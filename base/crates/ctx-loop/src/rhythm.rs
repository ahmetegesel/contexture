//! The rhythm's reader: the grammar of a rhythm file, the effective copy of a name (the
//! workspace's first, then the extensions', then the builtin authoring rhythm), and the steps the
//! record's rhythm question is answered with. A rhythm is a file of the workspace outside the
//! store, so the loop reads it; the pure core only asks for the named rhythm's steps.

use std::ffi::OsString;
use std::path::PathBuf;

use ctx_core::contract::{
    RhythmAnswer, RhythmCatalog, RhythmInForce, RhythmLine, RhythmOrigin, RhythmSkip, RhythmStep,
    RhythmText,
};

use ctx_core::text::trimb as trim;
use ctx_storage::sys::q;

const BUILTIN: &[(&[u8], &[u8])] = &[(
    b"authoring",
    include_bytes!("builtin_data/rhythm/authoring"),
)];

/// Where a rhythm's text lives: a file under one of the two roots, or the binary's builtin copy.
pub enum Source {
    File(Vec<u8>),
    Builtin(&'static [u8]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Origin {
    #[default]
    Workspace,
    Extension,
    Builtin,
}

impl Origin {
    pub fn name(self) -> &'static [u8] {
        match self {
            Origin::Workspace => b"workspace",
            Origin::Extension => b"extension",
            Origin::Builtin => b"builtin",
        }
    }
}

impl From<Origin> for RhythmOrigin {
    fn from(o: Origin) -> RhythmOrigin {
        match o {
            Origin::Workspace => RhythmOrigin::Workspace,
            Origin::Extension => RhythmOrigin::Extension,
            Origin::Builtin => RhythmOrigin::Builtin,
        }
    }
}

fn builtin(name: &[u8]) -> Option<&'static [u8]> {
    BUILTIN
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, body)| *body)
}

pub fn builtin_present(name: &[u8]) -> bool {
    builtin(name).is_some()
}

/// Whether an extension root copy of the name exists, which a workspace copy may shadow.
pub fn extension_present(root: &[u8], name: &[u8]) -> bool {
    let [(_, _), (ext, _)] = roots(root);
    file_rhythm(&q(&[&ext, b"/", name, b".md"]))
}

pub fn read(source: &Source) -> Option<Vec<u8>> {
    match source {
        Source::File(file) => read_file(file),
        Source::Builtin(body) => Some(body.to_vec()),
    }
}

#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub declared: Vec<u8>,
    pub use_when: Vec<u8>,
    pub activation: Vec<u8>,
    pub steps: Vec<(u64, Vec<u8>, Vec<u8>)>,
    pub defects: Vec<Vec<u8>>,
    pub has_use: bool,
    pub has_activation: bool,
}

pub fn name_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && v[0].is_ascii_alphanumeric()
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Whether the rhythm module is installed: its manifest in the workspace modules root or the
/// base mirror. The board and a stamped write read no rhythm line without it.
pub fn present(root: &[u8]) -> bool {
    [
        b"/.contexture/modules/rhythm/module".as_slice(),
        b"/base/.contexture/modules/rhythm/module",
    ]
    .into_iter()
    .any(|p| ctx_storage::sys::is_file(&q(&[root, p])))
}

/// The rhythm roots of the drawer: the workspace's, then the extensions'.
pub fn roots(root: &[u8]) -> [(Vec<u8>, Origin); 2] {
    [
        (q(&[root, b"/.contexture/rhythms"]), Origin::Workspace),
        (
            q(&[root, b"/.contexture/extensions/rhythms"]),
            Origin::Extension,
        ),
    ]
}

fn read_file(file: &[u8]) -> Option<Vec<u8>> {
    std::fs::read(PathBuf::from(String::from_utf8_lossy(file).into_owned())).ok()
}

fn has_rhythm(text: &[u8]) -> bool {
    text.split(|&c| c == b'\n').any(|l| {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        l.strip_prefix(b"@rhythm").is_some_and(|r| {
            r.first().is_some_and(|c| *c == b' ' || *c == b'\t')
                && r.iter().any(|c| !matches!(c, b' ' | b'\t'))
        })
    })
}

fn file_rhythm(file: &[u8]) -> bool {
    read_file(file).is_some_and(|t| has_rhythm(&t))
}

/// The effective copy of a name: the workspace's first, else the extensions', else the builtin,
/// and whether it shadows a lower copy.
pub fn locate(root: &[u8], name: &[u8]) -> Option<(Source, Origin, bool)> {
    let [(ws, _), (ext, _)] = roots(root);
    let w = q(&[&ws, b"/", name, b".md"]);
    let e = q(&[&ext, b"/", name, b".md"]);
    let has_builtin = builtin(name).is_some();
    if file_rhythm(&w) {
        return Some((
            Source::File(w),
            Origin::Workspace,
            file_rhythm(&e) || has_builtin,
        ));
    }
    if file_rhythm(&e) {
        return Some((Source::File(e), Origin::Extension, has_builtin));
    }
    builtin(name).map(|body| (Source::Builtin(body), Origin::Builtin, false))
}

