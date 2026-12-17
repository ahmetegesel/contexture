//! One module's search question: the module's data program run as a child of this binary for one
//! unit, exactly as today's search fan-out ran it, its answer's flattened result lines or the
//! child's failure as values. The loop knows the question's shape, never a module's record layout.

use std::io::Write;
use std::process::{Command, Stdio};

use ctx_core::contract::{ReadFailed, SearchLine};
use ctx_storage::sys::{is_file, path_of, placed, q};

/// One unit's search answer as flattened `results.<n>.<field>` lines, or the child's failure.
pub fn answer(
    root: &[u8],
    owner: &[u8],
    unit: &[u8],
    mode: &[u8],
    query: &[u8],
) -> Result<Vec<SearchLine>, ReadFailed> {
    let data = placed(&q(&[
        root,
        b"/.contexture/modules/",
        owner,
        b"/scripts/data",
    ]));
    if !is_file(&data) {
        return Err(failed(
            2,
            b"search: error: the unit module data script is not installed (ERR_DRIVER_NOT_FOUND)\n"
                .to_vec(),
        ));
    }
    let mut c = Command::new(path_of(&data));
    c.arg("search.query")
        .arg(path_of(unit))
        .arg("--limit=0")
        .arg(path_of(&q(&[b"--mode=", mode])));
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    ctx_storage::entry::child(&mut c);
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Err(failed(
                2,
                q(&[b"search: error: ", e.to_string().as_bytes(), b"\n"]),
            ))
        }
    };
    let payload = q(&[b"query=", &payload_escape(query), b"\n"]);
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(&payload);
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => {
            return Err(failed(
                2,
                q(&[b"search: error: ", e.to_string().as_bytes(), b"\n"]),
            ))
        }
    };
    if !out.status.success() {
        return Err(failed(out.status.code().unwrap_or(2), out.stderr));
    }
    let flat = match ctx_storage::json::flatten(&out.stdout) {
        Ok(f) => f,
        Err(e) => return Err(failed(2, q(&[b"json.awk: error: ", &e, b"\n"]))),
    };
    let mut lines = Vec::new();
    for l in flat.split(|&c| c == b'\n') {
        let Some(eq) = l.iter().position(|&c| c == b'=') else {
            continue;
        };
        let path = &l[..eq];
        let Some(rest) = path.strip_prefix(b"results.") else {
            continue;
        };
        let Some(dot) = rest.iter().position(|&c| c == b'.') else {
            continue;
        };
        let Ok(index) = String::from_utf8_lossy(&rest[..dot]).parse::<usize>() else {
            continue;
        };
        let field = &rest[dot + 1..];
        if !matches!(
            field,
            b"entity_type" | b"entity_id" | b"section" | b"snippet"
        ) {
            continue;
        }
        lines.push(SearchLine {
            index,
            field: field.to_vec(),
            value: l[eq + 1..].to_vec(),
        });
    }
    Ok(lines)
}

fn failed(code: i32, line: Vec<u8>) -> ReadFailed {
    ReadFailed { code, line }
}

fn payload_escape(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c => o.push(c),
        }
    }
    o
}
