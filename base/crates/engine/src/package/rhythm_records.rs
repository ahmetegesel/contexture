//! The installer's extension records beyond the store's container declarations: an extension's
//! rhythm files written as records of the rhythm module's container on install and update and
//! removed on uninstall, and each module's shipped declaration files written as the reserved
//! `_decl` records of its namespace on install and update and removed with the namespace on an
//! uninstall that deletes its data. Every write here is untraced like the declarations the
//! installer writes, one clock reading fills a new record, and an unchanged record keeps its
//! stored bytes. Pure parsing and record building sit beside the store calls.

use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::mechanical::{changed, fill_birth};
use ctx_core::store_text::{Field, Record};
use ctx_record::store::{Fail, Store};
use ctx_storage::sys::{is_file, q};

/// The rhythm module's namespace and its data root folder.
pub const RHYTHM_NS: &[u8] = b"rhythm";

/// One parsed rhythm file's fields for its record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rhythm {
    pub name: Vec<u8>,
    pub use_when: Vec<u8>,
    pub activation: Vec<u8>,
    pub steps: Vec<(Vec<u8>, Vec<u8>)>,
    pub lines: Vec<(Vec<u8>, Vec<u8>)>,
}

/// One record the install plans to write, in a module namespace under a key.
#[derive(Clone, Debug)]
pub(crate) struct RecordPlan {
    pub ns: Vec<u8>,
    pub key: Vec<u8>,
    pub content: Record,
}

/// A rhythm name: a letter or digit, then letters, digits, underscore, or dash.
pub(crate) fn name_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && v[0].is_ascii_alphanumeric()
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn trim(s: &[u8]) -> &[u8] {
    let a = s
        .iter()
        .position(|&c| !c.is_ascii_whitespace())
        .unwrap_or(s.len());
    let b = s
        .iter()
        .rposition(|&c| !c.is_ascii_whitespace())
        .map(|i| i + 1)
        .unwrap_or(a);
    &s[a..b]
}

fn gate_ok(g: &[u8]) -> bool {
    g.first().is_some_and(u8::is_ascii_uppercase)
        && g.iter()
            .all(|&c| c.is_ascii_uppercase() || c == b'_' || c == b'+')
}

fn line_no(n: usize, what: &[u8]) -> Vec<u8> {
    q(&[b"line ", n.to_string().as_bytes(), b": ", what])
}

