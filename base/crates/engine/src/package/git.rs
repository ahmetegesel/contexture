//! The git source's fetch through the machine's git: a git URL or a GitHub owner/repo, its ref
//! resolved to an exact commit, the tree at that commit and subfolder, and the per machine cache
//! keyed by the source and the exact commit. Git is the one program the engine runs beyond the
//! storage core's tools; a run with no git on the machine refuses naming the need. A commit is
//! pinned at the configuration line and the install record, so a fresh clone's bare install
//! fetches by it with no ref lookup.

use std::process::{Command, Stdio};

use ctx_storage::sys::{
    is_dir, mkdir_p, mktemp_dir, names, path_of, q, remove_tree, status_rc, which,
};

/// One fetched git source's extension tree and its exact commit.
pub(crate) struct Fetched {
    pub root: Vec<u8>,
    pub commit: Vec<u8>,
}

const NEED_GIT: &[u8] = b"a git source needs git on the machine; install git and retry";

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

/// One git command, its working folder when it takes one, its stdout captured and its streams
/// closed or dropped; None when git is not on this host.
fn run(dir: Option<&[u8]>, args: &[&[u8]]) -> Option<(i32, Vec<u8>)> {
    let found = which(b"git")?;
    let mut c = Command::new(path_of(&found.path));
    if let Some(d) = dir {
        c.current_dir(path_of(d));
    }
    for a in args {
        c.arg(path_of(a));
    }
    c.env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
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
    match super::spawn(&mut c) {
        Ok(ch) => ch
            .wait_with_output()
            .ok()
            .map(|o| (status_rc(o.status), o.stdout)),
        Err(e) => Some((super::exec_rc(&e), Vec::new())),
    }
}

/// One git command's answer, a run with no git refusing naming the need.
fn git(dir: Option<&[u8]>, args: &[&[u8]]) -> Result<(i32, Vec<u8>), (i32, Vec<u8>)> {
    match run(dir, args) {
        Some((127, _)) | None => Err((2, NEED_GIT.to_vec())),
        Some(answer) => Ok(answer),
    }
}

