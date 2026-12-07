//! The per machine extension cache: the OS cache folder, overridden by CTX_CACHE and never a
//! folder named .contexture; an archive downloads there with the machine's curl or wget, its
//! sha256 is checked (the given one, else the computed one), and it is extracted with tar or
//! unzip; the install copies the extension tree out of the cache. The cache is keyed by the exact
//! source and its pin, so a fresh clone's bare install reproduces the pin with no network. The
//! engine stays std-only: the tools are the host's, refused by name when absent.

use std::io::Read;
use std::process::Command;

use ctx_storage::sys::{
    env_bytes, is_dir, mkdir_p, mktemp_dir, names, path_of, q, remove_tree, status_rc, which,
};

use crate::fail::Fail;

/// One fetched archive's extension tree and its exact pin, and the length the server declared
/// before a download (None when the tree was already cached or the server named none).
pub(crate) struct Fetched {
    pub root: Vec<u8>,
    pub pin: Vec<u8>,
    pub length: Option<u64>,
}

fn trim_slash(p: &[u8]) -> Vec<u8> {
    let mut e = p.len();
    while e > 1 && (p[e - 1] == b'/' || p[e - 1] == b'\\') {
        e -= 1;
    }
    p[..e].to_vec()
}

fn last_seg(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| c == b'/' || c == b'\\').next().unwrap_or(p)
}

/// An archive's folder and its own name: GNU tar reads a drive-prefixed argument (`D:\...`) as
/// a remote host, so the tar calls run with this folder as their working folder and the bare
/// name, which POSIX reads the same.
fn split_archive(archive: &[u8]) -> (Vec<u8>, Vec<u8>) {
    match archive.iter().rposition(|&c| c == b'/' || c == b'\\') {
        Some(i) if i > 0 => (archive[..i].to_vec(), archive[i + 1..].to_vec()),
        _ => (b".".to_vec(), archive.to_vec()),
    }
}

fn is_abs(p: &[u8]) -> bool {
    p.first() == Some(&b'/')
        || (p.len() >= 3
            && p[0].is_ascii_alphabetic()
            && p[1] == b':'
            && (p[2] == b'/' || p[2] == b'\\'))
}

fn nonempty(k: &str) -> Option<Vec<u8>> {
    let v = env_bytes(k);
    (!v.is_empty()).then_some(v)
}

/// The OS cache folder: macOS ~/Library/Caches/contexture, Linux $XDG_CACHE_HOME/contexture else
/// ~/.cache/contexture, Windows %LOCALAPPDATA%\contexture; CTX_CACHE overrides it, a relative
/// value read under the workspace root, and the folder may never be named .contexture.
pub(crate) fn root(ws: &[u8]) -> Result<Vec<u8>, Fail> {
    let p = match nonempty("CTX_CACHE") {
        Some(v) => {
            let v = trim_slash(&v);
            if is_abs(&v) {
                v
            } else {
                q(&[ws, b"/", &v])
            }
        }
        None => os_cache().ok_or_else(|| {
            Fail::new(
                2,
                b"cannot find the machine cache folder; set CTX_CACHE to a folder".to_vec(),
            )
        })?,
    };
    if last_seg(&p) == b".contexture".as_slice() {
        return Err(Fail::new(
            2,
            b"the extension cache may not be a folder named .contexture; set CTX_CACHE to another folder".to_vec(),
        ));
    }
    Ok(p)
}