/// Parse one extension rhythm file's bytes: its `@rhythm <name>` line must name the file stem,
/// it needs its `use when` line, activation `propose` or `auto` (absent reads propose), steps
/// numbered 1 to N with gates in the stamp grammar, and standing lines after the header. A
/// malformed file answers the defect naming what is wrong.
pub(crate) fn parse(text: &[u8], stem: &[u8]) -> Result<Rhythm, Vec<u8>> {
    let mut declared: Option<Vec<u8>> = None;
    let mut use_when: Option<Vec<u8>> = None;
    let mut activation: Option<Vec<u8>> = None;
    let mut steps: Vec<(u64, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut lines: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (i0, raw) in text.split(|&c| c == b'\n').enumerate() {
        let n = i0 + 1;
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if trim(line).is_empty() {
            continue;
        }
        if declared.is_none() {
            if let Some(rest) = line.strip_prefix(b"@rhythm") {
                if rest.first().is_some_and(|c| *c == b' ' || *c == b'\t')
                    && rest.iter().any(|c| !c.is_ascii_whitespace())
                {
                    declared = Some(trim(&rest[1..]).to_vec());
                    continue;
                }
            }
            return Err(b"has no @rhythm line".to_vec());
        }
        if let Some(rest) = line.strip_prefix(b"  use when:") {
            if use_when.is_some() {
                return Err(line_no(n, b"is a second use when line"));
            }
            use_when = Some(trim(rest).to_vec());
            continue;
        }
        if let Some(rest) = line.strip_prefix(b"  activation:") {
            if activation.is_some() {
                return Err(line_no(n, b"is a second activation line"));
            }
            activation = Some(trim(rest).to_vec());
            continue;
        }
        let s = trim(line);
        let digits = s.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0
            && s.get(digits) == Some(&b'.')
            && matches!(s.get(digits + 1), Some(b' ' | b'\t'))
        {
            let k: u64 = std::str::from_utf8(&s[..digits])
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let r = &s[digits + 2..];
            let Some(c) = r.iter().position(|&c| c == b':') else {
                return Err(q(&[
                    b"step ",
                    k.to_string().as_bytes(),
                    b" has no colon before its outcome",
                ]));
            };
            let g = trim(&r[..c]).to_vec();
            let o = trim(&r[c + 1..]).to_vec();
            if o.is_empty() {
                return Err(q(&[
                    b"step ",
                    k.to_string().as_bytes(),
                    b" has no outcome after its gate",
                ]));
            }
            steps.push((k, g, o));
            continue;
        }
        if let Some(rest) = line.strip_prefix(b"  ") {
            if let Some(c) = rest.iter().position(|&x| x == b':') {
                let name = trim(&rest[..c]);
                let body = trim(&rest[c + 1..]);
                if name_ok(name) {
                    lines.push((name.to_vec(), body.to_vec()));
                    continue;
                }
            }
        }
        return Err(line_no(n, b"is neither a step line nor a standing line"));
    }
    let Some(declared) = declared else {
        return Err(b"has no @rhythm line".to_vec());
    };
    if declared != stem {
        return Err(q(&[
            b"its @rhythm line names '",
            &declared,
            b"', not the file name '",
            stem,
            b"'",
        ]));
    }
    let Some(use_when) = use_when else {
        return Err(b"has no use when line".to_vec());
    };
    let activation = activation.unwrap_or_else(|| b"propose".to_vec());
    if activation != b"propose" && activation != b"auto" {
        return Err(q(&[
            b"activation '",
            &activation,
            b"' is neither propose nor auto",
        ]));
    }
    if steps.is_empty() {
        return Err(b"has no step lines".to_vec());
    }
    let mut want = 1u64;
    let mut seen: Vec<&[u8]> = Vec::with_capacity(steps.len());
    for (k, g, _) in &steps {
        if !gate_ok(g) {
            return Err(q(&[
                b"step ",
                k.to_string().as_bytes(),
                b" gate '",
                g,
                b"' is outside the stamp grammar",
            ]));
        }
        if *k != want {
            return Err(q(&[
                b"the steps break their 1 to N order at step ",
                k.to_string().as_bytes(),
            ]));
        }
        if seen.contains(&g.as_slice()) {
            return Err(q(&[
                b"step ",
                k.to_string().as_bytes(),
                b" gate '",
                g,
                b"' repeats an earlier gate (gates are unique within a rhythm)",
            ]));
        }
        seen.push(g.as_slice());
        want = k.saturating_add(1);
    }
    Ok(Rhythm {
        name: stem.to_vec(),
        use_when,
        activation,
        steps: steps
            .into_iter()
            .map(|(_, gate, outcome)| (gate, outcome))
            .collect(),
        lines,
    })
}

fn join_lines(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(p);
    }
    out
}

/// The record content of one extension rhythm copy, in the rhythm declaration's field order and
/// without its mechanical fields (the store write fills them from the clock).
pub(crate) fn rhythm_record(r: &Rhythm, pkg: &[u8]) -> Record {
    let mut out = Record::default();
    out.fields.push(Field::line(b"name", vec![r.name.clone()]));
    out.fields
        .push(Field::line(b"use_when", vec![r.use_when.clone()]));
    out.fields
        .push(Field::line(b"activation", vec![r.activation.clone()]));
    let mut step_lines: Vec<Vec<u8>> = Vec::with_capacity(r.steps.len());
    for (i, (gate, outcome)) in r.steps.iter().enumerate() {
        let mut l = Vec::new();
        l.extend_from_slice((i + 1).to_string().as_bytes());
        l.extend_from_slice(b". ");
        l.extend_from_slice(gate);
        l.extend_from_slice(b": ");
        l.extend_from_slice(outcome);
        step_lines.push(l);
    }
    out.fields
        .push(Field::block(b"steps", join_lines(&step_lines)));
    let mut standing: Vec<Vec<u8>> = Vec::with_capacity(r.lines.len());
    for (name, text) in &r.lines {
        let mut l = name.clone();
        l.extend_from_slice(b": ");
        l.extend_from_slice(text);
        standing.push(l);
    }
    out.fields
        .push(Field::block(b"lines", join_lines(&standing)));
    out.fields
        .push(Field::line(b"origin", vec![b"extension".to_vec()]));
    out.fields
        .push(Field::line(b"extension", vec![pkg.to_vec()]));
    out.fields
        .push(Field::line(b"standing", vec![b"in_use".to_vec()]));
    out
}

