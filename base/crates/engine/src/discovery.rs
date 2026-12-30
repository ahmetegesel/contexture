//! Module discovery as the shell engine reads it: the module manifest's grammar (its private
//! reader ctx _module), the builtin and reserved name sets (ctx _builtin, ctx _reserved), and
//! the module name rule.

use ctx_storage::sys::{dirname, is_file, path_of, q};

/// One declared command: its name, its program, and the fixed arguments after it.
pub struct Command {
    pub name: Vec<u8>,
    pub program: Vec<u8>,
    pub args: Vec<Vec<u8>>,
    pub line: usize,
}

/// One declared hook: its point or lifecycle name, its block mode, its program, and the fixed
/// arguments after it.
pub struct Hook {
    pub point: Vec<u8>,
    pub block: bool,
    pub program: Vec<u8>,
    pub args: Vec<Vec<u8>>,
    pub line: usize,
}

/// One declared filter: its name, its program, and the fixed arguments after it.
pub struct Filter {
    pub name: Vec<u8>,
    pub program: Vec<u8>,
    pub args: Vec<Vec<u8>>,
    pub line: usize,
}

/// The manifest's fields: the summary, the version (empty when absent), the description block,
/// each of its lines ending with a newline, and the declaration lines in file order.
#[derive(Default)]
pub struct Manifest {
    pub summary: Vec<u8>,
    pub version: Vec<u8>,
    pub description: Vec<u8>,
    pub commands: Vec<Command>,
    pub hooks: Vec<Hook>,
    pub filters: Vec<Filter>,
    pub data_format: Vec<u8>,
    /// the `# config: owner` line's number
    pub config: Option<usize>,
}

/// The C locale's `[[:space:]]` class and the trim over it, the shared contracts.
pub use ctx_storage::text::{is_space as space, trim};

/// The lines a shell's `while IFS= read -r line || [ -n "$line" ]` reads: split at newlines, a
/// last line without one still read, NUL bytes dropped.
pub fn sh_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = bytes
        .split(|&c| c == b'\n')
        .map(|l| l.iter().copied().filter(|&c| c != 0).collect())
        .collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// The blanks separated fields of a declaration line's value.
fn parts(v: &[u8]) -> Vec<&[u8]> {
    v.split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect()
}

/// A command name: a letter or digit, then letters, digits, underscore, and dash.
fn command_name_ok(n: &[u8]) -> bool {
    n.first().is_some_and(u8::is_ascii_alphanumeric)
        && n.iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

/// A filter name: a letter or digit, then letters, digits, dot, underscore, and dash.
fn filter_name_ok(n: &[u8]) -> bool {
    n.first().is_some_and(u8::is_ascii_alphanumeric)
        && n.iter()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c))
}

/// A program token's rule: a path with a slash is relative to the module folder, with no
/// leading slash and no empty, dot, or parent segment; a bare word is found on the PATH.
fn program_check(p: &[u8]) -> Result<(), Vec<u8>> {
    if p.is_empty() {
        return Err(b"the program is empty".to_vec());
    }
    if ctx_storage::sys::find(p, b"{module}").is_some() {
        return Err(b"the program is a path or a bare word; put {module} in an argument".to_vec());
    }
    if p.contains(&b'/') {
        let p = p.strip_prefix(b"./").unwrap_or(p);
        if p.first() == Some(&b'/') {
            return Err(
                b"a program holding a slash is relative to the module folder, not absolute"
                    .to_vec(),
            );
        }
        if p.split(|&c| c == b'/')
            .any(|s| s.is_empty() || s == b"." || s == b"..")
        {
            return Err(b"a program path holds no empty, dot, or parent segment".to_vec());
        }
    }
    Ok(())
}

