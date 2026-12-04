//! The manifest declaration lines and the engine paths that answer from them: the private
//! reader's fields and file checks, discovery and listing, help files and computed help,
//! dispatch of a declared program with its fixed arguments and {module}, point hooks in
//! manifest line order with block mode, and filters selected through their rules file. A
//! script's header declares nothing.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("manifest-declarations")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    fs::create_dir_all(w.join(".contexture/tmp")).unwrap();
    let ctx = w.join(".contexture/ctx");
    fs::copy(env!("CARGO_BIN_EXE_ctx"), &ctx).unwrap();
    fs::set_permissions(&ctx, fs::Permissions::from_mode(0o755)).unwrap();
    w
}

fn put(path: &Path, text: &str, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn module(
    ws: &Path,
    root: &str,
    name: &str,
    manifest: &str,
    files: &[(&str, &str, u32)],
) -> PathBuf {
    let dir = ws.join(".contexture").join(root).join(name);
    put(&dir.join("module"), manifest, 0o644);
    for (rel, text, mode) in files {
        put(&dir.join(rel), text, *mode);
    }
    dir
}

fn run(ws: &Path, args: &[&str], path: Option<&Path>, input: &str) -> Output {
    let mut c = Command::new(ws.join(".contexture/ctx"));
    c.args(args)
        .current_dir(ws)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        });
    if let Some(p) = path {
        c.env(
            "PATH",
            format!(
                "{}:{}",
                p.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        );
    }
    let mut child = c.spawn().unwrap();
    if !input.is_empty() {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn the_reader_answers_each_field_and_each_file_refusal() {
    let ws = workspace("reader");
    let full = module(
        &ws,
        "modules",
        "full",
        "# summary: the full module\n# version: 1.0.0\n# command: hi ./bin/hi --module {module}\n# hook: load-pre ./hooks/a\n# hook: close block ./hooks/b\n# filter: vitest awk -f {module}/filters/vitest.awk\n# data-format: 2\n# config: owner\n# description:\n# The preamble.\n",
        &[("config", "mode: optional string\n", 0o644)],
    );
    let file = full.join("module");
    let f = file.to_str().unwrap();
    for (field, want) in [
        ("commands", "hi ./bin/hi --module {module}\n"),
        ("hooks", "load-pre ./hooks/a\nclose block ./hooks/b\n"),
        ("filters", "vitest awk -f {module}/filters/vitest.awk\n"),
        ("data-format", "2\n"),
        ("config", "owner\n"),
        ("summary", "the full module\n"),
    ] {
        let o = run(&ws, &["_module", f, field], None, "");
        assert_eq!(o.status.code(), Some(0), "{field}: {}", err(&o));
        assert_eq!(text(&o), want, "{field}");
    }
    let o = run(&ws, &["_module", f, "validate"], None, "");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(text(&o).is_empty());

    let no_schema = module(
        &ws,
        "modules",
        "noconfig",
        "# summary: x\n# config: owner\n",
        &[],
    );
    let o = run(
        &ws,
        &[
            "_module",
            no_schema.join("module").to_str().unwrap(),
            "validate",
        ],
        None,
        "",
    );
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(err(&o), "module-file: error: line 2: the config line needs a config schema file beside the manifest\n");

    let script = module(
        &ws,
        "modules",
        "scriptconfig",
        "# summary: x\n# config: owner\n",
        &[
            ("config", "mode: optional string\n", 0o644),
            (
                "scripts/config",
                "#!/bin/sh\n# summary: own config\n",
                0o755,
            ),
        ],
    );
    let o = run(
        &ws,
        &[
            "_module",
            script.join("module").to_str().unwrap(),
            "validate",
        ],
        None,
        "",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "a script header declares nothing: {}",
        err(&o)
    );

    let crlf = module(
        &ws,
        "modules",
        "crlf",
        "# summary: crlf\r\n# command: hi ./bin/hi\r\n",
        &[],
    );
    let o = run(
        &ws,
        &["_module", crlf.join("module").to_str().unwrap(), "commands"],
        None,
        "",
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(text(&o), "hi ./bin/hi\n");
}

#[test]
fn discovery_lists_a_command_manifest_and_ignores_a_script_header() {
    let ws = workspace("discovery");
    module(
        &ws,
        "modules",
        "migrated",
        "# summary: the migrated module\n# command: hi ./bin/hi\n",
        &[("bin/hi", "#!/bin/sh\necho migrated\n", 0o755)],
    );
    module(
        &ws,
        "modules",
        "helponly",
        "# hook: load-pre ./bin/noop\n",
        &[],
    );
    module(&ws, "modules", "filteronly", "# filter: f ./bin/f\n", &[]);
    module(
        &ws,
        "modules",
        "old",
        "# summary: the old module\n",
        &[(
            "scripts/hi",
            "#!/bin/sh\n# summary: say hi\n# usage: ctx old hi\necho old\n",
            0o755,
        )],
    );
    let o = run(&ws, &["help"], None, "");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let out = text(&o);
    assert!(out.contains("the migrated module"));
    assert!(!out.contains("the old module"));
    assert!(!out.contains("helponly") && !err(&o).contains("helponly"));
    assert!(!out.contains("filteronly") && !err(&o).contains("filteronly"));
    assert_eq!(text(&run(&ws, &["migrated", "hi"], None, "")), "migrated\n");
    let old = run(&ws, &["old", "hi"], None, "");
    assert_eq!(old.status.code(), Some(1), "{}", err(&old));
    assert!(err(&old).contains("unknown command: old"), "{}", err(&old));
}

#[test]
fn help_renders_the_help_file_and_the_computed_help() {
    let ws = workspace("help");
    module(
        &ws,
        "modules",
        "greeter",
        "# summary: the greeter\n# command: greet ./bin/greet\n",
        &[
            (
                "help/greet",
                "summary: greet someone\nusage: ctx greeter greet <name>\nhelp: prints a greeting\nhelp-from: code\nsubcommand: loud shout it\nusage: ctx greeter greet loud <name>\nhelp: the loud section\n",
                0o644,
            ),
            (
                "bin/greet",
                "#!/bin/sh\nif [ \"${CTX_HELP:-}\" = 1 ]; then printf 'computed %s %s\\n' \"$CTX_HELP_VERB\" \"$CTX_HELP_SUB\"; exit 0; fi\nprintf 'hello %s\\n' \"$1\"\n",
                0o755,
            ),
        ],
    );
    let o = run(&ws, &["greeter", "help", "greet"], None, "");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let out = text(&o);
    assert!(out.contains("ctx greeter greet: greet someone"));
    assert!(out.contains("usage:\n  ctx greeter greet <name>"));
    assert!(out.contains("help:\n  prints a greeting"));
    assert!(out.contains("subcommands:\n  loud       shout it"));
    assert!(out.contains("computed greet \n"));
    let o = run(&ws, &["greeter", "help", "greet", "loud"], None, "");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(text(&o).contains("ctx greeter greet loud: shout it"));
    assert!(text(&o).contains("the loud section"));
    assert!(text(&o).contains("computed greet loud\n"));
    let flag = run(&ws, &["greeter", "greet", "-h"], None, "");
    assert_eq!(flag.status.code(), Some(0), "{}", err(&flag));
    assert_eq!(
        text(&flag),
        text(&run(&ws, &["greeter", "help", "greet"], None, ""))
    );
}

#[test]
fn dispatch_runs_a_declared_program_with_args_and_module() {
    let ws = workspace("dispatch");
    module(
        &ws,
        "modules",
        "runner",
        "# summary: the runner\n# command: args ./bin/args --module {module}\n# command: bare echo\n# command: missing no-such-program-md\n",
        &[("bin/args", "#!/bin/sh\nprintf '%s\\n' \"$@\"\n", 0o755)],
    );
    let o = run(&ws, &["runner", "args", "user"], None, "");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let out = text(&o);
    let module_dir = ws.join(".contexture/modules/runner");
    assert!(out.contains("--module"));
    assert!(out.contains(module_dir.to_str().unwrap()));
    assert!(out.ends_with("user\n"));
    let o = run(&ws, &["runner", "bare", "hello"], None, "");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(text(&o), "hello\n");
    let o = run(&ws, &["runner", "missing"], None, "");
    assert_eq!(o.status.code(), Some(127));
    assert!(err(&o).contains("no-such-program-md"), "{}", err(&o));
}

#[test]
fn hooks_run_in_manifest_line_order_with_block_mode() {
    let ws = workspace("hooks");
    module(
        &ws,
        "modules",
        "ordered",
        "# summary: the ordered hooks\n# hook: load-pre ./hooks/z-first\n# hook: load-pre ./hooks/a-second\n# hook: load-pre block ./hooks/b-fail\n",
        &[
            ("hooks/z-first", "#!/bin/sh\nprintf Z >> marker\n", 0o755),
            ("hooks/a-second", "#!/bin/sh\nprintf A >> marker\n", 0o755),
            ("hooks/b-fail", "#!/bin/sh\nprintf B >> marker\nexit 1\n", 0o755),
        ],
    );
    let o = run(&ws, &["_hooks", "load-pre"], None, "");
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(
        err(&o).contains("hook blocked the point at load-pre: ordered: ./hooks/b-fail (rc=1)"),
        "{}",
        err(&o)
    );
    assert_eq!(fs::read_to_string(ws.join("marker")).unwrap(), "ZAB");
}

#[test]
fn filters_select_by_command_and_signature_with_rules() {
    let ws = workspace("filters");
    module(
        &ws,
        "modules",
        "filters",
        "# summary: the filter declarations\n# filter: bycmd ./bin/bycmd\n# filter: bysig ./bin/bysig\n# filter: fallback ./bin/fallback\n",
        &[
            (
                "filter-rules/bycmd",
                "command: ^fc( |$)\nformat-only: layout\ndefault: false\n",
                0o644,
            ),
            ("filter-rules/bysig", "match: ^SIG\nformat-only: signature\ndefault: false\n", 0o644),
            ("filter-rules/fallback", "default: true\nformat-only: fallback\n", 0o644),
            ("bin/bycmd", "#!/bin/sh\ncat >/dev/null\nprintf 'CMD %s\\n' \"$COMPACT_EXIT\"\n", 0o755),
            ("bin/bysig", "#!/bin/sh\ncat >/dev/null\nprintf 'SIG\\n'\n", 0o755),
            ("bin/fallback", "#!/bin/sh\ncat >/dev/null\nprintf 'DEF\\n'\n", 0o755),
        ],
    );
    put(
        &ws.join("bin/fc"),
        "#!/bin/sh\nprintf 'fc %s\\n' \"$(printf '%050d' 0)\"\nexit 7\n",
        0o755,
    );
    let bin = ws.join("bin");
    let o = run(&ws, &["run", "fc"], Some(&bin), "");
    assert_eq!(o.status.code(), Some(7), "{}", err(&o));
    assert_eq!(text(&o), "CMD 7\n");
    let o = run(
        &ws,
        &["run"],
        Some(&bin),
        "SIG aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(text(&o), "SIG\n");
    let o = run(
        &ws,
        &["run"],
        Some(&bin),
        "hello aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(text(&o), "DEF\n");
    let o = run(&ws, &["run", "--filter=bycmd", "fc"], Some(&bin), "");
    assert_eq!(o.status.code(), Some(7), "{}", err(&o));
    assert_eq!(text(&o), "CMD 7\n");
}
