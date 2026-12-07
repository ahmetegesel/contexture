//! The extension manifest reader (package_file_parse, the private ctx _package): the extension
//! root's manifest of `# <field>: <value>` lines, its refusal texts and their order as the shell
//! reader gave them. A line's carriage return before its newline reads as its LF twin.

use std::io::Write;

use ctx_storage::sys::{is_file, os_bytes, path_of, q};

use crate::discovery::{sh_lines, space, trim};

use super::needs::{self, Need};

/// One '# container:' line: a store container the extension owns, its declaration file relative
/// to the extension folder and outside the extension tree, read at install and update only.
#[derive(Clone, Debug)]
pub struct Container {
    /// the store container name, by the store's word rule
    pub name: Vec<u8>,
    /// the declaration file, relative to the extension folder
    pub file: Vec<u8>,
    /// the manifest line, for a refusal at the file's own place
    pub line: usize,
}

/// One '# binary:' line: a ready made program for one released platform, copied from the
/// extension folder to the extension tree at install.
#[derive(Clone, Debug)]
pub struct Binary {
    /// relative to the extension tree, inside a declared module part, in the module's own name
    pub installed: Vec<u8>,
    /// the release target triple the install matches against this machine
    pub platform: Vec<u8>,
    /// relative to the extension folder, outside the extension tree
    pub file: Vec<u8>,
    /// the manifest line, for a refusal after the parts are known
    pub line: usize,
}

#[derive(Default)]
pub struct Manifest {
    pub summary: Vec<u8>,
    pub version: Vec<u8>,
    pub kind: Vec<u8>,
    pub driver: Vec<u8>,
    pub format: Vec<u8>,
    /// the part lines, each `<type> <path>`
    pub parts: Vec<(Vec<u8>, Vec<u8>)>,
    pub category: Vec<u8>,
    pub pitch: Vec<u8>,
    pub when: Vec<u8>,
    /// the supported platform tokens of the '# os:' line, empty when unrestricted
    pub os: Vec<Vec<u8>>,
    /// the '# needs:' lines, each `<program> [<range>] [(<version flag>)]`
    pub needs: Vec<Need>,
    /// the '# probe:' program, empty when the extension declares none
    pub probe: Vec<u8>,
    /// the '# binary:' lines, one ready made program per platform
    pub binaries: Vec<Binary>,
    /// the '# container:' lines, the store containers this extension owns
    pub containers: Vec<Container>,
    pub tags: Vec<u8>,
    pub description: Vec<u8>,
    /// whether the manifest carries the '# description:' marker, its block empty or not
    pub has_description: bool,
}

fn at(n: usize, what: &[u8]) -> Vec<u8> {
    q(&[b"line ", n.to_string().as_bytes(), b": ", what])
}

fn only(s: &[u8], ok: impl Fn(u8) -> bool) -> bool {
    s.iter().all(|&c| ok(c))
}

fn token(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"._-".contains(&c)
}

const FIELDS: &[&[u8]] = &[
    b"summary",
    b"version",
    b"kind",
    b"part",
    b"driver",
    b"format",
    b"category",
    b"pitch",
    b"when",
    b"os",
    b"needs",
    b"probe",
    b"binary",
    b"container",
    b"tags",
    b"description",
];

/// package_file_parse: the manifest's fields, or the refusal (the text after
/// 'package-file: error: ').
///
/// # Errors
///
/// The refusal's message bytes: the file is absent, or a line is malformed.
pub fn parse(file: &[u8]) -> Result<Manifest, Vec<u8>> {
    if !is_file(file) {
        return Err(q(&[b"no extension manifest at ", file]));
    }
    let bytes = std::fs::read(path_of(file)).unwrap_or_default();
    parse_bytes(&bytes)
}

