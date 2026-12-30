//! The reference route: a retired spelling's full address, as the owner its first path segment
//! names spells it. The owner's program answers an index read (its own `query --index`), and the
//! owner's address form composes the full address over the repo the index lists. The loop is the
//! router; the core asks only for the full address. Nothing here prints or chooses an exit code.
//!
//! The spelling is `<owner>/<repo>/<slug>.md[#<entity>|:<line>]`: a corpus owner writes it as
//! `<owner>#<repo>/<slug>/<entity>`, the header entity for no anchor or a line anchor. An owner
//! whose index does not answer, or whose index does not list the repo, does not spell the value,
//! and the check reads it as another class; a listed repo whose entity makes no address is the
//! owner's spelling rejected, today's malformed value.

use std::process::{Command, Stdio};

use ctx_core::contract::{Ask, RefAnswer};
use ctx_storage::sys::path_of;
use ctx_storage::sys::q;

use crate::store::Store;

/// Answer one retired spelling's full-address question and record exactly what was asked.
pub fn answer(store: &Store, bin: &[u8], value: &[u8]) -> Ask {
    Ask::RefFull {
        value: value.to_vec(),
        answer: full(store.root(), bin, value),
    }
}

/// The corpus owner whose retired spellings the route answers today: the docs module's own index
/// read lists its repositories. The loop is the router and names the owner it routes to; the core
/// asks only for the full address.
const CORPUS_OWNER: &[u8] = b"docs";

/// The full address a retired spelling is written as: the owner's index read, then the owner's
/// address form. An absent or unreadable index reads as no repo, as today's empty repo list did;
/// a value under the owner's folder reads its index whatever its form, as today's check did.
pub fn full(root: &[u8], bin: &[u8], value: &[u8]) -> RefAnswer {
    let v = value.strip_prefix(b"./").unwrap_or(value);
    let Some(at) = v.iter().position(|&c| c == b'/') else {
        return RefAnswer::NotOurs;
    };
    let owner = &v[..at];
    if owner != CORPUS_OWNER {
        return RefAnswer::NotOurs;
    }
    let repos = index(root, bin, owner);
    let Some(form) = spelling(value) else {
        return RefAnswer::NotOurs;
    };
    if !repos.iter().any(|repo| repo == &form.repo) {
        return RefAnswer::NotOurs;
    }
    let entity: &[u8] = match &form.anchor {
        Anchor::Header => b"header",
        Anchor::Id(id) => id,
    };
    let address = q(&[
        &form.owner,
        b"#",
        &form.repo,
        b"/",
        &form.slug,
        b"/",
        entity,
    ]);
    if address_ok(&address) {
        RefAnswer::Full(address)
    } else {
        RefAnswer::Rejected
    }
}

/// One owner spelling: the owner, the repo its index must list, the slug, and the entity.
#[derive(Debug, PartialEq, Eq)]
struct Form {
    owner: Vec<u8>,
    repo: Vec<u8>,
    slug: Vec<u8>,
    anchor: Anchor,
}

#[derive(Debug, PartialEq, Eq)]
enum Anchor {
    Header,
    Id(Vec<u8>),
}

/// The owner spelling a value carries, or nothing when it is no spelling: exactly
/// `<owner>/<repo>/<slug>.md` with an entity or a line anchor after it. A malformed anchor is no
/// spelling, as today's empty and non-numeric anchors fell to another class.
fn spelling(value: &[u8]) -> Option<Form> {
    let v = value.strip_prefix(b"./").unwrap_or(value);
    let mut seg = v.splitn(3, |&c| c == b'/');
    let owner = seg.next().filter(|s| !s.is_empty())?;
    let repo = seg.next().filter(|s| word(s))?;
    let tail = seg.next()?;
    let h = tail.iter().position(|&c| c == b'#' || c == b':');
    let (path, anchor) = match h {
        Some(i) => (&tail[..i], Some(&tail[i..])),
        None => (tail, None),
    };
    let slug = path.strip_suffix(b".md").filter(|s| !s.is_empty())?;
    if !word(slug) {
        return None;
    }
    let anchor = match anchor {
        None => Anchor::Header,
        Some(a) if a[0] == b'#' && a.len() > 1 => Anchor::Id(a[1..].to_vec()),
        // today's rule: the anchor's first byte after the colon is a digit, whatever follows,
        // so a line anchor that starts numeric and carries another byte is still the header
        Some(a) if a[0] == b':' && a.len() > 1 && a[1].is_ascii_digit() => Anchor::Header,
        _ => return None,
    };
    Some(Form {
        owner: owner.to_vec(),
        repo: repo.to_vec(),
        slug: slug.to_vec(),
        anchor,
    })
}