fn command(m: &Manifest, v: &[u8], line: usize) -> Result<Command, Vec<u8>> {
    let t = parts(v);
    if t.len() < 2 {
        return Err(q(&[
            b"line ",
            line.to_string().as_bytes(),
            b": the command line takes <name> <program> [<arg>...]",
        ]));
    }
    let at = |what: &[u8]| q(&[b"line ", line.to_string().as_bytes(), b": ", what]);
    if t[0] == b"help" {
        return Err(at(b"help is engine-owned; a command cannot be named help"));
    }
    if !command_name_ok(t[0]) {
        return Err(at(&q(&[b"command '", t[0], b"' breaks the command name rule (letters, digits, underscore, and dash, starting with a letter or digit)"])));
    }
    if m.commands.iter().any(|c| c.name == t[0]) {
        return Err(at(&q(&[b"duplicate command '", t[0], b"'"])));
    }
    program_check(t[1]).map_err(|e| at(&e))?;
    Ok(Command {
        name: t[0].to_vec(),
        program: t[1].to_vec(),
        args: t[2..].iter().map(|a| a.to_vec()).collect(),
        line,
    })
}

const HOOK_POINTS: &[&[u8]] = &[
    b"scope-in-hand",
    b"scope-concluded",
    b"scope-dropped",
    b"scope-reopened",
    b"close",
    b"load-pre",
    b"load-post",
    b"load-end",
];

fn hook(m: &mut Manifest, v: &[u8], line: usize) -> Result<(), Vec<u8>> {
    let t = parts(v);
    let at = |what: &[u8]| q(&[b"line ", line.to_string().as_bytes(), b": ", what]);
    if t.len() < 2 {
        return Err(at(
            b"the hook line takes <point> [block] <program> [<arg>...]",
        ));
    }
    let point = t[0];
    let lifecycle = matches!(point, b"install" | b"uninstall" | b"upgrade");
    if !lifecycle && !HOOK_POINTS.contains(&point) {
        return Err(at(&q(&[
            b"'",
            point,
            b"' is not a hook point (the points: scope-in-hand, scope-concluded, scope-dropped, scope-reopened, close, load-pre, load-post, load-end; the lifecycle names: install, uninstall, upgrade); its extension is older than this ctx",
        ])));
    }
    let mut i = 1;
    let block = t.get(i).is_some_and(|w| *w == b"block");
    if block {
        if lifecycle {
            return Err(at(b"block belongs to a point hook, not a lifecycle name"));
        }
        if point == b"scope-in-hand" {
            return Err(at(
                b"block is refused on scope-in-hand: it is a voice and no veto (the points: scope-in-hand, scope-concluded, scope-dropped, scope-reopened, close, load-pre, load-post, load-end; the lifecycle names: install, uninstall, upgrade)",
            ));
        }
        i += 1;
    }
    let Some(program) = t.get(i) else {
        return Err(at(
            b"the hook line takes <point> [block] <program> [<arg>...]",
        ));
    };
    program_check(program).map_err(|e| at(&e))?;
    m.hooks.push(Hook {
        point: point.to_vec(),
        block,
        program: program.to_vec(),
        args: t[i + 1..].iter().map(|a| a.to_vec()).collect(),
        line,
    });
    Ok(())
}

fn filter(m: &mut Manifest, v: &[u8], line: usize) -> Result<(), Vec<u8>> {
    let t = parts(v);
    let at = |what: &[u8]| q(&[b"line ", line.to_string().as_bytes(), b": ", what]);
    if t.len() < 2 {
        return Err(at(b"the filter line takes <name> <program> [<arg>...]"));
    }
    if !filter_name_ok(t[0]) {
        return Err(at(&q(&[b"filter '", t[0], b"' breaks the filter name rule (letters, digits, dot, underscore, and dash, starting with a letter or digit)"])));
    }
    if m.filters.iter().any(|f| f.name == t[0]) {
        return Err(at(&q(&[b"duplicate filter '", t[0], b"'"])));
    }
    program_check(t[1]).map_err(|e| at(&e))?;
    let normalized = t[1].strip_prefix(b"./").unwrap_or(t[1]);
    if normalized == q(&[b"filter-rules/", t[0]]) {
        return Err(at(b"the filter program and its rules file are one path"));
    }
    m.filters.push(Filter {
        name: t[0].to_vec(),
        program: t[1].to_vec(),
        args: t[2..].iter().map(|a| a.to_vec()).collect(),
        line,
    });
    Ok(())
}

