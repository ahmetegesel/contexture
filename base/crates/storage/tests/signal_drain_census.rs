//! The signal drain census: every filesystem mutation of the file driver's write path, the
//! front door's staged writes, and the lock protocol sits inside a held cell guard region or in
//! the pinned allow table with its reason. The checker is exercised on a planted unwrapped write
//! and a wrapped control, and every guard region and allow count is pinned.

#![cfg(test)]

use std::collections::BTreeMap;

const BATCH: &str = include_str!("../src/posix/batch.rs");
const WRITE: &str = include_str!("../src/posix/write.rs");
const UNDO: &str = include_str!("../src/posix/undo.rs");
const SWEEP: &str = include_str!("../src/posix/sweep.rs");
const HELD: &str = include_str!("../src/posix/held.rs");
const LOCKDIR: &str = include_str!("../src/lockdir.rs");
const GATE: &str = include_str!("../src/resolver/gate.rs");
const FREEZE: &str = include_str!("../src/resolver/freeze.rs");
const RESOLVER: &str = include_str!("../src/resolver/mod.rs");
const FRONT: &str = include_str!("../src/front.rs");
const REGISTRY: &str = include_str!("../src/registry.rs");

const FILES: &[(&str, &str)] = &[
    ("posix/batch.rs", BATCH),
    ("posix/write.rs", WRITE),
    ("posix/undo.rs", UNDO),
    ("posix/sweep.rs", SWEEP),
    ("posix/held.rs", HELD),
    ("lockdir.rs", LOCKDIR),
    ("resolver/gate.rs", GATE),
    ("resolver/freeze.rs", FREEZE),
    ("resolver/mod.rs", RESOLVER),
    ("front.rs", FRONT),
    ("registry.rs", REGISTRY),
];

const TOKENS: &[&str] = &[
    "fs::write",
    "create_dir",
    "remove_dir",
    "remove_file",
    "hard_link",
    "OpenOptions",
    "File::create",
    "create_new",
    "mkdir_p",
    "mkdir_private",
    "remove_file_with",
    "remove_tree_with",
    "remove_tree",
    "replace(",
    "replace_with",
    "move_entry_with",
    "copy_file",
    "copy_tree",
    "sync_dir",
    "prune",
    "lift",
    "settle_all",
    "settle_dead",
    "remove_stage",
    "write_all",
    "flush",
    "io::copy",
];

struct Allow {
    file: &'static str,
    func: &'static str,
    token: &'static str,
    count: usize,
    reason: &'static str,
}

