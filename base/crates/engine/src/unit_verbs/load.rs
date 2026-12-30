//! ctx unit load: the core's selection and page plan, and this app's words, pages, hook points,
//! warnings, and exit codes. The core decides which task loads as one line, which block compacts,
//! which finding is left out, which receipt is short, and the counts the footers need; the views
//! make today's text from that answer, and this file prints it.

use crate::stream::Output;
use crate::views::{Flat, Inputs};
use ctx_core::contract::{Answer, Ask, GroupAnswer, Key, Notice, Refusal, RefusalKind};
use ctx_core::job::{Caller, Job, Load, LoadRefs};
use ctx_core::load::{paginate, PagePlan};
use ctx_core::unit_records::load::{refs_tagged, section_key};
use ctx_core::wire::load_text as lt;
use ctx_loop::store::Store;
use ctx_record::refusal::{self, Form};

use super::records_wire;
use super::wire::{self, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(first) = args.first() else {
        return usage(sink);
    };
    if first == b"refs" {
        return refs_form(inputs, &args[1..], sink);
    }
    let record_flag = args
        .iter()
        .any(|a| a == b"--lane" || a.starts_with(b"--lane=") || a == b"--json");
    let word = records_wire::first_word(args).unwrap_or(b"");
    let unit_bytes = match records_wire::read_unit_record(inputs, word) {
        Ok(Some(bytes)) => Some(bytes),
        _ => None,
    };
    if unit_bytes.is_none() && !record_flag && !records_wire::unit_takes_records(inputs, word) {
        return legacy_main_form(inputs, args, sink);
    }
    record_main(inputs, args, sink, unit_bytes)
}

/// The record-shaped load over the unit's raw record bytes when the caller already read them:
/// the board's one read hands them in so its page reads the unit record once.
pub fn run_record(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    unit_bytes: Option<Vec<u8>>,
) -> i32 {
    record_main(inputs, args, sink, unit_bytes)
}