fn data_format(m: &mut Manifest, v: &[u8], line: usize, seen: &mut usize) -> Result<(), Vec<u8>> {
    let t = parts(v);
    let at = |what: &[u8]| q(&[b"line ", line.to_string().as_bytes(), b": ", what]);
    if t.len() != 1 {
        return Err(at(b"the data-format line takes a positive whole number"));
    }
    let v = t[0];
    if *seen > 0 {
        return Err(at(b"duplicate # data-format:"));
    }
    let lead_zero = v[0] == b'0' && v.iter().any(|&c| (b'1'..=b'9').contains(&c));
    if !v.iter().all(u8::is_ascii_digit) || lead_zero {
        return Err(at(&q(&[
            b"malformed data-format '",
            v,
            b"' (a positive whole number)",
        ])));
    }
    if v[0] == b'0' {
        return Err(at(b"the data-format is zero (a positive whole number)"));
    }
    *seen = line;
    m.data_format = v.to_vec();
    Ok(())
}

fn config(m: &mut Manifest, v: &[u8], line: usize) -> Result<(), Vec<u8>> {
    let t = parts(v);
    let at = |what: &[u8]| q(&[b"line ", line.to_string().as_bytes(), b": ", what]);
    if t.len() != 1 || t[0] != b"owner" {
        return Err(at(b"the config line takes the word owner"));
    }
    if m.config.is_some() {
        return Err(at(b"duplicate # config:"));
    }
    m.config = Some(line);
    Ok(())
}

/// module_file_parse: the manifest's fields, or the reader's refusal (the text after
/// 'module-file: error: '). A line's carriage return before its newline reads as its LF twin.
///
/// # Errors
///
/// The refusal's message bytes: the file is absent or unreadable, or a line is malformed.
pub fn manifest(file: &[u8]) -> Result<Manifest, Vec<u8>> {
    if !is_file(file) {
        return Err(q(&[b"no module file at ", file]));
    }
    let bytes = match std::fs::read(path_of(file)) {
        Ok(b) => b,
        Err(_) => return Err(q(&[b"the module file cannot be read: ", file])),
    };
    let m = parse_manifest(&bytes)?;
    if let Some(line) = m.config {
        let at = |what: &[u8]| q(&[b"line ", line.to_string().as_bytes(), b": ", what]);
        let md = dirname(file);
        if !is_file(&q(&[&md, b"/config"])) {
            return Err(at(
                b"the config line needs a config schema file beside the manifest",
            ));
        }
    }
    Ok(m)
}

