//! ctx unit load: the core's selection and page plan, and this app's words, pages, hook points,
//! warnings, and exit codes. The core decides which task loads as one line, which block compacts,
//! which finding is left out, which receipt is short, and the counts the footers need; the views
//! make today's text from that answer, and this file prints it.

use std::io::Write;
use std::process::{Command, Stdio};

use ctx_core::contract::{Answer, Notice, Refusal, RefusalKind};
use ctx_core::job::{Caller, Job, Load, LoadRefs};
use ctx_core::load::{paginate, PagePlan};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_record::views::{Flat, Inputs};
use ctx_storage::sys::path_of;

use super::wire::{self, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let Some(first) = args.first() else {
        return usage();
    };
    if first == b"refs" {
        refs_form(inputs, &args[1..])
    } else {
        main_form(inputs, args)
    }
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit load <unit> [<page>]",
        b"       ctx unit load refs <ref_1> ... <ref_N> [<page>]",
        b"help: ctx unit help",
    ])
}

fn ref_hint() -> i32 {
    line(b"to read a reference unit: ctx unit load refs <ref-slug>");
    usage()
}

/// A second argument that is neither a page nor a ref slug: one line naming the page form.
fn page_hint(v: &[u8]) -> i32 {
    line(&wire::cat(&[
        b"unit load: '",
        v,
        b"' is not a page; the page is a positive whole number: ctx unit load <unit> [<page>]",
    ]));
    1
}

fn numeric(v: &[u8]) -> bool {
    !v.is_empty() && v.iter().all(u8::is_ascii_digit)
}

fn number(v: &[u8]) -> usize {
    String::from_utf8_lossy(v).parse().unwrap_or(0)
}

fn refs_form(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let mut items = args.to_vec();
    let mut page = 1;
    if let Some(last) = items.last() {
        if numeric(last) {
            let p = number(last);
            if p < 1 {
                return usage();
            }
            page = p;
            items.pop();
        }
    }
    if items.is_empty() {
        return usage();
    }
    for a in &items {
        if !wire::slug_ok(a) || numeric(a) {
            return usage();
        }
    }
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: items.clone(),
    });
    let (answer, notice) = match run_job(inputs, &job) {
        Ran::Answered { answer, notice } => (answer, notice),
        Ran::Refused(r) => return refused(&r, true),
        Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            return rc;
        }
    };
    let (wire_bytes, selection) = match answer.as_ref() {
        Answer::RefLoaded { wire, selection } => (wire, selection),
        _ => return breach(),
    };
    let inp = Inputs {
        view: b"refload".to_vec(),
        selection: Some(selection.clone()),
        ..Inputs::default()
    };
    let r = match wire::view(wire_bytes, &inp) {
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
    let rc = pages_refs(&plan, &refstr, page);
    let _ = std::io::stderr().write_all(&r.err);
    if rc == 0 {
        notice_line(notice);
    }
    rc
}

fn main_form(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    if let Some(flag) = args.iter().find(|a| a.starts_with(b"--")) {
        return wire::unknown(b"unit load", flag);
    }
    if args.len() > 2 {
        return usage();
    }
    let Some(slug) = args.first().cloned() else {
        return usage();
    };
    if !wire::slug_ok(&slug) {
        return usage();
    }
    let mut page = 1;
    if let Some(p) = args.get(1) {
        if !numeric(p) {
            if wire::slug_ok(p) {
                return ref_hint();
            }
            return page_hint(p);
        }
        page = number(p);
        if page < 1 {
            return usage();
        }
    }
    let job = Job::Load(Load {
        caller: Caller::default(),
        unit: slug.clone(),
    });
    let (answer, notice) = match run_job(inputs, &job) {
        Ran::Answered { answer, notice } => (answer, notice),
        Ran::Refused(r) => return refused(&r, false),
        Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            return rc;
        }
    };
    let (wire_bytes, selection) = match answer.as_ref() {
        Answer::Loaded {
            wire, selection, ..
        } => (wire, selection),
        _ => return breach(),
    };
    let inp = Inputs {
        view: b"load".to_vec(),
        compress: true,
        selection: Some(selection.clone()),
        ..Inputs::default()
    };
    let r = match wire::view(wire_bytes, &inp) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    let old = match ctx_storage::json::flatten(wire_bytes) {
        Ok(flat) => old_ref_count(&flat),
        Err(_) => 0,
    };
    let plan = paginate(&r.out);
    let rc = pages_main(&plan, &slug, page, &selection.repos, &inputs.root);
    let _ = std::io::stderr().write_all(&r.err);
    if rc == 0 && old > 0 {
        line(&wire::cat(&[
            b"WARNING: unit ",
            &slug,
            b" holds ",
            old.to_string().as_bytes(),
            b" refs in an old form; ctx migrate rewrites them",
        ]));
    }
    if rc == 0 {
        notice_line(notice);
    }
    rc
}

/// What one run left, before the app's text.
enum Ran {
    Answered {
        answer: Box<Answer>,
        notice: Option<Notice>,
    },
    Refused(Refusal),
    Failed {
        rc: i32,
        err: Vec<u8>,
    },
}

