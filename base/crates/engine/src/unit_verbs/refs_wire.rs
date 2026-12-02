//! The ref values a verb takes: the compressed view form's refusal, a retired form's full
//! address (the migration's suggest classes), the full address shape (the storage library's one
//! check), and whether each target exists through its owner's get.

use std::io::Write;
use std::process::{Command, Stdio};

use ctx_record::engine::ref_shape_ok;
use ctx_storage::sys::{path_of, placed};

use crate::discovery::is_builtin;
use crate::listing::{module_dir, modules, Drawer};

use super::wire::{cat, line};

/// The payload escape a refusal names a value by: a backslash pair as one backslash, then the
/// newline, tab, and carriage return.
pub fn esc(v: &[u8]) -> Vec<u8> {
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

/// vb_ref_ok: the compressed view form's refusal, then a retired form's, then the full address
/// shape. The value's quotes are dropped for the suggestion alone; the shape check reads the
/// value as given.
pub fn ok(root: &[u8], label: &[u8], value: &[u8], unit: &[u8]) -> Option<i32> {
    let mut v = value;
    if v.len() >= 2 && v.first() == Some(&b'"') && v.last() == Some(&b'"') {
        v = &v[1..v.len() - 1];
    }
    if let Some(rest) = v.strip_prefix(b"~/") {
        line(&cat(&[
            label,
            b": error: malformed ref '",
            &esc(value),
            b"': a compressed view form; a reference is a full address <owner>#<path>; write unit#",
            unit,
            b"/",
            rest,
            b" (ERR_INVALID_ARGUMENT)",
        ]));
        return Some(1);
    }
    if let Some(full) = suggest(root, v, unit).or_else(|| general(v, unit)) {
        line(&cat(&[
            label,
            b": error: malformed ref '",
            &esc(value),
            b"': a reference is a full address <owner>#<path>; write ",
            &full,
            b" (ERR_INVALID_ARGUMENT)",
        ]));
        return Some(1);
    }
    if !ref_shape_ok(value) {
        line(&cat(&[label, b": error: malformed ref '", &esc(value), b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)"]));
        return Some(1);
    }
    None
}

/// The full address a retired form is written as, the retired migration's suggest classes: the migration's
/// own table, so a write's suggestion and a migration's rewrite name the same address. Nothing
/// for a value no class rewrites.
pub(crate) fn suggest(root: &[u8], t: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    // a caller with no unit (refs-to) rewrites under a stand in no unit slug can be, then names
    // <unit> in the answer
    let stand = unit == b"<unit>";
    let u: &[u8] = if stand { b".unit." } else { unit };
    // MG_REPOS is read for a corpus doc path alone, as vb_ref_full read it
    let repos = if t.strip_prefix(b"./").unwrap_or(t).starts_with(b"docs/") {
        repos(root)
    } else {
        Vec::new()
    };
    let out = classify(t, u, &repos)?;
    // a rewrite whose address is not an address (a pointer glued to text) stays as it stands
    if (out.starts_with(b"unit#") || out.starts_with(b"store#") || out.starts_with(b"docs#"))
        && !addr_ok(&out)
    {
        return None;
    }
    if stand {
        if let Some(rest) = out.strip_prefix(b"unit#.unit./") {
            return Some(cat(&[b"unit#<unit>/", rest]));
        }
    }
    Some(out)
}

/// The retired short owners a value names with no path: the general form the refusal names.
fn general(t: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    let h = t.iter().position(|&c| c == b'#')?;
    let owner = &t[..h];
    if !matches!(
        owner,
        b"journal" | b"knowledge" | b"backlog" | b"lane" | b"task" | b"finding" | b"entry"
    ) {
        return None;
    }
    Some(cat(&[b"unit#", unit, b"/<entry|task|finding|lane>/<id>"]))
}

/// The drawer's own ctx answering a program this wire names: a ref owner's get, and the docs
/// module's index read for a retired docs path's suggestion, the two starts the shell made.
fn ctx_run(root: &[u8], args: &[&[u8]]) -> Option<std::process::Output> {
    let bin = placed(&cat(&[root, b"/.contexture/ctx"]));
    if !ctx_storage::sys::is_file(&bin) {
        return None;
    }
    let mut c = Command::new(path_of(&bin));
    for a in args {
        c.arg(path_of(a));
    }
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    ctx_storage::entry::child(&mut c);
    c.output().ok()
}

/// MG_REPOS: the corpus repositories the docs module lists, the one read vb_ref_full makes.
fn repos(root: &[u8]) -> Vec<Vec<u8>> {
    let Some(o) = ctx_run(root, &[b"docs", b"query", b"--index"]) else {
        return Vec::new();
    };
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for l in o.stdout.split(|&c| c == b'\n') {
        let mut w = l
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|x| !x.is_empty());
        let Some(first) = w.next() else { continue };
        if first == b"index" || w.next().is_none() {
            continue;
        }
        if !seen.iter().any(|s| s == first) {
            seen.push(first.to_vec());
        }
    }
    seen
}

/// The exclusions and placeholders the table pins, then the classes in the migration's order; the
/// suggest mode reads every token as a REF value's first token (inref 1), in no lane, every unit
/// held, and no address forward.
fn classify(t: &[u8], unit: &[u8], repos: &[Vec<u8>]) -> Option<Vec<u8>> {
    const EXCL: &[&[u8]] = &[
        b"task#nope",
        b"finding#NAME",
        b"lane#L",
        b"lane#L/journal#X",
    ];
    if EXCL.contains(&t) || is_placeholder(t) || prefix_only(t) || law(t) || url(t) || receipt(t) {
        return None;
    }
    if let Some(a) = md_short(t, unit) {
        return Some(a);
    }
    if t.starts_with(b"unit#") && t.len() > 5
        || t.starts_with(b"store#") && t.len() > 6
        || t.starts_with(b"docs#") && t.len() > 5
        || t.starts_with(b"file#") && t.len() > 5
    {
        return None;
    }
    if t.last() == Some(&b':') && t.len() >= 2 && t[t.len() - 2] != b':' {
        if let Some(a) = classify(&t[..t.len() - 1], unit, repos) {
            if a.starts_with(b"file#") || a.starts_with(b"docs#") {
                return Some(a);
            }
        }
    }
    if let Some(a) = ideas(t) {
        return Some(a);
    }
    if let Some(a) = corpus_doc(t, repos) {
        return Some(a);
    }
    if let Some(a) = short_owner(t, unit) {
        return Some(a);
    }
    if t.starts_with(b"lanes/") {
        if let Some(a) = in_unit_path(unit, t) {
            return Some(a);
        }
    }
    if another_owner(t) {
        return None;
    }
    if let Some(r) = t.strip_prefix(b"../") {
        if let Some(a) = in_unit_path(unit, r) {
            return Some(a);
        }
    }
    if storage_path(t) {
        return None;
    }
    if let Some(a) = file_line(t) {
        return Some(a);
    }
    if t.contains(&b'/') {
        return Some(cat(&[b"file#", t]));
    }
    if dotted_symbol(t) {
        return Some(cat(&[b"file#", t]));
    }
    if dotted_name(t) {
        return Some(cat(&[b"file#./", t]));
    }
    None
}

/// A placeholder pattern: a bracketed form, an ellipsis, or a one-letter lane's artifact.
fn is_placeholder(t: &[u8]) -> bool {
    if t.iter().any(|c| matches!(c, b'<' | b'>' | b'*')) || t.windows(3).any(|w| w == b"...") {
        return true;
    }
    let Some(r) = t.strip_prefix(b"lane#") else {
        return false;
    };
    let Some(sl) = r.iter().position(|&c| c == b'/') else {
        return false;
    };
    let (l, rest) = (&r[..sl], &r[sl + 1..]);
    l.len() == 1
        && l[0].is_ascii_alphabetic()
        && matches!(
            rest.split(|&c| c == b'#').next().unwrap_or_default(),
            b"recipe" | b"report" | b"journal"
        )
}

/// An owner with no path: `<owner>#`.
fn prefix_only(t: &[u8]) -> bool {
    const OWNERS: &[&[u8]] = &[
        b"lane",
        b"unit",
        b"task",
        b"journal",
        b"knowledge",
        b"backlog",
        b"finding",
        b"entry",
        b"store",
        b"docs",
        b"file",
        b"journal.md",
        b"knowledge.md",
        b"backlog.md",
        b"IDEAS.md",
    ];
    t.last() == Some(&b'#') && OWNERS.contains(&&t[..t.len() - 1])
}

/// A law pointer: @section#step.
fn law(t: &[u8]) -> bool {
    let Some(r) = t.strip_prefix(b"@") else {
        return false;
    };
    if r.is_empty() || !r[0].is_ascii_alphabetic() {
        return false;
    }
    let Some(h) = r.iter().position(|&c| c == b'#') else {
        return false;
    };
    h + 1 < r.len()
        && r[..h]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// A URL.
fn url(t: &[u8]) -> bool {
    if t.is_empty() || !t[0].is_ascii_alphabetic() {
        return false;
    }
    let Some(end) = t.iter().position(|&c| c == b':') else {
        return false;
    };
    end + 2 < t.len()
        && t[end + 1] == b'/'
        && t[end + 2] == b'/'
        && t[1..end]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-'))
}

/// A completion receipt's prefix: backlog/<slug>[:].
fn receipt(t: &[u8]) -> bool {
    let Some(r) = t.strip_prefix(b"backlog/") else {
        return false;
    };
    let r = r.strip_suffix(b":").unwrap_or(r);
    !r.is_empty()
        && r[0].is_ascii_alphanumeric()
        && r.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// The .md short forms: (file#)?(./)?<kind>.md#<id>.
fn md_short(t: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    let mut r = t;
    if let Some(x) = r.strip_prefix(b"file#") {
        r = x;
    }
    if let Some(x) = r.strip_prefix(b"./") {
        r = x;
    }
    for (lead, kind) in [
        (b"journal.md#".as_slice(), b"entry".as_slice()),
        (b"knowledge.md#", b"finding"),
        (b"backlog.md#", b"task"),
    ] {
        if let Some(id) = r.strip_prefix(lead).filter(|x| !x.is_empty()) {
            return Some(cat(&[b"unit#", unit, b"/", kind, b"/", id]));
        }
    }
    None
}

/// IDEAS.md, bare or with a slug.
fn ideas(t: &[u8]) -> Option<Vec<u8>> {
    if t == b"IDEAS.md" || t.ends_with(b"/IDEAS.md") {
        return Some(b"store#containers/ideas".to_vec());
    }
    let h = t.iter().position(|&c| c == b'#')?;
    let head = &t[..h];
    if head != b"IDEAS.md" && !head.ends_with(b"/IDEAS.md") {
        return None;
    }
    let id = &t[h + 1..];
    if id.is_empty() {
        return None;
    }
    Some(cat(&[b"store#ideas/", id]))
}

/// A corpus doc path: (./)?docs/<repo>/<slug>.md[#<id>|:<line>], its repo one the corpus lists.
fn corpus_doc(t: &[u8], repos: &[Vec<u8>]) -> Option<Vec<u8>> {
    let r = t.strip_prefix(b"./").unwrap_or(t);
    let rest = r.strip_prefix(b"docs/")?;
    let mut seg = rest.splitn(2, |&c| c == b'/');
    let repo = seg.next()?;
    let tail = seg.next()?;
    if !word(repo) || tail.is_empty() {
        return None;
    }
    if !repos.iter().any(|x| x == repo) {
        return None;
    }
    // <slug>.md, then an optional #<id> or :<line>
    let h = tail.iter().position(|&c| c == b'#' || c == b':');
    let (path, anchor) = match h {
        Some(i) => (&tail[..i], Some(&tail[i..])),
        None => (tail, None),
    };
    let slug = path.strip_suffix(b".md")?;
    if slug.is_empty() || !word(slug) {
        return None;
    }
    let id = match anchor {
        None => b"header".to_vec(),
        Some(a) if a[0] == b'#' && a.len() > 1 => a[1..].to_vec(),
        Some(a) if a[0] == b':' && a.len() > 1 && a[1].is_ascii_digit() => b"header".to_vec(),
        _ => return None,
    };
    Some(cat(&[b"docs#", repo, b"/", slug, b"/", &id]))
}

fn word(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// The retired short owners: journal#, knowledge#, backlog#, lane#, task#, finding#, entry#.
fn short_owner(t: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    for (lead, kind) in [
        (b"journal#".as_slice(), b"entry".as_slice()),
        (b"knowledge#", b"finding"),
        (b"backlog#", b"task"),
        (b"task#", b"task"),
        (b"finding#", b"finding"),
        (b"entry#", b"entry"),
    ] {
        if let Some(id) = t.strip_prefix(lead).filter(|x| !x.is_empty()) {
            return Some(cat(&[b"unit#", unit, b"/", kind, b"/", id]));
        }
    }
    let r = t.strip_prefix(b"lane#")?;
    if r.is_empty() {
        return None;
    }
    let sl = r.iter().position(|&c| c == b'/');
    let (l, rest) = match sl {
        Some(i) => (&r[..i], &r[i + 1..]),
        None => return None,
    };
    if l.is_empty() || rest.is_empty() {
        return None;
    }
    let mut it = rest.splitn(2, |&c| c == b'#');
    let art = it.next().unwrap_or_default();
    if !matches!(art, b"recipe" | b"report" | b"journal") {
        return None;
    }
    let mut path = cat(&[b"unit#", unit, b"/lane/", l, b"/", art]);
    if let Some(id) = it.next().filter(|x| !x.is_empty()) {
        path.extend_from_slice(&cat(&[b"/", id]));
    }
    Some(path)
}

/// in_unit: a path inside unit u's folder set as its unit address.
fn in_unit_path(u: &[u8], r: &[u8]) -> Option<Vec<u8>> {
    for (lead, kind) in [
        (b"journal.md#".as_slice(), b"entry".as_slice()),
        (b"backlog.md#", b"task"),
        (b"knowledge.md#", b"finding"),
    ] {
        if let Some(id) = r.strip_prefix(lead).filter(|x| !x.is_empty()) {
            return Some(cat(&[b"unit#", u, b"/", kind, b"/", id]));
        }
    }
    let rest = r.strip_prefix(b"lanes/")?;
    let sl = rest.iter().position(|&c| c == b'/')?;
    let (l, tail) = (&rest[..sl], &rest[sl + 1..]);
    if l.is_empty() || tail.is_empty() {
        return None;
    }
    let h = tail.iter().position(|&c| c == b'#');
    let (art, id) = match h {
        Some(i) => (&tail[..i], Some(&tail[i + 1..])),
        None => (tail, None),
    };
    let art = art.strip_suffix(b".md").unwrap_or(art);
    if !matches!(art, b"recipe" | b"journal" | b"report") {
        return None;
    }
    let mut path = cat(&[b"unit#", u, b"/lane/", l, b"/", art]);
    if let Some(i) = id.filter(|x| !x.is_empty()) {
        path.extend_from_slice(&cat(&[b"/", i]));
    }
    Some(path)
}

/// An address of another owner: <owner>#<path>, an owner of lowercase letters, digits, and
/// underscore and dash.
fn another_owner(t: &[u8]) -> bool {
    let Some(h) = t.iter().position(|&c| c == b'#') else {
        return false;
    };
    if h == 0 || h + 1 >= t.len() {
        return false;
    }
    let o = &t[..h];
    (o[0].is_ascii_lowercase() || o[0].is_ascii_digit())
        && o.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// A record storage path: (.contexture/)?(sessions|units)/<unit>/<path>.
fn storage_path(t: &[u8]) -> bool {
    if t.iter().any(|&c| c <= 0x20 || c == 0x7f || c == b'"') {
        return false;
    }
    let r = t.strip_prefix(b".contexture/").unwrap_or(t);
    let rest = match r
        .strip_prefix(b"sessions/")
        .or_else(|| r.strip_prefix(b"units/"))
    {
        Some(x) => x,
        None => return false,
    };
    rest.iter().position(|&c| c == b'/').is_some_and(|i| {
        i > 0
            && (rest[0].is_ascii_alphanumeric())
            && rest[..i]
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    })
}

/// A file path with a line anchor: <path>:<line>.
fn file_line(t: &[u8]) -> Option<Vec<u8>> {
    let colon = t.iter().rposition(|&c| c == b':')?;
    if colon + 1 >= t.len()
        || !t[colon + 1].is_ascii_digit()
        || !t[colon + 1..]
            .iter()
            .all(|&c| c.is_ascii_digit() || matches!(c, b',' | b':' | b'-'))
    {
        return None;
    }
    let r = &t[..colon];
    let dotted = {
        let Some(dot) = r.iter().rposition(|&c| c == b'.') else {
            return None;
        };
        dot > 0
            && dot + 1 < r.len()
            && r[dot + 1].is_ascii_alphabetic()
            && r[dot + 1..].iter().all(u8::is_ascii_alphanumeric)
    };
    if r.contains(&b'/') {
        return Some(cat(&[b"file#", r]));
    }
    if dotted || (r.first() == Some(&b'.') && r.len() > 1 && r[1].is_ascii_alphabetic()) {
        return Some(cat(&[b"file#./", r]));
    }
    None
}

/// A root file address with a symbol: <name>.<ext>#<symbol>.
fn dotted_symbol(t: &[u8]) -> bool {
    let Some(h) = t.iter().position(|&c| c == b'#') else {
        return false;
    };
    if h + 1 >= t.len() {
        return false;
    }
    let n = &t[..h];
    if n.first() == Some(&b'.')
        && n.len() > 1
        && n[1].is_ascii_alphabetic()
        && n[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    {
        return true;
    }
    if n.is_empty() || !n[0].is_ascii_alphanumeric() && n[0] != b'_' && n[0] != b'-' {
        return false;
    }
    let Some(dot) = n.iter().rposition(|&c| c == b'.') else {
        return false;
    };
    dot > 0
        && dot + 1 < n.len()
        && n[dot + 1].is_ascii_alphabetic()
        && n[dot + 1..].iter().all(u8::is_ascii_alphanumeric)
        && n[..dot]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// A bare file name with a dot suffix: <name>.<ext>.
fn dotted_name(t: &[u8]) -> bool {
    if t.is_empty() || !t[0].is_ascii_alphanumeric() && t[0] != b'_' && t[0] != b'-' {
        return false;
    }
    let Some(dot) = t.iter().rposition(|&c| c == b'.') else {
        return false;
    };
    dot > 0
        && dot + 1 < t.len()
        && t[dot + 1].is_ascii_alphabetic()
        && t[dot + 1..].iter().all(u8::is_ascii_alphanumeric)
        && t[..dot]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// addr_ok: every segment of a rewritten address is a slug, and the segments make its owner's
/// form, so a pointer glued to text never yields a corrupt address.
fn addr_ok(a: &[u8]) -> bool {
    let Some(h) = a.iter().position(|&c| c == b'#') else {
        return false;
    };
    let o = &a[..h];
    let seg: Vec<&[u8]> = a[h + 1..].split(|&c| c == b'/').collect();
    for s in &seg {
        if s.is_empty()
            || !s
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        {
            return false;
        }
    }
    let n = seg.len();
    if o == b"store" {
        return n == 2;
    }
    if o == b"docs" {
        return n == 3;
    }
    if seg.get(1) == Some(&b"lane".as_slice()) {
        return (n == 4 || n == 5) && matches!(seg[3], b"recipe" | b"journal" | b"report");
    }
    n == 3 && matches!(seg[1], b"entry" | b"task" | b"finding")
}

/// vb_ref_state's answer for one full address: ok, missing, none, or noget.
enum State {
    Ok,
    Missing,
    None,
    NoGet,
}

/// vb_refs_exist: each full address names something that exists, checked before any write, a ref
/// given twice checked once. A miss refuses rc 1 naming the ref, nothing written.
pub fn exist(root: &[u8], label: &[u8], refs: &[Vec<u8>]) -> Option<i32> {
    let mut seen: Vec<&[u8]> = Vec::new();
    let d = Drawer {
        dir: cat(&[root, b"/.contexture"]),
        root: root.to_vec(),
    };
    let r = d.reserved();
    let listed = modules(&d, &r).0;
    let mut have: Vec<Vec<u8>> = Vec::new();
    let mut noget: Vec<Vec<u8>> = Vec::new();
    let mut none: Vec<Vec<u8>> = Vec::new();
    for rf in refs {
        if seen.contains(&rf.as_slice()) {
            continue;
        }
        seen.push(rf);
        let state = state(root, &d, &r, &listed, rf, &mut have, &mut noget, &mut none);
        let owner = rf
            .iter()
            .position(|&c| c == b'#')
            .map(|h| &rf[..h])
            .unwrap_or_default();
        match state {
            State::Ok => continue,
            State::None => line(&cat(&[
                label,
                b": error: ref '",
                rf,
                b"': owner '",
                owner,
                b"' is not installed (ERR_ENTITY_NOT_FOUND)",
            ])),
            State::NoGet => line(&cat(&[
                label,
                b": error: ref '",
                rf,
                b"': owner '",
                owner,
                b"' has no get verb (ERR_ENTITY_NOT_FOUND)",
            ])),
            State::Missing => line(&cat(&[
                label,
                b": error: ref '",
                rf,
                b"': target not found (ERR_ENTITY_NOT_FOUND)",
            ])),
        }
        return Some(1);
    }
    None
}

/// vb_ref_state: a file# path is the core's, every other owner answers through its own get.
#[expect(
    clippy::too_many_arguments,
    reason = "the state walk threads its four caches and three outputs; a context struct would only rename the same eight values"
)]
fn state(
    root: &[u8],
    d: &Drawer,
    r: &crate::discovery::Reserved,
    listed: &[Vec<u8>],
    rf: &[u8],
    have: &mut Vec<Vec<u8>>,
    noget: &mut Vec<Vec<u8>>,
    none: &mut Vec<Vec<u8>>,
) -> State {
    let h = rf.iter().position(|&c| c == b'#').unwrap_or(rf.len());
    let owner = &rf[..h];
    let path = if h < rf.len() { &rf[h + 1..] } else { &[][..] };
    if owner == b"file" {
        let f = path.split(|&c| c == b'#').next().unwrap_or_default();
        if !inside(root, f) {
            return State::Ok;
        }
        let t = if ctx_storage::sys::root_len(f) > 0 {
            f.to_vec()
        } else {
            cat(&[root, b"/", f])
        };
        return if path_of(&t).exists() {
            State::Ok
        } else {
            State::Missing
        };
    }
    if !have.iter().any(|o| o == owner)
        && !noget.iter().any(|o| o == owner)
        && !none.iter().any(|o| o == owner)
    {
        match classify_owner(d, r, listed, owner) {
            b"has" => have.push(owner.to_vec()),
            b"noget" => noget.push(owner.to_vec()),
            _ => none.push(owner.to_vec()),
        }
    }
    if none.iter().any(|o| o == owner) {
        return State::None;
    }
    if noget.iter().any(|o| o == owner) {
        return State::NoGet;
    }
    if path.first() == Some(&b'-') {
        return State::Missing;
    }
    if owner_get(root, owner, path) {
        State::Ok
    } else {
        State::Missing
    }
}

/// vb_owner: a reserved name is classed by the engine's readers alone, else a listed module with
/// a get verb has one, a listed module without one has none, and no module of that name is none.
fn classify_owner(
    d: &Drawer,
    r: &crate::discovery::Reserved,
    listed: &[Vec<u8>],
    name: &[u8],
) -> &'static [u8] {
    if r.has(name) {
        return if is_builtin(name) { b"noget" } else { b"none" };
    }
    if !listed.iter().any(|n| n == name) || module_dir(d, name).is_none() {
        return b"none";
    }
    let md = module_dir(d, name).unwrap_or_default();
    if crate::listing::verb_exists(d, r, &md, b"get") {
        b"has"
    } else {
        b"noget"
    }
}

/// The owner's own get through the drawer's ctx.
fn owner_get(root: &[u8], owner: &[u8], path: &[u8]) -> bool {
    ctx_run(root, &[owner, b"get", path]).is_some_and(|o| o.status.success())
}

/// vb_path_inside: whether a file path lies inside the workspace, in or out.
pub(crate) fn inside(root: &[u8], p: &[u8]) -> bool {
    let rel: &[u8] = if ctx_storage::sys::root_len(p) > 0 {
        let pl = cat(&[p, b"/"]);
        let rl = cat(&[root, b"/"]);
        if !pl.starts_with(&rl) {
            return false;
        }
        p.get(root.len() + 1..).unwrap_or_default()
    } else {
        p
    };
    let mut depth: i64 = 0;
    for s in rel.split(|&c| c == b'/') {
        if s == b".." {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        } else if !s.is_empty() && s != b"." {
            depth += 1;
        }
    }
    true
}

/// One stderr line, for the shared refusals.
pub fn say(text: &[u8]) {
    let _ = std::io::stderr().write_all(&cat(&[text, b"\n"]));
}

#[cfg(test)]
mod tests {
    use super::{addr_ok, classify, in_unit_path, short_owner};

    fn one(t: &str, unit: &str) -> Option<String> {
        classify(t.as_bytes(), unit.as_bytes(), &[])
            .map(|v| String::from_utf8_lossy(&v).into_owned())
    }

    #[test]
    fn the_retired_forms_name_their_full_address() {
        assert_eq!(one("journal#j1", "u").as_deref(), Some("unit#u/entry/j1"));
        assert_eq!(one("knowledge#K", "u").as_deref(), Some("unit#u/finding/K"));
        assert_eq!(one("backlog#t", "u").as_deref(), Some("unit#u/task/t"));
        assert_eq!(one("task#t", "u").as_deref(), Some("unit#u/task/t"));
        assert_eq!(one("finding#F", "u").as_deref(), Some("unit#u/finding/F"));
        assert_eq!(one("entry#e", "u").as_deref(), Some("unit#u/entry/e"));
        assert_eq!(
            one("lane#lane-one/report", "u").as_deref(),
            Some("unit#u/lane/lane-one/report")
        );
        assert_eq!(
            one("lane#lane-one/report#VERDICT", "u").as_deref(),
            Some("unit#u/lane/lane-one/report/VERDICT")
        );
        assert_eq!(one("lane#L/report", "u"), None);
        assert_eq!(
            one("lanes/l/recipe", "u").as_deref(),
            Some("unit#u/lane/l/recipe")
        );
        assert_eq!(one("./README.md", "u").as_deref(), Some("file#./README.md"));
        assert_eq!(one("README.md", "u").as_deref(), Some("file#./README.md"));
        assert_eq!(one("src/a.sh#fn", "u").as_deref(), Some("file#src/a.sh#fn"));
        assert_eq!(one("IDEAS.md#x", "u").as_deref(), Some("store#ideas/x"));
        assert_eq!(
            one("IDEAS.md", "u").as_deref(),
            Some("store#containers/ideas")
        );
        assert_eq!(
            one("journal.md#j1", "u").as_deref(),
            Some("unit#u/entry/j1")
        );
        assert_eq!(
            one("file#journal.md#j1", "u").as_deref(),
            Some("unit#u/entry/j1")
        );
    }

    #[test]
    fn a_full_address_and_a_free_word_stay_as_they_stand() {
        assert_eq!(one("unit#u/task/t", "u"), None);
        assert_eq!(one("file#.contexture/ctx", "u"), None);
        assert_eq!(one("store#notes/n1", "u"), None);
        assert_eq!(one("@laws#slug", "u"), None);
        assert_eq!(one("https://x/y", "u"), None);
        assert_eq!(one("task#nope", "u"), None);
        assert_eq!(one("bareword", "u"), None);
        assert_eq!(one("backlog/x:", "u"), None);
    }

    #[test]
    fn the_lane_artifacts_and_the_shape_rule_hold() {
        assert_eq!(
            in_unit_path(b"u", b"lanes/l/report.md#V")
                .map(|v| String::from_utf8_lossy(&v).into_owned()),
            Some("unit#u/lane/l/report/V".to_string())
        );
        assert_eq!(
            short_owner(b"lane#l/recipe", b"u").map(|v| String::from_utf8_lossy(&v).into_owned()),
            Some("unit#u/lane/l/recipe".to_string())
        );
        assert!(addr_ok(b"unit#u/lane/l/report"));
        assert!(!addr_ok(b"unit#u/lane/l/nope"));
        assert!(addr_ok(b"store#ideas/x"));
        assert!(!addr_ok(b"unit#u/task/a b"));
    }
}
