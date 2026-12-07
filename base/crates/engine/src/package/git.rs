//! The git source's fetch through the machine's git: a git URL or a GitHub owner/repo, its ref
//! resolved to an exact commit, the tree at that commit and subfolder, and the per machine cache
//! keyed by the source and the exact commit. Git is the one program the engine runs beyond the
//! storage core's tools; a run with no git on the machine refuses naming the need. A commit is
//! pinned at the configuration line and the install record, so a fresh clone's bare install
//! fetches by it with no ref lookup.

use std::process::{Command, Stdio};

use ctx_storage::sys::{
    is_dir, is_file, mkdir_p, mktemp_dir, names, os_bytes, path_of, q, remove_tree, status_rc,
    which,
};

use crate::fail::Fail;

/// One fetched git source's extension tree and its exact commit.
pub(crate) struct Fetched {
    pub root: Vec<u8>,
    pub commit: Vec<u8>,
}

/// One picked folder's tree, its exact commit, and the files and bytes it holds, the size the
/// install's preview prints. A picked tree is a plain folder, never a checkout with its own .git.
pub(crate) struct Picked {
    pub root: Vec<u8>,
    pub commit: Vec<u8>,
    pub files: u64,
    pub bytes: u64,
}

const NEED_GIT: &[u8] = b"a git source needs git on the machine; install git and retry";

/// The picked folder's file bound: the count is read from the tree before any content is fetched,
/// and a folder over it refuses naming the count and the entry.
const MAX_PICKED_FILES: u64 = 10_000;

/// A manifest file's own cap: its size is read first and the bytes are refused over it, so the
/// parse and the cached read stay bounded. A partial clone's cat-file -s fetches the blob, so the
/// cap never bounds the transfer, only the read.
const MAX_MANIFEST: u64 = 1_048_576;

/// One manifest read's bytes and the exact commit they came from.
type ManifestRead = Result<(Vec<u8>, Vec<u8>), Fail>;

fn lower(c: u8) -> u8 {
    c.to_ascii_lowercase()
}

fn ends_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.len() >= needle.len()
        && hay[hay.len() - needle.len()..]
            .iter()
            .zip(needle)
            .all(|(a, b)| lower(*a) == lower(*b))
}

fn strip_git(name: &[u8]) -> &[u8] {
    if ends_ci(name, b".git") {
        &name[..name.len() - 4]
    } else {
        name
    }
}

/// The repository name a git URL names: its last path segment (after a slash or an scp colon),
/// its .git suffix left out. None when the URL ends in no segment.
pub(crate) fn url_name(url: &[u8]) -> Option<Vec<u8>> {
    let end = url
        .iter()
        .position(|&c| c == b'?' || c == b'#')
        .unwrap_or(url.len());
    let mut u = &url[..end];
    while u.last() == Some(&b'/') {
        u = &u[..u.len() - 1];
    }
    if let Some(i) = u.windows(3).position(|w| w == b"://") {
        if !u[i + 3..].contains(&b'/') {
            return None;
        }
    }
    let seg = u.rsplit(|&c| c == b'/' || c == b':').next()?;
    let n = strip_git(seg);
    (!n.is_empty()).then(|| n.to_vec())
}

/// A GitHub path's clone URL and subfolder: owner/repo[/subfolder] reads as
/// https://github.com/owner/repo and the subfolder (empty when none names one).
pub(crate) fn github(path: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let segs: Vec<&[u8]> = path.split(|&c| c == b'/').collect();
    if segs.len() < 2 || segs[2..].iter().any(|s| *s == b"." || *s == b"..") {
        return None;
    }
    let repo = strip_git(segs[1]);
    if repo.is_empty() {
        return None;
    }
    let sub = segs[2..].join(&b'/');
    Some((q(&[b"https://github.com/", segs[0], b"/", repo]), sub))
}

/// A ref git reads as one token and a configuration line can carry: no leading dash (an option),
/// no blank or control byte, and no # (a configuration value cuts at one).
fn ref_ok(r: &[u8]) -> bool {
    !r.is_empty()
        && r.first() != Some(&b'-')
        && !r
            .iter()
            .any(|&c| c.is_ascii_whitespace() || c < 0x20 || c == 0x7f || c == b'#')
}

/// A resolved commit as git prints it: 40 or 64 hex digits, folded to lowercase.
fn commit_of(out: &[u8]) -> Option<Vec<u8>> {
    let t = out.strip_suffix(b"\n").unwrap_or(out);
    let t = t.strip_suffix(b"\r").unwrap_or(t);
    (matches!(t.len(), 40 | 64) && t.iter().all(u8::is_ascii_hexdigit))
        .then(|| t.iter().map(|c| c.to_ascii_lowercase()).collect())
}

/// One git command, its working folder when it takes one, its stdout and stderr captured and its
/// stdin closed; None when git is not on this host. The answer carries git's own stderr so a
/// refusal can name the command's line instead of losing it.
fn run(dir: Option<&[u8]>, args: &[&[u8]]) -> Option<(i32, Vec<u8>, Vec<u8>)> {
    run_with(dir, args, None)
}

/// The same run with a private index file: the picked folder's read and checkout use an index in
/// their own short scratch, never the shared clone's index.
fn run_with(
    dir: Option<&[u8]>,
    args: &[&[u8]],
    index: Option<&[u8]>,
) -> Option<(i32, Vec<u8>, Vec<u8>)> {
    let found = which(b"git")?;
    let mut c = Command::new(path_of(&found.path));
    if let Some(d) = dir {
        c.current_dir(path_of(d));
    }
    for a in args {
        c.arg(path_of(a));
    }
    c.env("GIT_TERMINAL_PROMPT", "0")
        // a picked folder is a literal path, never a glob: a path holding [ ] * or ? is checked
        // out and counted by its own bytes
        .env("GIT_LITERAL_PATHSPECS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // the caller may stand in a git hook, which exports the repository it serves; these steps
    // act on the clone alone, never the caller's repository
    for k in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
        "GIT_PREFIX",
    ] {
        c.env_remove(k);
    }
    // set after the removals: the picked side's private index, when it carries one
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", path_of(i));
    }
    match super::spawn(&mut c) {
        Ok(ch) => ch
            .wait_with_output()
            .ok()
            .map(|o| (status_rc(o.status), o.stdout, o.stderr)),
        Err(e) => Some((super::exec_rc(&e), Vec::new(), Vec::new())),
    }
}