/// The record-shaped load: the core decides the load view (or its JSON data form) over the unit's
/// records; this runner parses the flags, pages the tagged view with the shared paginator, and
/// prints the banners, map, page lines, hooks, and bound refusals.
fn record_main(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    unit_bytes: Option<Vec<u8>>,
) -> i32 {
    const FLAGS: &[ctx_storage::flags::Flag] =
        &[records_wire::value(b"lane"), records_wire::word(b"json")];
    let parsed = match records_wire::parse(args, FLAGS, b"load", b"load", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.is_empty() || parsed.operands.len() > 2 {
        return usage(sink);
    }
    let unit = parsed.operands[0].clone();
    if !wire::slug_ok(&unit) {
        line(
            &wire::cat(&[
                b"refused: load: unit ",
                &unit,
                b" names nothing; check the name (ctx unit list)",
            ]),
            sink,
        );
        return 1;
    }
    let lane = parsed
        .flags
        .iter()
        .rev()
        .find(|f| f.name == b"lane")
        .and_then(|f| f.value.clone());
    if let Some(l) = &lane {
        if !wire::slug_ok(l) {
            line(
                &wire::cat(&[
                    b"refused: load: lane ",
                    l,
                    b" names nothing in unit ",
                    &unit,
                ]),
                sink,
            );
            return 1;
        }
    }
    let json = parsed.flags.iter().any(|f| f.name == b"json");
    let page = match parsed.operands.get(1) {
        Some(p) => match std::str::from_utf8(p)
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        {
            Some(n) if n >= 1 => n,
            _ => 1,
        },
        None => 1,
    };
    let job = Job::RecordLoad(records_wire::job(inputs, parsed, lane.clone(), json));
    let seed = match unit_bytes.as_deref() {
        Some(bytes) => vec![Ask::Group {
            keys: vec![Key::new(unit.clone())],
            answer: GroupAnswer::Keys(vec![Some(bytes.to_vec())]),
        }],
        None => Vec::new(),
    };
    let run = records_wire::run_seeded(inputs, &job, seed);
    match run {
        records_wire::Run::Refused(r) => {
            sink.err(&refusal::line(&r, Form::Refused));
            refusal::exit_class(&r)
        }
        records_wire::Run::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
        records_wire::Run::Answered {
            out: answer,
            err,
            notice,
            tells,
        } => {
            debug_assert!(tells.is_empty());
            if json {
                sink.out(&answer);
                if !err.is_empty() {
                    sink.err(&err);
                }
                if notice.is_some() {
                    sink.err(&wire::warning(notice));
                }
                return 0;
            }
            let plan = paginate(&answer);
            if plan.is_empty() {
                line(b"ERROR: nothing to load", sink);
                return 1;
            }
            let repos = unit_repos(inputs, &unit, unit_bytes.as_deref());
            let ref_units = unit_ref_units(inputs, &unit, unit_bytes.as_deref());
            let rc = pages_record(
                &plan,
                &unit,
                lane.as_deref(),
                page,
                &repos,
                &ref_units,
                inputs,
                sink,
            );
            if !err.is_empty() {
                sink.err(&err);
            }
            if rc == 0 && notice.is_some() {
                sink.err(&wire::warning(notice));
            }
            rc
        }
    }
}

/// The unit record's repos field joined by commas, empty when the record holds none: the record
/// bytes the page already read are reused, and only a path that arrived without them reads the
/// record again.
fn unit_repos(inputs: &crate::inputs::Inputs, unit: &[u8], unit_bytes: Option<&[u8]>) -> Vec<u8> {
    let raw = match unit_bytes {
        Some(raw) => raw.to_vec(),
        None => {
            let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
            let Ok(Some(raw)) = store.record_get(unit) else {
                return Vec::new();
            };
            raw
        }
    };
    let Ok(rec) = ctx_core::store_text::parse(&raw) else {
        return Vec::new();
    };
    let mut joined = Vec::new();
    for (i, v) in rec.values(b"repos").into_iter().enumerate() {
        if i > 0 {
            joined.push(b',');
        }
        joined.extend_from_slice(&v);
    }
    joined
}

/// The unit's referenced units from its ref_units field, normalized to bare unit names in the
/// field's order, each once, the unit itself left out, as the core load reads them.
fn unit_ref_units(
    inputs: &crate::inputs::Inputs,
    unit: &[u8],
    unit_bytes: Option<&[u8]>,
) -> Vec<Vec<u8>> {
    let raw = match unit_bytes {
        Some(raw) => raw.to_vec(),
        None => {
            let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
            let Ok(Some(raw)) = store.record_get(unit) else {
                return Vec::new();
            };
            raw
        }
    };
    let Ok(rec) = ctx_core::store_text::parse(&raw) else {
        return Vec::new();
    };
    let mut out: Vec<Vec<u8>> = Vec::new();
    for value in rec.values(b"ref_units") {
        let name = value.strip_prefix(b"unit#").unwrap_or(&value).to_vec();
        if name.is_empty() || name.contains(&b'/') || name == unit || out.contains(&name) {
            continue;
        }
        out.push(name);
    }
    out
}

/// The top-level sections of the page plan grouped by the tag's section key, in line order: the
/// section name, its first and last line, and its first and last page.
fn record_map(out: &mut Vec<u8>, plan: &PagePlan) {
    let mut groups: Vec<(Vec<u8>, usize, usize, usize, usize)> = Vec::new();
    for s in &plan.sections {
        let key = section_key(&s.name).to_vec();
        match groups.last_mut() {
            Some(g) if g.0 == key => {
                g.2 = g.2.max(s.last);
                g.4 = g.4.max(s.to);
            }
            _ => groups.push((key, s.first, s.last, s.from, s.to)),
        }
    }
    for (name, first, last, from, to) in groups {
        let span = if from == to {
            format!("page {from}")
        } else {
            format!("pages {from}-{to}")
        };
        out.extend_from_slice(
            format!("  {}: lines {}-{} | {}\n", text(&name), first, last, span).as_bytes(),
        );
    }
}

/// The record load's page banner: the top-level section key of the page's first line and the page
/// span.
fn record_header(out: &mut Vec<u8>, plan: &PagePlan, unit: &[u8], page: usize) {
    let sec = plan
        .pages
        .get(page.saturating_sub(1))
        .map(|p| section_key(&p.section).to_vec())
        .unwrap_or_default();
    let npages = plan.count();
    out.extend_from_slice(
        format!(
            "[load {} | {} | page {}/{} | from {}]\n",
            text(unit),
            text(&sec),
            page,
            npages,
            text(&sec)
        )
        .as_bytes(),
    );
}

/// One record load page: the pre point, the banner, the post point, the map, the write scope, the
/// page body, and the trailer, with the end point after the last page. A blocked point prints its
/// error line and ends the run, as today.
#[expect(
    clippy::too_many_arguments,
    reason = "the page printer takes the plan, unit, lane, page, repos, referenced units, inputs, and sink it prints"
)]
fn pages_record(
    plan: &PagePlan,
    unit: &[u8],
    lane: Option<&[u8]>,
    page: usize,
    repos: &[u8],
    ref_units: &[Vec<u8>],
    inputs: &crate::inputs::Inputs,
    sink: &mut Output,
) -> i32 {
    let npages = plan.count();
    if page > npages {
        return range_error(page, npages, sink);
    }
    if !hook(inputs, unit, b"load-pre", page, sink) {
        line(b"ERROR: load-pre point failed (block hook)", sink);
        return 1;
    }
    let mut o = Vec::new();
    if page < npages {
        o.extend_from_slice(
            format!("LOAD INCOMPLETE (page {} of {}): keep calling until a page reads complete; do not start work from a partial record\n", page, npages).as_bytes(),
        );
    } else {
        o.extend_from_slice(format!("LOAD COMPLETE: pages {}/{}\n", npages, npages).as_bytes());
    }
    out(&o, sink);
    if !hook(inputs, unit, b"load-post", page, sink) {
        line(b"ERROR: load-post point failed (block hook)", sink);
        return 1;
    }
    let mut o = Vec::new();
    o.extend_from_slice(
        format!(
            "unit-load {}: {} lines, {} pages\n",
            text(unit),
            plan.total(),
            npages
        )
        .as_bytes(),
    );
    record_map(&mut o, plan);
    o.extend_from_slice(&lt::write_scope_record(unit, repos, ref_units));
    o.extend_from_slice(&lt::legend_line(unit));
    record_header(&mut o, plan, unit, page);
    body_record(&mut o, plan, page, unit);
    if page < npages {
        if let Some(l) = lane {
            o.extend_from_slice(
                format!(
                    "keep reading: ctx unit load {} {} --lane={} ({} pages remain)\n",
                    text(unit),
                    page + 1,
                    text(l),
                    npages - page
                )
                .as_bytes(),
            );
        } else {
            o.extend_from_slice(
                format!(
                    "keep reading: ctx unit load {} {} ({} pages remain)\n",
                    text(unit),
                    page + 1,
                    npages - page
                )
                .as_bytes(),
            );
        }
        out(&o, sink);
        return 0;
    }
    o.extend_from_slice(format!("load complete: pages {}/{}", npages, npages).as_bytes());
    o.push(b'\n');
    out(&o, sink);
    if !hook(inputs, unit, b"load-end", page, sink) {
        line(b"ERROR: load-end point failed (block hook)", sink);
        return 1;
    }
    0
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[
            b"Usage: ctx unit load <unit> [<page>]",
            b"       ctx unit load refs <ref_1> ... <ref_N> [<page>]",
            b"help: ctx unit help",
        ],
        sink,
    )
}