#[cfg(target_os = "macos")]
fn os_cache() -> Option<Vec<u8>> {
    nonempty("HOME").map(|h| q(&[&h, b"/Library/Caches/contexture"]))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_cache() -> Option<Vec<u8>> {
    nonempty("XDG_CACHE_HOME")
        .map(|x| q(&[&trim_slash(&x), b"/contexture"]))
        .or_else(|| nonempty("HOME").map(|h| q(&[&h, b"/.cache/contexture"])))
}

#[cfg(windows)]
fn os_cache() -> Option<Vec<u8>> {
    nonempty("LOCALAPPDATA").map(|l| q(&[&trim_slash(&l), b"/contexture"]))
}

#[cfg(not(any(unix, windows)))]
fn os_cache() -> Option<Vec<u8>> {
    None
}

const NEED_DOWNLOAD: &[u8] =
    b"an archive source needs curl or wget to download it; install one and retry";
const NEED_TAR: &[u8] = b"a .tar.gz or .tgz archive needs tar to extract it; install it and retry";
const NEED_ZIP: &[u8] = b"a .zip archive needs unzip or tar to extract it; install one and retry";
const CANNOT_LIST: &[u8] =
    b"the archive's entries cannot be read for the containment check; the archive is not extracted";
const CANNOT_MATCH: &[u8] =
    b"the archive's entries cannot be matched to their kinds; the archive is not extracted";

/// One host tool's command, its stdin closed; the caller takes its output or its exit code, and
/// a working folder when the tool reads a path whose drive colon GNU tar would take for a remote
/// host on Windows.
fn command(program: &[u8], args: &[&[u8]], dir: Option<&[u8]>) -> Command {
    let mut c = Command::new(path_of(program));
    if let Some(d) = dir {
        c.current_dir(path_of(d));
    }
    for a in args {
        c.arg(path_of(a));
    }
    c.stdin(std::process::Stdio::null());
    c
}

/// Run one host tool through the start's child state and take its stdout, its exit code; none
/// when the tool is not on this host (Windows names it through the PATH, else the name is the
/// system's to find).
fn output(program: &[u8], args: &[&[u8]], dir: Option<&[u8]>) -> Option<(i32, Vec<u8>)> {
    let found = which(program)?;
    let mut c = command(&found.path, args, dir);
    c.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    match super::spawn(&mut c) {
        Ok(ch) => ch
            .wait_with_output()
            .ok()
            .map(|o| (status_rc(o.status), o.stdout)),
        Err(e) => Some((super::exec_rc(&e), Vec::new())),
    }
}

/// Run one host tool for its exit code alone.
fn run(program: &[u8], args: &[&[u8]], dir: Option<&[u8]>) -> i32 {
    output(program, args, dir).map(|(rc, _)| rc).unwrap_or(127)
}

/// A host tool named for its exit code, the need named when it is absent.
fn tool_run(name: &[u8], args: &[&[u8]], dir: Option<&[u8]>) -> i32 {
    run(name, args, dir)
}

fn sha_of(p: &[u8]) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(path_of(p)).ok()?;
    let mut h = ctx_storage::sha256::Sha256::default();
    let mut buf = [0u8; 65_536];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return None,
        }
    }
    Some(h.hex())
}

/// Download the URL with curl, else wget, refused naming the need when neither can start.
fn download(url: &[u8], dest: &[u8]) -> Result<(), Fail> {
    for tool in [b"curl".as_slice(), b"wget".as_slice()] {
        if which(tool).is_none() {
            continue;
        }
        let rc = if tool == b"curl" {
            tool_run(tool, &[b"-fsSL", b"-o", dest, b"--", url], None)
        } else {
            tool_run(tool, &[b"-q", b"-O", dest, url], None)
        };
        if rc == 127 {
            continue;
        }
        if rc != 0 {
            let mut e = b"the download failed (rc ".to_vec();
            e.extend_from_slice(rc.to_string().as_bytes());
            e.extend_from_slice(b"): ");
            e.extend_from_slice(url);
            return Err(Fail::new(2, e));
        }
        return Ok(());
    }
    Err(Fail::new(2, NEED_DOWNLOAD.to_vec()))
}