pub(crate) fn parse_manifest(bytes: &[u8]) -> Result<Manifest, Vec<u8>> {
    let mut m = Manifest::default();
    let mut seen = (false, false, false);
    let mut data_line = 0usize;
    for (i, raw) in sh_lines(bytes).iter().enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let at = |what: &[u8]| q(&[b"line ", (i + 1).to_string().as_bytes(), b": ", what]);
        if seen.2 {
            match line {
                b"#" => m.description.push(b'\n'),
                l if l.starts_with(b"# ") => {
                    m.description.extend_from_slice(&l[2..]);
                    m.description.push(b'\n');
                }
                _ => {
                    return Err(at(
                        b"the description block takes only # lines to the end of the file",
                    ))
                }
            }
            continue;
        }
        if line.first().is_some_and(|&c| space(c)) {
            if line.iter().any(|&c| !space(c)) {
                return Err(at(b"not a # header line"));
            }
            continue;
        }
        if line.is_empty() || line == b"#" {
            continue;
        }
        if let Some(v) = line.strip_prefix(b"# summary: ") {
            if seen.0 {
                return Err(at(b"duplicate # summary:"));
            }
            let v = trim(v);
            if v.is_empty() {
                return Err(at(b"the summary is empty"));
            }
            m.summary = v.to_vec();
            seen.0 = true;
        } else if line == b"# summary:" {
            return Err(at(b"the summary is empty"));
        } else if let Some(v) = line.strip_prefix(b"# version: ") {
            if seen.1 {
                return Err(at(b"duplicate # version:"));
            }
            let v = trim(v);
            if v.is_empty()
                || !v
                    .iter()
                    .all(|&c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
            {
                return Err(at(&q(&[
                    b"malformed version '",
                    v,
                    b"' (one token of letters, digits, dot, underscore, plus, or hyphen)",
                ])));
            }
            m.version = v.to_vec();
            seen.1 = true;
        } else if line == b"# version:" {
            return Err(at(b"the version is empty"));
        } else if line.starts_with(b"# requires:") {
            return Err(at(b"requires is reserved and refused"));
        } else if line == b"# description:" {
            if seen.2 {
                return Err(at(b"duplicate # description:"));
            }
            seen.2 = true;
        } else if line.starts_with(b"# description: ") {
            return Err(at(b"the description marker carries no value"));
        } else if let Some(v) = line.strip_prefix(b"# command: ") {
            m.commands.push(command(&m, v, i + 1)?);
        } else if line == b"# command:" {
            return Err(at(b"the command line takes <name> <program> [<arg>...]"));
        } else if let Some(v) = line.strip_prefix(b"# hook: ") {
            hook(&mut m, v, i + 1)?;
        } else if line == b"# hook:" {
            return Err(at(
                b"the hook line takes <point> [block] <program> [<arg>...]",
            ));
        } else if let Some(v) = line.strip_prefix(b"# filter: ") {
            filter(&mut m, v, i + 1)?;
        } else if line == b"# filter:" {
            return Err(at(b"the filter line takes <name> <program> [<arg>...]"));
        } else if let Some(v) = line.strip_prefix(b"# data-format: ") {
            data_format(&mut m, v, i + 1, &mut data_line)?;
        } else if line == b"# data-format:" {
            return Err(at(b"the data-format is empty"));
        } else if let Some(v) = line.strip_prefix(b"# config: ") {
            config(&mut m, v, i + 1)?;
        } else if line == b"# config:" {
            return Err(at(b"the config line takes the word owner"));
        } else if [
            &b"# summary:"[..],
            b"# version:",
            b"# description:",
            b"# command:",
            b"# hook:",
            b"# filter:",
            b"# data-format:",
            b"# config:",
        ]
        .iter()
        .any(|p| line.starts_with(p))
        {
            return Err(at(b"malformed field line (expected '# <field>: <value>')"));
        } else if let Some(key) = line.strip_prefix(b"# ") {
            if key.first().is_some_and(u8::is_ascii_alphabetic) {
                if let Some(colon) = key.iter().position(|&c| c == b':') {
                    let k = &key[..colon];
                    if k.iter()
                        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                    {
                        return Err(at(&q(&[b"unknown field '", k, b"'"])));
                    }
                }
            }
        } else {
            return Err(at(b"not a # header line"));
        }
    }
    if !m.commands.is_empty() && !seen.0 {
        return Err(b"a module declaring a command carries no # summary: line".to_vec());
    }
    if let Some(line) = m.config {
        if m.commands.iter().any(|c| c.name == b"config") {
            return Err(q(&[
                b"line ",
                line.to_string().as_bytes(),
                b": a module declaring # config: owner cannot declare a config command",
            ]));
        }
    }
    Ok(m)
}

/// header_field's rule over bytes already read: the first `# <key>: ` line's value in the
/// leading header block, trimmed of its blanks; empty when none. The builtin table's embedded
/// help keeps this private grammar; a module's script headers declare nothing.
pub fn field(bytes: &[u8], key: &[u8]) -> Vec<u8> {
    let prefix = q(&[b"# ", key, b": "]);
    for line in sh_lines(bytes) {
        if let Some(v) = line.strip_prefix(prefix.as_slice()) {
            return trim(v).to_vec();
        }
        if line.first() == Some(&b'#') {
            continue;
        }
        if line.iter().any(|&c| !space(c)) {
            break;
        }
    }
    Vec::new()
}