fn ref_hint(sink: &mut Output) -> i32 {
    line(
        b"to read a reference unit: ctx unit load refs <ref-slug>",
        sink,
    );
    usage(sink)
}

/// A second argument that is neither a page nor a ref slug: one line naming the page form.
fn page_hint(v: &[u8], sink: &mut Output) -> i32 {
    line(
        &wire::cat(&[
            b"unit load: '",
            v,
            b"' is not a page; the page is a positive whole number: ctx unit load <unit> [<page>]",
        ]),
        sink,
    );
    1
}

fn numeric(v: &[u8]) -> bool {
    !v.is_empty() && v.iter().all(u8::is_ascii_digit)
}

fn number(v: &[u8]) -> usize {
    String::from_utf8_lossy(v).parse().unwrap_or(0)
}

/// The kept refs form at record format 2: each named unit's read-only section, built from the
/// core's record load and tagged under its `ref <unit>` section; no load hook fires, and the
/// record path is read only.
fn record_refs_form(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let mut items = args.to_vec();
    let mut page = 1;
    if let Some(last) = items.last() {
        if numeric(last) {
            let p = number(last);
            if p < 1 {
                return usage(sink);
            }
            page = p;
            items.pop();
        }
    }
    if items.is_empty() {
        return usage(sink);
    }
    for a in &items {
        if !wire::slug_ok(a) || numeric(a) {
            return usage(sink);
        }
    }
    let mut units: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut notices: Vec<Option<Notice>> = Vec::new();
    for unit in &items {
        if !records_wire::unit_record_exists(inputs, unit) {
            line(&lt::refs_no_such_unit(unit), sink);
            return 1;
        }
        let job = Job::RecordLoad(records_wire::job(
            inputs,
            records_wire::Parsed {
                operands: vec![unit.clone()],
                flags: Vec::new(),
            },
            None,
            false,
        ));
        match records_wire::run(inputs, &job) {
            records_wire::Run::Answered {
                out, err, notice, ..
            } => {
                if !err.is_empty() {
                    sink.err(&err);
                }
                notices.push(notice);
                units.push((unit.clone(), out));
            }
            records_wire::Run::Refused(r) => return refused(&r, true, sink),
            records_wire::Run::Failed { rc, err } => {
                sink.err(&err);
                return rc;
            }
        }
    }
    let tagged = refs_tagged(&units);
    let plan = paginate(&tagged);
    let mut refstr = Vec::new();
    for (i, u) in items.iter().enumerate() {
        if i > 0 {
            refstr.push(b' ');
        }
        refstr.extend_from_slice(u);
    }
    let rc = pages_refs(&plan, &refstr, page, sink);
    if rc == 0 {
        for notice in notices {
            notice_line(notice, sink);
        }
    }
    rc
}