/// One git command's answer, a run with no git refusing naming the need.
fn git(dir: Option<&[u8]>, args: &[&[u8]]) -> Result<(i32, Vec<u8>, Vec<u8>), Fail> {
    match run(dir, args) {
        Some((127, _, _)) | None => Err(Fail::new(2, NEED_GIT.to_vec())),
        Some(answer) => Ok(answer),
    }
}

/// One git command reading and writing the given private index.
fn git_index(
    dir: Option<&[u8]>,
    args: &[&[u8]],
    index: &[u8],
) -> Result<(i32, Vec<u8>, Vec<u8>), Fail> {
    match run_with(dir, args, Some(index)) {
        Some((127, _, _)) | None => Err(Fail::new(2, NEED_GIT.to_vec())),
        Some(answer) => Ok(answer),
    }
}

/// The failing git command's own first line, the permanent diagnostic a refusal carries, cut to
/// one line of at most 200 bytes: the product's error never hides git's reason.
fn because(err: &[u8]) -> Vec<u8> {
    let line = err
        .split(|&c| c == b'\n')
        .find(|l| !l.iter().all(u8::is_ascii_whitespace))
        .unwrap_or(b"");
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.is_empty() {
        return Vec::new();
    }
    let mut out = b": ".to_vec();
    out.extend_from_slice(&line[..line.len().min(200)]);
    out
}

/// The fetched tree's extension root, the subfolder checked at the commit.
fn at(tree: Vec<u8>, sub: &[u8], commit: Vec<u8>, url: &[u8]) -> Result<Fetched, Fail> {
    if sub.is_empty() {
        return Ok(Fetched { root: tree, commit });
    }
    let root = q(&[&tree, b"/", sub]);
    if !is_dir(&root) {
        return Err(Fail::new(
            1,
            q(&[
                b"the git source holds no subfolder '",
                sub,
                b"' at commit ",
                &commit,
                b": ",
                url,
            ]),
        ));
    }
    Ok(Fetched { root, commit })
}

/// Clone the source into the cache stage, resolve or verify the exact commit, check it out, and
/// move the clone into the cache under the source key and the commit, the clone named after the
/// repository so its own base is the installed name.
fn fetch_into(
    stage: &[u8],
    keydir: &[u8],
    url: &[u8],
    sub: &[u8],
    reference: &[u8],
    pin: &[u8],
    name: &[u8],
) -> Result<Fetched, Fail> {
    let repo = q(&[stage, b"/repo"]);
    let (rc, _, err) = git(
        None,
        &[
            b"clone".as_slice(),
            b"--quiet".as_slice(),
            b"--no-checkout".as_slice(),
            b"--".as_slice(),
            url,
            &repo,
        ],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            q(&[
                b"the git source could not be fetched (git exit ",
                rc.to_string().as_bytes(),
                b"): ",
                url,
                b"; check the URL and your git credentials",
                &because(&err),
            ]),
        ));
    }
    let commit = if !pin.is_empty() {
        let spec = q(&[pin, b"^{commit}"]);
        let (rc, out, _) = git(
            Some(&repo),
            &[
                b"rev-parse".as_slice(),
                b"--verify".as_slice(),
                b"--quiet".as_slice(),
                &spec,
            ],
        )?;
        if rc != 0 || commit_of(&out).as_deref() != Some(pin) {
            return Err(Fail::new(
                1,
                q(&[
                    b"the git source no longer holds the pinned commit ",
                    pin,
                    b": ",
                    url,
                ]),
            ));
        }
        pin.to_vec()
    } else {
        let spec = if reference.is_empty() {
            b"HEAD^{commit}".to_vec()
        } else {
            q(&[reference, b"^{commit}"])
        };
        let (rc, out, _) = git(
            Some(&repo),
            &[
                b"rev-parse".as_slice(),
                b"--verify".as_slice(),
                b"--quiet".as_slice(),
                &spec,
            ],
        )?;
        let Some(c) = commit_of(&out) else {
            let named = if reference.is_empty() {
                b"HEAD".to_vec()
            } else {
                reference.to_vec()
            };
            return Err(Fail::new(
                1,
                q(&[
                    b"the git source holds no ref '",
                    &named,
                    b"' (git exit ",
                    rc.to_string().as_bytes(),
                    b"): ",
                    url,
                ]),
            ));
        };
        c
    };
    let (rc, _, err) = git(
        Some(&repo),
        &[
            b"checkout".as_slice(),
            b"--quiet".as_slice(),
            b"--detach".as_slice(),
            &commit,
        ],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            q(&[
                b"the git source's commit ",
                &commit,
                b" could not be checked out (git exit ",
                rc.to_string().as_bytes(),
                b"): ",
                url,
                &because(&err),
            ]),
        ));
    }
    let version = q(&[keydir, b"/", &commit]);
    let tree = q(&[&version, b"/", name]);
    if is_dir(&q(&[&tree, b"/.git"])) {
        return at(tree, sub, commit, url);
    }
    if !mkdir_p(&version) {
        return Err(Fail::new(
            2,
            b"the extension cache's git folder cannot be written".to_vec(),
        ));
    }
    if is_dir(&tree) {
        remove_tree(&tree);
    }
    match std::fs::rename(path_of(&repo), path_of(&tree)) {
        Ok(()) => {}
        Err(_) if is_dir(&q(&[&tree, b"/.git"])) => {}
        Err(_) => {
            return Err(Fail::new(
                2,
                b"cannot move the git source's tree into the extension cache".to_vec(),
            ))
        }
    }
    at(tree, sub, commit, url)
}

