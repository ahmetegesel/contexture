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

/// One fetched archive's extension tree and its exact pin.
pub(crate) struct Fetched {
    pub root: Vec<u8>,
    pub pin: Vec<u8>,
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
pub(crate) fn root(ws: &[u8]) -> Result<Vec<u8>, (i32, Vec<u8>)> {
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
            (
                2,
                b"cannot find the machine cache folder; set CTX_CACHE to a folder".to_vec(),
            )
        })?,
    };
    if last_seg(&p) == b".contexture".as_slice() {
        return Err((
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

/// The first found tool among the names, or the need's line.
fn find_tool(name: &[u8], need: &[u8]) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    which(name).map(|f| f.path).ok_or_else(|| {
        let mut e = b"an archive source needs ".to_vec();
        e.extend_from_slice(need);
        e.extend_from_slice(b"; install it and retry");
        (2, e)
    })
}

/// Run one host tool through the start's child state, its exit code.
fn run(c: &mut Command) -> i32 {
    match super::spawn(c) {
        Ok(mut ch) => ch.wait().map(status_rc).unwrap_or(2),
        Err(e) => super::exec_rc(&e),
    }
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

/// Download the URL with curl, else wget, refused naming the need when neither is present.
fn download(url: &[u8], dest: &[u8]) -> Result<(), (i32, Vec<u8>)> {
    let curl = which(b"curl");
    let wget = if curl.is_none() { which(b"wget") } else { None };
    let mut c = if let Some(f) = curl {
        let mut c = Command::new(path_of(&f.path));
        c.arg("-fsSL")
            .arg("-o")
            .arg(path_of(dest))
            .arg("--")
            .arg(path_of(url));
        c
    } else if let Some(f) = wget {
        let mut c = Command::new(path_of(&f.path));
        c.arg("-q").arg("-O").arg(path_of(dest)).arg(path_of(url));
        c
    } else {
        return Err((
            2,
            b"an archive source needs curl or wget to download it; install one and retry".to_vec(),
        ));
    };
    c.stdin(std::process::Stdio::null());
    let rc = run(&mut c);
    if rc != 0 {
        let mut e = b"the download failed (rc ".to_vec();
        e.extend_from_slice(rc.to_string().as_bytes());
        e.extend_from_slice(b"): ");
        e.extend_from_slice(url);
        return Err((2, e));
    }
    Ok(())
}

fn extract(archive: &[u8], url: &[u8], dest: &[u8]) -> Result<(), (i32, Vec<u8>)> {
    let lower: Vec<u8> = url.iter().map(|c| c.to_ascii_lowercase()).collect();
    let mut c = if lower.ends_with(b".zip") {
        if let Some(f) = which(b"unzip") {
            let mut c = Command::new(path_of(&f.path));
            c.arg("-q")
                .arg(path_of(archive))
                .arg("-d")
                .arg(path_of(dest));
            c
        } else if let Some(f) = which(b"tar") {
            let mut c = Command::new(path_of(&f.path));
            c.arg("-xf")
                .arg(path_of(archive))
                .arg("-C")
                .arg(path_of(dest));
            c
        } else {
            return Err((
                2,
                b"a .zip archive needs unzip or tar to extract it; install one and retry".to_vec(),
            ));
        }
    } else {
        let f = find_tool(b"tar", b"tar")?;
        let mut c = Command::new(path_of(&f));
        c.arg("-xzf")
            .arg(path_of(archive))
            .arg("-C")
            .arg(path_of(dest));
        c
    };
    c.stdin(std::process::Stdio::null());
    let rc = run(&mut c);
    if rc != 0 {
        let mut e = b"the archive could not be extracted (tar rc ".to_vec();
        e.extend_from_slice(rc.to_string().as_bytes());
        e.extend_from_slice(b"): ");
        e.extend_from_slice(url);
        return Err((2, e));
    }
    Ok(())
}

/// The archive's single top folder, dot entries and __MACOSX left out.
fn top(dir: &[u8]) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    let mut v: Vec<Vec<u8>> = names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && n.as_slice() != b"__MACOSX".as_slice())
        .collect();
    v.sort();
    if v.len() != 1 || !is_dir(&q(&[dir, b"/", &v[0]])) {
        return Err((
            1,
            b"the archive holds no single top folder; pack the extension under one folder named for it".to_vec(),
        ));
    }
    Ok(v.remove(0))
}

/// Fetch an archive into the cache keyed by its exact source and pin: an existing tree at the
/// given pin is read with no network, and a computed pin is checked against the download.
pub(crate) fn archive(url: &[u8], given: &[u8], ws: &[u8]) -> Result<Fetched, (i32, Vec<u8>)> {
    let cache = root(ws)?;
    let key = ctx_storage::sha256::hex(url);
    let version_root = |pin: &[u8]| q(&[&cache, b"/archives/", &key, b"/", pin]);
    if !given.is_empty() {
        let tree = q(&[&version_root(given), b"/tree"]);
        if let Ok(t) = top(&tree) {
            return Ok(Fetched {
                root: q(&[&tree, b"/", &t]),
                pin: given.to_vec(),
            });
        }
    }
    if !mkdir_p(&q(&[&cache, b"/tmp"])) {
        let mut e = b"the cache folder cannot be written: ".to_vec();
        e.extend_from_slice(&cache);
        return Err((2, e));
    }
    let pid = std::process::id().to_string();
    let stage = mktemp_dir(&q(&[&cache, b"/tmp/src.", pid.as_bytes(), b"."])).ok_or_else(|| {
        (
            2,
            b"cannot make a scratch folder in the extension cache".to_vec(),
        )
    })?;
    let done = fetch_into(&cache, &key, url, given, &stage);
    remove_tree(&stage);
    done
}

fn fetch_into(
    cache: &[u8],
    key: &[u8],
    url: &[u8],
    given: &[u8],
    stage: &[u8],
) -> Result<Fetched, (i32, Vec<u8>)> {
    let downloaded = q(&[stage, b"/archive"]);
    download(url, &downloaded)?;
    let computed =
        sha_of(&downloaded).ok_or_else(|| (2, b"cannot compute the archive's sha256".to_vec()))?;
    if !given.is_empty() && computed != given {
        let mut e = b"checksum mismatch for ".to_vec();
        e.extend_from_slice(url);
        e.extend_from_slice(b": the source pins ");
        e.extend_from_slice(given);
        e.extend_from_slice(b", the download is ");
        e.extend_from_slice(&computed);
        return Err((2, e));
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
        });
    }
    let out = q(&[stage, b"/tree"]);
    if !mkdir_p(&out) {
        return Err((2, b"cannot make the archive's extraction folder".to_vec()));
    }
    extract(&downloaded, url, &out)?;
    let t = top(&out)?;
    if !mkdir_p(&version) {
        let mut e = b"the cache folder cannot be written: ".to_vec();
        e.extend_from_slice(&version);
        return Err((2, e));
    }
    match std::fs::rename(path_of(&out), path_of(&tree)) {
        Ok(()) => {}
        Err(_) if is_dir(&tree) => {}
        Err(_) => return Err((2, b"cannot move the archive's tree into the cache".to_vec())),
    }
    Ok(Fetched {
        root: q(&[&tree, b"/", &t]),
        pin,
    })
}

#[cfg(test)]
mod tests {
    use super::{last_seg, trim_slash};

    #[test]
    fn the_cache_path_reads_without_its_trailing_separator() {
        assert_eq!(trim_slash(b"/a/b/"), b"/a/b".to_vec());
        assert_eq!(last_seg(b"/a/contexture"), b"contexture".as_slice());
        assert_eq!(last_seg(b"C:\\a\\contexture"), b"contexture".as_slice());
    }
}