const ALLOW: &[Allow] = &[
    Allow {
        file: "posix/batch.rs",
        func: "batch",
        token: "lift",
        count: 1,
        reason: "Drv::lift wraps its own parent mkdir_p, move_entry_with and fallback_drop in held.with",
    },
    Allow {
        file: "posix/write.rs",
        func: "namespace_lock_folder",
        token: "mkdir_p",
        count: 1,
        reason: "the namespace lock folder is made before the namespace lock is taken, the lock protocol guarded by lockdir and the own-pid registry lease, never a value write of the change",
    },
    Allow {
        file: "posix/write.rs",
        func: "lift_for",
        token: "lift",
        count: 1,
        reason: "Drv::lift wraps its own parent mkdir_p, move_entry_with and fallback_drop in held.with; lift_for stays outside any cell lock because its error paths call unlock",
    },
    Allow {
        file: "posix/write.rs",
        func: "prune",
        token: "remove_dir",
        count: 1,
        reason: "prune is called only under held.with in write_delete and from undo Log::prune under settle_state's cell lock",
    },
    Allow {
        file: "posix/write.rs",
        func: "promote",
        token: "lift",
        count: 1,
        reason: "Drv::lift wraps its own parent mkdir_p, move_entry_with and fallback_drop in held.with",
    },
    Allow {
        file: "resolver/gate.rs",
        func: "write_staged",
        token: "write_all",
        count: 2,
        reason: "write_staged is called only from kv_stage while holding the front cell lock",
    },
    Allow {
        file: "resolver/mod.rs",
        func: "run_driver",
        token: "write_all",
        count: 1,
        reason: "writes the extension child's stdin pipe, not a filesystem mutation of the record",
    },
    Allow {
        file: "resolver/mod.rs",
        func: "probe",
        token: "write_all",
        count: 2,
        reason: "writes the move probe's answer file, a read-only probe of the source driver, not a write step of the record",
    },
    Allow {
        file: "resolver/mod.rs",
        func: "exec",
        token: "write_all",
        count: 3,
        reason: "writes the extension child's stdin pipe and the live output sink, not a filesystem mutation of the record",
    },
    Allow {
        file: "front.rs",
        func: "err_line",
        token: "write_all",
        count: 1,
        reason: "writes the error sink, not a filesystem mutation of the record",
    },
    Allow {
        file: "front.rs",
        func: "err_raw",
        token: "write_all",
        count: 1,
        reason: "writes the error sink, not a filesystem mutation of the record",
    },
    Allow {
        file: "front.rs",
        func: "own_out",
        token: "write_all",
        count: 1,
        reason: "writes the answer sink, not a filesystem mutation of the record",
    },
    Allow {
        file: "front.rs",
        func: "call",
        token: "write_all",
        count: 1,
        reason: "writes the error sink, not a filesystem mutation of the record",
    },
    Allow {
        file: "posix/undo.rs",
        func: "move_with",
        token: "replace_with",
        count: 1,
        reason: "move_with is called only from Log::rollback under settle_state's cell lock or settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "move_with",
        token: "copy_tree",
        count: 1,
        reason: "move_with is called only from Log::rollback under settle_state's cell lock or settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "move_with",
        token: "remove_tree_with",
        count: 1,
        reason: "move_with is called only from Log::rollback under settle_state's cell lock or settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "rollback",
        token: "remove_file_with",
        count: 1,
        reason: "Log::rollback runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "rollback",
        token: "remove_dir",
        count: 1,
        reason: "Log::rollback runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "prune",
        token: "prune",
        count: 1,
        reason: "Log::prune runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "settle",
        token: "prune",
        count: 1,
        reason: "Log::settle runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "settle",
        token: "replace_with",
        count: 1,
        reason: "Log::settle runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "settle_all",
        token: "remove_stage",
        count: 1,
        reason: "settle_all is called only from settle_dead and recover, each under self.held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "remove_stage",
        token: "remove_tree_with",
        count: 1,
        reason: "remove_stage runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "remove_stage",
        token: "remove_file_with",
        count: 1,
        reason: "remove_stage runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "remove_stage",
        token: "remove_dir",
        count: 1,
        reason: "remove_stage runs under settle_state's cell lock or under settle_all under held.with",
    },
    Allow {
        file: "posix/undo.rs",
        func: "recover_for_read",
        token: "settle_dead",
        count: 1,
        reason: "settle_dead wraps settle_all in self.held.with",
    },
    Allow {
        file: "posix/sweep.rs",
        func: "sw_move",
        token: "replace_with",
        count: 1,
        reason: "sw_move is called only from sw_batch inside per-item held.with closures",
    },
    Allow {
        file: "posix/sweep.rs",
        func: "sw_move",
        token: "copy_tree",
        count: 1,
        reason: "sw_move is called only from sw_batch inside per-item held.with closures",
    },
    Allow {
        file: "posix/sweep.rs",
        func: "sw_move",
        token: "remove_tree_with",
        count: 1,
        reason: "sw_move is called only from sw_batch inside per-item held.with closures",
    },
    Allow {
        file: "posix/held.rs",
        func: "disk_unlock_parts",
        token: "remove_dir",
        count: 1,
        reason: "disk_unlock_parts runs from release_released after the batch claim and from the drain after removing the claim directly under the held registry guard before the exit seam",
    },
    Allow {
        file: "posix/held.rs",
        func: "settle_state",
        token: "remove_file_with",
        count: 1,
        reason: "settle_state runs under the cell lock via with_cell in Guard::settle and under the drain's held driver cell guard",
    },
    Allow {
        file: "posix/held.rs",
        func: "settle_state",
        token: "remove_stage",
        count: 1,
        reason: "settle_state runs under the cell lock via with_cell in Guard::settle and under the drain's held driver cell guard",
    },
    Allow {
        file: "lockdir.rs",
        func: "guard",
        token: "OpenOptions",
        count: 1,
        reason: "the lock protocol's OS guard file, the lock protocol runs outside the value cell lock by design since the take waits up to the handed lock wait",
    },
    Allow {
        file: "lockdir.rs",
        func: "make",
        token: "create_dir",
        count: 1,
        reason: "the lock protocol makes the lock folder and writes its holder pid and start token under the guard",
    },
    Allow {
        file: "lockdir.rs",
        func: "make",
        token: "fs::write",
        count: 2,
        reason: "the lock protocol makes the lock folder and writes its holder pid and start token under the guard",
    },
    Allow {
        file: "lockdir.rs",
        func: "make",
        token: "remove_tree",
        count: 1,
        reason: "the lock protocol removes a lock whose holder pid could not be written under the guard",
    },
    Allow {
        file: "lockdir.rs",
        func: "attempt",
        token: "remove_tree",
        count: 3,
        reason: "the lock protocol removes a dead or own-pid lock under the OS guard before taking it",
    },
    Allow {
        file: "lockdir.rs",
        func: "release_steps",
        token: "remove_tree",
        count: 1,
        reason: "the lock protocol removes the lock folder while its pid names the releaser under the OS guard",
    },
    Allow {
        file: "resolver/freeze.rs",
        func: "freeze_drain",
        token: "remove_tree",
        count: 1,
        reason: "public standalone freeze_drain wrapper has no Front cell; the front-door move_take path calls freeze_drain_inner and removes the marker under the front cell guard with the same refusal bytes",
    },
    Allow {
        file: "front.rs",
        func: "release_held",
        token: "remove_file",
        count: 2,
        reason: "release_held runs only under the front cell lock, from Front::finish's held() guard or the registry drain's retained front cell guard",
    },
    Allow {
        file: "front.rs",
        func: "release_held",
        token: "remove_tree",
        count: 1,
        reason: "release_held runs only under the front cell lock, from Front::finish's held() guard or the registry drain's retained front cell guard",
    },
    Allow {
        file: "front.rs",
        func: "mktemp_nonce",
        token: "OpenOptions",
        count: 1,
        reason: "mktemp_nonce is called only from open_stage while holding the front cell lock",
    },
    Allow {
        file: "front.rs",
        func: "mktemp_nonce",
        token: "create_new",
        count: 1,
        reason: "mktemp_nonce is called only from open_stage while holding the front cell lock",
    },
    Allow {
        file: "registry.rs",
        func: "drain_holds",
        token: "remove_file",
        count: 1,
        reason: "drain_holds removes held Path files under the registry guard while every settled front and driver cell guard is held; these are the drain's cleanup paths, not a writer step",
    },
    Allow {
        file: "registry.rs",
        func: "drain_holds",
        token: "remove_tree",
        count: 1,
        reason: "drain_holds removes held Path folders under the registry guard while every settled front and driver cell guard is held; these are the drain's cleanup paths, not a writer step",
    },
];