/// The newest cached clone of a source whose own ref answers its commit, with the subfolder
/// checked at that commit: search and info read a catalog's list from what the cache holds, with
/// no git run against the network. None when the cache holds no clone or no clone's ref answers
/// it (an empty reference means the repository's default branch, which the clone's remote HEAD
/// names).
pub(crate) fn cached(url: &[u8], sub: &[u8], reference: &[u8], ws: &[u8]) -> Option<Fetched> {
    let name = url_name(url)?;
    let cache = super::cache::root(ws).ok()?;
    let key = ctx_storage::sha256::hex(url);
    let keydir = q(&[&cache, b"/git/", &key]);
    let mut commits: Vec<Vec<u8>> = names(&keydir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .filter(|c| is_dir(&q(&[&keydir, b"/", c, b"/", &name, b"/.git"])))
        .collect();
    commits.sort_by(|a, b| {
        let when = |c: &Vec<u8>| {
            std::fs::metadata(path_of(&q(&[&keydir, b"/", c, b"/", &name])))
                .and_then(|m| m.modified())
                .ok()
        };
        when(b).cmp(&when(a)).then(b.cmp(a))
    });
    for commit in commits {
        let tree = q(&[&keydir, b"/", &commit, b"/", &name]);
        let answers = if reference.is_empty() {
            default_answers(&tree, &commit)
        } else {
            ref_answers(&keydir, &commit, &name, reference)
        };
        if !answers {
            continue;
        }
        if let Ok(f) = at(tree, sub, commit, url) {
            return Some(f);
        }
    }
    None
}

/// Whether the cached clone checked out at `commit` carries `reference` pointing at that same
/// commit: a ref fetched elsewhere and moved past the clone does not answer it.
fn ref_answers(keydir: &[u8], commit: &[u8], name: &[u8], reference: &[u8]) -> bool {
    let tree = q(&[keydir, b"/", commit, b"/", name]);
    let spec = q(&[reference, b"^{commit}"]);
    match run(
        Some(&tree),
        &[
            b"rev-parse".as_slice(),
            b"--verify".as_slice(),
            b"--quiet".as_slice(),
            &spec,
        ],
    ) {
        Some((0, out, _)) => commit_of(&out).as_deref() == Some(commit),
        _ => false,
    }
}

/// The cached clone at one commit and subfolder, None when the cache holds none: an update's
/// preview reads the installed copy's declarations from it with no git run.
pub(crate) fn lookup(url: &[u8], sub: &[u8], pin: &[u8], ws: &[u8]) -> Option<Fetched> {
    if pin.is_empty() {
        return None;
    }
    let name = url_name(url)?;
    let cache = super::cache::root(ws).ok()?;
    let key = ctx_storage::sha256::hex(url);
    let tree = q(&[&cache, b"/git/", &key, b"/", pin, b"/", &name]);
    if !is_dir(&q(&[&tree, b"/.git"])) {
        return None;
    }
    at(tree, sub, pin.to_vec(), url).ok()
}

/// One catalog list read: the catalog file's bytes and the exact commit they were read at.
pub(crate) struct CatalogList {
    pub bytes: Vec<u8>,
    pub commit: Vec<u8>,
}

fn commit_hex(c: &[u8]) -> bool {
    matches!(c.len(), 40 | 64) && c.iter().all(u8::is_ascii_hexdigit)
}

fn trimmed(b: &[u8]) -> &[u8] {
    let b = b.strip_suffix(b"\n").unwrap_or(b);
    b.strip_suffix(b"\r").unwrap_or(b)
}

/// The shared metadata clone's folder: keyed by the repository source and the exact commit, one
/// clone per repository and commit serving every catalog and every picked folder under it.
fn meta_clone(cache: &[u8], url: &[u8], commit: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[
        cache,
        b"/git/meta/",
        &ctx_storage::sha256::hex(url),
        b"/",
        commit,
        b"/",
        name,
    ])
}

/// The newest metadata clone of a repository whose own ref answers its commit; an empty reference
/// means the repository's default branch, which the clone's remote HEAD names. None when the cache
/// holds no such clone.
fn meta_commit(cache: &[u8], url: &[u8], reference: &[u8], name: &[u8]) -> Option<Vec<u8>> {
    let keydir = q(&[cache, b"/git/meta/", &ctx_storage::sha256::hex(url)]);
    let mut commits: Vec<Vec<u8>> = names(&keydir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .filter(|c| is_dir(&q(&[&keydir, b"/", c, b"/", name, b"/.git"])))
        .collect();
    commits.sort_by(|a, b| {
        let when = |c: &Vec<u8>| {
            std::fs::metadata(path_of(&q(&[&keydir, b"/", c, b"/", name])))
                .and_then(|m| m.modified())
                .ok()
        };
        when(b).cmp(&when(a)).then(b.cmp(a))
    });
    for commit in commits {
        let answers = if reference.is_empty() {
            default_answers(&q(&[&keydir, b"/", commit.as_slice(), b"/", name]), &commit)
        } else {
            ref_answers(&keydir, &commit, name, reference)
        };
        if !answers {
            continue;
        }
        return Some(commit);
    }
    None
}

/// Whether the cached clone's remote default branch is the commit its folder names: an empty
/// reference means that branch, and a clone fetched at a tag, another branch, or a pin keeps the
/// remote HEAD on the default branch's own commit.
fn default_answers(tree: &[u8], commit: &[u8]) -> bool {
    match run(
        Some(tree),
        &[
            b"rev-parse".as_slice(),
            b"--verify".as_slice(),
            b"--quiet".as_slice(),
            b"refs/remotes/origin/HEAD^{commit}".as_slice(),
        ],
    ) {
        Some((0, out, _)) => commit_of(&out).as_deref() == Some(commit),
        _ => false,
    }
}

/// The one catalog file at the addressed folder and exact commit: its size first, refused over the
/// cap naming the size and the catalog, its bytes only after; no extension file is read.
fn read_catalog(repo: &[u8], commit: &[u8], sub: &[u8], source: &[u8]) -> Result<Vec<u8>, Fail> {
    let rel = if sub.is_empty() {
        b"catalog".to_vec()
    } else {
        q(&[sub, b"/catalog"])
    };
    let spec = q(&[commit, b":", &rel]);
    let (rc, out, _) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"-s".as_slice(), &spec],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            1,
            q(&[
                b"the catalog '",
                source,
                b"' holds no catalog file at its addressed folder",
            ]),
        ));
    }
    let size = std::str::from_utf8(trimmed(&out))
        .ok()
        .and_then(|s| s.parse::<u64>().ok());
    let Some(size) = size else {
        return Err(Fail::new(
            2,
            q(&[b"the catalog '", source, b"' file size cannot be read"]),
        ));
    };
    if size > super::cache::MAX_CATALOG {
        return Err(Fail::new(
            1,
            q(&[
                b"the catalog '",
                source,
                b"' file is ",
                size.to_string().as_bytes(),
                b" bytes, over the 1 MiB limit; a catalog file is capped at 1 MiB",
            ]),
        ));
    }
    let (rc, out, _) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"blob".as_slice(), &spec],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            q(&[b"the catalog '", source, b"' file cannot be read"]),
        ));
    }
    Ok(out)
}

