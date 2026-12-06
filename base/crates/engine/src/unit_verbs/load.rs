//! ctx unit load: the load map plus one page, its sections the state, the backlog, the knowledge,
//! the live journal, the declared reference units, and the write scope trailer.

use std::collections::HashMap;
use std::process::{Command, Stdio};

use ctx_record::views::{Flat, Inputs};
use ctx_storage::sys::path_of;

use std::io::Write;

use super::wire::{self, line, out};

const LINE_TARGET: usize = 500;
const BYTE_BUDGET: usize = 40960;

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let receipts = match receipt_count(root) {
        Ok(n) => n,
        Err(rc) => return rc,
    };
    let Some(first) = args.first() else {
        return usage();
    };
    if first == b"refs" {
        refs_form(root, &args[1..], receipts)
    } else {
        main_form(root, args, receipts)
    }
}

/// The unit module's receipt count: `unit.receipts` from the workspace configuration, 3 when
/// the file, key, or value is absent. A value that is not a non-negative whole number refuses
/// rc 1 with its line; an unreadable file refuses rc 2 with the configuration reader's line.
fn receipt_count(root: &[u8]) -> Result<usize, i32> {
    let file = wire::cat(&[root, b"/.contexture/config"]);
    match ctx_storage::conf::get_file(&file, b"unit.receipts") {
        Ok(None) => Ok(3),
        Ok(Some(v)) => {
            if !v.is_empty() && v.iter().all(u8::is_ascii_digit) {
                if let Ok(n) = String::from_utf8_lossy(&v).parse::<usize>() {
                    return Ok(n);
                }
            }
            line(&wire::cat(&[
                b"unit load: error: unit.receipts takes a whole number: '",
                &v,
                b"' (ERR_INVALID_ARGUMENT)",
            ]));
            Err(1)
        }
        Err(e) => {
            let _ = std::io::stderr().write_all(&wire::cat(&[&e, b"\n"]));
            Err(2)
        }
    }
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit load <unit> [<page>]",
        b"       ctx unit load <unit> --whole",
        b"       ctx unit load refs <ref_1> ... <ref_N> [<page>]",
        b"help: ctx unit help",
    ])
}