fn declaration_refusal(shown: &[u8], e: &ctx_core::store_text::StoreTextError) -> Vec<u8> {
    q(&[
        b"the declaration file '",
        shown,
        b"' is malformed: ",
        &ctx_record::refusal::store_text_body(&e.kind, e.line),
    ])
}

/// Parse one shipped module declaration file for the namespace it installs into: its own
/// identity and key come from `DeclarationRecord`, the key is `_decl/<name>` or
/// `_decl/<parent>/<name>`, its module line must name the namespace (a module installed under
/// an alias carries its original module name and is adapted to the installed namespace), and its
/// fields must pass the declaration grammar. A malformed file answers the part after
/// `extension-install: `, naming the file.
pub(crate) fn declaration_plan(
    bytes: &[u8],
    ns: &[u8],
    original: &[u8],
    file_name: &[u8],
    shown: &[u8],
) -> Result<(Vec<u8>, Record), Vec<u8>> {
    let mut rec = DeclarationRecord::parse(bytes).map_err(|e| declaration_refusal(shown, &e))?;
    if rec.name != file_name {
        return Err(q(&[
            b"the declaration file '",
            shown,
            b"' declares the name '",
            &rec.name,
            b"'",
        ]));
    }
    let key = rec.key().map_err(|e| declaration_refusal(shown, &e))?;
    if rec.module != ns {
        if rec.module == original {
            rec.module = ns.to_vec();
        } else {
            return Err(q(&[
                b"the declaration file '",
                shown,
                b"' declares the module '",
                &rec.module,
                b"', not '",
                ns,
                b"'",
            ]));
        }
    }
    let emitted = rec.emit();
    DeclarationRecord::parse_at(ns, &key, &emitted).map_err(|e| declaration_refusal(shown, &e))?;
    let mut content = Record::default();
    content
        .fields
        .push(Field::line(b"module", vec![rec.module.clone()]));
    content
        .fields
        .push(Field::line(b"parent", vec![rec.parent.clone()]));
    content
        .fields
        .push(Field::line(b"name", vec![rec.name.clone()]));
    content
        .fields
        .push(Field::line(b"description", vec![rec.description.clone()]));
    content
        .fields
        .push(Field::line(b"minting", vec![rec.minting.clone()]));
    if !rec.fields.is_empty() {
        content
            .fields
            .push(Field::line(b"fields", rec.fields.clone()));
    }
    if !rec.moves.is_empty() {
        content
            .fields
            .push(Field::line(b"moves", rec.moves.clone()));
    }
    if let Some(r) = &rec.remove {
        content.fields.push(Field::line(b"remove", vec![r.clone()]));
    }
    Ok((key, content))
}

/// One content record written untraced under `key`: absent creates it with its mechanical fields
/// from the clock; equal content keeps the existing stored bytes; changed content replaces it
/// keeping its birth and raising its version. Returns whether bytes were written.
pub(crate) fn put_content(
    store: &Store,
    key: &[u8],
    content: &Record,
    now: &[u8],
) -> Result<bool, Fail> {
    let existing = store.record_get(key)?;
    let mut declared: Vec<Vec<u8>> = Vec::new();
    for f in &content.fields {
        if !declared.iter().any(|n| n == &f.name) {
            declared.push(f.name.clone());
        }
    }
    let bytes = match existing {
        Some(raw) => match ctx_core::store_text::parse(&raw) {
            Ok(old) => match changed(&old, content, None, now) {
                Some(next) => ctx_core::record_write::mechanical::emit(&next, &declared),
                None => return Ok(false),
            },
            Err(_) => {
                let mut fresh = content.clone();
                fill_birth(&mut fresh, now);
                ctx_core::record_write::mechanical::emit(&fresh, &declared)
            }
        },
        None => {
            let mut fresh = content.clone();
            fill_birth(&mut fresh, now);
            ctx_core::record_write::mechanical::emit(&fresh, &declared)
        }
    };
    store.record_put(key, &bytes)?;
    Ok(true)
}

/// One key removed on the record path when present; an absent key is already done.
pub(crate) fn delete_if_present(store: &Store, key: &[u8]) -> Result<(), Fail> {
    if store.record_get(key)?.is_some() {
        store.record_delete(key)?;
    }
    Ok(())
}