/// The manifest's fields from its bytes, or the refusal's message.
///
/// # Errors
///
/// The refusal's message bytes: a malformed line, an unknown field, or a duplicate.
pub fn parse_bytes(bytes: &[u8]) -> Result<Manifest, Vec<u8>> {
    let mut m = Manifest::default();
    let mut seen: Vec<&[u8]> = Vec::new();
    let mut format_line = 0usize;
    let mut desc = false;
    for (i, raw) in sh_lines(bytes).iter().enumerate() {
        let n = i + 1;
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if desc {
            if line == b"#" {
                m.description.push(b'\n');
            } else if let Some(r) = line.strip_prefix(b"# ") {
                m.description.extend_from_slice(r);
                m.description.push(b'\n');
            } else {
                return Err(at(
                    n,
                    b"the description block takes only # lines to the end of the file",
                ));
            }
            continue;
        }
        if line.is_empty() || space(line[0]) {
            continue;
        }
        if line == b"#" {
            continue;
        }
        let Some(rest) = line.strip_prefix(b"# ") else {
            return Err(at(n, b"not a # header line"));
        };
        let field = FIELDS
            .iter()
            .find(|f| rest.starts_with(f) && rest.get(f.len()) == Some(&b':'));
        let Some(&field) = field else {
            if rest.starts_with(b"requires:") {
                return Err(at(n, b"requires is reserved and refused"));
            }
            if rest.first().is_some_and(u8::is_ascii_alphabetic) {
                if let Some(c) = rest.iter().position(|&b| b == b':') {
                    let key = &rest[..c];
                    if only(key, |b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
                        return Err(at(n, &q(&[b"unknown field '", key, b"'"])));
                    }
                }
            }
            continue;
        };
        let after = &rest[field.len() + 1..];
        if field == b"description" {
            if after.is_empty() {
                if desc || seen.contains(&field) {
                    return Err(at(n, b"duplicate # description:"));
                }
                seen.push(field);
                desc = true;
                m.has_description = true;
                continue;
            }
            if after.starts_with(b" ") {
                return Err(at(n, b"the description marker carries no value"));
            }
            return Err(at(
                n,
                b"malformed field line (expected '# <field>: <value>')",
            ));
        }
        let Some(value) = after.strip_prefix(b" ") else {
            return Err(at(
                n,
                match (after.is_empty(), field) {
                    (true, b"summary") => b"the summary is empty",
                    (true, b"version") => b"the version is empty",
                    (true, b"kind") => b"the kind is empty",
                    (true, b"part") => b"a part line takes <type> <path>",
                    (true, b"driver") => b"the driver name is empty",
                    (true, b"format") => b"the format is empty",
                    (true, b"category") => b"the category is empty",
                    (true, b"pitch") => b"the pitch is empty",
                    (true, b"when") => b"the when field is empty",
                    (true, b"os") => b"the os field is empty",
                    (true, b"needs") => b"the needs field is empty",
                    (true, b"probe") => b"the probe field is empty",
                    (true, b"binary") => {
                        b"the binary line takes <installed path> <platform> <file>"
                    }
                    (true, b"container") => b"the container line takes <name> <declaration file>",
                    (true, _) => b"the tags field is empty",
                    (false, _) => b"malformed field line (expected '# <field>: <value>')",
                },
            ));
        };
        if field == b"part" {
            part(&mut m, value, n)?;
            continue;
        }
        if field == b"needs" {
            need(&mut m, value, n)?;
            continue;
        }
        if field == b"binary" {
            binary(&mut m, value, n)?;
            continue;
        }
        if field == b"container" {
            container(&mut m, value, n)?;
            continue;
        }
        let dup = if field == b"format" {
            format_line > 0
        } else {
            seen.contains(&field)
        };
        if dup {
            return Err(at(n, &q(&[b"duplicate # ", field, b":"])));
        }
        let v = trim(value).to_vec();
        match field {
            b"summary" | b"pitch" | b"when" if v.is_empty() => {
                return Err(at(
                    n,
                    match field {
                        b"summary" => b"the summary is empty",
                        b"pitch" => b"the pitch is empty",
                        _ => b"the when field is empty",
                    },
                ))
            }
            b"os" => os(&mut m, &v, n)?,
            b"probe" => probe(&mut m, &v, n)?,
            b"version" if v.is_empty() || !only(&v, |c| token(c) || c == b'+') => {
                return Err(at(
                    n,
                    &q(&[
                        b"malformed version '",
                        &v,
                        b"' (one token of letters, digits, dot, underscore, plus, or hyphen)",
                    ]),
                ))
            }
            b"kind" if v != b"feature" && v != b"driver" => {
                return Err(at(n, &q(&[b"kind '", &v, b"' is not feature or driver"])))
            }
            b"driver" if v.is_empty() || v[0] == b'.' || !only(&v, token) => {
                return Err(at(
                    n,
                    &q(&[
                        b"malformed driver name '",
                        &v,
                        b"' (letters, digits, dot, underscore, hyphen; not starting with a dot)",
                    ]),
                ))
            }
            b"format" => {
                if v.is_empty() {
                    return Err(at(n, b"the format is empty"));
                }
                let lead_zero = v[0] == b'0' && v.iter().any(|&c| (b'1'..=b'9').contains(&c));
                if !only(&v, |c| c.is_ascii_digit()) || lead_zero {
                    return Err(at(
                        n,
                        &q(&[b"malformed format '", &v, b"' (a positive whole number)"]),
                    ));
                }
                if v[0] == b'0' {
                    return Err(at(n, b"the format is zero (a positive whole number)"));
                }
                format_line = n;
            }
            b"category"
                if v.is_empty()
                    || !v[0].is_ascii_lowercase()
                    || !only(&v, |c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'
                    }) =>
            {
                return Err(at(
                    n,
                    &q(&[
                        b"malformed category '",
                        &v,
                        b"' (lowercase letters, digits, and hyphens, starting with a letter)",
                    ]),
                ))
            }
            b"tags" => {
                m.tags = tags(&v, n)?;
            }
            _ => {}
        }
        match field {
            b"summary" => m.summary = v,
            b"version" => m.version = v,
            b"kind" => m.kind = v,
            b"driver" => m.driver = v,
            b"format" => m.format = v,
            b"category" => m.category = v,
            b"pitch" => m.pitch = v,
            b"when" => m.when = v,
            _ => {}
        }
        if field != b"format" {
            seen.push(field);
        }
    }
    let has = |f: &[u8]| seen.contains(&f);
    if !has(b"summary") {
        return Err(b"the extension manifest carries no # summary: line".to_vec());
    }
    if !has(b"version") {
        return Err(b"the extension manifest carries no # version: line".to_vec());
    }
    if !has(b"kind") {
        return Err(b"the extension manifest carries no # kind: line".to_vec());
    }
    if m.parts.is_empty() {
        return Err(b"the extension manifest declares no # part: line".to_vec());
    }
    let count = |t: &[u8]| m.parts.iter().filter(|(pt, _)| pt == t).count();
    if m.kind == b"driver" {
        if !has(b"driver") {
            return Err(b"a driver extension carries no # driver: line".to_vec());
        }
        if format_line == 0 {
            return Err(b"a driver extension carries no # format: line".to_vec());
        }
        if count(b"driver") != 1 {
            return Err(b"a driver extension declares exactly one driver part".to_vec());
        }
        let dpath = m
            .parts
            .iter()
            .find(|(t, _)| t == b"driver")
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        if dpath != q(&[b"storage/drivers/", &m.driver]) {
            return Err(q(&[b"the driver part is storage/drivers/", &m.driver]));
        }
        if count(b"module") != 0 {
            return Err(b"a driver extension carries no module part (its install and uninstall move the record)".to_vec());
        }
    } else {
        if has(b"driver") {
            return Err(b"a feature extension carries no # driver: line".to_vec());
        }
        if format_line != 0 {
            return Err(at(
                format_line,
                b"a feature extension carries no # format: line",
            ));
        }
        if count(b"driver") != 0 {
            return Err(b"a feature extension carries no driver part".to_vec());
        }
    }
    for b in &m.binaries {
        let inside = m.parts.iter().any(|(t, p)| {
            t == b"module"
                && b.installed.len() > p.len()
                && b.installed.starts_with(p)
                && b.installed[p.len()] == b'/'
        });
        if !inside {
            return Err(at(
                b.line,
                &q(&[
                    b"the binary installed path '",
                    &b.installed,
                    b"' is inside no declared module part",
                ]),
            ));
        }
    }
    Ok(m)
}

