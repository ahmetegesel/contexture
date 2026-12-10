//! The address walk: whether one full address names something, answered as today's reference
//! check answered it. A `file#` path inside the workspace is its existence and one outside it is
//! the shape alone; every other owner is its module table class (not installed, no get verb) and
//! then its own get child's success. The walk starts children, so it lives in the loop, never in
//! the core: the core asks only whether the address exists.

use std::process::{Command, Stdio};

use ctx_core::contract::{AddressOutcome, Ask, Ref};
use ctx_storage::sys::{path_of, q, root_len};

use crate::fetch::FetchError;
use crate::store::Store;

/// The drawer's own ctx answering the owner class: `has`, `noget`, or `none` on stdout.
const OWNER: &[u8] = b"_owner";

/// Answer one address question and record exactly what was asked.
///
/// # Errors
///
/// Returns [`FetchError`] when the answer cannot be read; the walk itself records its outcome.
pub fn answer(store: &Store, bin: &[u8], r: &Ref) -> Result<Ask, FetchError> {
    Ok(Ask::Address {
        address: r.clone(),
        outcome: walk(&store.root, bin, r.as_bytes()),
    })
}

/// One full address's outcome, as the reference check classes it.
fn walk(root: &[u8], bin: &[u8], rf: &[u8]) -> AddressOutcome {
    let h = rf.iter().position(|&c| c == b'#').unwrap_or(rf.len());
    let owner = &rf[..h];
    let path = if h < rf.len() { &rf[h + 1..] } else { &[][..] };
    if owner == b"file" {
        let f = path.split(|&c| c == b'#').next().unwrap_or_default();
        if !inside(root, f) {
            return AddressOutcome::Seen;
        }
        let t = if root_len(f) > 0 {
            f.to_vec()
        } else {
            q(&[root, b"/", f])
        };
        return if path_of(&t).exists() {
            AddressOutcome::Seen
        } else {
            AddressOutcome::Missing
        };
    }
    match owner_class(root, bin, owner) {
        Some(b"has") => {
            if path.first() == Some(&b'-') {
                return AddressOutcome::Missing;
            }
            if owner_get(root, bin, owner, path) {
                AddressOutcome::Seen
            } else {
                AddressOutcome::Missing
            }
        }
        Some(b"noget") => AddressOutcome::NoGetVerb,
        Some(_) => AddressOutcome::NoSuchOwner,
        None => {
            // The drawer did not answer the class: today's get probe is the only fact left, so a
            // success is seen and a failure is missing, as today's failed owner get read.
            if owner_get(root, bin, owner, path) {
                AddressOutcome::Seen
            } else {
                AddressOutcome::Missing
            }
        }
    }
}

/// The drawer's class for a name as a reference's owner, from the private reader the engine's
/// one listing rule answers.
fn owner_class(root: &[u8], bin: &[u8], owner: &[u8]) -> Option<&'static [u8]> {
    let mut c = Command::new(path_of(bin));
    ctx_storage::entry::child(&mut c);
    c.arg(path_of(OWNER)).arg(path_of(owner));
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let out = c.output().ok()?;
    if !out.status.success() {
        return None;
    }
    match out.stdout.split(|&c| c == b'\n').next()? {
        b"has" => Some(b"has"),
        b"noget" => Some(b"noget"),
        b"none" => Some(b"none"),
        _ => None,
    }
}

/// The owner's own get through the drawer's ctx: today's one child with the folder, the root,
/// the C locale, a null stdin, and its answer read.
fn owner_get(root: &[u8], bin: &[u8], owner: &[u8], path: &[u8]) -> bool {
    let mut c = Command::new(path_of(bin));
    ctx_storage::entry::child(&mut c);
    c.arg(path_of(owner)).arg("get").arg(path_of(path));
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    matches!(c.output(), Ok(o) if o.status.success())
}

/// Whether a path lies inside the workspace: an absolute path under the root is; a relative one
/// is unless its parent segments climb above the root. A path outside reads as one, which the
/// walk leaves unchallenged, as today.
fn inside(root: &[u8], p: &[u8]) -> bool {
    let rel: &[u8] = if root_len(p) > 0 {
        let pl = q(&[p, b"/"]);
        let rl = q(&[root, b"/"]);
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