/// The shipped builtin modules, the run module among them: its filters are the binary's, though
/// it carries no verb. The list is the pure core's one definition, shared with the reference
/// walk's core owner table.
pub use ctx_core::owners::BUILTINS;

/// is_builtin: the shipped builtin modules.
pub fn is_builtin(name: &[u8]) -> bool {
    ctx_core::owners::is_builtin(name)
}

/// The builtin module names as the configuration edge hands them to the core.
pub fn builtin_names() -> Vec<Vec<u8>> {
    BUILTINS.iter().map(|n| n.to_vec()).collect()
}

/// module_name_ok: lowercase letters, digits, dot, underscore, and dash, starting with a
/// letter or digit.
pub fn name_ok(name: &[u8]) -> bool {
    let word = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.first().is_some_and(word) && name.iter().all(|c| word(c) || b"._-".contains(c))
}

/// The engine's reserved names, the leaf's one definition.
pub use crate::reserved::Reserved;

#[cfg(test)]
mod tests {
    use super::{name_ok, parse_manifest};

    fn refusal(b: &[u8]) -> String {
        String::from_utf8(parse_manifest(b).err().unwrap()).unwrap()
    }

    #[test]
    fn reads_lf_and_crlf_manifests_alike() {
        let lf = b"# summary: the twin module\n# version: 1.2.3\n# command: greet scripts/greet\n# hook: load-pre hooks/10-note\n# hook: load-pre block hooks/20-stop\n# filter: twin awk -f {module}/filters/twin.awk\n# description:\n# A module read alike in LF and CRLF.\n#\n# Its second paragraph.\n";
        let mut crlf = Vec::with_capacity(lf.len() + 12);
        for &c in lf {
            if c == b'\n' {
                crlf.push(b'\r');
            }
            crlf.push(c);
        }
        let a = parse_manifest(lf).unwrap();
        let b = parse_manifest(&crlf).unwrap();
        assert_eq!(a.summary, b.summary);
        assert_eq!(a.version, b.version);
        assert_eq!(a.description, b.description);
        assert_eq!(a.commands.len(), b.commands.len());
        for (x, y) in a.commands.iter().zip(&b.commands) {
            assert_eq!(x.name, y.name);
            assert_eq!(x.program, y.program);
            assert_eq!(x.args, y.args);
            assert_eq!(x.line, y.line);
        }
        assert_eq!(a.hooks.len(), b.hooks.len());
        for (x, y) in a.hooks.iter().zip(&b.hooks) {
            assert_eq!(x.point, y.point);
            assert_eq!(x.block, y.block);
            assert_eq!(x.program, y.program);
            assert_eq!(x.args, y.args);
            assert_eq!(x.line, y.line);
        }
        assert_eq!(a.filters.len(), b.filters.len());
        for (x, y) in a.filters.iter().zip(&b.filters) {
            assert_eq!(x.name, y.name);
            assert_eq!(x.program, y.program);
            assert_eq!(x.args, y.args);
            assert_eq!(x.line, y.line);
        }
        let bad = b"# summary: a\n# version: 1 2\n";
        let mut bad_crlf = Vec::new();
        for &c in bad {
            if c == b'\n' {
                bad_crlf.push(b'\r');
            }
            bad_crlf.push(c);
        }
        assert_eq!(
            refusal(bad),
            "line 2: malformed version '1 2' (one token of letters, digits, dot, underscore, plus, or hyphen)"
        );
        assert_eq!(refusal(&bad_crlf), refusal(bad));
    }