/// The whole form's one refusal: the flag takes the unit alone.
fn whole_alone() -> i32 {
    line(b"unit load: error: --whole takes the unit alone: ctx unit load <unit> --whole (ERR_INVALID_ARGUMENT)");
    1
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

fn refs_form(root: &[u8], args: &[Vec<u8>], receipts: usize) -> i32 {
    if args.iter().any(|a| a == b"--whole") {
        return whole_alone();
    }
    if let Some(flag) = args.iter().find(|a| a.starts_with(b"--")) {
        return wire::unknown(b"unit load", flag);
    }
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
    let a = wire::call(
        root,
        b"session.refload",
        &items[0],
        &items[1..],
        HashMap::new(),
    );
    if a.rc == 1 {
        for r in &items {
            if wire::err_has(&a, &wire::cat(&[b"unit '", r, b"' not found"])) {
                line(&wire::cat(&[b"ERROR: no such unit: ", r]));
                return 1;
            }
        }
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    let inp = Inputs {
        view: b"refload".to_vec(),
        receipts: Some(receipts),
        ..Inputs::default()
    };
    let r = match wire::view(&a.out, &inp) {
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
    let rc = pages(root, &r.out, b"refs", b"", page, &refstr);
    let _ = std::io::stderr().write_all(&r.err);
    if rc == 0 {
        let _ = std::io::stderr().write_all(&a.err);
    }
    rc
}

fn main_form(root: &[u8], args: &[Vec<u8>], receipts: usize) -> i32 {
    if let Some(at) = args.iter().position(|a| a == b"--whole") {
        if at != 1 || args.len() != 2 {
            return whole_alone();
        }
        let Some(slug) = args.first() else {
            return whole_alone();
        };
        if !wire::slug_ok(slug) {
            return usage();
        }
        return whole_form(root, slug, receipts);
    }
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
    let a = wire::call(root, b"session.load", &slug, &[], HashMap::new());
    if a.rc == 1 && wire::err_has(&a, &wire::cat(&[b"unit '", &slug, b"' not found"])) {
        line(&wire::cat(&[b"ERROR: missing state: unit ", &slug]));
        return 1;
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    let inp = Inputs {
        view: b"load".to_vec(),
        compress: true,
        receipts: Some(receipts),
        ..Inputs::default()
    };
    let r = match wire::view(&a.out, &inp) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    let old = match ctx_storage::json::flatten(&a.out) {
        Ok(flat) => old_ref_count(&flat),
        Err(_) => 0,
    };
    let rc = pages(root, &r.out, b"main", &slug, page, b"");
    let _ = std::io::stderr().write_all(&r.err);
    if rc == 0 && old > 0 {
        line(&wire::cat(&[
            b"WARNING: unit ",
            &slug,
            b" holds ",
            old.to_string().as_bytes(),
            b" refs in an old form; ctx unit migrate ",
            &slug,
            b" rewrites them",
        ]));
    }
    if rc == 0 {
        let _ = std::io::stderr().write_all(&a.err);
    }
    rc
}

/// The whole form: the same compressed render, every page body joined in page order, with its
/// line count, byte length, and SHA-256, and no load hook fired.
fn whole_form(root: &[u8], slug: &[u8], receipts: usize) -> i32 {
    let a = wire::call(root, b"session.load", slug, &[], HashMap::new());
    if a.rc == 1 && wire::err_has(&a, &wire::cat(&[b"unit '", slug, b"' not found"])) {
        line(&wire::cat(&[b"ERROR: missing state: unit ", slug]));
        return 1;
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    let inp = Inputs {
        view: b"load".to_vec(),
        compress: true,
        receipts: Some(receipts),
        ..Inputs::default()
    };
    let r = match wire::view(&a.out, &inp) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    let old = match ctx_storage::json::flatten(&a.out) {
        Ok(flat) => old_ref_count(&flat),
        Err(_) => 0,
    };
    let p = load_lines(&r.out);
    if p.l.is_empty() {
        line(b"ERROR: nothing to load");
        return 1;
    }
    let mut piece = Vec::new();
    for l in &p.l {
        piece.extend_from_slice(l);
        piece.push(b'\n');
    }
    let hash = ctx_storage::sha256::hex(&piece);
    let mut o = Vec::new();
    o.extend_from_slice(
        format!(
            "unit-load {} whole: {} lines, {} bytes, sha256 {}\n",
            text(slug),
            p.l.len(),
            piece.len(),
            text(&hash)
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
    o.extend_from_slice(&piece);
    out(&o);
    let _ = std::io::stderr().write_all(&r.err);
    if old > 0 {
        line(&wire::cat(&[
            b"WARNING: unit ",
            slug,
            b" holds ",
            old.to_string().as_bytes(),
            b" refs in an old form; ctx unit migrate ",
            slug,
            b" rewrites them",
        ]));
    }
    let _ = std::io::stderr().write_all(&a.err);
    0
}

/// The REF and REFS values a migration would still rewrite, counted as the retired migration's check mode
/// counts them: a value stays only when it is one address of a known owner or of another one,
/// never an old form, a placeholder, a note, or prose.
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

/// The render's tagged lines parsed once: every page body line, its section, the block flags,
/// the section ranges, and the repos control line.
struct LoadLines {
    l: Vec<Vec<u8>>,
    sec: Vec<Vec<u8>>,
    block: Vec<bool>,
    seclist: Vec<Vec<u8>>,
    secstart: HashMap<Vec<u8>, usize>,
    secend: HashMap<Vec<u8>, usize>,
    repos: Vec<u8>,
}

fn load_lines(lines: &[u8]) -> LoadLines {
    let mut p = LoadLines {
        l: Vec::new(),
        sec: Vec::new(),
        block: Vec::new(),
        seclist: Vec::new(),
        secstart: HashMap::new(),
        secend: HashMap::new(),
        repos: Vec::new(),
    };
    for raw in lines.split(|&c| c == b'\n') {
        if raw.is_empty() {
            continue;
        }
        if let Some(r) = raw.strip_prefix(b"\x01repos\t") {
            p.repos = r.to_vec();
            continue;
        }
        let Some(t) = raw.iter().position(|&c| c == b'\t') else {
            continue;
        };
        let s = raw[..t].to_vec();
        let text = raw[t + 1..].to_vec();
        p.l.push(text.clone());
        let total = p.l.len();
        let first = !p.secstart.contains_key(&s);
        if first {
            p.seclist.push(s.clone());
            p.secstart.insert(s.clone(), total);
        }
        p.secend.insert(s.clone(), total);
        p.sec.push(s);
        p.block.push(
            first
                || text.starts_with(b"@entry ")
                || text.starts_with(b"@finding ")
                || text.starts_with(b"@task ")
                || text.starts_with(b"@anchor "),
        );
    }
    p
}

/// The page algorithm: a page never spans sections; within a section it ends before the block
/// whose addition would pass the line target or the byte budget; a page always holds its first
/// block whole.
fn pages(root: &[u8], lines: &[u8], form: &[u8], slug: &[u8], page: usize, refstr: &[u8]) -> i32 {
    let LoadLines {
        l,
        sec,
        block,
        seclist,
        secstart,
        secend,
        repos,
    } = load_lines(lines);
    let total = l.len();
    if total == 0 {
        line(b"ERROR: nothing to load");
        return 1;
    }
    let mut cum = vec![0usize; total + 1];
    for j in 1..=total {
        cum[j] = cum[j - 1] + l[j - 1].len() + 1;
    }
    let mut pstart: Vec<usize> = Vec::new();
    let mut pend: Vec<usize> = Vec::new();
    let mut psec: Vec<Vec<u8>> = Vec::new();
    let mut start = 1;
    while start <= total {
        let mut end = total;
        for j in start + 1..=total {
            if sec[j - 1] != sec[start - 1] {
                end = j - 1;
                break;
            }
        }
        for j in start + 1..=end {
            if !block[j - 1] {
                continue;
            }
            let pl = j - start;
            let pb = cum[j - 1] - cum[start - 1];
            let mut k = j + 1;
            while k <= end && !block[k - 1] {
                k += 1;
            }
            let bl = k - j;
            let bblk = cum[k - 1] - cum[j - 1];
            if pl + bl > LINE_TARGET || pb + bblk > BYTE_BUDGET {
                end = j - 1;
                break;
            }
        }
        pstart.push(start);
        pend.push(end);
        psec.push(sec[start - 1].clone());
        start = end + 1;
    }
    let npages = pstart.len();
    if page > npages {
        line(&wire::cat(&[
            b"ERROR: page out of range: ",
            page.to_string().as_bytes(),
            b" (1-",
            npages.to_string().as_bytes(),
            b")",
        ]));
        return 1;
    }
    let map = |out: &mut Vec<u8>| {
        for s in &seclist {
            let pf = (1..=npages).find(|&pi| &psec[pi - 1] == s).unwrap_or(0);
            let pl = (1..=npages)
                .rev()
                .find(|&pi| &psec[pi - 1] == s)
                .unwrap_or(0);
            let span = if pf == pl {
                format!("page {}", pf)
            } else {
                format!("pages {}-{}", pf, pl)
            };
            out.extend_from_slice(
                format!(
                    "  {}: lines {}-{} | {}\n",
                    text(s),
                    secstart[s],
                    secend[s],
                    span
                )
                .as_bytes(),
            );
        }
    };
    let header = |out: &mut Vec<u8>, form: &[u8]| {
        let ps = pstart[page - 1];
        let mut label = sec[ps - 1].clone();
        if secstart[&label] != ps {
            let text = &l[ps - 1];
            let mut w = text
                .split(|&c| c == b' ' || c == b'\t')
                .filter(|w| !w.is_empty());
            label = wire::cat(&[
                w.next().unwrap_or_default(),
                b" ",
                w.next().unwrap_or_default(),
            ]);
        }
        out.extend_from_slice(
            format!(
                "[load {} | {} | page {}/{} | from {}]\n",
                text(form),
                text(&psec[page - 1]),
                page,
                npages,
                text(&label)
            )
            .as_bytes(),
        );
    };
    let body = |out: &mut Vec<u8>| {
        for i in pstart[page - 1]..=pend[page - 1] {
            out.extend_from_slice(&l[i - 1]);
            out.push(b'\n');
        }
    };
    let mut o = Vec::new();
    if form == b"refs" {
        if page < npages {
            o.extend_from_slice(
                format!(
                    "REF LOAD INCOMPLETE (page {} of {}): keep reading the ref\n",
                    page, npages
                )
                .as_bytes(),
            );
        } else {
            o.extend_from_slice(
                format!("REF LOAD COMPLETE: pages {}/{}\n", npages, npages).as_bytes(),
            );
        }
        o.extend_from_slice(
            format!(
                "unit-load refs {}: {} lines, {} pages\n",
                text(refstr),
                total,
                npages
            )
            .as_bytes(),
        );
        map(&mut o);
        o.extend_from_slice(b"WRITE SCOPE: none; ref units READ-ONLY\n\n");
        header(&mut o, b"refs");
        body(&mut o);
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
            o.extend_from_slice(
                format!("ref load complete: pages {}/{}\n", npages, npages).as_bytes(),
            );
        }
        out(&o);
        return 0;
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
            total,
            npages
        )
        .as_bytes(),
    );
    map(&mut o);
    o.extend_from_slice(
        format!(
            "WRITE SCOPE: unit {} + repos: [{}]; ref units READ-ONLY\n",
            text(slug),
            text(&repos)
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
    header(&mut o, slug);
    body(&mut o);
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
    o.extend_from_slice(format!("load complete: pages {}/{}\n", npages, npages).as_bytes());
    out(&o);
    if !hook(root, slug, b"load-end", page) {
        line(b"ERROR: load-end point failed (block hook)");
        return 1;
    }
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