/// Clone a catalog's repository shallow and blobless into the shared metadata cache, no checkout,
/// at the reference or the pin. The exact commit is resolved and a pin verified; a host that
/// ignores the filter still gives a shallow clone whose tree holds that repository's files.
fn clone_meta(
    cache: &[u8],
    keydir: &[u8],
    url: &[u8],
    reference: &[u8],
    pin: &[u8],
    name: &[u8],
) -> Result<Fetched, Fail> {
    if !mkdir_p(&q(&[cache, b"/tmp"])) {
        return Err(Fail::new(
            2,
            b"the extension cache's scratch folder cannot be written".to_vec(),
        ));
    }
    let pid = std::process::id().to_string();
    let stage = mktemp_dir(&q(&[cache, b"/tmp/git.", pid.as_bytes(), b"."])).ok_or_else(|| {
        Fail::new(
            2,
            b"cannot make a scratch folder in the extension cache".to_vec(),
        )
    })?;
    let repo = q(&[&stage, b"/repo"]);
    let at_commit = commit_hex(reference);
    let mut args: Vec<&[u8]> = vec![
        b"clone",
        b"--quiet",
        b"--filter=blob:none",
        b"--depth",
        b"1",
        b"--no-checkout",
    ];
    if !reference.is_empty() && !at_commit {
        args.push(b"--branch");
        args.push(reference);
    }
    args.push(b"--");
    args.push(url);
    args.push(&repo);
    let fail = |stage: &[u8], rc: i32, err: &[u8]| {
        remove_tree(stage);
        Fail::new(
            2,
            q(&[
                b"the catalog source could not be fetched (git exit ",
                rc.to_string().as_bytes(),
                b"): ",
                url,
                b"; check the URL and your git credentials",
                &because(err),
            ]),
        )
    };
    let (rc, _, err) = match git(None, &args) {
        Ok(a) => a,
        Err(e) => {
            remove_tree(&stage);
            return Err(e);
        }
    };
    if rc != 0 {
        return Err(fail(&stage, rc, &err));
    }
    let rev = |spec: &[u8]| -> Result<Option<Vec<u8>>, Fail> {
        match git(
            Some(&repo),
            &[
                b"rev-parse".as_slice(),
                b"--verify".as_slice(),
                b"--quiet".as_slice(),
                spec,
            ],
        ) {
            Ok((0, out, _)) => Ok(commit_of(&out)),
            Ok(_) => Ok(None),
            Err(e) => Err(e),
        }
    };
    let fetch_one = |spec: &[u8]| -> Result<Option<Vec<u8>>, Fail> {
        let (rc, _, _) = git(
            Some(&repo),
            &[
                b"fetch".as_slice(),
                b"--quiet".as_slice(),
                b"--depth".as_slice(),
                b"1".as_slice(),
                b"--filter=blob:none".as_slice(),
                b"origin".as_slice(),
                spec,
            ],
        )?;
        if rc != 0 {
            return Ok(None);
        }
        rev(b"FETCH_HEAD^{commit}")
    };
    let local = if !reference.is_empty() && !at_commit {
        rev(&q(&[reference, b"^{commit}"]))?
    } else if reference.is_empty() {
        rev(b"HEAD^{commit}")?
    } else {
        None
    };
    let commit = match local {
        Some(c) if pin.is_empty() || c.as_slice() == pin => c,
        _ => {
            let spec = if !pin.is_empty() {
                pin
            } else if !reference.is_empty() {
                reference
            } else {
                b"HEAD".as_slice()
            };
            let Some(c) = fetch_one(spec)? else {
                remove_tree(&stage);
                let e = if pin.is_empty() {
                    q(&[b"the catalog source holds no ref '", reference, b"': ", url])
                } else {
                    q(&[
                        b"the catalog source no longer holds the pinned commit ",
                        pin,
                        b": ",
                        url,
                    ])
                };
                return Err(Fail::new(1, e));
            };
            if !pin.is_empty() && c.as_slice() != pin {
                remove_tree(&stage);
                return Err(Fail::new(
                    1,
                    q(&[
                        b"the catalog source no longer holds the pinned commit ",
                        pin,
                        b": ",
                        url,
                    ]),
                ));
            }
            c
        }
    };
    let tree = meta_clone(cache, url, &commit, name);
    if !is_dir(&tree) {
        if !mkdir_p(&q(&[keydir, b"/", &commit])) {
            remove_tree(&stage);
            return Err(Fail::new(
                2,
                b"the extension cache's git folder cannot be written".to_vec(),
            ));
        }
        match std::fs::rename(path_of(&repo), path_of(&tree)) {
            Ok(()) => {}
            Err(_) if is_dir(&tree) => {}
            Err(_) => {
                remove_tree(&stage);
                return Err(Fail::new(
                    2,
                    b"cannot move the catalog's clone into the extension cache".to_vec(),
                ));
            }
        }
    }
    remove_tree(&stage);
    Ok(Fetched { root: tree, commit })
}