// Every guard region (held.with, held(), cell.lock()) in each production source is pinned.
const GUARD_COUNTS: &[(&str, usize)] = &[
    ("posix/batch.rs", 9),
    ("posix/write.rs", 15),
    ("posix/undo.rs", 3),
    ("posix/sweep.rs", 3),
    ("posix/held.rs", 1),
    ("lockdir.rs", 0),
    ("resolver/gate.rs", 5),
    ("resolver/freeze.rs", 7),
    ("resolver/mod.rs", 2),
    ("front.rs", 2),
    ("registry.rs", 2),
];

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().unwrap_or(src)
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Blank out comments and string literals byte for byte, keeping newlines and byte offsets.
fn sanitize(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = vec![b' '; b.len()];
    let mut i = 0;
    let mut line_comment = false;
    let mut block_comment = false;
    let mut in_string = false;
    while i < b.len() {
        let c = b[i];
        if line_comment {
            if c == b'\n' {
                out[i] = b'\n';
                line_comment = false;
            }
            i += 1;
            continue;
        }
        if block_comment {
            if c == b'*' && i + 1 < b.len() && b[i + 1] == b'/' {
                i += 2;
                block_comment = false;
                continue;
            }
            if c == b'\n' {
                out[i] = b'\n';
            }
            i += 1;
            continue;
        }
        if in_string {
            if c == b'\\' && i + 1 < b.len() {
                if b[i + 1] == b'\n' {
                    out[i + 1] = b'\n';
                }
                i += 2;
                continue;
            }
            if c == b'"' {
                in_string = false;
                i += 1;
                continue;
            }
            if c == b'\n' {
                out[i] = b'\n';
            }
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2;
            line_comment = true;
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            block_comment = true;
            continue;
        }
        if c == b'"' {
            in_string = true;
            i += 1;
            continue;
        }
        out[i] = c;
        i += 1;
    }
    String::from_utf8(out).unwrap_or_default()
}