pub fn parse(text: &[u8], name: &[u8]) -> Parsed {
    let mut p = Parsed::default();
    let mut seen = false;
    for raw in text.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if !seen {
            if let Some(rest) = line.strip_prefix(b"@rhythm") {
                if rest.first().is_some_and(|c| *c == b' ' || *c == b'\t')
                    && rest.iter().any(|c| !matches!(c, b' ' | b'\t'))
                {
                    p.declared = trim(&rest[1..]).to_vec();
                    seen = true;
                    continue;
                }
            }
        }
        if !p.has_use {
            if let Some(rest) = line.strip_prefix(b"  use when:") {
                p.has_use = true;
                p.use_when = trim(rest).to_vec();
                continue;
            }
        }
        if !p.has_activation {
            if let Some(rest) = line.strip_prefix(b"  activation:") {
                p.has_activation = true;
                p.activation = trim(rest).to_vec();
                continue;
            }
        }
        let s = trim(line);
        let digits = s.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0
            && s.get(digits) == Some(&b'.')
            && matches!(s.get(digits + 1), Some(b' ' | b'\t'))
        {
            let k: u64 = String::from_utf8_lossy(&s[..digits]).parse().unwrap_or(0);
            let r = &s[digits + 2..];
            let (g, o) = match r.iter().position(|&c| c == b':') {
                Some(c) => (trim(&r[..c]).to_vec(), trim(&r[c + 1..]).to_vec()),
                None => (trim(r).to_vec(), Vec::new()),
            };
            p.steps.push((k, g, o));
        }
    }
    if !p.has_use {
        p.defects.push(b"no use when line".to_vec());
    }
    if p.has_activation && p.activation != b"propose" && p.activation != b"auto" {
        p.defects.push(q(&[
            b"activation '",
            &p.activation,
            b"' is neither propose nor auto, read as propose",
        ]));
    }
    if p.declared != name {
        p.defects
            .push(q(&[b"its @rhythm line names '", &p.declared, b"'"]));
    }
    let mut want = 1u64;
    for (k, g, _) in &p.steps {
        if !gate_ok(g) {
            p.defects.push(q(&[
                b"step ",
                k.to_string().as_bytes(),
                b" gate '",
                g,
                b"' is outside the stamp grammar",
            ]));
        } else if *k != want {
            p.defects.push(q(&[
                b"the steps break their 1 to N order at step ",
                k.to_string().as_bytes(),
            ]));
        }
        want = k + 1;
    }
    if p.steps.is_empty() {
        p.defects.push(b"no step line".to_vec());
    }
    p
}

/// The stamp grammar: an uppercase letter, then uppercase letters, underscores, and plus.
pub fn gate_ok(g: &[u8]) -> bool {
    g.first().is_some_and(u8::is_ascii_uppercase)
        && g.iter()
            .all(|&c| c.is_ascii_uppercase() || c == b'_' || c == b'+')
}

pub fn body(root: &[u8], name: &[u8]) -> Option<Vec<u8>> {
    locate(root, name).and_then(|(source, _, _)| read(&source))
}