/// Read a catalog's list for the selection side: the exact commit at the ref or pin, the one
/// catalog file, the list cache under the catalog source and commit, the shared shallow blobless
/// clone under the repository source. No extension tree and no history is fetched.
pub(crate) fn catalog_fetch(
    url: &[u8],
    sub: &[u8],
    reference: &[u8],
    pin: &[u8],
    source: &[u8],
    ws: &[u8],
) -> Result<CatalogList, Fail> {
    if !reference.is_empty() && !ref_ok(reference) {
        return Err(Fail::new(
            1,
            q(&[b"the catalog source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name) = url_name(url) else {
        return Err(Fail::new(
            1,
            q(&[b"the catalog source names no repository: ", url]),
        ));
    };
    let cache = super::cache::root(ws)?;
    // a pin names one immutable commit, so the whole cache answers it; a ref can move, so every
    // fetch resolves it against the repository instead of taking the cached clone's answer
    if !pin.is_empty() {
        if let Some(bytes) = super::cache::list_read(source, pin, ws) {
            return Ok(CatalogList {
                bytes,
                commit: pin.to_vec(),
            });
        }
        let repo = meta_clone(&cache, url, pin, &name);
        if is_dir(&q(&[&repo, b"/.git"])) {
            let bytes = read_catalog(&repo, pin, sub, source)?;
            super::cache::list_write(source, pin, &bytes, ws);
            return Ok(CatalogList {
                bytes,
                commit: pin.to_vec(),
            });
        }
    }
    let keydir = q(&[&cache, b"/git/meta/", &ctx_storage::sha256::hex(url)]);
    let f = clone_meta(&cache, &keydir, url, reference, pin, &name)?;
    let bytes = read_catalog(&f.root, &f.commit, sub, source)?;
    super::cache::list_write(source, &f.commit, &bytes, ws);
    // a ref can move, so every fetch resolves it against the repository and records the answer:
    // the cached read resolves that same commit beside the list, never through git. A pin is its
    // own answer, so it is never recorded under the ref key: two configured catalogs sharing one
    // source text, one pinned and one not, must not read each other's commit
    if pin.is_empty() {
        super::cache::ref_write(source, reference, &f.commit, ws);
    }
    Ok(CatalogList {
        bytes,
        commit: f.commit,
    })
}

/// Read a catalog's list from the cache alone, None when the cache holds neither the list nor a
/// metadata clone at the ref or pin. A recorded ref answers from plain files; only a cache fetched
/// before the record reaches the clone's own refs through git. No git run reaches the network.
pub(crate) fn catalog_cached(
    url: &[u8],
    sub: &[u8],
    reference: &[u8],
    pin: &[u8],
    source: &[u8],
    ws: &[u8],
) -> Result<Option<CatalogList>, Fail> {
    if !reference.is_empty() && !ref_ok(reference) {
        return Err(Fail::new(
            1,
            q(&[b"the catalog source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name) = url_name(url) else {
        return Err(Fail::new(
            1,
            q(&[b"the catalog source names no repository: ", url]),
        ));
    };
    let cache = super::cache::root(ws)?;
    if !pin.is_empty() {
        if let Some(bytes) = super::cache::list_read(source, pin, ws) {
            return Ok(Some(CatalogList {
                bytes,
                commit: pin.to_vec(),
            }));
        }
        let repo = meta_clone(&cache, url, pin, &name);
        if is_dir(&q(&[&repo, b"/.git"])) {
            let bytes = read_catalog(&repo, pin, sub, source)?;
            super::cache::list_write(source, pin, &bytes, ws);
            return Ok(Some(CatalogList {
                bytes,
                commit: pin.to_vec(),
            }));
        }
        return Ok(None);
    }
    // the ref index records the commit the last fetch resolved, so the cached read answers that
    // commit beside the list with no git: the cache clone can sit past MAX_PATH on Windows, where
    // git reads it only under a long path setting the caller's config may not carry
    if let Some(commit) = super::cache::ref_read(source, reference, ws) {
        if let Some(bytes) = super::cache::list_read(source, &commit, ws) {
            return Ok(Some(CatalogList { bytes, commit }));
        }
    }
    // a cache fetched before the record answers through the clone's own refs
    let Some(commit) = meta_commit(&cache, url, reference, &name) else {
        return Ok(None);
    };
    if let Some(bytes) = super::cache::list_read(source, &commit, ws) {
        return Ok(Some(CatalogList { bytes, commit }));
    }
    let repo = meta_clone(&cache, url, &commit, &name);
    let bytes = read_catalog(&repo, &commit, sub, source)?;
    super::cache::list_write(source, &commit, &bytes, ws);
    Ok(Some(CatalogList { bytes, commit }))
}

/// A repository folder as one relative path: no leading slash, no empty or dot segment, no
/// backslash, so a catalog line or a GitHub subfolder cannot leave the repository's tree.
fn folder_ok(f: &[u8]) -> bool {
    !f.is_empty()
        && f.first() != Some(&b'/')
        && !f.contains(&b'\\')
        && !f.iter().any(|&c| c < 0x20 || c == 0x7f)
        && f.split(|&c| c == b'/')
            .all(|s| !s.is_empty() && s != b"." && s != b"..")
}

/// A picked tree's leaf, the extension's own name.
fn leaf_ok(n: &[u8]) -> bool {
    !n.is_empty()
        && n != b"."
        && n != b".."
        && !n.contains(&b'/')
        && !n.contains(&b'\\')
        && !n.iter().any(|&c| c < 0x20 || c == 0x7f)
}

/// The shared metadata clone at one repository and exact commit: a pin answers from the cache,
/// a ref resolves against the repository on every fetch, as the list read does.
fn meta_at(
    cache: &[u8],
    url: &[u8],
    reference: &[u8],
    pin: &[u8],
    name: &[u8],
) -> Result<Fetched, Fail> {
    if !pin.is_empty() {
        let repo = meta_clone(cache, url, pin, name);
        if is_dir(&q(&[&repo, b"/.git"])) {
            return Ok(Fetched {
                root: repo,
                commit: pin.to_vec(),
            });
        }
    }
    let keydir = q(&[cache, b"/git/meta/", &ctx_storage::sha256::hex(url)]);
    clone_meta(cache, &keydir, url, reference, pin, name)
}

/// One file at one commit, its size read first and refused over its cap naming the size: the
/// manifest read of a pick, no checkout and no other file read.
fn read_manifest(
    repo: &[u8],
    commit: &[u8],
    rel: &[u8],
    name: &[u8],
    source: &[u8],
) -> Result<Vec<u8>, Fail> {
    let spec = q(&[commit, b":", rel]);
    let (rc, out, _) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"-s".as_slice(), &spec],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            1,
            q(&[
                b"the extension '",
                name,
                b"' holds no manifest file at its folder: ",
                source,
            ]),
        ));
    }
    let size = std::str::from_utf8(trimmed(&out))
        .ok()
        .and_then(|s| s.parse::<u64>().ok());
    let Some(size) = size else {
        return Err(Fail::new(
            2,
            q(&[
                b"the extension '",
                name,
                b"' manifest file size cannot be read",
            ]),
        ));
    };
    if size > MAX_MANIFEST {
        return Err(Fail::new(
            1,
            q(&[
                b"the extension '",
                name,
                b"' manifest file is ",
                size.to_string().as_bytes(),
                b" bytes, over the 1 MiB limit: ",
                source,
            ]),
        ));
    }
    let (rc, out, _) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"blob".as_slice(), &spec],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            q(&[
                b"the extension '",
                name,
                b"' manifest file cannot be read: ",
                source,
            ]),
        ));
    }
    Ok(out)
}