    #[test]
    fn reads_the_module_fields_and_blank_lines() {
        let m = parse_manifest(
            b"# summary: a full manifest\n# version: 1.2.3\n# description:\n# The corpus preamble.\n#\n# A second paragraph.\n",
        )
        .unwrap();
        assert_eq!(m.summary, b"a full manifest");
        assert_eq!(m.version, b"1.2.3");
        assert_eq!(
            m.description,
            b"The corpus preamble.\n\nA second paragraph.\n"
        );
        let s = parse_manifest(b"# summary: a summary-only manifest\n").unwrap();
        assert_eq!(s.summary, b"a summary-only manifest");
        assert_eq!(s.version, b"");
        assert_eq!(s.description, b"");
        let blank = parse_manifest(b"\n  \n# summary: blank lines around\n\t\n").unwrap();
        assert_eq!(blank.summary, b"blank lines around");
        assert_eq!(
            refusal(b"  an indented note\n# summary: a blank led text line\n"),
            "line 1: not a # header line"
        );
        assert_eq!(
            refusal(b"# summary: the first\n# summary: the second\n"),
            "line 2: duplicate # summary:"
        );
    }

    #[test]
    fn reads_the_fields_and_refuses_as_the_shell_reader() {
        let m = parse_manifest(
            b"# summary:  the s \r\n# version: 1.2.3\r\n#\n# description:\n# One.\n#\n# Two.\n",
        )
        .unwrap();
        assert_eq!(m.summary, b"the s");
        assert_eq!(m.version, b"1.2.3");
        assert_eq!(m.description, b"One.\n\nTwo.\n");
        assert_eq!(
            refusal(b"# summary: a\n# requires: x\n"),
            "line 2: requires is reserved and refused"
        );
        assert_eq!(
            refusal(b"# summary: a\n# owner: x\n"),
            "line 2: unknown field 'owner'"
        );
        assert_eq!(
            refusal(b"# summary: a\n# note: two words: ok\n# a b: c\n"),
            "line 2: unknown field 'note'"
        );
        assert!(parse_manifest(b"# summary: a\n# a b: c\n").is_ok());
        assert_eq!(
            refusal(b"# summary:x\n"),
            "line 1: malformed field line (expected '# <field>: <value>')"
        );
        assert_eq!(parse_manifest(b"# version: 1\n").unwrap().version, b"1");
        assert_eq!(refusal(b"# summary: a\n# version: 1 2\n"), "line 2: malformed version '1 2' (one token of letters, digits, dot, underscore, plus, or hyphen)");
        assert_eq!(
            refusal(b"# summary: a\n  # x\n"),
            "line 2: not a # header line"
        );
        assert_eq!(
            refusal(b"# summary: a\n# description:\n\n"),
            "line 3: the description block takes only # lines to the end of the file"
        );
        assert_eq!(
            refusal(b"# summary: a\n# description: x\n"),
            "line 2: the description marker carries no value"
        );
        assert_eq!(refusal(b"#!/bin/sh\n"), "line 1: not a # header line");
        assert!(parse_manifest(b"\t \n# summary: a").is_ok());
    }

    #[test]
    fn reads_the_declaration_lines_in_order() {
        let m = parse_manifest(
            b"# summary: a fixture\n# command: hi ./bin/hi --module {module}\n# command: show echo hello\n# hook: load-pre ./hooks/a\n# hook: load-pre block ./hooks/b --x\n# filter: vitest awk -f {module}/filters/vitest.awk\n# data-format: 2\n# config: owner\n# description:\n# The preamble.\n",
        )
        .unwrap();
        assert_eq!(m.commands.len(), 2);
        assert_eq!(m.commands[0].name, b"hi");
        assert_eq!(m.commands[0].program, b"./bin/hi");
        assert_eq!(
            m.commands[0].args,
            vec![b"--module".to_vec(), b"{module}".to_vec()]
        );
        assert_eq!(m.commands[0].line, 2);
        assert_eq!(m.commands[1].program, b"echo");
        assert_eq!(m.hooks.len(), 2);
        assert_eq!(m.hooks[0].point, b"load-pre");
        assert!(!m.hooks[0].block);
        assert!(m.hooks[1].block);
        assert_eq!(m.hooks[1].args, vec![b"--x".to_vec()]);
        assert_eq!(m.filters[0].name, b"vitest");
        assert_eq!(m.filters[0].program, b"awk");
        assert_eq!(
            m.filters[0].args,
            vec![b"-f".to_vec(), b"{module}/filters/vitest.awk".to_vec()]
        );
        assert_eq!(m.data_format, b"2");
        assert_eq!(m.config, Some(8));
        assert_eq!(m.description, b"The preamble.\n");
    }

