//! The human's answer (cfg_answer, cfg_answer_value): a question only the human answers, asked
//! only when stdin and stderr are both terminals or CTX_PACKAGE_TTY names a file read as the
//! terminal (the test seam); never the controlling terminal, so a harness shell never blocks;
//! with no terminal one stderr line relays the question, rc 1, never a default. Nothing is
//! written in any case.

use std::io::{IsTerminal, Read, Write};

use ctx_storage::sys::{env_bytes, is_file, path_of, q, readable};

fn ask(b: &[u8]) {
    let _ = std::io::stderr().write_all(b);
}

/// The input the answer reads: the seam's file, or stdin when both stdin and stderr are
/// terminals; the refusal's rc otherwise, its line printed.
fn input(label: &[u8], relay: &[u8]) -> Result<Box<dyn Read>, i32> {
    let seam = env_bytes("CTX_PACKAGE_TTY");
    if !seam.is_empty() {
        if !is_file(&seam) || !readable(&seam) {
            ask(&q(&[label, b": the answer cannot be read: CTX_PACKAGE_TTY names no readable file\n"]));
            return Err(2);
        }
        return std::fs::File::open(path_of(&seam)).map(|f| Box::new(f) as Box<dyn Read>).map_err(|_| 2);
    }
    if !(std::io::stdin().is_terminal() && std::io::stderr().is_terminal()) {
        ask(&q(&[label, b": ", relay, b"\n"]));
        return Err(1);
    }
    ctx_storage::sys::stdin_reader().map_err(|_| 2)
}

/// One line as the shell's read -r takes it, a byte at a time so nothing past it is taken; none
/// at the end of the input before a newline.
fn line(r: &mut dyn Read) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    loop {
        match r.read(&mut b) {
            Ok(0) => return None,
            Ok(_) if b[0] == b'\n' => return Some(out),
            Ok(_) => out.push(b[0]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}

fn answer(word: &[u8]) -> i32 {
    match ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(&q(&[word, b"\n"]))) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

/// cfg_answer <label> <subject> <word1> <flag1> <word2> <flag2>: the chosen word on stdout.
pub fn choice(label: &[u8], subject: &[u8], w1: &[u8], f1: &[u8], w2: &[u8], f2: &[u8]) -> i32 {
    match choose(label, subject, w1, f1, w2, f2) {
        Ok(w) => answer(&w),
        Err(rc) => rc,
    }
}

/// The chosen word, or the exit code of a question no one answered (its line printed).
pub fn choose(label: &[u8], subject: &[u8], w1: &[u8], f1: &[u8], w2: &[u8], f2: &[u8]) -> Result<Vec<u8>, i32> {
    let relay = q(&[subject, b"; this needs the human's answer, ", w1, b" (", f1, b") or ", w2, b" (", f2, b"): relay the question and run it again with the flag the human chooses (the answer is the human's, never a default)"]);
    let mut r = input(label, &relay)?;
    let mut prompt = q(&[label, b": ", subject, b"; answer ", w1, b" or ", w2, b": "]);
    loop {
        ask(&prompt);
        let Some(l) = line(&mut r) else {
            ask(&q(&[b"\n", label, b": no answer was read; answer ", w1, b" or ", w2, b", or run it again with ", f1, b" or ", f2, b" as the human chooses\n"]));
            return Err(1);
        };
        let l: Vec<u8> = l.into_iter().filter(|c| !b" \t\r".contains(c)).collect();
        if l == w1 || l == w2 {
            return Ok(l);
        }
        prompt = q(&[label, b": '", &l, b"' is no answer; answer ", w1, b" or ", w2, b": "]);
    }
}

/// cfg_answer_value <label> <subject> <flag>: one value, its carriage returns removed and its
/// edges' blanks trimmed, on stdout.
pub fn value(label: &[u8], subject: &[u8], flag: &[u8]) -> i32 {
    match value_of(label, subject, flag) {
        Ok(v) => answer(&v),
        Err(rc) => rc,
    }
}

/// The value, or the exit code of a question no one answered (its line printed).
pub fn value_of(label: &[u8], subject: &[u8], flag: &[u8]) -> Result<Vec<u8>, i32> {
    let relay = q(&[subject, b"; this needs the human's answer, a value given as ", flag, b": relay the question and run it again with the value the human chooses (the answer is the human's, never a default)"]);
    let mut r = input(label, &relay)?;
    let mut prompt = q(&[label, b": ", subject, b"; answer a value: "]);
    loop {
        ask(&prompt);
        let Some(l) = line(&mut r) else {
            ask(&q(&[b"\n", label, b": no answer was read; answer a value, or run it again with ", flag, b" as the human chooses\n"]));
            return Err(1);
        };
        let l: Vec<u8> = l.into_iter().filter(|&c| c != b'\r').collect();
        let v = ctx_storage::conf::trim(&l);
        if !v.is_empty() {
            return Ok(v.to_vec());
        }
        prompt = q(&[label, b": an empty answer is no answer; answer a value: "]);
    }
}