/// Read only one extension's manifest file at the addressed folder and exact commit, from the
/// shared metadata clone: the picked side's info read, no checkout and no other file.
pub(crate) fn manifest_at(
    url: &[u8],
    folder: &[u8],
    reference: &[u8],
    pin: &[u8],
    name: &[u8],
    source: &[u8],
    ws: &[u8],
) -> ManifestRead {
    if !folder_ok(folder) {
        return Err(Fail::new(
            1,
            q(&[
                b"the picked folder '",
                folder,
                b"' leaves the repository: ",
                source,
            ]),
        ));
    }
    if !reference.is_empty() && !ref_ok(reference) {
        return Err(Fail::new(
            1,
            q(&[b"the git source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name_of_repo) = url_name(url) else {
        return Err(Fail::new(
            1,
            q(&[b"the git source names no repository: ", url]),
        ));
    };
    let cache = super::cache::root(ws)?;
    let f = meta_at(&cache, url, reference, pin, &name_of_repo)?;
    let rel = q(&[folder, b"/manifest"]);
    let bytes = read_manifest(&f.root, &f.commit, &rel, name, source)?;
    Ok((bytes, f.commit))
}

/// The folder's file count and total bytes at one commit and folder: the count first from the
/// tree alone, so the bound refuses before any content is fetched.
fn tree_count(repo: &[u8], commit: &[u8], folder: &[u8]) -> Result<u64, Fail> {
    let spec = q(&[commit, b":", folder]);
    let (rc, _, _) = git(
        Some(repo),
        &[
            b"rev-parse".as_slice(),
            b"--verify".as_slice(),
            b"--quiet".as_slice(),
            &spec,
        ],
    )?;
    if rc != 0 {
        return Ok(0);
    }
    let (rc, out, _) = git(
        Some(repo),
        &[
            b"ls-tree".as_slice(),
            b"-r".as_slice(),
            b"--name-only".as_slice(),
            commit,
            b"--".as_slice(),
            folder,
        ],
    )?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            b"the picked folder's tree cannot be read".to_vec(),
        ));
    }
    Ok(out.split(|&c| c == b'\n').filter(|l| !l.is_empty()).count() as u64)
}

/// One checked-out folder's files and bytes: every non-directory entry counts, a symlink by its
/// link itself and no bytes, and a directory's entries recurse.
fn dir_size(dir: &[u8]) -> (u64, u64) {
    let mut files = 0u64;
    let mut bytes = 0u64;
    fn walk(dir: &[u8], files: &mut u64, bytes: &mut u64) {
        let Ok(entries) = std::fs::read_dir(path_of(dir)) else {
            return;
        };
        for e in entries.flatten() {
            let Ok(kind) = e.file_type() else {
                continue;
            };
            let name = os_bytes(e.file_name().as_os_str());
            let p = q(&[dir, b"/", &name]);
            if kind.is_dir() {
                walk(&p, files, bytes);
            } else {
                *files += 1;
                if kind.is_file() {
                    if let Ok(m) = e.metadata() {
                        *bytes += m.len();
                    }
                }
            }
        }
    }
    walk(dir, &mut files, &mut bytes);
    (files, bytes)
}

/// The picked folder's tree path: keyed by the extension source and its exact commit, apart from
/// the list (catalog source) and the shared clone (repository source).
fn picked_tree(cache: &[u8], source_key: &[u8], commit: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[
        cache,
        b"/git/",
        &ctx_storage::sha256::hex(source_key),
        b"/",
        commit,
        b"/",
        name,
    ])
}