fn rhythm_key(pkg: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[pkg, b"/", name])
}

/// Whether the drawer declares the rhythm namespace: its workspace module or an extension module
/// carries a data file. A pre-rhythm drawer carries none, so the installer leaves the extension
/// rhythm files for `ctx migrate` to convert instead of failing on the missing namespace.
fn rhythm_declared(ws: &[u8]) -> bool {
    is_file(&q(&[ws, b"/.contexture/modules/rhythm/data"]))
        || is_file(&q(&[ws, b"/.contexture/extensions/modules/rhythm/data"]))
}

/// Write each shipped extension rhythm as a record keyed `<pkg>/<name>` untraced; on an update
/// (`remove_stale`) delete every record under the extension's prefix that the payload no longer
/// ships. An unchanged rhythm keeps its stored bytes; a changed one replaces them untraced.
pub(crate) fn write_extension_rhythms(
    ws: &[u8],
    pkg: &[u8],
    rhythms: &[(Vec<u8>, Rhythm)],
    remove_stale: bool,
    now: &[u8],
) -> Result<(), Fail> {
    if !rhythm_declared(ws) {
        return Ok(());
    }
    let store = Store::open(ws, RHYTHM_NS);
    let prefix = q(&[pkg, b"/"]);
    let mut wanted: Vec<Vec<u8>> = Vec::with_capacity(rhythms.len());
    for (name, r) in rhythms {
        let key = rhythm_key(pkg, name);
        let content = rhythm_record(r, pkg);
        put_content(&store, &key, &content, now)?;
        wanted.push(key);
    }
    if remove_stale {
        let existing = store.list_checked(&prefix)?;
        for key in existing {
            if !wanted.iter().any(|k| k == &key) {
                delete_if_present(&store, &key)?;
            }
        }
    }
    Ok(())
}

/// Remove every rhythm record under the extension's prefix, untraced, whatever the uninstall's
/// keep or delete answer for its data.
pub(crate) fn remove_extension_rhythms(ws: &[u8], pkg: &[u8]) -> Result<(), Fail> {
    if !rhythm_declared(ws) {
        return Ok(());
    }
    let store = Store::open(ws, RHYTHM_NS);
    let prefix = q(&[pkg, b"/"]);
    let existing = store.list_checked(&prefix)?;
    for key in existing {
        if key.starts_with(&prefix) {
            delete_if_present(&store, &key)?;
        }
    }
    Ok(())
}