/// The loop's run turned into the app's facts: the core's answer or refusal, and the storage's
/// notice after a success.
fn run_job(inputs: &crate::inputs::Inputs, job: &Job) -> Ran {
    // the moved path owns the signal cleanup, as the record engine's Work did for the old path
    crate::signals::arm();
    let store = Store::open(&inputs.root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin).run(job) {
        Outcome::Answered {
            answer, landing, ..
        } => Ran::Answered {
            answer: Box::new(answer),
            notice: landing.notice,
        },
        Outcome::Refused(r) => Ran::Refused(r),
        Outcome::LandingRefused { refusal, .. } => Ran::Refused(refusal),
        Outcome::TurnFailed(f) => {
            let label = job.function().name().to_vec();
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            Ran::Failed {
                rc: f.rc,
                err: wire::cat(&[&label, b": error: ", msg]),
            }
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Ran::Failed {
            rc: 2,
            err: b"unit load: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
        },
    }
}

/// A refused run: the load's own missing-unit lines for a unit's absence, the one renderer's line
/// and exit class for everything else.
fn refused(r: &Refusal, refs_form: bool) -> i32 {
    if let RefusalKind::UnitNotFound { unit } = &r.kind {
        if refs_form {
            line(&wire::cat(&[b"ERROR: no such unit: ", unit]));
        } else {
            line(&wire::cat(&[b"ERROR: missing state: unit ", unit]));
        }
        return 1;
    }
    let _ = std::io::stderr().write_all(&refusal::line(r, Form::Line));
    refusal::exit_class(r)
}

fn breach() -> i32 {
    line(b"unit load: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)");
    2
}

/// The storage's deprecated root warning after a success, as today's relay printed it.
fn notice_line(notice: Option<Notice>) {
    if notice == Some(Notice::DeprecatedRoot) {
        let _ = std::io::stderr().write_all(wire::DEPRECATED_WARNING);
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
fn range_error(page: usize, npages: usize) -> i32 {
    line(&wire::cat(&[
        b"ERROR: page out of range: ",
        page.to_string().as_bytes(),
        b" (1-",
        npages.to_string().as_bytes(),
        b")",
    ]));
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

/// The main load's page: the banner between the pre and post points, then the map, the write
/// scope, the legend, the page, and the end point after the last page. A blocked point prints its
/// error line and ends the run, as today.
fn pages_main(plan: &PagePlan, slug: &[u8], page: usize, repos: &[u8], root: &[u8]) -> i32 {
    if plan.is_empty() {
        line(b"ERROR: nothing to load");
        return 1;
    }
    let npages = plan.count();
    if page > npages {
        return range_error(page, npages);
    }
    if !hook(root, slug, b"load-pre", page) {
        line(b"ERROR: load-pre point failed (block hook)");
        return 1;
    }
    let mut o = Vec::new();
    if page < npages {
        o.extend_from_slice(
            format!("LOAD INCOMPLETE (page {} of {}): keep calling until a page reads complete; do not start work from a partial record\n", page, npages).as_bytes(),
        );
    } else {
        o.extend_from_slice(
            format!(
                "LOAD COMPLETE: pages {}/{}; stamp the new period: ctx unit stamp {}\n",
                npages,
                npages,
                text(slug)
            )
            .as_bytes(),
        );
    }
    out(&o);
    if !hook(root, slug, b"load-post", page) {
        line(b"ERROR: load-post point failed (block hook)");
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
        out(&o);
        return 0;
    }
    o.extend_from_slice(format!("load complete: pages {}/{}", npages, npages).as_bytes());
    o.push(b'\n');
    out(&o);
    if !hook(root, slug, b"load-end", page) {
        line(b"ERROR: load-end point failed (block hook)");
        return 1;
    }
    0
}

/// The refs form's page: its banners, the map, the read-only trailer, the page, and its end. No
/// point fires for the refs form.
fn pages_refs(plan: &PagePlan, refstr: &[u8], page: usize) -> i32 {
    if plan.is_empty() {
        line(b"ERROR: nothing to load");
        return 1;
    }
    let npages = plan.count();
    if page > npages {
        return range_error(page, npages);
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
    out(&o);
    0
}

/// The point's hooks through the drawer's own ctx, when it is at hand; false on a failing block
/// hook.
fn hook(root: &[u8], slug: &[u8], point: &[u8], page: usize) -> bool {
    let bin = ctx_storage::drawer::engine_bin(&wire::cat(&[root, b"/.contexture"]));
    let mut c = Command::new(path_of(&bin));
    ctx_storage::entry::child(&mut c);
    let status = c
        .arg("_hooks")
        .arg(String::from_utf8_lossy(point).as_ref())
        .arg("CTX_UNIT")
        .arg(String::from_utf8_lossy(slug).as_ref())
        .arg("CTX_LOAD_FORM")
        .arg("main")
        .arg("CTX_LOAD_PAGE")
        .arg(page.to_string())
        .current_dir(path_of(root))
        .stdin(Stdio::null())
        .status();
    matches!(status, Ok(s) if s.success())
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