/// The effective names in list order, then, in file order, `skipped` for a file holding no
/// @rhythm line and `badname` for a name the slug rule refuses though the file holds one.
pub type Skips = Vec<(&'static [u8], Vec<u8>, Origin)>;

pub fn all(root: &[u8]) -> (Vec<Vec<u8>>, Skips) {
    let mut names = Vec::new();
    let mut skipped = Vec::new();
    for (dir, origin) in roots(root) {
        let Ok(rd) = std::fs::read_dir(PathBuf::from(String::from_utf8_lossy(&dir).into_owned()))
        else {
            continue;
        };
        let mut files: Vec<OsString> = rd.flatten().map(|e| e.file_name()).collect();
        files.sort();
        for f in files {
            let raw = f.to_string_lossy().into_owned();
            let Some(n) = raw.strip_suffix(".md") else {
                continue;
            };
            if n.is_empty() {
                continue;
            }
            let file = q(&[&dir, b"/", raw.as_bytes()]);
            let Some(text) = read_file(&file) else {
                continue;
            };
            let holds = has_rhythm(&text);
            if !name_ok(n.as_bytes()) {
                if holds {
                    skipped.push((b"badname".as_slice(), n.as_bytes().to_vec(), origin));
                }
                continue;
            }
            if origin == Origin::Extension {
                let (ws, _) = roots(root)[0].clone();
                if file_rhythm(&q(&[&ws, b"/", n.as_bytes(), b".md"])) {
                    continue;
                }
            }
            if holds {
                names.push(n.as_bytes().to_vec());
            } else {
                skipped.push((b"skipped".as_slice(), n.as_bytes().to_vec(), origin));
            }
        }
    }
    let [(ws, _), (ext, _)] = roots(root);
    for (name, _) in BUILTIN {
        let w = q(&[&ws, b"/", name, b".md"]);
        let e = q(&[&ext, b"/", name, b".md"]);
        if !file_rhythm(&w) && !file_rhythm(&e) {
            names.push(name.to_vec());
        }
    }
    (names, skipped)
}

/// The loop's answer to the core's rhythm-in-force question: whether the workspace holds a rhythm
/// source at all, and, when a name is asked, that rhythm's declared name and steps or that the
/// name is not in force. The reader holds the workspace's files and the builtin copy.
pub fn in_force(root: &[u8], name: Option<&[u8]>) -> RhythmInForce {
    if !present(root) {
        return RhythmInForce::Absent;
    }
    let Some(name) = name else {
        return RhythmInForce::Present;
    };
    match steps(root, name) {
        RhythmAnswer::Steps { declared, steps } => RhythmInForce::Steps { declared, steps },
        RhythmAnswer::Missing => RhythmInForce::Missing,
    }
}

/// The loop's answer to the core's rhythm question: the effective rhythm's declared name and
/// steps, or that no rhythm of that name is in force. The core holds the step and gate rules; this
/// reader holds the workspace's files and the builtin copy, as the rhythm module always read them.
pub fn steps(root: &[u8], name: &[u8]) -> RhythmAnswer {
    if !present(root) {
        return RhythmAnswer::Missing;
    }
    let Some((source, _, _)) = locate(root, name) else {
        return RhythmAnswer::Missing;
    };
    let Some(text) = read(&source) else {
        return RhythmAnswer::Missing;
    };
    let p = parse(&text, name);
    RhythmAnswer::Steps {
        declared: p.declared,
        steps: p
            .steps
            .into_iter()
            .map(|(step, gate, outcome)| RhythmStep {
                step,
                gate,
                outcome,
            })
            .collect(),
    }
}

/// The effective copy's text for the show verb: the workspace's first, then the extensions', then
/// the builtin, absent when no rhythm of that name is in force and unreadable when the effective
/// file was found and its read failed.
pub fn text(root: &[u8], name: &[u8]) -> RhythmText {
    let Some((source, _, _)) = locate(root, name) else {
        return RhythmText::Missing;
    };
    match read(&source) {
        Some(body) => RhythmText::Text(body),
        None => RhythmText::Unreadable,
    }
}

/// The list's catalog: every effective rhythm in list order with its origin, its shadowed copies,
/// its `use when` and activation values, and its grammar defects, then every file passed over in
/// file order. A name whose effective copy cannot be located or read is passed over in silence,
/// as today's listing passed over it.
pub fn catalog(root: &[u8]) -> RhythmCatalog {
    let (names, skipped) = all(root);
    let mut rhythms = Vec::new();
    for name in names {
        let Some((source, origin, _)) = locate(root, &name) else {
            continue;
        };
        let Some(body) = read(&source) else {
            continue;
        };
        let p = parse(&body, &name);
        rhythms.push(RhythmLine {
            name: name.clone(),
            origin: origin.into(),
            extension_copy: extension_present(root, &name),
            builtin_copy: builtin_present(&name),
            use_when: p.use_when,
            activation: p.activation,
            defects: p.defects,
        });
    }
    RhythmCatalog {
        rhythms,
        skipped: skipped
            .into_iter()
            .map(|(kind, name, origin)| RhythmSkip {
                name,
                origin: origin.into(),
                holds_rhythm: kind == b"badname",
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rhythm_parses_its_grammar_and_defects() {
        let p = parse(b"@rhythm probe\n  use when: the suite needs it\n  1. OPEN: open it\n  2. CLOSE: close it\n", b"probe");
        assert_eq!(p.use_when, b"the suite needs it".to_vec());
        assert_eq!(p.steps.len(), 2);
        assert!(p.defects.is_empty());
        let bad = parse(b"@rhythm other\n  1. open: x\n  3. CLOSE: y\n", b"probe");
        assert!(bad
            .defects
            .iter()
            .any(|d| d.windows(7).any(|w| w == b"names '")));
        assert!(bad.defects.iter().any(|d| d.starts_with(b"step 1 gate")));
        assert!(bad
            .defects
            .iter()
            .any(|d| d.starts_with(b"the steps break")));
    }

    #[test]
    fn the_stamp_grammar_reads() {
        assert!(gate_ok(b"OPEN") && gate_ok(b"A_B+") && !gate_ok(b"Open") && !gate_ok(b""));
        assert!(name_ok(b"probe-1") && !name_ok(b"p.b"));
    }

    #[test]
    fn the_builtin_authoring_rhythm_reads_and_shadows_nothing() {
        let (source, origin, shadows) = locate(b"/nonexistent", b"authoring").expect("builtin");
        assert_eq!(origin, Origin::Builtin);
        assert!(!shadows);
        let text = read(&source).expect("its body");
        let p = parse(&text, b"authoring");
        assert!(p.defects.is_empty());
        assert_eq!(p.steps.len(), 8);
        assert!(locate(b"/nonexistent", b"nosuch").is_none());
    }
}