fn refs_form(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if records_wire::record_world(inputs) {
        return record_refs_form(inputs, args, sink);
    }
    let mut items = args.to_vec();
    let mut page = 1;
    if let Some(last) = items.last() {
        if numeric(last) {
            let p = number(last);
            if p < 1 {
                return usage(sink);
            }
            page = p;
            items.pop();
        }
    }
    if items.is_empty() {
        return usage(sink);
    }
    for a in &items {
        if !wire::slug_ok(a) || numeric(a) {
            return usage(sink);
        }
    }
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: items.clone(),
    });
    let (answer, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => (answer, notice),
        wire::Ran::Refused(r) => return refused(&r, true, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    let (wire_bytes, selection) = match answer.as_ref() {
        Answer::RefLoaded { wire, selection } => (wire, selection),
        _ => return breach(sink),
    };
    let inp = Inputs {
        view: b"refload".to_vec(),
        selection: Some(selection.clone()),
        ..Inputs::default()
    };
    let r = match wire::view(wire_bytes, &inp, sink) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    let mut refstr = Vec::new();
    for (i, r) in items.iter().enumerate() {
        if i > 0 {
            refstr.push(b' ');
        }
        refstr.extend_from_slice(r);
    }
    let plan = paginate(&r.out);
    let rc = pages_refs(&plan, &refstr, page, sink);
    sink.err(&r.err);
    if rc == 0 {
        notice_line(notice, sink);
    }
    rc
}

fn legacy_main_form(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if let Some(flag) = args.iter().find(|a| a.starts_with(b"--")) {
        return wire::unknown(b"unit load", flag, sink);
    }
    if args.len() > 2 {
        return usage(sink);
    }
    let Some(slug) = args.first().cloned() else {
        return usage(sink);
    };
    if !wire::slug_ok(&slug) {
        return usage(sink);
    }
    let mut page = 1;
    if let Some(p) = args.get(1) {
        if !numeric(p) {
            if wire::slug_ok(p) {
                return ref_hint(sink);
            }
            return page_hint(p, sink);
        }
        page = number(p);
        if page < 1 {
            return usage(sink);
        }
    }
    let job = Job::Load(Load {
        caller: Caller::default(),
        unit: slug.clone(),
    });
    let (answer, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => (answer, notice),
        wire::Ran::Refused(r) => return refused(&r, false, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    let (wire_bytes, selection) = match answer.as_ref() {
        Answer::Loaded {
            wire, selection, ..
        } => (wire, selection),
        _ => return breach(sink),
    };
    let inp = Inputs {
        view: b"load".to_vec(),
        compress: true,
        selection: Some(selection.clone()),
        ..Inputs::default()
    };
    let r = match wire::view(wire_bytes, &inp, sink) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    let old = match ctx_storage::json::flatten(wire_bytes) {
        Ok(flat) => old_ref_count(&flat),
        Err(_) => 0,
    };
    let plan = paginate(&r.out);
    let rc = pages_main(&plan, &slug, page, &selection.repos, inputs, sink);
    sink.err(&r.err);
    if rc == 0 && old > 0 {
        line(
            &wire::cat(&[
                b"WARNING: unit ",
                &slug,
                b" holds ",
                old.to_string().as_bytes(),
                b" refs in an old form; ctx migrate rewrites them",
            ]),
            sink,
        );
    }
    if rc == 0 {
        notice_line(notice, sink);
    }
    rc
}

/// A refused run: the load's own missing-unit lines for a unit's absence, the one renderer's line
/// and exit class for everything else.
fn refused(r: &Refusal, refs_form: bool, sink: &mut Output) -> i32 {
    if let RefusalKind::UnitNotFound { unit } = &r.kind {
        if refs_form {
            line(&lt::refs_no_such_unit(unit), sink);
        } else {
            line(&wire::cat(&[b"ERROR: missing state: unit ", unit]), sink);
        }
        return 1;
    }
    sink.err(&refusal::line(r, Form::Line));
    refusal::exit_class(r)
}

fn breach(sink: &mut Output) -> i32 {
    line(
        b"unit load: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)",
        sink,
    );
    2
}

/// The storage's deprecated root warning after a success, as today's relay printed it.
fn notice_line(notice: Option<Notice>, sink: &mut Output) {
    if notice == Some(Notice::DeprecatedRoot) {
        sink.err(wire::DEPRECATED_WARNING);
    }
}

/// The REF and REFS values a migration would still rewrite, counted as the retired migration's
/// check mode counts them: a value stays only when it is one address of a known owner or of
/// another one, never an old form, a placeholder, a note, or prose.
fn old_ref_count(flat: &[u8]) -> usize {
    let f = Flat::new(flat);
    f.entries(b"")
        .into_iter()
        .filter(|(path, _)| ref_path(path))
        .filter(|(_, v)| !kept_ref(v))
        .count()
}

/// <artifact>.<index>.refs.<index>, the three artifacts migrate reads.
fn ref_path(p: &[u8]) -> bool {
    let rest = if let Some(r) = p.strip_prefix(b"backlog.tasks.") {
        r
    } else if let Some(r) = p.strip_prefix(b"knowledge.findings.") {
        r
    } else if let Some(r) = p.strip_prefix(b"board.live.") {
        r
    } else {
        return false;
    };
    let mut it = rest.split(|&c| c == b'.');
    let (Some(i), Some(k), Some(j), None) = (it.next(), it.next(), it.next(), it.next()) else {
        return false;
    };
    k == b"refs"
        && !i.is_empty()
        && !j.is_empty()
        && i.iter().all(u8::is_ascii_digit)
        && j.iter().all(u8::is_ascii_digit)
}

/// The migration's kept classes: a full address of the four owners, an address of another
/// owner, and none of the excluded shapes the class table names.
fn kept_ref(v: &[u8]) -> bool {
    if v.is_empty()
        || v.contains(&b' ')
        || v.contains(&b'\t')
        || v.contains(&b'<')
        || v.contains(&b'>')
        || v.contains(&b'*')
    {
        return false;
    }
    if v.windows(3).any(|w| w == b"...")
        || v.starts_with(b"@")
        || v.windows(3).any(|w| w == b"://")
        || v.starts_with(b"backlog/")
    {
        return false;
    }
    const EXCL: &[&[u8]] = &[
        b"task#nope",
        b"finding#NAME",
        b"lane#L",
        b"lane#L/journal#X",
    ];
    if EXCL.contains(&v) {
        return false;
    }
    for owner in [
        b"journal".as_slice(),
        b"knowledge",
        b"backlog",
        b"lane",
        b"task",
        b"finding",
        b"entry",
    ] {
        if v.starts_with(owner) && v.get(owner.len()) == Some(&b'#') {
            return false;
        }
    }
    for lead in [
        b"lanes/".as_slice(),
        b"../",
        b".contexture/",
        b"sessions/",
        b"units/",
    ] {
        if v.starts_with(lead) {
            return false;
        }
    }
    if v.starts_with(b"journal.md#")
        || v.starts_with(b"knowledge.md#")
        || v.starts_with(b"backlog.md#")
        || v.starts_with(b"./journal.md#")
        || v.starts_with(b"./knowledge.md#")
        || v.starts_with(b"./backlog.md#")
        || v.starts_with(b"file#journal.md#")
        || v.starts_with(b"file#knowledge.md#")
        || v.starts_with(b"file#backlog.md#")
        || v.starts_with(b"file#./journal.md#")
        || v.starts_with(b"file#./knowledge.md#")
        || v.starts_with(b"file#./backlog.md#")
    {
        return false;
    }
    if v.starts_with(b"IDEAS.md") || v.ends_with(b"/IDEAS.md") {
        return false;
    }
    let Some(h) = v.iter().position(|&c| c == b'#') else {
        return false;
    };
    let owner = &v[..h];
    if owner.is_empty() || h + 1 >= v.len() {
        return false;
    }
    if matches!(owner, b"unit" | b"store" | b"docs" | b"file") {
        return true;
    }
    (owner[0].is_ascii_lowercase() || owner[0].is_ascii_digit())
        && owner
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// One page's range refusal, today's bytes.
fn range_error(page: usize, npages: usize, sink: &mut Output) -> i32 {
    line(
        &wire::cat(&[
            b"ERROR: page out of range: ",
            page.to_string().as_bytes(),
            b" (1-",
            npages.to_string().as_bytes(),
            b")",
        ]),
        sink,
    );
    1
}

/// The map's rows, each section's line range and the page or pages it lies on.
fn map(out: &mut Vec<u8>, plan: &PagePlan) {
    for s in &plan.sections {
        let span = if s.from == s.to {
            format!("page {}", s.from)
        } else {
            format!("pages {}-{}", s.from, s.to)
        };
        out.extend_from_slice(
            format!(
                "  {}: lines {}-{} | {}\n",
                text(&s.name),
                s.first,
                s.last,
                span
            )
            .as_bytes(),
        );
    }
}

/// One page's header, its section and the page span.
fn header(out: &mut Vec<u8>, plan: &PagePlan, form: &[u8], page: usize) {
    let section = plan
        .pages
        .get(page.saturating_sub(1))
        .map(|p| text(&p.section).to_string())
        .unwrap_or_default();
    let npages = plan.count();
    out.extend_from_slice(
        format!(
            "[load {} | {} | page {}/{} | from {}]\n",
            text(form),
            section,
            page,
            npages,
            section
        )
        .as_bytes(),
    );
}

/// One page's body lines.
fn body(out: &mut Vec<u8>, plan: &PagePlan, page: usize) {
    let Some(p) = plan.pages.get(page.saturating_sub(1)) else {
        return;
    };
    for i in p.first..=p.last {
        if let Some(l) = plan.lines.get(i.saturating_sub(1)) {
            out.extend_from_slice(l);
            out.push(b'\n');
        }
    }
}

/// One record page's body lines, with the viewed unit's own addresses printed as `~/` under the
/// load's legend; the refs form keeps full addresses through `body`.
fn body_record(out: &mut Vec<u8>, plan: &PagePlan, page: usize, unit: &[u8]) {
    let Some(p) = plan.pages.get(page.saturating_sub(1)) else {
        return;
    };
    for i in p.first..=p.last {
        if let Some(l) = plan.lines.get(i.saturating_sub(1)) {
            out.extend_from_slice(&lt::shorten_own_addresses(unit, l));
            out.push(b'\n');
        }
    }
}

/// The main load's page: the banner between the pre and post points, then the map, the write
/// scope, the legend, the page, and the end point after the last page. A blocked point prints its
/// error line and ends the run, as today.
fn pages_main(
    plan: &PagePlan,
    slug: &[u8],
    page: usize,
    repos: &[u8],
    inputs: &crate::inputs::Inputs,
    sink: &mut Output,
) -> i32 {
    if plan.is_empty() {
        line(b"ERROR: nothing to load", sink);
        return 1;
    }
    let npages = plan.count();
    if page > npages {
        return range_error(page, npages, sink);
    }
    if !hook(inputs, slug, b"load-pre", page, sink) {
        line(b"ERROR: load-pre point failed (block hook)", sink);
        return 1;
    }
    let mut o = Vec::new();
    if page < npages {
        o.extend_from_slice(
            format!("LOAD INCOMPLETE (page {} of {}): keep calling until a page reads complete; do not start work from a partial record\n", page, npages).as_bytes(),
        );
    } else {
        o.extend_from_slice(format!("LOAD COMPLETE: pages {}/{}\n", npages, npages).as_bytes());
    }
    out(&o, sink);
    if !hook(inputs, slug, b"load-post", page, sink) {
        line(b"ERROR: load-post point failed (block hook)", sink);
        return 1;
    }
    let mut o = Vec::new();
    o.extend_from_slice(
        format!(
            "unit-load {}: {} lines, {} pages\n",
            text(slug),
            plan.total(),
            npages
        )
        .as_bytes(),
    );
    map(&mut o, plan);
    o.extend_from_slice(
        format!(
            "WRITE SCOPE: unit {} + repos: [{}]; ref units READ-ONLY\n",
            text(slug),
            text(repos)
        )
        .as_bytes(),
    );
    o.extend_from_slice(
        format!(
            "legend: ~/ stands for unit#{}/ (ctx unit get prints the full address)\n\n",
            text(slug)
        )
        .as_bytes(),
    );
    header(&mut o, plan, slug, page);
    body(&mut o, plan, page);
    if page < npages {
        o.extend_from_slice(
            format!(
                "keep reading: ctx unit load {} {} ({} pages remain)\n",
                text(slug),
                page + 1,
                npages - page
            )
            .as_bytes(),
        );
        out(&o, sink);
        return 0;
    }
    o.extend_from_slice(format!("load complete: pages {}/{}", npages, npages).as_bytes());
    o.push(b'\n');
    out(&o, sink);
    if !hook(inputs, slug, b"load-end", page, sink) {
        line(b"ERROR: load-end point failed (block hook)", sink);
        return 1;
    }
    0
}

/// The refs form's page: its banners, the map, the read-only trailer, the page, and its end. No
/// point fires for the refs form.
fn pages_refs(plan: &PagePlan, refstr: &[u8], page: usize, sink: &mut Output) -> i32 {
    if plan.is_empty() {
        line(b"ERROR: nothing to load", sink);
        return 1;
    }
    let npages = plan.count();
    if page > npages {
        return range_error(page, npages, sink);
    }
    let mut o = Vec::new();
    if page < npages {
        o.extend_from_slice(
            format!(
                "REF LOAD INCOMPLETE (page {} of {}): keep reading the ref\n",
                page, npages
            )
            .as_bytes(),
        );
    } else {
        o.extend_from_slice(format!("REF LOAD COMPLETE: pages {}/{}\n", npages, npages).as_bytes());
    }
    o.extend_from_slice(
        format!(
            "unit-load refs {}: {} lines, {} pages\n",
            text(refstr),
            plan.total(),
            npages
        )
        .as_bytes(),
    );
    map(&mut o, plan);
    o.extend_from_slice(b"WRITE SCOPE: none; ref units READ-ONLY\n\n");
    header(&mut o, plan, b"refs", page);
    body(&mut o, plan, page);
    if page < npages {
        o.extend_from_slice(
            format!(
                "keep reading: ctx unit load refs {} {} ({} pages remain)\n",
                text(refstr),
                page + 1,
                npages - page
            )
            .as_bytes(),
        );
    } else {
        o.extend_from_slice(format!("ref load complete: pages {}/{}\n", npages, npages).as_bytes());
    }
    out(&o, sink);
    0
}

/// The point's hooks in this process; false on a failing block hook.
fn hook(
    inputs: &crate::inputs::Inputs,
    slug: &[u8],
    point: &[u8],
    page: usize,
    sink: &mut Output,
) -> bool {
    let d = crate::listing::Drawer {
        dir: inputs.drawer.clone(),
        root: inputs.root.clone(),
    };
    let page = page.to_string();
    crate::hooks::run_point(
        &d,
        point,
        &[
            (b"CTX_UNIT", slug),
            (b"CTX_LOAD_FORM", b"main"),
            (b"CTX_LOAD_PAGE", page.as_bytes()),
        ],
        sink,
    ) == 0
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::kept_ref;

    #[test]
    fn the_md_short_forms_with_a_file_owner_are_old_forms() {
        for v in [
            b"file#journal.md#x".as_slice(),
            b"file#knowledge.md#X",
            b"file#backlog.md#t",
            b"file#./journal.md#x",
        ] {
            assert!(!kept_ref(v), "{}", String::from_utf8_lossy(v));
        }
        assert!(kept_ref(b"unit#u/task/t"));
        assert!(kept_ref(b"a#b"));
    }
}
