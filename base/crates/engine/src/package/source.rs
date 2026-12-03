//! The extension source's one parser, in the fixed order the record settled: a leading dot, a
//! leading slash, or a Windows drive letter is a folder; a .tar.gz, .tgz, or .zip ending is an
//! http(s) archive with an optional #sha256=<hex>; a value holding :// or the scp host:path form
//! is a git URL with its ref after #; a value holding a slash is a GitHub owner/repo[/subfolder]
//! with its ref after the last @; anything else is a catalog name with an optional @<catalog>.
//! A git URL, a GitHub source, and a named catalog are recognized here and refused by the install
//! verb until their phase lands; the folder and archive forms install today.

/// One parsed extension source. An archive keeps its URL without the fragment and its given
/// checksum (empty when none was given); a GitHub source keeps its path and its ref separately.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Folder(Vec<u8>),
    Archive { url: Vec<u8>, sha: Vec<u8> },
    Git { url: Vec<u8>, reference: Vec<u8> },
    GitHub { path: Vec<u8>, reference: Vec<u8> },
    Catalog { name: Vec<u8>, catalog: Vec<u8> },
}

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

fn scheme(url: &[u8], name: &[u8]) -> bool {
    url.len() > name.len()
        && url[..name.len()]
            .iter()
            .zip(name)
            .all(|(a, b)| lower(*a) == *b)
        && url.get(name.len()) == Some(&b':')
}

/// A Windows drive path: an ASCII letter, a colon, and a slash or a backslash.
fn drive(p: &[u8]) -> bool {
    p.len() >= 3 && p[0].is_ascii_alphabetic() && p[1] == b':' && (p[2] == b'/' || p[2] == b'\\')
}

/// An absolute path: a leading slash or a Windows drive.
pub(crate) fn is_absolute(p: &[u8]) -> bool {
    p.first() == Some(&b'/') || drive(p)
}

/// The scp host:path form: a colon before any slash, outside a drive path.
fn scp(p: &[u8]) -> bool {
    if drive(p) {
        return false;
    }
    let Some(colon) = p.iter().position(|&c| c == b':') else {
        return false;
    };
    !p[..colon].contains(&b'/')
}

fn archive_suffix(p: &[u8]) -> bool {
    ends_ci(p, b".tar.gz") || ends_ci(p, b".tgz") || ends_ci(p, b".zip")
}

fn hex64(s: &[u8]) -> bool {
    s.len() == 64 && s.iter().all(u8::is_ascii_hexdigit)
}

fn fold_hex(s: &[u8]) -> Vec<u8> {
    s.iter().map(|c| c.to_ascii_lowercase()).collect()
}

/// Parse one source value. The error is one line for the verb's label; the caller prefixes it.
pub(crate) fn parse(arg: &[u8]) -> Result<Source, Vec<u8>> {
    if arg.is_empty() {
        return Err(b"an extension source is empty".to_vec());
    }
    if arg[0] == b'.' || arg[0] == b'/' || drive(arg) {
        return Ok(Source::Folder(arg.to_vec()));
    }
    if let Some(h) = arg.iter().position(|&c| c == b'#') {
        let (base, frag) = (&arg[..h], &arg[h + 1..]);
        if archive_suffix(base) {
            return archive(base, frag, arg);
        }
    } else if archive_suffix(arg) {
        return archive(arg, b"", arg);
    }
    if arg.windows(3).any(|w| w == b"://") || scp(arg) {
        let at = arg.iter().rposition(|&c| c == b'#');
        let (url, reference) = match at {
            Some(i) => (&arg[..i], arg[i + 1..].to_vec()),
            None => (arg, Vec::new()),
        };
        if url.is_empty() {
            return Err(b"a git source names no URL".to_vec());
        }
        return Ok(Source::Git {
            url: url.to_vec(),
            reference,
        });
    }
    if arg.contains(&b'/') {
        let at = arg.iter().rposition(|&c| c == b'@');
        let (path, reference) = match at {
            Some(i) => (&arg[..i], arg[i + 1..].to_vec()),
            None => (arg, Vec::new()),
        };
        let segs: Vec<&[u8]> = path.split(|&c| c == b'/').collect();
        if segs.len() < 2 || segs.iter().any(|s| s.is_empty()) {
            return Err(b"a GitHub source is owner/repo[/subfolder]@<ref>".to_vec());
        }
        return Ok(Source::GitHub {
            path: path.to_vec(),
            reference,
        });
    }
    let at = arg.iter().rposition(|&c| c == b'@');
    let (name, catalog) = match at {
        Some(i) => (&arg[..i], arg[i + 1..].to_vec()),
        None => (arg, Vec::new()),
    };
    if name.is_empty() || (at.is_some() && catalog.is_empty()) {
        return Err(b"a catalog source is <name>@<catalog>".to_vec());
    }
    Ok(Source::Catalog {
        name: name.to_vec(),
        catalog,
    })
}