    #[test]
    fn refuses_each_declaration_line() {
        assert_eq!(
            refusal(b"# summary: a\n# command:\n"),
            "line 2: the command line takes <name> <program> [<arg>...]"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: help echo\n"),
            "line 2: help is engine-owned; a command cannot be named help"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: Bad.Name echo\n"),
            "line 2: command 'Bad.Name' breaks the command name rule (letters, digits, underscore, and dash, starting with a letter or digit)"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: hi echo\n# command: hi true\n"),
            "line 3: duplicate command 'hi'"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: hi /bin/echo\n"),
            "line 2: a program holding a slash is relative to the module folder, not absolute"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: hi ./a/../b\n"),
            "line 2: a program path holds no empty, dot, or parent segment"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: hi ./a//b\n"),
            "line 2: a program path holds no empty, dot, or parent segment"
        );
        assert_eq!(
            refusal(b"# summary: a\n# command: hi {module}/bin/hi\n"),
            "line 2: the program is a path or a bare word; put {module} in an argument"
        );
        assert_eq!(
            refusal(b"# summary: a\n# hook:\n"),
            "line 2: the hook line takes <point> [block] <program> [<arg>...]"
        );
        assert_eq!(
            refusal(b"# summary: a\n# hook: nowhere ./h\n"),
            "line 2: 'nowhere' is not a hook point (the points: scope-in-hand, scope-concluded, scope-dropped, scope-reopened, close, load-pre, load-post, load-end; the lifecycle names: install, uninstall, upgrade); its extension is older than this ctx"
        );
        for removed in ["task-landing", "stamp", "refresh", "unit-end"] {
            let line = format!("# summary: a\n# hook: {removed} ./h\n");
            assert_eq!(
                refusal(line.as_bytes()),
                format!("line 2: '{removed}' is not a hook point (the points: scope-in-hand, scope-concluded, scope-dropped, scope-reopened, close, load-pre, load-post, load-end; the lifecycle names: install, uninstall, upgrade); its extension is older than this ctx")
            );
        }
        assert_eq!(
            refusal(b"# summary: a\n# hook: scope-in-hand block ./h\n"),
            "line 2: block is refused on scope-in-hand: it is a voice and no veto (the points: scope-in-hand, scope-concluded, scope-dropped, scope-reopened, close, load-pre, load-post, load-end; the lifecycle names: install, uninstall, upgrade)"
        );
        assert_eq!(
            refusal(b"# summary: a\n# hook: install block ./h\n"),
            "line 2: block belongs to a point hook, not a lifecycle name"
        );
        assert_eq!(
            refusal(b"# summary: a\n# hook: load-pre block\n"),
            "line 2: the hook line takes <point> [block] <program> [<arg>...]"
        );
        assert_eq!(
            refusal(b"# summary: a\n# filter:\n"),
            "line 2: the filter line takes <name> <program> [<arg>...]"
        );
        assert_eq!(
            refusal(b"# summary: a\n# filter: a/b awk -f {module}/x\n"),
            "line 2: filter 'a/b' breaks the filter name rule (letters, digits, dot, underscore, and dash, starting with a letter or digit)"
        );
        assert_eq!(
            refusal(b"# summary: a\n# filter: f awk\n# filter: f true\n"),
            "line 3: duplicate filter 'f'"
        );
        assert_eq!(
            refusal(b"# summary: a\n# filter: f filter-rules/f\n"),
            "line 2: the filter program and its rules file are one path"
        );
        assert_eq!(
            refusal(b"# summary: a\n# filter: f ./filter-rules/f\n"),
            "line 2: the filter program and its rules file are one path"
        );
        assert_eq!(
            refusal(b"# summary: a\n# data-format: 01\n"),
            "line 2: malformed data-format '01' (a positive whole number)"
        );
        assert_eq!(
            refusal(b"# summary: a\n# data-format: 0\n"),
            "line 2: the data-format is zero (a positive whole number)"
        );
        assert_eq!(
            refusal(b"# summary: a\n# data-format: 1\n# data-format: 2\n"),
            "line 3: duplicate # data-format:"
        );
        assert_eq!(
            refusal(b"# summary: a\n# config: other\n"),
            "line 2: the config line takes the word owner"
        );
        assert_eq!(
            refusal(b"# summary: a\n# config: owner\n# config: owner\n"),
            "line 3: duplicate # config:"
        );
        assert_eq!(
            refusal(b"# summary: a\n# config: owner\n# command: config true\n"),
            "line 2: a module declaring # config: owner cannot declare a config command"
        );
    }

