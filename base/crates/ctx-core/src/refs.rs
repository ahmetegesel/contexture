//! The retired spellings a reference may still be written in, and the reference check the app
//! asks before a write: the compressed view form's refusal, the owner's full address for a
//! retired form, the full address shape, and, where the check walks, each target's existence.
//! The spelling table is pure. A retired spelling's full address is the owner's answer to the
//! check's question, asked in the contract's words; the core never names an owner or a program.

use crate::contract::{
    Answer, Data, Decision, Function, Lacked, Plan, Ref, RefAnswer, Refusal, RefusalKind,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};

/// The reference check one verb asks: its line label, the writing unit, the values in their
/// argument order, and the two passes it makes. A shape pass suggests each retired form's full
/// address and proves each value's address shape; a walk pass proves each full address exists
/// through its owner. The app's label is data, so today's words stay the app's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefCheck {
    pub label: Vec<u8>,
    pub unit: Vec<u8>,
    pub values: Vec<Vec<u8>>,
    pub shape: bool,
    pub walk: bool,
}

/// The value a suggestion is looked up for: the quotes round a quoted value dropped, then one
/// trailing colon, since the table strips it before it reads an owner's spelling.
pub fn suggestion_value(value: &[u8]) -> &[u8] {
    let mut v = value;
    if v.len() >= 2 && v.first() == Some(&b'"') && v.last() == Some(&b'"') {
        v = &v[1..v.len() - 1];
    }
    if v.last() == Some(&b':') && v.len() >= 2 && v[v.len() - 2] != b':' {
        v = &v[..v.len() - 1];
    }
    v
}

/// The value with the quotes round a quoted value dropped, as the suggestion reads it.
fn unquote(value: &[u8]) -> &[u8] {
    if value.len() >= 2 && value.first() == Some(&b'"') && value.last() == Some(&b'"') {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// The check's one decision round: the compressed view form, each value's full address, its
/// shape, and the walk each distinct target where the job asks for it.
pub fn decide_ref_check(job: &RefCheck, data: &Data) -> Decision {
    let function = Function::RefCheck;
    if job.shape {
        for value in &job.values {
            let v = unquote(value);
            if let Some(rest) = v.strip_prefix(b"~/") {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::RefCompressed {
                        label: job.label.clone(),
                        value: value.clone(),
                        unit: job.unit.clone(),
                        rest: rest.to_vec(),
                    },
                ));
            }
            let token = suggestion_value(value);
            let Some(answer) = data.ref_full(token) else {
                return Decision::Lacked(Lacked::RefFull {
                    value: token.to_vec(),
                });
            };
            if let Some(full) = suggest(v, &job.unit, answer).or_else(|| general(v, &job.unit)) {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::RefSuggested {
                        label: job.label.clone(),
                        value: value.clone(),
                        full,
                    },
                ));
            }
            if !crate::contract::ref_shape_ok(value) {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::RefCheckShape {
                        label: job.label.clone(),
                        value: value.clone(),
                    },
                ));
            }
        }
    }
    if job.walk {
        for value in distinct(&job.values) {
            let Ok(r) = Ref::new(value) else {
                continue;
            };
            if data.address(&r).is_none() {
                return Decision::Lacked(Lacked::Address { address: r });
            }
        }
        for value in distinct(&job.values) {
            let Ok(r) = Ref::new(value) else {
                continue;
            };
            let owner = r.owner().to_vec();
            let kind = match data.address(&r) {
                Some(Ok(crate::contract::AddressOutcome::Seen)) => continue,
                Some(Err(f)) => {
                    return Decision::refused(Refusal::unreadable(
                        function,
                        f.call,
                        f.failed.clone(),
                    ))
                }
                Some(Ok(crate::contract::AddressOutcome::Missing)) => {
                    RefusalKind::RefCheckMissing {
                        label: job.label.clone(),
                        reference: value.to_vec(),
                    }
                }
                Some(Ok(crate::contract::AddressOutcome::NoSuchOwner)) => {
                    RefusalKind::RefCheckOwnerNotInstalled {
                        label: job.label.clone(),
                        reference: value.to_vec(),
                        owner,
                    }
                }
                Some(Ok(crate::contract::AddressOutcome::NoGetVerb)) => {
                    RefusalKind::RefCheckOwnerNoGetVerb {
                        label: job.label.clone(),
                        reference: value.to_vec(),
                        owner,
                    }
                }
                None => RefusalKind::RefCheckMissing {
                    label: job.label.clone(),
                    reference: value.to_vec(),
                },
            };
            return Decision::refused(Refusal::new(function, ERR_ENTITY_NOT_FOUND, kind));
        }
    }
    Decision::Planned(Plan::default())
}