/// The last content-length header of one header block, case-insensitive.
fn length_of(headers: &[u8]) -> Option<u64> {
    let mut last = None;
    for raw in headers.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.len() > 15 && line[..15].eq_ignore_ascii_case(b"content-length:") {
            let value = crate::discovery::trim(&line[15..]);
            if let Some(n) = std::str::from_utf8(value)
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
            {
                last = Some(n);
            }
        }
    }
    last
}

/// The archive's declared length, read with one HEAD request before its download: curl's headers
/// on stdout, else wget's server response on stderr; a redirect is followed, so the final
/// response's length is read, not the redirect's. None when neither tool can answer or the server
/// names no length; the download still runs.
fn head_length(url: &[u8]) -> Option<u64> {
    if let Some(found) = which(b"curl") {
        let mut c = command(&found.path, &[b"-fsSIL", b"--", url], None);
        c.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        if let Ok(ch) = super::spawn(&mut c) {
            if let Ok(o) = ch.wait_with_output() {
                if o.status.success() {
                    if let Some(n) = length_of(&o.stdout) {
                        return Some(n);
                    }
                }
            }
        }
    }
    if let Some(found) = which(b"wget") {
        let mut c = command(&found.path, &[b"--spider", b"--server-response", url], None);
        c.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        if let Ok(ch) = super::spawn(&mut c) {
            if let Ok(o) = ch.wait_with_output() {
                if o.status.success() {
                    return length_of(&o.stderr);
                }
            }
        }
    }
    None
}

/// An entry name's escape from its extraction folder, or none: an absolute path (a leading
/// slash or backslash, or a Windows drive) and a `..` component under either separator.
fn escape(name: &[u8]) -> Option<&'static str> {
    if name.first().is_some_and(|c| *c == b'/' || *c == b'\\') {
        return Some("an absolute path");
    }
    if name.len() >= 2 && name[0].is_ascii_alphabetic() && name[1] == b':' {
        return Some("an absolute path");
    }
    if name.split(|&c| c == b'/' || c == b'\\').any(|s| s == b"..") {
        return Some("a traversal");
    }
    None
}

/// One listing tool's output, the need named when it cannot run.
fn listed(
    program: &[u8],
    args: &[&[u8]],
    need: &[u8],
    dir: Option<&[u8]>,
) -> Result<Vec<u8>, Fail> {
    match output(program, args, dir) {
        Some((0, out)) => Ok(out),
        Some((127, _)) | None => Err(Fail::new(2, need.to_vec())),
        Some(_) => Err(Fail::new(2, CANNOT_LIST.to_vec())),
    }
}

fn lines(out: &[u8]) -> Vec<Vec<u8>> {
    out.split(|&c| c == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec())
        .collect()
}

/// An entry kind line's first byte: the type column of tar's or zipinfo's own listing.
fn kind(types: &[Vec<u8>]) -> Vec<u8> {
    let known = b"-dlhcps?";
    types
        .iter()
        .filter_map(|l| l.first().copied().filter(|c| known.contains(c)))
        .collect()
}

/// The entry names and their kinds from one listing.
type Entries = (Vec<Vec<u8>>, Vec<u8>);

/// The archive's entry names and their kinds, from the host's own listing: tar for a tar archive,
/// unzip (else tar) for a zip; an error when the kinds cannot be paired with the names.
fn entries(archive: &[u8], zip: bool) -> Result<Entries, Fail> {
    let (dir, file) = split_archive(archive);
    let (names, verbose) = if zip {
        match output(b"unzip", &[b"-Z1", archive], None) {
            Some((0, n)) => {
                let v = listed(b"unzip", &[b"-Z", b"-l", archive], NEED_ZIP, None)?;
                (n, v)
            }
            Some((127, _)) | None => {
                let n = listed(b"tar", &[b"-tf", &file], NEED_ZIP, Some(&dir))?;
                let v = listed(b"tar", &[b"-tvf", &file], NEED_ZIP, Some(&dir))?;
                (n, v)
            }
            Some(_) => return Err(Fail::new(2, CANNOT_LIST.to_vec())),
        }
    } else {
        let n = listed(b"tar", &[b"-tzf", &file], NEED_TAR, Some(&dir))?;
        let v = listed(b"tar", &[b"-tvzf", &file], NEED_TAR, Some(&dir))?;
        (n, v)
    };
    let names = lines(&names);
    let types = lines(&verbose);
    let kinds = kind(&types);
    if kinds.len() != names.len() {
        return Err(Fail::new(2, CANNOT_MATCH.to_vec()));
    }
    Ok((names, kinds))
}