/// '# needs: <program> [<range>] [(<version flag>)]': one program on the PATH, an optional
/// approved range, and an optional version flag that needs a range and stands last.
fn need(m: &mut Manifest, rest: &[u8], n: usize) -> Result<(), Vec<u8>> {
    let v = trim(rest);
    let toks: Vec<&[u8]> = v
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect();
    let Some(program) = toks.first() else {
        return Err(at(n, b"the needs field is empty"));
    };
    if !only(program, |c| {
        c.is_ascii_alphanumeric() || b"._-+".contains(&c)
    }) {
        return Err(at(
            n,
            &q(&[
                b"malformed need program '",
                program,
                b"' (a program on the PATH)",
            ]),
        ));
    }
    let (mut range, mut flag) = (None, None);
    for (i, t) in toks.iter().enumerate().skip(1) {
        if t.starts_with(b"(") || t.ends_with(b")") {
            let inner = t
                .strip_prefix(b"(")
                .and_then(|r| r.strip_suffix(b")"))
                .filter(|r| {
                    !r.is_empty() && !r.contains(&b' ') && !r.contains(&b'(') && !r.contains(&b')')
                });
            let Some(inner) = inner else {
                return Err(at(
                    n,
                    &q(&[
                        b"malformed version flag '",
                        t,
                        b"' (one token in parentheses)",
                    ]),
                ));
            };
            if range.is_none() {
                return Err(at(
                    n,
                    &q(&[b"a version flag '", t, b"' needs a range before it"]),
                ));
            }
            if i + 1 != toks.len() {
                return Err(at(n, b"the version flag stands last on its # needs: line"));
            }
            flag = Some(inner.to_vec());
        } else if range.is_none() && i == 1 {
            range = Some(needs::parse_range(t).map_err(|e| at(n, &e))?);
        } else {
            return Err(at(
                n,
                b"the needs line takes <program> [<range>] [(<version flag>)]",
            ));
        }
    }
    if range.is_some() && flag.is_none() && program != b"ctx" {
        return Err(at(n, b"a range declares its version flag, as (version)"));
    }
    if m.needs.iter().any(|x| x.program == *program) {
        return Err(at(
            n,
            &q(&[b"duplicate # needs: line for '", program, b"'"]),
        ));
    }
    m.needs.push(Need {
        program: program.to_vec(),
        range,
        flag,
    });
    Ok(())
}