    #[test]
    fn accepts_the_eight_hook_points_and_the_lifecycle_names() {
        for point in [
            "scope-in-hand",
            "scope-concluded",
            "scope-dropped",
            "scope-reopened",
            "close",
            "load-pre",
            "load-post",
            "load-end",
        ] {
            let manifest = format!("# hook: {point} ./h\n");
            let m = parse_manifest(manifest.as_bytes()).unwrap();
            assert_eq!(m.hooks.len(), 1);
            assert_eq!(m.hooks[0].point, point.as_bytes());
            assert!(!m.hooks[0].block);
        }
        for point in [
            "scope-concluded",
            "scope-dropped",
            "scope-reopened",
            "close",
            "load-pre",
            "load-post",
            "load-end",
        ] {
            let manifest = format!("# hook: {point} block ./h\n");
            let m = parse_manifest(manifest.as_bytes()).unwrap();
            assert!(m.hooks[0].block);
        }
        for lifecycle in ["install", "uninstall", "upgrade"] {
            let manifest = format!("# hook: {lifecycle} ./h\n");
            let m = parse_manifest(manifest.as_bytes()).unwrap();
            assert_eq!(m.hooks[0].point, lifecycle.as_bytes());
        }
    }

    #[test]
    fn an_old_hook_point_refusal_says_its_extension_is_older_than_this_ctx() {
        let err =
            refusal(b"# summary: a\n# hook: task-landing ./bin/docs lifecycle task-landing\n");
        assert_eq!(
            err,
            "line 2: 'task-landing' is not a hook point (the points: scope-in-hand, scope-concluded, scope-dropped, scope-reopened, close, load-pre, load-post, load-end; the lifecycle names: install, uninstall, upgrade); its extension is older than this ctx"
        );
        assert!(err.contains("is not a hook point"));
        assert!(err.ends_with("; its extension is older than this ctx"));
    }

    #[test]
    fn summary_is_optional_only_without_a_command() {
        assert!(parse_manifest(b"# hook: load-pre ./h\n").is_ok());
        assert!(parse_manifest(b"# filter: f awk\n").is_ok());
        assert!(parse_manifest(b"# data-format: 1\n").is_ok());
        assert!(parse_manifest(b"# config: owner\n").is_ok());
        assert_eq!(
            refusal(b"# command: hi true\n"),
            "a module declaring a command carries no # summary: line"
        );
        assert_eq!(
            refusal(b"# summary:\n# command: hi true\n"),
            "line 1: the summary is empty"
        );
    }

    #[test]
    fn names_and_manifest_lines() {
        assert!(name_ok(b"a.b_c-1"));
        assert!(!name_ok(b"_hooks") && !name_ok(b"A") && !name_ok(b"") && !name_ok(b"a b"));
    }
}