/// A slug word: a first ASCII alphanumeric, then ASCII alphanumerics, dot, underscore, dash.
fn word(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// The entity address an owner writes: every segment nonempty and alphanumeric, dot, underscore,
/// or dash, and exactly three segments, the corpus key's `<repo>/<slug>/<entity>`.
fn address_ok(a: &[u8]) -> bool {
    let Some(h) = a.iter().position(|&c| c == b'#') else {
        return false;
    };
    let seg: Vec<&[u8]> = a[h + 1..].split(|&c| c == b'/').collect();
    seg.len() == 3
        && seg.iter().all(|s| {
            !s.is_empty()
                && s.iter()
                    .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        })
}

/// The drawer's own ctx answering an owner's index read: the owner's first stdout words, one
/// repo a line, as today's reference check read the index; a failed or unstarted read answers
/// nothing.
fn index(root: &[u8], bin: &[u8], owner: &[u8]) -> Vec<Vec<u8>> {
    let mut c = Command::new(path_of(bin));
    ctx_storage::entry::child(&mut c);
    c.arg(path_of(owner)).arg("query").arg("--index");
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    match c.output() {
        Ok(out) => repos(&out.stdout),
        Err(_) => Vec::new(),
    }
}

/// The repositories an index answer lists: the first word of each line that holds a second one,
/// the completion marker left out, each named once in order.
fn repos(stdout: &[u8]) -> Vec<Vec<u8>> {
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for line in stdout.split(|&c| c == b'\n') {
        let mut words = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|x| !x.is_empty());
        let Some(first) = words.next() else {
            continue;
        };
        if first == b"index" || words.next().is_none() {
            continue;
        }
        if !seen.iter().any(|s| s == first) {
            seen.push(first.to_vec());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::{repos, spelling, Anchor, Form};

    fn one(value: &str) -> Option<Form> {
        spelling(value.as_bytes())
    }

    #[test]
    fn the_docs_spelling_names_its_three_parts_and_its_entity() {
        assert_eq!(
            one("docs/workspace/the-record.md"),
            Some(Form {
                owner: b"docs".to_vec(),
                repo: b"workspace".to_vec(),
                slug: b"the-record".to_vec(),
                anchor: Anchor::Header,
            })
        );
        assert_eq!(
            one("./docs/workspace/the-record.md#head"),
            Some(Form {
                owner: b"docs".to_vec(),
                repo: b"workspace".to_vec(),
                slug: b"the-record".to_vec(),
                anchor: Anchor::Id(b"head".to_vec()),
            })
        );
        assert_eq!(
            one("docs/workspace/the-record.md:3,4").map(|f| f.anchor),
            Some(Anchor::Header)
        );
        // today's anchor rule reads the first byte after the colon alone: a digit, whatever
        // follows, is the header entity
        assert_eq!(
            one("docs/workspace/the-record.md:3zz").map(|f| f.anchor),
            Some(Anchor::Header)
        );
        assert_eq!(
            one("docs/workspace/the-record.md:3x").map(|f| f.anchor),
            Some(Anchor::Header)
        );
        assert_eq!(
            one("docs/workspace/the-record.md:3/4").map(|f| f.anchor),
            Some(Anchor::Header)
        );
        assert_eq!(one("docs/workspace/the-record.md#"), None);
        assert_eq!(one("docs/workspace/the-record.md:zz"), None);
        assert_eq!(one("docs/workspace/sub/the-record.md"), None);
        assert_eq!(one("docs/workspace/the-record.txt"), None);
        assert_eq!(one("docs/workspace/the-record"), None);
        assert_eq!(one("src/a.sh"), None);
    }

    #[test]
    fn the_index_answer_lists_each_repo_once() {
        assert_eq!(
            repos(b"workspace the-record structural the doc\nindex complete: 1 entries\nother x y\nworkspace another z"),
            vec![b"workspace".to_vec(), b"other".to_vec()]
        );
        assert_eq!(repos(b"index complete: 0 entries\n"), Vec::<Vec<u8>>::new());
        assert_eq!(repos(b""), Vec::<Vec<u8>>::new());
    }
}