/// '# os: <token>...': the approved platform tokens, each once.
fn os(m: &mut Manifest, v: &[u8], n: usize) -> Result<(), Vec<u8>> {
    for t in v
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
    {
        if !needs::platform_ok(t) {
            return Err(at(
                n,
                &q(&[
                    b"unknown platform token '",
                    t,
                    b"' (macos, linux, or windows)",
                ]),
            ));
        }
        if m.os.iter().any(|x| x == t) {
            return Err(at(n, &q(&[b"duplicate platform token '", t, b"'"])));
        }
        m.os.push(t.to_vec());
    }
    Ok(())
}

/// '# probe: <program>': one token, a path relative to the extension folder or a PATH program.
fn probe(m: &mut Manifest, v: &[u8], n: usize) -> Result<(), Vec<u8>> {
    if v.contains(&b' ') || v.contains(&b'\t') {
        return Err(at(n, b"the probe line takes one program"));
    }
    if v.starts_with(b"/") {
        return Err(at(n, b"the probe path is relative to the extension folder"));
    }
    if !only(v, |c| token(c) || c == b'/') {
        return Err(at(n, &q(&[b"malformed probe program '", v, b"'"])));
    }
    if v.split(|&c| c == b'/').any(|s| s == b"." || s == b"..")
        || v.ends_with(b"/")
        || ctx_storage::sys::find(v, b"//").is_some()
    {
        return Err(at(
            n,
            b"the probe path is relative to the extension folder and holds no . or .. segment",
        ));
    }
    m.probe = v.to_vec();
    Ok(())
}

/// '# binary: <installed path> <platform> <file>': a ready made program for one released
/// platform. The installed path is relative to the extension tree and inside a declared module
/// part (checked after the parts are known); the file is relative to the extension folder and
/// outside the extension tree.
fn binary(m: &mut Manifest, rest: &[u8], n: usize) -> Result<(), Vec<u8>> {
    let toks: Vec<&[u8]> = rest
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect();
    if toks.len() != 3 {
        return Err(at(
            n,
            b"the binary line takes <installed path> <platform> <file>",
        ));
    }
    let (installed, platform, file) = (toks[0], toks[1], toks[2]);
    if installed[0] == b'/' {
        return Err(at(
            n,
            b"the binary installed path is relative to .contexture/extensions",
        ));
    }
    if !only(installed, |c| token(c) || c == b'/') {
        return Err(at(
            n,
            &q(&[b"malformed binary installed path '", installed, b"'"]),
        ));
    }
    if installed
        .split(|&c| c == b'/')
        .any(|s| s == b"." || s == b"..")
    {
        return Err(at(n, b"the binary installed path holds no . or .. segment"));
    }
    if installed.ends_with(b"/") || ctx_storage::sys::find(installed, b"//").is_some() {
        return Err(at(n, b"the binary installed path holds no empty segment"));
    }
    if installed.split(|&c| c == b'/').any(|s| s == b".state") {
        return Err(at(
            n,
            &q(&[b"the install record area is reserved: ", installed]),
        ));
    }
    if !needs::triple_ok(platform) {
        return Err(at(
            n,
            &q(&[
                b"unknown platform '",
                platform,
                b"' (aarch64-apple-darwin, x86_64-apple-darwin, x86_64-unknown-linux-musl, aarch64-unknown-linux-musl, x86_64-pc-windows-msvc, or aarch64-pc-windows-msvc)",
            ]),
        ));
    }
    if file[0] == b'/' {
        return Err(at(
            n,
            b"the binary file is relative to the extension folder",
        ));
    }
    if !only(file, |c| token(c) || c == b'/') {
        return Err(at(n, &q(&[b"malformed binary file '", file, b"'"])));
    }
    if file.split(|&c| c == b'/').any(|s| s == b"." || s == b"..") {
        return Err(at(n, b"the binary file holds no . or .. segment"));
    }
    if file.ends_with(b"/") || ctx_storage::sys::find(file, b"//").is_some() {
        return Err(at(n, b"the binary file holds no empty segment"));
    }
    if file == b".contexture/extensions" || file.starts_with(b".contexture/extensions/") {
        return Err(at(n, b"the binary file is outside .contexture/extensions"));
    }
    if m.binaries
        .iter()
        .any(|b| b.installed == installed && b.platform == platform)
    {
        return Err(at(
            n,
            &q(&[
                b"duplicate binary line for '",
                installed,
                b"' on ",
                platform,
            ]),
        ));
    }
    m.binaries.push(Binary {
        installed: installed.to_vec(),
        platform: platform.to_vec(),
        file: file.to_vec(),
        line: n,
    });
    Ok(())
}