/// Refuse an archive whose entries would write outside the extraction folder before any of it
/// is extracted: an absolute path, a traversal, or a link entry, the entry named in the refusal.
fn contained(archive: &[u8], zip: bool) -> Result<(), Fail> {
    let (names, kinds) = entries(archive, zip)?;
    for (name, kind) in names.iter().zip(kinds) {
        let what = match escape(name) {
            Some(w) => w,
            None if kind == b'l' || kind == b'h' => "a link entry",
            None => continue,
        };
        let mut e = b"the archive entry '".to_vec();
        e.extend_from_slice(name);
        e.extend_from_slice(b"' is ");
        e.extend_from_slice(what.as_bytes());
        e.extend_from_slice(b"; the archive is not extracted");
        return Err(Fail::new(1, e));
    }
    Ok(())
}

fn extract(archive: &[u8], url: &[u8], dest: &[u8]) -> Result<(), Fail> {
    let lower: Vec<u8> = url.iter().map(|c| c.to_ascii_lowercase()).collect();
    let zip = lower.ends_with(b".zip");
    contained(archive, zip)?;
    let (dir, file) = split_archive(archive);
    let rc = if zip {
        let mut rc = tool_run(b"unzip", &[b"-q", archive, b"-d", dest], None);
        if rc == 127 {
            rc = tool_run(b"tar", &[b"-xf", &file, b"-C", dest], Some(&dir));
        }
        if rc == 127 {
            return Err(Fail::new(2, NEED_ZIP.to_vec()));
        }
        rc
    } else {
        let rc = tool_run(b"tar", &[b"-xzf", &file, b"-C", dest], Some(&dir));
        if rc == 127 {
            return Err(Fail::new(2, NEED_TAR.to_vec()));
        }
        rc
    };
    if rc != 0 {
        let mut e = b"the archive could not be extracted (rc ".to_vec();
        e.extend_from_slice(rc.to_string().as_bytes());
        e.extend_from_slice(b"): ");
        e.extend_from_slice(url);
        return Err(Fail::new(2, e));
    }
    Ok(())
}

/// The archive's single top folder, dot entries and __MACOSX left out.
fn top(dir: &[u8]) -> Result<Vec<u8>, Fail> {
    let mut v: Vec<Vec<u8>> = names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && n.as_slice() != b"__MACOSX".as_slice())
        .collect();
    v.sort();
    if v.len() != 1 || !is_dir(&q(&[dir, b"/", &v[0]])) {
        return Err(Fail::new(
            1,
            b"the archive holds no single top folder; pack the extension under one folder named for it".to_vec(),
        ));
    }
    Ok(v.remove(0))
}

/// The cached tree at one pin, None when the cache holds none: an update's preview reads the
/// installed copy's declarations from it with no download.
pub(crate) fn lookup(url: &[u8], pin: &[u8], ws: &[u8]) -> Option<Fetched> {
    if pin.is_empty() {
        return None;
    }
    let cache = root(ws).ok()?;
    let key = ctx_storage::sha256::hex(url);
    let tree = q(&[&cache, b"/archives/", &key, b"/", pin, b"/tree"]);
    let t = top(&tree).ok()?;
    Some(Fetched {
        root: q(&[&tree, b"/", &t]),
        pin: pin.to_vec(),
        length: None,
    })
}