/// The check's answer: nothing to say once every pass held.
pub fn answer_ref_check(_job: &RefCheck, _data: &Data) -> Option<Answer> {
    Some(Answer::RefsChecked)
}

/// The values in first-occurrence order, as today's existence check read each ref once.
fn distinct(values: &[Vec<u8>]) -> Vec<&[u8]> {
    let mut out: Vec<&[u8]> = Vec::new();
    for v in values {
        if !out.contains(&v.as_slice()) {
            out.push(v);
        }
    }
    out
}

/// The full address a retired form is written as, the migration's suggest classes: the owner's
/// answer at the spelling slot, or the table's own classes. Nothing for a value no class rewrites.
pub fn suggest(t: &[u8], unit: &[u8], owner: &RefAnswer) -> Option<Vec<u8>> {
    // a caller with no unit (refs-to) rewrites under a stand in no unit slug can be, then names
    // <unit> in the answer
    let stand = unit == b"<unit>";
    let u: &[u8] = if stand { b".unit." } else { unit };
    let out = classify(t, u, owner)?;
    // a rewrite whose address is not an address (a pointer glued to text) stays as it stands
    if (out.starts_with(b"unit#") || out.starts_with(b"store#")) && !addr_ok(&out) {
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
pub fn general(t: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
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

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

/// The exclusions and placeholders the table pins, then the classes in the migration's order; the
/// suggest mode reads every token as a REF value's first token (inref 1), in no lane, every unit
/// held, and no address forward.
fn classify(t: &[u8], unit: &[u8], owner: &RefAnswer) -> Option<Vec<u8>> {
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
        || t.starts_with(b"file#") && t.len() > 5
    {
        return None;
    }
    if t.last() == Some(&b':') && t.len() >= 2 && t[t.len() - 2] != b':' {
        if let Some(a) = classify(&t[..t.len() - 1], unit, owner) {
            if a.starts_with(b"file#") {
                return Some(a);
            }
        }
    }
    if let Some(a) = ideas(t) {
        return Some(a);
    }
    match owner {
        RefAnswer::Full(full) => return Some(full.clone()),
        RefAnswer::Rejected => return None,
        RefAnswer::NotOurs => {}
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
    let (l, rest) = {
        let i = sl?;
        (&r[..i], &r[i + 1..])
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
    let dot = r.iter().rposition(|&c| c == b'.')?;
    let dotted = dot > 0
        && dot + 1 < r.len()
        && r[dot + 1].is_ascii_alphabetic()
        && r[dot + 1..].iter().all(u8::is_ascii_alphanumeric);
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
/// form, so a pointer glued to text never yields a corrupt address. The owners here are the
/// record's own and the workspace file's; an owner's own spelling is that owner's answer.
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
    if seg.get(1) == Some(&b"lane".as_slice()) {
        return (n == 4 || n == 5) && matches!(seg[3], b"recipe" | b"journal" | b"report");
    }
    n == 3 && matches!(seg[1], b"entry" | b"task" | b"finding")
}

#[cfg(test)]
mod tests {
    use super::{
        addr_ok, decide_ref_check, general, in_unit_path, short_owner, suggest, RefAnswer,
    };

    fn one(t: &str, unit: &str) -> Option<String> {
        suggest(t.as_bytes(), unit.as_bytes(), &RefAnswer::NotOurs)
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
        assert_eq!(one("journal#j1:", "u"), None);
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
    fn the_owner_answer_takes_the_spelling_slot() {
        let full = RefAnswer::Full(b"docs#repo/doc/header".to_vec());
        assert_eq!(
            suggest(b"docs/repo/doc.md", b"u", &full)
                .map(|v| String::from_utf8_lossy(&v).into_owned())
                .as_deref(),
            Some("docs#repo/doc/header")
        );
        assert_eq!(
            suggest(b"docs/repo/doc.md", b"u", &RefAnswer::Rejected),
            None
        );
        assert_eq!(
            suggest(b"docs/repo/doc.md", b"u", &RefAnswer::NotOurs)
                .map(|v| String::from_utf8_lossy(&v).into_owned())
                .as_deref(),
            Some("file#docs/repo/doc.md")
        );
    }

    #[test]
    fn the_general_form_names_the_unit() {
        assert_eq!(
            general(b"journal#x", b"u")
                .map(|v| String::from_utf8_lossy(&v).into_owned())
                .as_deref(),
            Some("unit#u/<entry|task|finding|lane>/<id>")
        );
        assert_eq!(general(b"file#x", b"u"), None);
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
        assert!(!addr_ok(b"docs#repo/doc/header"));
    }

    #[test]
    fn the_check_decides_each_order_it_reads() {
        // a shape check with no owner answer lacks the question first
        let job = super::RefCheck {
            label: b"record".to_vec(),
            unit: b"u".to_vec(),
            values: vec![b"docs/repo/doc.md".to_vec()],
            shape: true,
            walk: false,
        };
        let data = crate::contract::Data::new();
        assert_eq!(
            decide_ref_check(&job, &data),
            crate::contract::Decision::Lacked(crate::contract::Lacked::RefFull {
                value: b"docs/repo/doc.md".to_vec(),
            })
        );
    }

    #[test]
    fn the_check_suggests_the_owner_answer_and_refuses_the_shape() {
        use crate::contract::{Ask, Decision, RefAnswer, RefusalKind, ERR_INVALID_ARGUMENT};
        let job = super::RefCheck {
            label: b"record".to_vec(),
            unit: b"u".to_vec(),
            values: vec![b"docs/repo/doc.md".to_vec(), b"bareword".to_vec()],
            shape: true,
            walk: false,
        };
        let mut data = crate::contract::Data::new();
        data.add(Ask::RefFull {
            value: b"docs/repo/doc.md".to_vec(),
            answer: RefAnswer::Full(b"docs#repo/doc/header".to_vec()),
        });
        match decide_ref_check(&job, &data) {
            Decision::Refused(r) => {
                assert_eq!(
                    (r.kind, r.code),
                    (
                        RefusalKind::RefSuggested {
                            label: b"record".to_vec(),
                            value: b"docs/repo/doc.md".to_vec(),
                            full: b"docs#repo/doc/header".to_vec(),
                        },
                        ERR_INVALID_ARGUMENT
                    )
                );
            }
            other => panic!("expected the suggestion refusal, read {other:?}"),
        }
        let bare = super::RefCheck {
            values: vec![b"bareword".to_vec()],
            ..job.clone()
        };
        let mut answered = crate::contract::Data::new();
        answered.add(Ask::RefFull {
            value: b"bareword".to_vec(),
            answer: RefAnswer::NotOurs,
        });
        match decide_ref_check(&bare, &answered) {
            Decision::Refused(r) => assert!(matches!(r.kind, RefusalKind::RefCheckShape { .. })),
            other => panic!("expected the shape refusal, read {other:?}"),
        }
    }

    #[test]
    fn the_check_refuses_the_compressed_view_form_before_the_question() {
        use crate::contract::{Decision, RefusalKind, ERR_INVALID_ARGUMENT};
        let job = super::RefCheck {
            label: b"record".to_vec(),
            unit: b"u".to_vec(),
            values: vec![b"~/entry/x".to_vec()],
            shape: true,
            walk: false,
        };
        match decide_ref_check(&job, &crate::contract::Data::new()) {
            Decision::Refused(r) => assert_eq!(
                (r.kind, r.code),
                (
                    RefusalKind::RefCompressed {
                        label: b"record".to_vec(),
                        value: b"~/entry/x".to_vec(),
                        unit: b"u".to_vec(),
                        rest: b"entry/x".to_vec(),
                    },
                    ERR_INVALID_ARGUMENT
                )
            ),
            other => panic!("expected the compressed refusal, read {other:?}"),
        }
    }

    #[test]
    fn the_walk_lacks_each_address_then_refuses_in_value_order() {
        use crate::contract::{
            AddressOutcome, Ask, Decision, Lacked, Ref, RefusalKind, ERR_ENTITY_NOT_FOUND,
        };
        let job = super::RefCheck {
            label: b"finding".to_vec(),
            unit: b"<unit>".to_vec(),
            values: vec![b"unit#u/task/t".to_vec(), b"memos#x/y".to_vec()],
            shape: false,
            walk: true,
        };
        let r = Ref::new(b"unit#u/task/t").expect("a full address");
        let mut data = crate::contract::Data::new();
        data.add(Ask::Address {
            address: r.clone(),
            answer: Ok(AddressOutcome::Seen),
        });
        // the second address is still unanswered: the walk lacks it
        assert_eq!(
            decide_ref_check(&job, &data),
            Decision::Lacked(Lacked::Address {
                address: Ref::new(b"memos#x/y").expect("a full address"),
            })
        );
        data.add(Ask::Address {
            address: Ref::new(b"memos#x/y").expect("a full address"),
            answer: Ok(AddressOutcome::NoSuchOwner),
        });
        match decide_ref_check(&job, &data) {
            Decision::Refused(r) => assert_eq!(
                (r.kind, r.code),
                (
                    RefusalKind::RefCheckOwnerNotInstalled {
                        label: b"finding".to_vec(),
                        reference: b"memos#x/y".to_vec(),
                        owner: b"memos".to_vec(),
                    },
                    ERR_ENTITY_NOT_FOUND
                )
            ),
            other => panic!("expected the owner refusal, read {other:?}"),
        }
    }
}