/// '# container: <name> <declaration file>': a store container the extension owns. The name
/// follows the store's word rule; the file is relative to the extension folder and outside
/// .contexture, read at install and update only.
fn container(m: &mut Manifest, rest: &[u8], n: usize) -> Result<(), Vec<u8>> {
    let toks: Vec<&[u8]> = rest
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect();
    if toks.len() != 2 {
        return Err(at(n, b"the container line takes <name> <declaration file>"));
    }
    let (name, file) = (toks[0], toks[1]);
    if !crate::store_verbs::wire::word_ok(name) {
        return Err(at(
            n,
            &q(&[
                b"malformed container name '",
                name,
                b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
            ]),
        ));
    }
    if name == b"containers" {
        return Err(at(
            n,
            b"the container name 'containers' is the store's reserved name",
        ));
    }
    let folded = crate::store_verbs::wire::lower(name);
    if m.containers
        .iter()
        .any(|c| crate::store_verbs::wire::lower(&c.name) == folded)
    {
        return Err(at(
            n,
            &q(&[
                b"duplicate # container: line for '",
                name,
                b"' (container names fold ASCII case)",
            ]),
        ));
    }
    if file[0] == b'/' {
        return Err(at(
            n,
            b"the container declaration file is relative to the extension folder",
        ));
    }
    if !only(file, |c| token(c) || c == b'/') {
        return Err(at(
            n,
            &q(&[b"malformed container declaration file '", file, b"'"]),
        ));
    }
    if file.split(|&c| c == b'/').any(|s| s == b"." || s == b"..") {
        return Err(at(
            n,
            b"the container declaration file holds no . or .. segment",
        ));
    }
    if file.ends_with(b"/") || ctx_storage::sys::find(file, b"//").is_some() {
        return Err(at(
            n,
            b"the container declaration file holds no empty segment",
        ));
    }
    if file == b".contexture" || file.starts_with(b".contexture/") {
        return Err(at(
            n,
            b"the container declaration file is outside .contexture",
        ));
    }
    m.containers.push(Container {
        name: name.to_vec(),
        file: file.to_vec(),
        line: n,
    });
    Ok(())
}

fn part(m: &mut Manifest, rest: &[u8], n: usize) -> Result<(), Vec<u8>> {
    let Some(sp) = rest.iter().position(|&c| c == b' ') else {
        return Err(at(n, b"a part line takes <type> <path>"));
    };
    let (ptype, ppath) = (&rest[..sp], &rest[sp + 1..]);
    if ppath.contains(&b' ') {
        return Err(at(n, b"a part path is one token"));
    }
    if !matches!(
        ptype,
        b"module" | b"driver" | b"laws" | b"rhythms" | b"hooks" | b"filters"
    ) {
        return Err(at(n, &q(&[b"unknown part type '", ptype, b"'"])));
    }
    if ppath.is_empty() || ppath[0] == b'/' {
        return Err(at(n, b"a part path is relative to .contexture/extensions"));
    }
    if !only(ppath, |c| token(c) || c == b'/') {
        return Err(at(n, &q(&[b"malformed part path '", ppath, b"'"])));
    }
    if ppath.split(|&c| c == b'/').any(|s| s == b"." || s == b"..") {
        return Err(at(n, b"a part path holds no . or .. segment"));
    }
    if ppath.ends_with(b"/") || ctx_storage::sys::find(ppath, b"//").is_some() {
        return Err(at(n, b"a part path holds no empty segment"));
    }
    let segs: Vec<&[u8]> = ppath.split(|&c| c == b'/').collect();
    match ptype {
        b"module" if segs[0] == b"modules" && segs.len() > 2 => {
            return Err(at(n, b"a module part is one folder under modules/"))
        }
        b"module" if segs[0] != b"modules" || segs.len() < 2 => {
            return Err(at(n, b"a module part is modules/<name>"))
        }
        b"driver" if ppath.starts_with(b"storage/drivers/") && segs.len() > 3 => {
            return Err(at(n, b"a driver part is one folder under storage/drivers/"))
        }
        b"driver" if !ppath.starts_with(b"storage/drivers/") => {
            return Err(at(n, b"a driver part is storage/drivers/<name>"))
        }
        b"rhythms" if segs[0] != b"rhythms" => {
            return Err(at(n, b"a rhythms part is under rhythms/"))
        }
        _ => {}
    }
    if m.parts.iter().any(|(_, p)| p == ppath) {
        return Err(at(n, &q(&[b"duplicate part path '", ppath, b"'"])));
    }
    m.parts.push((ptype.to_vec(), ppath.to_vec()));
    Ok(())
}