/// Fetch an archive into the cache keyed by its exact source and pin: an existing tree at the
/// given pin is read with no network, and a computed pin is checked against the download.
pub(crate) fn archive(url: &[u8], given: &[u8], ws: &[u8]) -> Result<Fetched, Fail> {
    let cache = root(ws)?;
    let key = ctx_storage::sha256::hex(url);
    let version_root = |pin: &[u8]| q(&[&cache, b"/archives/", &key, b"/", pin]);
    if !given.is_empty() {
        let tree = q(&[&version_root(given), b"/tree"]);
        if let Ok(t) = top(&tree) {
            return Ok(Fetched {
                root: q(&[&tree, b"/", &t]),
                pin: given.to_vec(),
                length: None,
            });
        }
    }
    let length = head_length(url);
    if !mkdir_p(&q(&[&cache, b"/tmp"])) {
        let mut e = b"the cache folder cannot be written: ".to_vec();
        e.extend_from_slice(&cache);
        return Err(Fail::new(2, e));
    }
    let pid = std::process::id().to_string();
    let stage = mktemp_dir(&q(&[&cache, b"/tmp/src.", pid.as_bytes(), b"."])).ok_or_else(|| {
        Fail::new(
            2,
            b"cannot make a scratch folder in the extension cache".to_vec(),
        )
    })?;
    let done = fetch_into(&cache, &key, url, given, length, &stage);
    remove_tree(&stage);
    done
}

fn fetch_into(
    cache: &[u8],
    key: &[u8],
    url: &[u8],
    given: &[u8],
    length: Option<u64>,
    stage: &[u8],
) -> Result<Fetched, Fail> {
    let downloaded = q(&[stage, b"/archive"]);
    download(url, &downloaded)?;
    let computed = sha_of(&downloaded)
        .ok_or_else(|| Fail::new(2, b"cannot compute the archive's sha256".to_vec()))?;
    if !given.is_empty() && computed != given {
        let mut e = b"checksum mismatch for ".to_vec();
        e.extend_from_slice(url);
        e.extend_from_slice(b": the source pins ");
        e.extend_from_slice(given);
        e.extend_from_slice(b", the download is ");
        e.extend_from_slice(&computed);
        return Err(Fail::new(2, e));
    }
    let pin = if given.is_empty() {
        computed
    } else {
        given.to_vec()
    };
    let version = q(&[cache, b"/archives/", key, b"/", &pin]);
    let tree = q(&[&version, b"/tree"]);
    if let Ok(t) = top(&tree) {
        return Ok(Fetched {
            root: q(&[&tree, b"/", &t]),
            pin,
            length,
        });
    }
    let out = q(&[stage, b"/tree"]);
    if !mkdir_p(&out) {
        return Err(Fail::new(
            2,
            b"cannot make the archive's extraction folder".to_vec(),
        ));
    }
    extract(&downloaded, url, &out)?;
    let t = top(&out)?;
    if !mkdir_p(&version) {
        let mut e = b"the cache folder cannot be written: ".to_vec();
        e.extend_from_slice(&version);
        return Err(Fail::new(2, e));
    }
    match std::fs::rename(path_of(&out), path_of(&tree)) {
        Ok(()) => {}
        Err(_) if is_dir(&tree) => {}
        Err(_) => {
            return Err(Fail::new(
                2,
                b"cannot move the archive's tree into the cache".to_vec(),
            ))
        }
    }
    Ok(Fetched {
        root: q(&[&tree, b"/", &t]),
        pin,
        length,
    })
}

/// A catalog file's size cap: the list is one small text file, read before its contents and
/// refused over this bound, so a catalog cannot make the selection side hold a large payload.
pub(crate) const MAX_CATALOG: u64 = 1_048_576;