/// A picked tree the cache already holds at one source and exact commit.
pub(crate) fn picked_lookup(
    source_key: &[u8],
    commit: &[u8],
    name: &[u8],
    ws: &[u8],
) -> Option<Fetched> {
    if commit.is_empty() || !leaf_ok(name) {
        return None;
    }
    let cache = super::cache::root(ws).ok()?;
    let tree = picked_tree(&cache, source_key, commit, name);
    is_dir(&tree).then(|| Fetched {
        root: tree,
        commit: commit.to_vec(),
    })
}

/// The newest picked tree the cache holds at one source, for a search or info read that has no
/// exact commit to hand. None when the cache holds none.
pub(crate) fn picked_cached(source_key: &[u8], name: &[u8], ws: &[u8]) -> Option<Fetched> {
    if !leaf_ok(name) {
        return None;
    }
    let cache = super::cache::root(ws).ok()?;
    let keydir = q(&[&cache, b"/git/", &ctx_storage::sha256::hex(source_key)]);
    let mut commits: Vec<Vec<u8>> = names(&keydir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .filter(|c| commit_hex(c) && is_dir(&q(&[&keydir, b"/", c, b"/", name])))
        .collect();
    commits.sort_by(|a, b| {
        let when = |c: &Vec<u8>| {
            std::fs::metadata(path_of(&q(&[&keydir, b"/", c, b"/", name])))
                .and_then(|m| m.modified())
                .ok()
        };
        when(b).cmp(&when(a)).then(b.cmp(a))
    });
    commits.into_iter().next().map(|commit| Fetched {
        root: q(&[&keydir, b"/", &commit, b"/", name]),
        commit,
    })
}

/// Materialize one folder at one commit from the shared metadata clone into the picked tree: the
/// folder's tree is read into a private index in the short scratch and checked out there, so no
/// worktree or sparse-checkout metadata is written under the shared clone's deep cache path (over
/// Windows's path limit on a deep cache). The picked tree stays a plain folder with only that
/// folder's files.
fn pick_into(
    repo: &[u8],
    stage: &[u8],
    folder: &[u8],
    commit: &[u8],
    version: &[u8],
    tree: &[u8],
    source: &[u8],
) -> Result<(u64, u64), Fail> {
    let spec = q(&[commit, b":", folder]);
    let (rc, kind, _) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"-t".as_slice(), &spec],
    )?;
    if rc != 0 || trimmed(&kind) != b"tree" {
        return Err(Fail::new(
            1,
            q(&[
                b"the git source holds no subfolder '",
                folder,
                b"' at commit ",
                commit,
                b": ",
                source,
            ]),
        ));
    }
    let index = q(&[stage, b"/index"]);
    let out = q(&[stage, b"/out"]);
    if !mkdir_p(&out) {
        return Err(Fail::new(
            2,
            b"the picked folder's scratch cannot be written".to_vec(),
        ));
    }
    let (rc, _, err) = git_index(Some(repo), &[b"read-tree".as_slice(), &spec], &index)?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            q(&[
                b"cannot check out the picked folder from its clone: ",
                source,
                &because(&err),
            ]),
        ));
    }
    let prefix = q(&[b"--prefix=", &out, b"/"]);
    let (rc, _, err) = git_index(
        Some(repo),
        &[
            b"checkout-index".as_slice(),
            b"--all".as_slice(),
            b"--force".as_slice(),
            &prefix,
        ],
        &index,
    )?;
    if rc != 0 {
        return Err(Fail::new(
            2,
            q(&[
                b"cannot check out the picked folder at its commit: ",
                source,
                &because(&err),
            ]),
        ));
    }
    let (files, bytes) = dir_size(&out);
    if files == 0 {
        return Err(Fail::new(
            1,
            q(&[
                b"the git source holds no subfolder '",
                folder,
                b"' at commit ",
                commit,
                b": ",
                source,
            ]),
        ));
    }
    if !mkdir_p(version) {
        return Err(Fail::new(
            2,
            b"the extension cache's picked tree folder cannot be written".to_vec(),
        ));
    }
    if is_dir(tree) {
        remove_tree(tree);
    }
    match std::fs::rename(path_of(&out), path_of(tree)) {
        Ok(()) => {}
        Err(_) if is_dir(tree) => {}
        Err(_) => {
            return Err(Fail::new(
                2,
                b"cannot move the picked folder into the extension cache".to_vec(),
            ));
        }
    }
    Ok((files, bytes))
}