fn tags(v: &[u8], n: usize) -> Result<Vec<u8>, Vec<u8>> {
    if v.is_empty() {
        return Err(at(n, b"the tags field is empty"));
    }
    if !only(v, |c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || b"\t -".contains(&c)
    }) {
        return Err(at(
            n,
            b"malformed tags (lowercase letters, digits, and hyphens, space-separated)",
        ));
    }
    let mut out: Vec<&[u8]> = Vec::new();
    for t in v
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
    {
        if !(t[0].is_ascii_lowercase() || t[0].is_ascii_digit()) {
            return Err(at(
                n,
                &q(&[
                    b"malformed tag '",
                    t,
                    b"' (lowercase letters, digits, and hyphens, starting with a letter or digit)",
                ]),
            ));
        }
        if out.contains(&t) {
            return Err(at(n, &q(&[b"duplicate tag '", t, b"'"])));
        }
        out.push(t);
    }
    if out.is_empty() {
        return Err(at(n, b"the tags field is empty"));
    }
    Ok(out.join(&b' '))
}

const USAGE: &[u8] = b"ctx: _package: usage: ctx _package <file> validate|summary|version|kind|parts|driver|format|category|pitch|when|os|needs|probe|binaries|containers|tags|description\n";

/// ctx _package `<file>` `<field>`: the field's value on stdout, the refusals on stderr rc 1.
pub fn reader(args: &[std::ffi::OsString]) -> i32 {
    let mut err = std::io::stderr();
    let [file, field] = args else {
        let _ = err.write_all(USAGE);
        return 1;
    };
    let m = match parse(&os_bytes(file)) {
        Ok(m) => m,
        Err(e) => {
            let _ = err.write_all(&q(&[b"package-file: error: ", &e, b"\n"]));
            return 1;
        }
    };
    let line = |v: &[u8]| q(&[v, b"\n"]);
    let out = match os_bytes(field).as_slice() {
        b"validate" => return 0,
        b"summary" => line(&m.summary),
        b"version" => line(&m.version),
        b"kind" => line(&m.kind),
        b"driver" => line(&m.driver),
        b"format" => line(&m.format),
        b"parts" => m
            .parts
            .iter()
            .flat_map(|(t, p)| q(&[t, b" ", p, b"\n"]))
            .collect(),
        b"category" => line(&m.category),
        b"pitch" => line(&m.pitch),
        b"when" => line(&m.when),
        b"os" => line(&m.os.join(&b' ')),
        b"needs" => m
            .needs
            .iter()
            .flat_map(|n| q(&[&n.text(), b"\n"]))
            .collect(),
        b"probe" => line(&m.probe),
        b"binaries" => m
            .binaries
            .iter()
            .flat_map(|b| q(&[&b.installed, b" ", &b.platform, b" ", &b.file, b"\n"]))
            .collect(),
        b"containers" => m
            .containers
            .iter()
            .flat_map(|c| q(&[&c.name, b" ", &c.file, b"\n"]))
            .collect(),
        b"tags" => line(&m.tags),
        b"description" => m.description.clone(),
        other => {
            let _ = err.write_all(&q(&[b"ctx: _package: unknown field: ", other, b"\n"]));
            return 1;
        }
    };
    super::answer(&out)
}

#[cfg(test)]
mod tests {
    use super::parse_bytes;

    fn refusal(text: &str) -> String {
        match parse_bytes(text.as_bytes()) {
            Ok(_) => String::new(),
            Err(e) => String::from_utf8_lossy(&e).into_owned(),
        }
    }

    const HEAD: &str = "# summary: x\n# version: 1.0.0\n";