/// A catalog list's cache file, keyed by the catalog source and its exact commit, apart from the
/// shared partial clone (keyed by the repository source) and the picked tree (its own key).
pub(crate) fn list_path(source: &[u8], commit: &[u8], ws: &[u8]) -> Result<Vec<u8>, Fail> {
    let cache = root(ws)?;
    Ok(q(&[
        &cache,
        b"/lists/",
        &ctx_storage::sha256::hex(source),
        b"/",
        commit,
        b"/catalog",
    ]))
}

/// The cached catalog file at one source and exact commit, None when the cache holds none or the
/// file is over the cap (a write never stores one, a tampered file is not read).
pub(crate) fn list_read(source: &[u8], commit: &[u8], ws: &[u8]) -> Option<Vec<u8>> {
    let p = list_path(source, commit, ws).ok()?;
    let m = std::fs::metadata(path_of(&p)).ok()?;
    if !m.is_file() || m.len() > MAX_CATALOG {
        return None;
    }
    std::fs::read(path_of(&p)).ok()
}

/// Store one catalog file under its source and exact commit; a file over the cap is never written.
pub(crate) fn list_write(source: &[u8], commit: &[u8], bytes: &[u8], ws: &[u8]) -> bool {
    if bytes.len() as u64 > MAX_CATALOG {
        return false;
    }
    let Ok(p) = list_path(source, commit, ws) else {
        return false;
    };
    let dir = &p[..p.len() - b"/catalog".len()];
    mkdir_p(dir) && std::fs::write(path_of(&p), bytes).is_ok()
}

/// A catalog list's ref index: the exact commit the last fetch resolved a reference to, beside
/// the list it keyed, so a cached read answers its own resolution without a git run. The cache's
/// clone can sit past MAX_PATH on Windows, where git reads it only under a long path setting the
/// caller's configuration may not carry; the list and the picked tree beside it are plain files.
fn ref_file(cache: &[u8], source: &[u8], reference: &[u8]) -> Vec<u8> {
    q(&[
        cache,
        b"/lists/",
        &ctx_storage::sha256::hex(source),
        b"/refs/",
        &ctx_storage::sha256::hex(reference),
    ])
}

pub(crate) fn ref_path(source: &[u8], reference: &[u8], ws: &[u8]) -> Result<Vec<u8>, Fail> {
    Ok(ref_file(&root(ws)?, source, reference))
}

/// A recorded commit's bytes, its one record newline left out; None when the record is not one
/// commit's hex.
fn record_commit(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut commit: &[u8] = bytes;
    if let Some(c) = commit.strip_suffix(b"\n") {
        commit = c;
    }
    if let Some(c) = commit.strip_suffix(b"\r") {
        commit = c;
    }
    (matches!(commit.len(), 40 | 64) && commit.iter().all(u8::is_ascii_hexdigit))
        .then(|| commit.to_vec())
}

/// The commit one source's reference last resolved to, None when no fetch recorded one or the
/// record is not a commit.
pub(crate) fn ref_read(source: &[u8], reference: &[u8], ws: &[u8]) -> Option<Vec<u8>> {
    let p = ref_path(source, reference, ws).ok()?;
    record_commit(&std::fs::read(path_of(&p)).ok()?)
}

/// Record the exact commit a reference resolved to, beside the list keyed by that commit.
pub(crate) fn ref_write(source: &[u8], reference: &[u8], commit: &[u8], ws: &[u8]) -> bool {
    let Ok(p) = ref_path(source, reference, ws) else {
        return false;
    };
    let Some(dir) = p.iter().rposition(|&c| c == b'/').map(|i| &p[..i]) else {
        return false;
    };
    mkdir_p(dir) && std::fs::write(path_of(&p), commit).is_ok()
}