/// The full declaration keys an installed module ships under `module_dir/declarations`, read
/// before uninstall removes the module folder.
pub(crate) fn module_declaration_keys(module_dir: &[u8], ns: &[u8]) -> Vec<Vec<u8>> {
    let dir = q(&[module_dir, b"/declarations"]);
    let mut keys = Vec::new();
    for name in ctx_storage::sys::names(&dir).unwrap_or_default() {
        if name.first() == Some(&b'.') {
            continue;
        }
        let file = q(&[&dir, b"/", &name]);
        if !is_file(&file) {
            continue;
        }
        let bytes = std::fs::read(ctx_storage::sys::path_of(&file)).unwrap_or_default();
        let Ok(mut rec) = DeclarationRecord::parse(&bytes) else {
            continue;
        };
        if rec.module != ns {
            rec.module = ns.to_vec();
        }
        if let Ok(key) = rec.key() {
            if !keys.iter().any(|k| k == &key) {
                keys.push(key);
            }
        }
    }
    keys.sort();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &[u8] = b"@rhythm probe\n  use when: the suite needs a rhythm\n  activation: auto\n  1. OPEN: open it\n  2. CLOSE: close it\n  ground: the rules\n";

    #[test]
    fn a_valid_rhythm_parses_its_lines_steps_and_standing_lines() {
        let r = parse(GOOD, b"probe").expect("valid rhythm");
        assert_eq!(r.name, b"probe");
        assert_eq!(r.use_when, b"the suite needs a rhythm");
        assert_eq!(r.activation, b"auto");
        assert_eq!(r.steps.len(), 2);
        assert_eq!(r.steps[0].0, b"OPEN");
        assert_eq!(r.steps[0].1, b"open it");
        assert_eq!(r.lines, vec![(b"ground".to_vec(), b"the rules".to_vec())]);
        let rec = rhythm_record(&r, b"pkg");
        let text = String::from_utf8(rec.emit(&[])).expect("utf8");
        assert!(text.starts_with("name: \"probe\"\nuse_when: \"the suite needs a rhythm\"\nactivation: \"auto\"\nsteps ::\n  1. OPEN: open it\n  2. CLOSE: close it\nlines ::\n  ground: the rules\norigin: \"extension\"\nextension: \"pkg\"\nstanding: \"in_use\"\n"), "stored shape: {text}");
    }

    #[test]
    fn the_installer_rhythm_record_key_origin_and_standing_parse_by_the_core_rule() {
        let r = parse(GOOD, b"probe").expect("valid rhythm");
        let content = rhythm_record(&r, b"pkg");
        let mut full = content;
        let born = b"2026-12-25T08:00:00.000000Z";
        fill_birth(&mut full, born);
        let decl = ctx_core::unit_records::declarations::rhythm_declaration(born)
            .decl()
            .expect("rhythm declaration");
        let bytes = ctx_core::record_write::mechanical::emit(&full, &decl.names());
        let parsed = ctx_core::rhythm_records::parse_rhythm_record(&bytes)
            .expect("the core rhythm parser accepts the installer record");
        assert_eq!(parsed.name, b"probe".to_vec());
        assert_eq!(
            parsed.origin,
            ctx_core::rhythm_records::RhythmOrigin::Extension
        );
        assert_eq!(parsed.extension, Some(b"pkg".to_vec()));
        assert_eq!(
            parsed.standing,
            ctx_core::rhythm_records::RhythmStanding::InUse
        );
        assert_eq!(parsed.key(), b"pkg/probe".to_vec());
        assert!(ctx_core::rhythm_records::key_matches(b"pkg/probe", &parsed));
        assert!(!ctx_core::rhythm_records::key_matches(b"probe", &parsed));
        assert_eq!(
            ctx_core::rhythm_records::emit_rhythm_record(&parsed).expect("canonical bytes"),
            bytes
        );
    }

    #[test]
    fn changed_text_parses_and_defaults_a_missing_activation_to_propose() {
        let r = parse(
            b"@rhythm probe\n  use when: changed\n  1. GO: go\n",
            b"probe",
        )
        .expect("changed rhythm");
        assert_eq!(r.activation, b"propose");
        assert_eq!(r.use_when, b"changed");
        assert!(r.lines.is_empty());
    }

    #[test]
    fn a_file_with_no_rhythm_line_refuses() {
        let e = parse(b"just prose\n", b"probe").expect_err("no @rhythm");
        assert_eq!(e, b"has no @rhythm line");
    }

    #[test]
    fn a_mismatched_rhythm_name_refuses() {
        let e = parse(GOOD, b"other").expect_err("mismatch");
        assert!(String::from_utf8_lossy(&e).contains("names 'probe', not the file name 'other'"));
    }

    #[test]
    fn a_bad_gate_refuses() {
        let bad = b"@rhythm probe\n  use when: x\n  1. lower: bad\n";
        let e = parse(bad, b"probe").expect_err("bad gate");
        assert!(String::from_utf8_lossy(&e).contains("gate 'lower' is outside the stamp grammar"));
    }

    #[test]
    fn a_missing_use_when_line_refuses() {
        let bad = b"@rhythm probe\n  activation: auto\n  1. GO: go\n";
        let e = parse(bad, b"probe").expect_err("no use when");
        assert_eq!(e, b"has no use when line");
    }

    #[test]
    fn a_step_gap_refuses() {
        let bad = b"@rhythm probe\n  use when: x\n  1. GO: one\n  3. END: three\n";
        let e = parse(bad, b"probe").expect_err("gap");
        assert!(String::from_utf8_lossy(&e).contains("break their 1 to N order at step 3"));
    }

    #[test]
    fn a_step_without_a_colon_refuses() {
        let bad = b"@rhythm probe\n  use when: x\n  1. GO\n";
        let e = parse(bad, b"probe").expect_err("no colon");
        assert_eq!(e, b"step 1 has no colon before its outcome");
    }

    #[test]
    fn a_step_with_an_empty_outcome_refuses() {
        let bad = b"@rhythm probe\n  use when: x\n  1. GO: \n";
        let e = parse(bad, b"probe").expect_err("empty outcome");
        assert_eq!(e, b"step 1 has no outcome after its gate");
    }

    #[test]
    fn a_duplicate_gate_refuses_naming_step_and_gate() {
        let bad = b"@rhythm probe\n  use when: x\n  1. GO: one\n  2. GO: two\n";
        let e = parse(bad, b"probe").expect_err("duplicate gate");
        let text = String::from_utf8_lossy(&e);
        assert!(
            text.contains("step 2 gate 'GO' repeats an earlier gate"),
            "{text}"
        );
    }

    #[test]
    fn a_standing_line_name_starting_with_an_underscore_or_dash_refuses() {
        for bad in [
            b"@rhythm probe\n  use when: x\n  1. GO: one\n  _ground: no\n".as_slice(),
            b"@rhythm probe\n  use when: x\n  1. GO: one\n  -ground: no\n".as_slice(),
        ] {
            let e = parse(bad, b"probe").expect_err("bad standing name");
            let text = String::from_utf8_lossy(&e);
            assert!(
                text.contains("is neither a step line nor a standing line"),
                "{text}"
            );
        }
    }

    #[test]
    fn a_second_activation_or_use_when_line_refuses() {
        let second_activation =
            b"@rhythm probe\n  use when: x\n  activation: auto\n  activation: propose\n  1. GO: one\n";
        let e = parse(second_activation, b"probe").expect_err("second activation");
        assert_eq!(e, b"line 4: is a second activation line");
        let second_use_when = b"@rhythm probe\n  use when: x\n  use when: y\n  1. GO: one\n";
        let e = parse(second_use_when, b"probe").expect_err("second use when");
        assert_eq!(e, b"line 3: is a second use when line");
    }

    const DECL: &[u8] = b"module: \"notes\"\nparent: \"\"\nname: \"note\"\ndescription: \"a note\"\nminting: \"given\"\nfields: \"text: required block\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";

    #[test]
    fn a_declaration_file_plans_its_key_and_content_in_declaration_order() {
        let (key, content) =
            declaration_plan(DECL, b"notes", b"notes", b"note", b"declarations/note")
                .expect("valid declaration");
        assert_eq!(key, b"_decl/note");
        let names: Vec<Vec<u8>> = content.fields.iter().map(|f| f.name.clone()).collect();
        assert_eq!(
            names,
            vec![
                b"module".to_vec(),
                b"parent".to_vec(),
                b"name".to_vec(),
                b"description".to_vec(),
                b"minting".to_vec(),
                b"fields".to_vec()
            ]
        );
    }

    #[test]
    fn a_child_declaration_keeps_its_parent_path_in_the_key() {
        let bytes = b"module: \"docs\"\nparent: \"doc\"\nname: \"responsibilities\"\ndescription: \"entries\"\nminting: \"given\"\nfields: \"text: required line\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
        let (key, _) = declaration_plan(
            bytes,
            b"docs",
            b"docs",
            b"responsibilities",
            b"declarations/responsibilities",
        )
        .expect("child declaration");
        assert_eq!(key, b"_decl/doc/responsibilities");
    }

    #[test]
    fn an_aliased_module_declaration_is_adapted_to_its_installed_namespace() {
        let (key, content) =
            declaration_plan(DECL, b"memo", b"notes", b"note", b"declarations/note")
                .expect("alias declaration");
        assert_eq!(key, b"_decl/note");
        assert_eq!(content.value(b"module"), b"memo");
    }

    #[test]
    fn a_declaration_file_with_a_reserved_field_refuses_naming_the_file() {
        let bad = b"module: \"notes\"\nparent: \"\"\nname: \"note\"\ndescription: \"a note\"\nminting: \"given\"\nfields: \"add-x: required line\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
        let e = declaration_plan(bad, b"notes", b"notes", b"note", b"declarations/note")
            .expect_err("reserved field");
        let text = String::from_utf8_lossy(&e);
        assert!(
            text.contains("the declaration file 'declarations/note' is malformed"),
            "{text}"
        );
        assert!(text.contains("reserved"), "{text}");
    }

    #[test]
    fn a_declaration_file_naming_another_file_or_module_refuses() {
        let e = declaration_plan(DECL, b"notes", b"notes", b"other", b"declarations/other")
            .expect_err("name mismatch");
        assert!(String::from_utf8_lossy(&e).contains("declares the name 'note'"));
        let e = declaration_plan(DECL, b"other", b"zzz", b"note", b"declarations/note")
            .expect_err("module mismatch");
        assert!(String::from_utf8_lossy(&e).contains("declares the module 'notes', not 'other'"));
    }
}