    #[test]
    fn reads_the_fields_and_refuses_as_the_shell_reader() {
        let ok = parse_bytes(format!("{HEAD}# kind: feature\n# part: module modules/x\n# tags: a  b-c\n# description:\n# one\n#\n# two\n").as_bytes()).ok().unwrap_or_default();
        assert_eq!(ok.tags, b"a b-c");
        assert_eq!(ok.description, b"one\n\ntwo\n");
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# format: 01\n"
            )),
            "line 5: malformed format '01' (a positive whole number)"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# format: 00\n"
            )),
            "line 5: the format is zero (a positive whole number)"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# format: 1\n"
            )),
            "line 5: a feature extension carries no # format: line"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x/y\n"
            )),
            "line 4: a module part is one folder under modules/"
        );
        assert_eq!(
            refusal(&format!("{HEAD}# kind: feature\n# part: module other/x\n")),
            "line 4: a module part is modules/<name>"
        );
        assert_eq!(
            refusal(&format!("{HEAD}# summary:x\n")),
            "line 3: malformed field line (expected '# <field>: <value>')"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# Some Note: free text\n# kind: feature\n# part: rhythms rhythms\n"
            )),
            ""
        );
        assert_eq!(
            refusal(&format!("{HEAD}# other: y\n")),
            "line 3: unknown field 'other'"
        );
        assert_eq!(
            refusal(&format!("{HEAD}#x\n")),
            "line 3: not a # header line"
        );
        assert_eq!(refusal("# summary: x\r\n# version: 1\r\n# kind: feature\r\n# part: hooks modules/m/hooks\r\n"), "");
    }

    #[test]
    fn reads_the_host_lines_and_refuses_their_shapes_at_the_line() {
        let ok = parse_bytes(
            b"# summary: x\n# version: 1\n# kind: feature\n# part: module modules/x\n# os: macos linux\n# needs: go >=1.22 (version)\n# needs: bash\n# probe: hooks/probe\n",
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(ok.os, vec![b"macos".to_vec(), b"linux".to_vec()]);
        assert_eq!(ok.needs.len(), 2);
        assert_eq!(ok.needs[0].text(), b"go >=1.22 (version)");
        assert_eq!(ok.needs[1].text(), b"bash");
        assert_eq!(ok.probe, b"hooks/probe");
        let ctx = parse_bytes(b"# summary: x\n# version: 1\n# kind: feature\n# part: module modules/x\n# needs: ctx >=0.87\n").ok().unwrap_or_default();
        assert_eq!(ctx.needs[0].text(), b"ctx >=0.87");
        assert_eq!(refusal(&format!("{HEAD}# part: module modules/x\n# needs: go 1.22\n")), "line 4: malformed range '1.22' (the approved forms are >=1.22, >1.22, <=1.22, <1.22, and =1.22)");
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# needs: go >=1.22 version\n"
            )),
            "line 4: the needs line takes <program> [<range>] [(<version flag>)]"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# needs: go (version)\n"
            )),
            "line 4: a version flag '(version)' needs a range before it"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# needs: go >=1 (version) extra\n"
            )),
            "line 4: the version flag stands last on its # needs: line"
        );
        assert_eq!(refusal(&format!("{HEAD}# part: module modules/x\n# needs: go >=1 (version)\n# needs: go >=2 (version)\n")), "line 5: duplicate # needs: line for 'go'");
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# needs: /bin/sh\n"
            )),
            "line 4: malformed need program '/bin/sh' (a program on the PATH)"
        );
        assert_eq!(
            refusal(&format!("{HEAD}# part: module modules/x\n# os: plan9\n")),
            "line 4: unknown platform token 'plan9' (macos, linux, or windows)"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# os: macos macos\n"
            )),
            "line 4: duplicate platform token 'macos'"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# probe: hooks/a hooks/b\n"
            )),
            "line 4: the probe line takes one program"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# part: module modules/x\n# probe: ../probe\n"
            )),
            "line 4: the probe path is relative to the extension folder and holds no . or .. segment"
        );
    }

    #[test]
    fn reads_the_binary_lines_and_refuses_their_shapes_at_the_line() {
        let ok = parse_bytes(
            b"# summary: x\n# version: 1\n# kind: feature\n# part: module modules/x\n# binary: modules/x/bin/tool aarch64-apple-darwin dist/tool-apple\n# binary: modules/x/bin/tool x86_64-unknown-linux-musl dist/tool-linux\n",
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(ok.binaries.len(), 2);
        assert_eq!(ok.binaries[0].installed, b"modules/x/bin/tool");
        assert_eq!(ok.binaries[0].platform, b"aarch64-apple-darwin");
        assert_eq!(ok.binaries[0].file, b"dist/tool-apple");
        assert_eq!(ok.binaries[0].line, 5);
        assert_eq!(ok.binaries[1].platform, b"x86_64-unknown-linux-musl");
        let two = |line: &str| {
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# binary: {line}\n"
            ))
        };
        assert_eq!(
            two("modules/x/bin/tool aarch64-apple-darwin"),
            "line 5: the binary line takes <installed path> <platform> <file>"
        );
        assert_eq!(
            two("modules/x/bin/tool aarch64-apple-darwin dist/tool extra"),
            "line 5: the binary line takes <installed path> <platform> <file>"
        );
        assert_eq!(
            two("/modules/x/bin/tool aarch64-apple-darwin dist/tool"),
            "line 5: the binary installed path is relative to .contexture/extensions"
        );
        assert_eq!(
            two("modules/x/../bin/tool aarch64-apple-darwin dist/tool"),
            "line 5: the binary installed path holds no . or .. segment"
        );
        assert_eq!(
            two("modules/x//bin/tool aarch64-apple-darwin dist/tool"),
            "line 5: the binary installed path holds no empty segment"
        );
        assert_eq!(
            two("modules/x/.state/tool aarch64-apple-darwin dist/tool"),
            "line 5: the install record area is reserved: modules/x/.state/tool"
        );
        assert_eq!(two("modules/y/bin/tool aarch64-apple-darwin dist/tool"), "line 5: the binary installed path 'modules/y/bin/tool' is inside no declared module part");
        assert_eq!(
            two("modules/x aarch64-apple-darwin dist/tool"),
            "line 5: the binary installed path 'modules/x' is inside no declared module part"
        );
        assert_eq!(two("modules/x/bin/tool plan9 dist/tool"), "line 5: unknown platform 'plan9' (aarch64-apple-darwin, x86_64-apple-darwin, x86_64-unknown-linux-musl, aarch64-unknown-linux-musl, x86_64-pc-windows-msvc, or aarch64-pc-windows-msvc)");
        assert_eq!(
            two("modules/x/bin/tool aarch64-apple-darwin /dist/tool"),
            "line 5: the binary file is relative to the extension folder"
        );
        assert_eq!(
            two("modules/x/bin/tool aarch64-apple-darwin ../dist/tool"),
            "line 5: the binary file holds no . or .. segment"
        );
        assert_eq!(
            two("modules/x/bin/tool aarch64-apple-darwin dist//tool"),
            "line 5: the binary file holds no empty segment"
        );
        assert_eq!(
            two("modules/x/bin/tool aarch64-apple-darwin .contexture/extensions/dist/tool"),
            "line 5: the binary file is outside .contexture/extensions"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# binary:\n"
            )),
            "line 5: the binary line takes <installed path> <platform> <file>"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# binary: modules/x/bin/tool aarch64-apple-darwin dist/a\n# binary: modules/x/bin/tool aarch64-apple-darwin dist/b\n"
            )),
            "line 6: duplicate binary line for 'modules/x/bin/tool' on aarch64-apple-darwin"
        );
    }

    #[test]
    fn reads_the_container_lines_and_refuses_their_shapes_at_the_line() {
        let ok = parse_bytes(
            b"# summary: x\n# version: 1\n# kind: feature\n# part: module modules/x\n# container: notes containers/notes\n# container: logs containers/logs\n",
        )
        .ok()
        .unwrap_or_default();
        assert_eq!(ok.containers.len(), 2);
        assert_eq!(ok.containers[0].name, b"notes");
        assert_eq!(ok.containers[0].file, b"containers/notes");
        assert_eq!(ok.containers[0].line, 5);
        let one = |line: &str| {
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# container: {line}\n"
            ))
        };
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# container:\n"
            )),
            "line 5: the container line takes <name> <declaration file>"
        );
        assert_eq!(
            one("notes"),
            "line 5: the container line takes <name> <declaration file>"
        );
        assert_eq!(
            one("notes containers/notes extra"),
            "line 5: the container line takes <name> <declaration file>"
        );
        assert_eq!(
            one("-notes containers/notes"),
            "line 5: malformed container name '-notes' (letters, digits, underscore, and dash, starting with a letter or digit)"
        );
        assert_eq!(
            one("containers containers/notes"),
            "line 5: the container name 'containers' is the store's reserved name"
        );
        assert_eq!(
            refusal(&format!(
                "{HEAD}# kind: feature\n# part: module modules/x\n# container: notes containers/notes\n# container: Notes containers/other\n"
            )),
            "line 6: duplicate # container: line for 'Notes' (container names fold ASCII case)"
        );
        assert_eq!(
            one("notes /containers/notes"),
            "line 5: the container declaration file is relative to the extension folder"
        );
        assert_eq!(
            one("notes containers/../notes"),
            "line 5: the container declaration file holds no . or .. segment"
        );
        assert_eq!(
            one("notes containers//notes"),
            "line 5: the container declaration file holds no empty segment"
        );
        assert_eq!(
            one("notes .contexture/extensions/notes"),
            "line 5: the container declaration file is outside .contexture"
        );
    }
}