/// The newest cached archive tree at one source, None when the cache holds none: search and info
/// read an archive's content from what the cache holds, with no download, and name the sha256 it
/// was cached under. A source carrying its own sha256 reads through `lookup` instead.
pub(crate) fn cached(url: &[u8], ws: &[u8]) -> Option<Fetched> {
    let cache = root(ws).ok()?;
    let key = ctx_storage::sha256::hex(url);
    let dir = q(&[&cache, b"/archives/", &key]);
    let mut pins: Vec<Vec<u8>> = names(&dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.len() == 64 && p.iter().all(u8::is_ascii_hexdigit))
        .collect();
    pins.sort_by(|a, b| {
        let when = |p: &Vec<u8>| {
            std::fs::metadata(path_of(&q(&[&dir, b"/", p, b"/tree"])))
                .and_then(|m| m.modified())
                .ok()
        };
        when(b).cmp(&when(a)).then(b.cmp(a))
    });
    for pin in pins {
        let tree = q(&[&dir, b"/", &pin, b"/tree"]);
        if let Ok(t) = top(&tree) {
            return Some(Fetched {
                root: q(&[&tree, b"/", &t]),
                pin,
                length: None,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{last_seg, record_commit, ref_file, split_archive, trim_slash};

    #[test]
    fn a_catalog_ref_records_one_commit_beside_its_list_key() {
        let p = ref_file(b"/cache", b"owner/catalog@v1", b"v1");
        // the same source's lists folder, the ref under its own refs leaf, so the list file at
        // lists/<source sha>/<commit>/catalog and this record never collide
        assert_eq!(
            p,
            b"/cache/lists/c8699c2a77fe119c2688335a671bbed2641f8cfaae9fb06d10249b7f79dcec7c/refs/3bfc269594ef649228e9a74bab00f042efc91d5acc6fbee31a382e80d42388fe".to_vec()
        );
        // an empty reference (the remote default branch) is its own leaf, never the list folder
        assert!(ref_file(b"/cache", b"owner/catalog", b"")
            .ends_with(b"refs/e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
    }

    #[test]
    fn a_recorded_commit_reads_one_commit_or_nothing() {
        let commit = b"0123456789abcdef0123456789abcdef01234567";
        assert_eq!(record_commit(commit), Some(commit.to_vec()));
        assert_eq!(
            record_commit(b"0123456789abcdef0123456789abcdef01234567\n"),
            Some(commit.to_vec())
        );
        assert_eq!(
            record_commit(b"0123456789abcdef0123456789abcdef01234567\r\n"),
            Some(commit.to_vec())
        );
        // a short, long, non hex or empty record is not a commit
        assert_eq!(record_commit(b"0123456789abcdef"), None);
        assert_eq!(
            record_commit(b"0123456789abcdef0123456789abcdef012345678"),
            None
        );
        assert_eq!(
            record_commit(b"0123456789abcdef0123456789abcdef0123456z"),
            None
        );
        assert_eq!(record_commit(b""), None);
    }

    #[test]
    fn the_cache_path_reads_without_its_trailing_separator() {
        assert_eq!(trim_slash(b"/a/b/"), b"/a/b".to_vec());
        assert_eq!(last_seg(b"/a/contexture"), b"contexture".as_slice());
        assert_eq!(last_seg(b"C:\\a\\contexture"), b"contexture".as_slice());
    }

    #[test]
    fn an_archive_path_splits_into_its_folder_and_bare_name() {
        assert_eq!(
            split_archive(b"D:/cache/tmp/src/archive"),
            (b"D:/cache/tmp/src".to_vec(), b"archive".to_vec())
        );
        assert_eq!(
            split_archive(b"D:\\cache\\tmp\\src\\archive"),
            (b"D:\\cache\\tmp\\src".to_vec(), b"archive".to_vec())
        );
        assert_eq!(
            split_archive(b"archive"),
            (b".".to_vec(), b"archive".to_vec())
        );
        // a file at a filesystem root keeps its absolute name; only a Windows drive path has a
        // colon, and its last separator is after the drive, so tar never sees the colon
        assert_eq!(
            split_archive(b"/archive"),
            (b".".to_vec(), b"/archive".to_vec())
        );
    }
}