fn archive(url: &[u8], frag: &[u8], whole: &[u8]) -> Result<Source, Vec<u8>> {
    if !(scheme(url, b"https") || scheme(url, b"http")) {
        return Err(b"an archive source is an http or https URL".to_vec());
    }
    let sha = if frag.is_empty() {
        Vec::new()
    } else if let Some(v) = frag.strip_prefix(b"sha256=") {
        if !hex64(v) {
            return Err(archive_shape(whole));
        }
        fold_hex(v)
    } else {
        return Err(archive_shape(whole));
    };
    Ok(Source::Archive {
        url: url.to_vec(),
        sha,
    })
}

fn archive_shape(whole: &[u8]) -> Vec<u8> {
    let mut e = b"malformed archive source '".to_vec();
    e.extend_from_slice(whole);
    e.extend_from_slice(b"' (a .tar.gz, .tgz, or .zip source takes an optional #sha256=<64 hex>)");
    e
}

#[cfg(test)]
mod tests {
    use super::{parse, Source};

    fn class(s: &[u8]) -> &'static str {
        match parse(s) {
            Ok(Source::Folder(_)) => "folder",
            Ok(Source::Archive { .. }) => "archive",
            Ok(Source::Git { .. }) => "git",
            Ok(Source::GitHub { .. }) => "github",
            Ok(Source::Catalog { .. }) => "catalog",
            Err(_) => "refused",
        }
    }

    #[test]
    fn the_shape_order_is_fixed() {
        assert_eq!(class(b"./catalog/x"), "folder");
        assert_eq!(class(b"../catalog/x"), "folder");
        assert_eq!(class(b"/abs/x"), "folder");
        assert_eq!(class(b"C:/x"), "folder");
        assert_eq!(class(b"C:\\x"), "folder");
        assert_eq!(class(b".hidden"), "folder");
        assert_eq!(class(b"https://e/x.tar.gz"), "archive");
        assert_eq!(class(b"HTTPS://e/x.TGZ"), "archive");
        assert_eq!(class(b"https://e/x.zip#sha256=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"), "archive");
        assert_eq!(class(b"https://e/o/r.git#main"), "git");
        assert_eq!(class(b"git@github.com:o/r.git#main"), "git");
        assert_eq!(class(b"github.com:o/r"), "git");
        assert_eq!(class(b"owner/repo"), "github");
        assert_eq!(class(b"owner/repo/sub@v1"), "github");
        assert_eq!(class(b"owner/repo@feature/x"), "github");
        assert_eq!(class(b"name"), "catalog");
        assert_eq!(class(b"name@official"), "catalog");
    }

    #[test]
    fn a_ref_is_split_at_the_last_separator() {
        match parse(b"owner/repo@feature/x").unwrap_or(Source::Catalog {
            name: b"x".to_vec(),
            catalog: Vec::new(),
        }) {
            Source::GitHub { path, reference } => {
                assert_eq!(path, b"owner/repo");
                assert_eq!(reference, b"feature/x");
            }
            _ => panic!("not a GitHub source"),
        }
        match parse(b"https://e/o/r.git#v1.0/x").unwrap_or(Source::Catalog {
            name: b"x".to_vec(),
            catalog: Vec::new(),
        }) {
            Source::Git { url, reference } => {
                assert_eq!(url, b"https://e/o/r.git");
                assert_eq!(reference, b"v1.0/x");
            }
            _ => panic!("not a git source"),
        }
    }

    #[test]
    fn an_archive_keeps_its_url_and_its_given_checksum() {
        let text = b"https://e/x.tar.gz#sha256=ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789";
        match parse(text).unwrap_or(Source::Catalog {
            name: b"x".to_vec(),
            catalog: Vec::new(),
        }) {
            Source::Archive { url, sha } => {
                assert_eq!(url, b"https://e/x.tar.gz");
                assert_eq!(
                    sha,
                    b"abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
                );
            }
            _ => panic!("not an archive"),
        }
        match parse(b"http://127.0.0.1:1/x.zip").unwrap_or(Source::Catalog {
            name: b"x".to_vec(),
            catalog: Vec::new(),
        }) {
            Source::Archive { url, sha } => {
                assert_eq!(url, b"http://127.0.0.1:1/x.zip");
                assert!(sha.is_empty());
            }
            _ => panic!("not an archive"),
        }
    }

    #[test]
    fn a_malformed_archive_is_refused() {
        assert!(parse(b"https://e/x.tar.gz#sha256=zz").is_err());
        assert!(parse(b"https://e/x.tar.gz#other").is_err());
        assert!(parse(b"file:///x.tar.gz").is_err());
    }

    #[test]
    fn an_empty_source_is_refused() {
        assert!(parse(b"").is_err());
    }
}