fn match_close(san: &str, open: usize) -> usize {
    let b = san.as_bytes();
    let mut depth = 0i32;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    san.len().saturating_sub(1)
}

struct Regions {
    spans: Vec<(usize, usize)>,
    count: usize,
}

impl Regions {
    fn covers(&self, off: usize) -> bool {
        self.spans
            .iter()
            .any(|&(start, end)| off >= start && off <= end)
    }
}

fn regions(prod: &str, san: &str) -> Regions {
    let line_count = san.lines().count().max(1);
    let mut starts = Vec::with_capacity(line_count);
    starts.push(0usize);
    for (i, &c) in san.as_bytes().iter().enumerate() {
        if c == b'\n' {
            starts.push(i + 1);
        }
    }
    let line_of = |off: usize| -> usize {
        match starts.binary_search(&off) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    };
    let line_end = |l: usize| -> usize {
        if l + 1 < starts.len() {
            starts[l + 1].saturating_sub(1)
        } else {
            san.len().saturating_sub(1)
        }
    };
    let mut depth_before = vec![0i32; line_count + 1];
    let mut depth_after = vec![0i32; line_count + 1];
    let mut depth = 0i32;
    for (l, line) in san.lines().enumerate() {
        depth_before[l] = depth;
        let mut delta = 0i32;
        for &c in line.as_bytes() {
            if c == b'{' {
                delta += 1;
            } else if c == b'}' {
                delta -= 1;
            }
        }
        depth += delta;
        depth_after[l] = depth;
    }
    let mut raw: Vec<(usize, usize, &'static str)> = Vec::new();
    let bytes = san.as_bytes();
    let mut idx = 0;
    while let Some(pos) = san[idx..].find(".with(") {
        let dot = idx + pos;
        let before = san[..dot].trim_end();
        if before.ends_with("held") {
            let open = dot + ".with".len();
            let close = match_close(san, open);
            let start = dot.saturating_sub("held".len());
            raw.push((start, close, "held.with"));
        }
        idx = dot + 1;
    }
    let mut idx = 0;
    while let Some(pos) = san[idx..].find(".held()") {
        let at = idx + pos;
        let start = line_of(at);
        let d = depth_before[start];
        let mut end = line_count - 1;
        for (l, &d_after) in depth_after
            .iter()
            .enumerate()
            .take(line_count)
            .skip(start + 1)
        {
            if d_after < d {
                end = l;
                break;
            }
        }
        raw.push((starts[start], line_end(end), "held()"));
        idx = at + 1;
    }
    let mut idx = 0;
    while let Some(pos) = san[idx..].find("cell.lock()") {
        let at = idx + pos;
        let start = line_of(at);
        let d = depth_before[start];
        let mut end = line_count - 1;
        for (l, &d_after) in depth_after
            .iter()
            .enumerate()
            .take(line_count)
            .skip(start + 1)
        {
            if d_after < d {
                end = l;
                break;
            }
        }
        raw.push((starts[start], line_end(end), "cell.lock()"));
        idx = at + 1;
    }
    let _ = prod;
    let _ = bytes;
    let spans = raw.iter().map(|&(start, end, _)| (start, end)).collect();
    Regions {
        spans,
        count: raw.len(),
    }
}

fn token_at(line: &[u8], idx: usize, token: &str) -> bool {
    let tb = token.as_bytes();
    if idx + tb.len() > line.len() || &line[idx..idx + tb.len()] != tb {
        return false;
    }
    if idx > 0 && is_ident(line[idx - 1]) && is_ident(tb[0]) {
        return false;
    }
    if let Some(&next) = line.get(idx + tb.len()) {
        if is_ident(*tb.last().unwrap_or(&b' ')) && is_ident(next) {
            return false;
        }
    }
    if token == "replace(" {
        if idx > 0 && line[idx - 1] == b'.' {
            return false;
        }
        if line[..idx].ends_with(b"mem::") {
            return false;
        }
    }
    true
}

fn fn_name(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut idx = 0;
    while let Some(pos) = line[idx..].find("fn ") {
        let at = idx + pos + 3;
        let mut end = at;
        while end < bytes.len() && is_ident(bytes[end]) {
            end += 1;
        }
        if end > at {
            return Some(line[at..end].to_string());
        }
        idx = at;
    }
    None
}

struct ScanResult {
    findings: Vec<String>,
    allow_observed: Vec<usize>,
    region_counts: BTreeMap<String, usize>,
}

fn scan_source(file: &str, src: &str, allow: &[Allow]) -> ScanResult {
    let prod = production(src);
    let san = sanitize(prod);
    let regs = regions(prod, &san);
    let mut findings = Vec::new();
    let mut allow_observed = vec![0usize; allow.len()];
    let mut current_fn = String::new();
    let mut in_use = false;
    let mut sorted_tokens: Vec<&str> = TOKENS.to_vec();
    sorted_tokens.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let mut line_start = 0usize;
    for (l, line) in san.lines().enumerate() {
        let this_line_start = line_start;
        line_start += line.len() + 1;
        if let Some(name) = fn_name(line) {
            current_fn = name;
        }
        let trimmed = line.trim_start();
        if in_use {
            if line.contains(';') {
                in_use = false;
            }
            continue;
        }
        if trimmed.starts_with("use ") || trimmed.starts_with("pub use ") {
            in_use = !line.contains(';');
            continue;
        }
        let lb = line.as_bytes();
        let mut covered = vec![false; lb.len()];
        for token in &sorted_tokens {
            let mut from = 0usize;
            while let Some(rel) = line[from..].find(token) {
                let at = from + rel;
                from = at + 1;
                if covered[at] {
                    continue;
                }
                if !token_at(lb, at, token) {
                    continue;
                }
                let before = line[..at].trim_end();
                if before.ends_with("fn") {
                    continue;
                }
                for c in covered.iter_mut().skip(at).take(token.len()) {
                    *c = true;
                }
                if !regs.covers(this_line_start + at) {
                    let mut matched = false;
                    for (i, a) in allow.iter().enumerate() {
                        if a.file == file && a.func == current_fn && a.token == *token {
                            allow_observed[i] += 1;
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        findings.push(format!(
                            "{file}:{}: {token} outside a held cell guard and not in the allow table (function {current_fn})",
                            l + 1
                        ));
                    }
                }
            }
        }
    }
    let mut region_counts = BTreeMap::new();
    region_counts.insert(file.to_string(), regs.count);
    ScanResult {
        findings,
        allow_observed,
        region_counts,
    }
}

#[test]
fn every_write_step_sits_inside_a_held_cell_guard_or_the_pinned_allow_table() {
    let mut findings = Vec::new();
    let mut observed = vec![0usize; ALLOW.len()];
    let mut counts = BTreeMap::new();
    for (file, src) in FILES {
        let r = scan_source(file, src, ALLOW);
        findings.extend(r.findings);
        for (i, n) in r.allow_observed.iter().enumerate() {
            observed[i] += n;
        }
        counts.extend(r.region_counts);
    }
    assert!(
        findings.is_empty(),
        "unwrapped write steps outside a held cell guard:\n{}",
        findings.join("\n")
    );
    for (i, a) in ALLOW.iter().enumerate() {
        assert!(
            !a.reason.is_empty(),
            "allow entry {}({}) {} carries its reason",
            a.file,
            a.func,
            a.token
        );
        assert_eq!(
            observed[i], a.count,
            "allow entry {}({}) {} count",
            a.file, a.func, a.token
        );
    }
    let pinned: BTreeMap<String, usize> = GUARD_COUNTS
        .iter()
        .map(|(f, n)| ((*f).to_string(), *n))
        .collect();
    assert_eq!(
        counts, pinned,
        "the guard region counts per source are pinned"
    );
    assert!(
        !production(WRITE).contains("io::copy"),
        "the put temp copy is chunked under the cell lock, never std::io::copy"
    );
}

#[test]
fn the_census_checker_flags_an_unwrapped_write_and_accepts_a_wrapped_control() {
    let bad = "fn plant(d: &Drv, f: &mut std::fs::File, p: &[u8]) {\n    let _ = std::fs::write(path_of(p), b\"x\");\n    let _ = f.write_all(b\"x\");\n    let _ = f.flush();\n}\n";
    let r = scan_source("synthetic.rs", bad, ALLOW);
    assert_eq!(r.findings.len(), 3, "{:?}", r.findings);
    assert!(
        r.findings[0].contains("synthetic.rs:2: fs::write"),
        "{:?}",
        r.findings
    );
    assert!(
        r.findings[1].contains("synthetic.rs:3: write_all"),
        "{:?}",
        r.findings
    );
    assert!(
        r.findings[2].contains("synthetic.rs:4: flush"),
        "{:?}",
        r.findings
    );
    let good = "fn plant(d: &Drv, f: &mut std::fs::File, p: &[u8]) {\n    d.held.with(|_st| {\n        let _ = std::fs::write(path_of(p), b\"x\");\n        let _ = f.write_all(b\"x\");\n        let _ = f.flush();\n    });\n}\n";
    let r = scan_source("synthetic.rs", good, ALLOW);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    let same_line = "fn plant(d: &Drv, f: &mut std::fs::File) {\n    d.held.with(|_st| {\n        let _ = f.write_all(b\"x\");\n    }) && f.flush().is_ok();\n}\n";
    let r = scan_source("synthetic.rs", same_line, ALLOW);
    assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
    assert!(
        r.findings[0].contains("synthetic.rs:4: flush"),
        "{:?}",
        r.findings
    );
    let same_line_good = "fn plant(d: &Drv, f: &mut std::fs::File) {\n    d.held.with(|_st| { let _ = f.write_all(b\"x\"); f.flush() });\n}\n";
    let r = scan_source("synthetic.rs", same_line_good, ALLOW);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
}

#[test]
fn release_released_holds_no_filesystem_mutation() {
    let prod = production(HELD);
    let start = prod
        .find("pub(crate) fn release_released(")
        .expect("release_released is present");
    let rest = &prod[start..];
    let end = rest.find("\n}\n").map(|i| i + 3).unwrap_or(rest.len());
    let body = sanitize(&rest[..end]);
    for token in TOKENS {
        assert!(
            !body.contains(token),
            "release_released names the filesystem token {token}; it is memory only"
        );
    }
    assert!(!prod.contains("fn settle_cell("));
    assert!(prod.contains("pub(crate) fn settle_state("));
    assert!(prod.contains("pub(crate) fn release_released("));
}