/// Fetch only one picked folder at the exact commit, from the shared shallow blobless clone: the
/// folder's file count is read from the tree before any content, over the bound refusing naming
/// the count and the entry, and the folder lands under its own source and commit. A host that
/// ignores the filter still gives the repository's objects, but only the folder is checked out
/// and only the folder enters the cache.
pub(crate) fn pick(
    url: &[u8],
    folder: &[u8],
    reference: &[u8],
    pin: &[u8],
    source_key: &[u8],
    leaf: &[u8],
    ws: &[u8],
) -> Result<Picked, Fail> {
    if !folder_ok(folder) {
        return Err(Fail::new(
            1,
            q(&[b"the picked folder '", folder, b"' leaves the repository"]),
        ));
    }
    if !leaf_ok(leaf) {
        return Err(Fail::new(
            1,
            q(&[
                b"the picked folder's extension name '",
                leaf,
                b"' is malformed",
            ]),
        ));
    }
    if !reference.is_empty() && !ref_ok(reference) {
        return Err(Fail::new(
            1,
            q(&[b"the git source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name_of_repo) = url_name(url) else {
        return Err(Fail::new(
            1,
            q(&[b"the git source names no repository: ", url]),
        ));
    };
    let cache = super::cache::root(ws)?;
    let f = meta_at(&cache, url, reference, pin, &name_of_repo)?;
    let count = tree_count(&f.root, &f.commit, folder)?;
    if count > MAX_PICKED_FILES {
        return Err(Fail::new(
            1,
            q(&[
                b"the entry '",
                leaf,
                b"' holds ",
                count.to_string().as_bytes(),
                b" files, over the 10,000 file limit; the folder is not fetched",
            ]),
        ));
    }
    let version = q(&[
        &cache,
        b"/git/",
        &ctx_storage::sha256::hex(source_key),
        b"/",
        &f.commit,
    ]);
    let tree = q(&[&version, b"/", leaf]);
    if is_dir(&tree) && is_file(&q(&[&tree, b"/manifest"])) {
        let (files, bytes) = dir_size(&tree);
        return Ok(Picked {
            root: tree,
            commit: f.commit,
            files,
            bytes,
        });
    }
    if !mkdir_p(&q(&[&cache, b"/tmp"])) {
        return Err(Fail::new(
            2,
            b"the extension cache's scratch folder cannot be written".to_vec(),
        ));
    }
    let pid = std::process::id().to_string();
    let stage =
        mktemp_dir(&q(&[&cache, b"/tmp/pick.", pid.as_bytes(), b"."])).ok_or_else(|| {
            Fail::new(
                2,
                b"cannot make a scratch folder in the extension cache".to_vec(),
            )
        })?;
    let source = if reference.is_empty() {
        url.to_vec()
    } else {
        q(&[url, b"@", reference])
    };
    let done = pick_into(&f.root, &stage, folder, &f.commit, &version, &tree, &source);
    remove_tree(&stage);
    let (files, bytes) = done?;
    Ok(Picked {
        root: tree,
        commit: f.commit,
        files,
        bytes,
    })
}

/// Fetch one git source: an existing clone at the given pin reads from the cache with no git run;
/// otherwise the source is cloned to a private cache stage, its ref resolved (or its pin
/// verified), that commit checked out, and the clone moved under git/<source sha256>/<commit>.
pub(crate) fn fetch(
    url: &[u8],
    sub: &[u8],
    reference: &[u8],
    pin: &[u8],
    ws: &[u8],
) -> Result<Fetched, Fail> {
    if !reference.is_empty() && !ref_ok(reference) {
        return Err(Fail::new(
            1,
            q(&[b"the git source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name) = url_name(url) else {
        return Err(Fail::new(
            1,
            q(&[b"the git source names no repository: ", url]),
        ));
    };
    let cache = super::cache::root(ws)?;
    let key = ctx_storage::sha256::hex(url);
    let keydir = q(&[&cache, b"/git/", &key]);
    if !pin.is_empty() {
        let tree = q(&[&keydir, b"/", pin, b"/", &name]);
        if is_dir(&q(&[&tree, b"/.git"])) {
            return at(tree, sub, pin.to_vec(), url);
        }
    }
    if !mkdir_p(&q(&[&cache, b"/tmp"])) {
        return Err(Fail::new(
            2,
            b"the extension cache's scratch folder cannot be written".to_vec(),
        ));
    }
    let pid = std::process::id().to_string();
    let stage = mktemp_dir(&q(&[&cache, b"/tmp/git.", pid.as_bytes(), b"."])).ok_or_else(|| {
        Fail::new(
            2,
            b"cannot make a scratch folder in the extension cache".to_vec(),
        )
    })?;
    let done = fetch_into(&stage, &keydir, url, sub, reference, pin, &name);
    remove_tree(&stage);
    done
}

#[cfg(test)]
mod tests {
    use super::{because, commit_of, github, url_name};

    #[test]
    fn a_repository_name_reads_from_its_url() {
        assert_eq!(url_name(b"https://host/o/repo.git"), Some(b"repo".to_vec()));
        assert_eq!(url_name(b"git@host:o/repo.git"), Some(b"repo".to_vec()));
        assert_eq!(url_name(b"ssh://git@host/o/repo/"), Some(b"repo".to_vec()));
        assert_eq!(url_name(b"https://host/x/repo?y=1"), Some(b"repo".to_vec()));
        assert_eq!(url_name(b"https://host/"), None);
    }

    #[test]
    fn a_github_path_splits_into_its_clone_url_and_subfolder() {
        assert_eq!(
            github(b"owner/repo"),
            Some((b"https://github.com/owner/repo".to_vec(), Vec::new()))
        );
        assert_eq!(
            github(b"owner/repo.git/ext/name"),
            Some((
                b"https://github.com/owner/repo".to_vec(),
                b"ext/name".to_vec()
            ))
        );
        assert_eq!(github(b"owner/repo/../x"), None);
        assert_eq!(github(b"owner"), None);
    }

    #[test]
    fn a_failed_command_carries_its_first_line_cut_to_the_bound() {
        assert_eq!(because(b""), b"".to_vec());
        assert_eq!(because(b"\n\n"), b"".to_vec());
        assert_eq!(because(b"fatal: nope\r\nmore\n"), b": fatal: nope".to_vec());
        assert_eq!(
            because(b"  \nwarning: later\n"),
            b": warning: later".to_vec()
        );
        let long = b"x".repeat(300);
        assert_eq!(because(&long).len(), 2 + 200);
    }

    #[test]
    fn a_commit_reads_as_forty_or_sixty_four_hex_digits() {
        let c = b"0123456789abcdef0123456789abcdef01234567";
        assert_eq!(commit_of(c), Some(c.to_vec()));
        assert_eq!(
            commit_of(b"0123456789ABCDEF0123456789ABCDEF01234567\n"),
            Some(c.to_vec())
        );
        assert_eq!(commit_of(b"main"), None);
        assert_eq!(commit_of(b"0123456789abcdef0123456789abcdef"), None);
    }
}