/// The fetched tree's extension root, the subfolder checked at the commit.
fn at(tree: Vec<u8>, sub: &[u8], commit: Vec<u8>, url: &[u8]) -> Result<Fetched, (i32, Vec<u8>)> {
    if sub.is_empty() {
        return Ok(Fetched { root: tree, commit });
    }
    let root = q(&[&tree, b"/", sub]);
    if !is_dir(&root) {
        return Err((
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
) -> Result<Fetched, (i32, Vec<u8>)> {
    let repo = q(&[stage, b"/repo"]);
    let (rc, _) = git(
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
        return Err((
            2,
            q(&[
                b"the git source could not be fetched (git exit ",
                rc.to_string().as_bytes(),
                b"): ",
                url,
                b"; check the URL and your git credentials",
            ]),
        ));
    }
    let commit = if !pin.is_empty() {
        let spec = q(&[pin, b"^{commit}"]);
        let (rc, out) = git(
            Some(&repo),
            &[
                b"rev-parse".as_slice(),
                b"--verify".as_slice(),
                b"--quiet".as_slice(),
                &spec,
            ],
        )?;
        if rc != 0 || commit_of(&out).as_deref() != Some(pin) {
            return Err((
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
        let (rc, out) = git(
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
            return Err((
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
    let (rc, _) = git(
        Some(&repo),
        &[
            b"checkout".as_slice(),
            b"--quiet".as_slice(),
            b"--detach".as_slice(),
            &commit,
        ],
    )?;
    if rc != 0 {
        return Err((
            2,
            q(&[
                b"the git source's commit ",
                &commit,
                b" could not be checked out (git exit ",
                rc.to_string().as_bytes(),
                b"): ",
                url,
            ]),
        ));
    }
    let version = q(&[keydir, b"/", &commit]);
    let tree = q(&[&version, b"/", name]);
    if is_dir(&q(&[&tree, b"/.git"])) {
        return at(tree, sub, commit, url);
    }
    if !mkdir_p(&version) {
        return Err((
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
            return Err((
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
        Some((0, out)) => commit_of(&out).as_deref() == Some(commit),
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
        Some((0, out)) => commit_of(&out).as_deref() == Some(commit),
        _ => false,
    }
}

/// The one catalog file at the addressed folder and exact commit: its size first, refused over the
/// cap naming the size and the catalog, its bytes only after; no extension file is read.
fn read_catalog(
    repo: &[u8],
    commit: &[u8],
    sub: &[u8],
    source: &[u8],
) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    let rel = if sub.is_empty() {
        b"catalog".to_vec()
    } else {
        q(&[sub, b"/catalog"])
    };
    let spec = q(&[commit, b":", &rel]);
    let (rc, out) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"-s".as_slice(), &spec],
    )?;
    if rc != 0 {
        return Err((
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
        return Err((
            2,
            q(&[b"the catalog '", source, b"' file size cannot be read"]),
        ));
    };
    if size > super::cache::MAX_CATALOG {
        return Err((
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
    let (rc, out) = git(
        Some(repo),
        &[b"cat-file".as_slice(), b"blob".as_slice(), &spec],
    )?;
    if rc != 0 {
        return Err((2, q(&[b"the catalog '", source, b"' file cannot be read"])));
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
) -> Result<Fetched, (i32, Vec<u8>)> {
    if !mkdir_p(&q(&[cache, b"/tmp"])) {
        return Err((
            2,
            b"the extension cache's scratch folder cannot be written".to_vec(),
        ));
    }
    let pid = std::process::id().to_string();
    let stage = mktemp_dir(&q(&[cache, b"/tmp/git.", pid.as_bytes(), b"."])).ok_or_else(|| {
        (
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
    let fail = |stage: &[u8], rc: i32| {
        remove_tree(stage);
        (
            2,
            q(&[
                b"the catalog source could not be fetched (git exit ",
                rc.to_string().as_bytes(),
                b"): ",
                url,
                b"; check the URL and your git credentials",
            ]),
        )
    };
    let (rc, _) = match git(None, &args) {
        Ok(a) => a,
        Err(e) => {
            remove_tree(&stage);
            return Err(e);
        }
    };
    if rc != 0 {
        return Err(fail(&stage, rc));
    }
    let rev = |spec: &[u8]| -> Result<Option<Vec<u8>>, (i32, Vec<u8>)> {
        match git(
            Some(&repo),
            &[
                b"rev-parse".as_slice(),
                b"--verify".as_slice(),
                b"--quiet".as_slice(),
                spec,
            ],
        ) {
            Ok((0, out)) => Ok(commit_of(&out)),
            Ok(_) => Ok(None),
            Err(e) => Err(e),
        }
    };
    let fetch_one = |spec: &[u8]| -> Result<Option<Vec<u8>>, (i32, Vec<u8>)> {
        let (rc, _) = git(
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
                return Err((1, e));
            };
            if !pin.is_empty() && c.as_slice() != pin {
                remove_tree(&stage);
                return Err((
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
            return Err((
                2,
                b"the extension cache's git folder cannot be written".to_vec(),
            ));
        }
        match std::fs::rename(path_of(&repo), path_of(&tree)) {
            Ok(()) => {}
            Err(_) if is_dir(&tree) => {}
            Err(_) => {
                remove_tree(&stage);
                return Err((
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
) -> Result<CatalogList, (i32, Vec<u8>)> {
    if !reference.is_empty() && !ref_ok(reference) {
        return Err((
            1,
            q(&[b"the catalog source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name) = url_name(url) else {
        return Err((1, q(&[b"the catalog source names no repository: ", url])));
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
    Ok(CatalogList {
        bytes,
        commit: f.commit,
    })
}

/// Read a catalog's list from the cache alone, None when the cache holds neither the list nor a
/// metadata clone at the ref or pin. No git run reaches the network.
pub(crate) fn catalog_cached(
    url: &[u8],
    sub: &[u8],
    reference: &[u8],
    pin: &[u8],
    source: &[u8],
    ws: &[u8],
) -> Result<Option<CatalogList>, (i32, Vec<u8>)> {
    if !reference.is_empty() && !ref_ok(reference) {
        return Err((
            1,
            q(&[b"the catalog source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name) = url_name(url) else {
        return Err((1, q(&[b"the catalog source names no repository: ", url])));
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

/// Fetch one git source: an existing clone at the given pin reads from the cache with no git run;
/// otherwise the source is cloned to a private cache stage, its ref resolved (or its pin
/// verified), that commit checked out, and the clone moved under git/<source sha256>/<commit>.
pub(crate) fn fetch(
    url: &[u8],
    sub: &[u8],
    reference: &[u8],
    pin: &[u8],
    ws: &[u8],
) -> Result<Fetched, (i32, Vec<u8>)> {
    if !reference.is_empty() && !ref_ok(reference) {
        return Err((
            1,
            q(&[b"the git source's ref '", reference, b"' is malformed"]),
        ));
    }
    let Some(name) = url_name(url) else {
        return Err((1, q(&[b"the git source names no repository: ", url])));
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
        return Err((
            2,
            b"the extension cache's scratch folder cannot be written".to_vec(),
        ));
    }
    let pid = std::process::id().to_string();
    let stage = mktemp_dir(&q(&[&cache, b"/tmp/git.", pid.as_bytes(), b"."])).ok_or_else(|| {
        (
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
    use super::{commit_of, github, url_name};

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
