//! The write verbs' one argument grammar: the control flags a verb takes into a [`Controls`]
//! value, every other `--<field>=<value>` (and `--add-`, `--remove-`, `--unset=`) into a field
//! action, the rest into positionals. The parse rule and its refusal are the shell's
//! `docs_parse`, so the field actions and the `--stdin` field read the same.

use crate::edit::{Act, Action};

/// The controls the write verbs share, each taken only when the verb declares it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Controls {
    /// `--after=<key>`.
    pub after: String,
    /// `--first`.
    pub first: bool,
    /// `--remove`.
    pub remove: bool,
    /// `--id=<id>`.
    pub id: String,
    /// `--dry-run`.
    pub dry: bool,
    /// `--replace`.
    pub replace: bool,
    /// `--kind=<kind>`.
    pub kind: String,
    /// `--old=<text>`.
    pub old: Vec<u8>,
    /// `--old` was given (even empty).
    pub has_old: bool,
    /// `--new=<text>`.
    pub new: Vec<u8>,
    /// `--new` was given (even empty).
    pub has_new: bool,
    /// `--count=<n>`.
    pub count: String,
    /// `--stdin=<field>`, dashes read as underscores.
    pub stdin_field: Option<String>,
    /// `--reason=<text>`.
    pub reason: String,
}

/// A parsed argument line: the controls, the field actions, and the positionals in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The control values.
    pub controls: Controls,
    /// The field actions, in argument order.
    pub actions: Vec<Action>,
    /// The positional arguments.
    pub positionals: Vec<String>,
    /// The `--stdin` payload, filled after the parse by the verb that reads stdin.
    pub payload: Vec<u8>,
    /// The index of the action the payload fills.
    pub stdin_action: Option<usize>,
}

/// How one verb reads its arguments.
#[derive(Debug, Clone, Copy)]
pub struct Spec<'a> {
    /// The controls the verb takes, by their spelling without the leading `--`.
    pub controls: &'a [&'a str],
    /// Whether a `--<field>=<value>` action is taken (a field verb).
    pub fields: bool,
    /// The verb's flags, as its refusal prints them.
    pub flags: &'a str,
    /// Singular spellings a field verb accepts (for example, `source` for `sources`).
    pub aliases: &'a [(&'a str, &'a str)],
}

/// Parse one verb's arguments.
///
/// # Errors
///
/// A flag the verb does not take, a malformed flag, or an unknown option: the line after the
/// verb's name, its code included.
pub fn parse(args: &[String], spec: &Spec<'_>) -> Result<Parsed, String> {
    let mut out = Parsed::default();
    for arg in args {
        let control = control_name(arg);
        if let Some((name, value)) = control {
            if spec.controls.contains(&name) {
                match name {
                    "after" => out.controls.after = value.to_string(),
                    "first" => out.controls.first = true,
                    "remove" => out.controls.remove = true,
                    "id" => out.controls.id = value.to_string(),
                    "dry-run" => out.controls.dry = true,
                    "replace" => out.controls.replace = true,
                    "kind" => out.controls.kind = value.to_string(),
                    "old" => {
                        out.controls.old = value.as_bytes().to_vec();
                        out.controls.has_old = true;
                    }
                    "new" => {
                        out.controls.new = value.as_bytes().to_vec();
                        out.controls.has_new = true;
                    }
                    "count" => out.controls.count = value.to_string(),
                    "stdin" => {
                        let field = value.replace('-', "_");
                        if !field.is_empty() {
                            out.controls.stdin_field = Some(field);
                        }
                    }
                    "reason" => out.controls.reason = value.to_string(),
                    _ => {}
                }
                continue;
            }
        }
        if let Some(rest) = arg.strip_prefix("--") {
            if !spec.fields {
                return Err(bad_flag(arg, spec.flags));
            }
            let Some((name, value)) = rest.split_once('=') else {
                return Err(bad_flag(arg, spec.flags));
            };
            if name.is_empty()
                || !name.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                })
            {
                return Err(bad_flag(arg, spec.flags));
            }
            let (act, name) = if name == "unset" {
                if value.is_empty() {
                    return Err(bad_flag(arg, spec.flags));
                }
                (Act::Unset, value)
            } else if let Some(field) = name.strip_prefix("add-") {
                // the shell strips the prefix only when a field follows; --add-=x is a set
                // action on the field named add-
                if field.is_empty() {
                    (Act::Set, name)
                } else {
                    (Act::Add, field)
                }
            } else if let Some(field) = name.strip_prefix("remove-") {
                if field.is_empty() {
                    (Act::Set, name)
                } else {
                    (Act::Remove, field)
                }
            } else {
                (Act::Set, name)
            };
            let mut field = name.replace('-', "_");
            for (from, to) in spec.aliases {
                if field == *from {
                    field = (*to).to_string();
                }
            }
            out.actions.push(Action {
                kind: act,
                field: field.into_bytes(),
                value: if act == Act::Unset {
                    Vec::new()
                } else {
                    value.as_bytes().to_vec()
                },
            });
            continue;
        }
        out.positionals.push(arg.clone());
    }
    Ok(out)
}

/// The control an argument names, and its value (empty for the flags without one).
fn control_name(arg: &str) -> Option<(&'static str, &str)> {
    if let Some(value) = arg.strip_prefix("--after=") {
        return Some(("after", value));
    }
    if arg == "--first" {
        return Some(("first", ""));
    }
    if arg == "--remove" {
        return Some(("remove", ""));
    }
    if let Some(value) = arg.strip_prefix("--id=") {
        return Some(("id", value));
    }
    if arg == "--dry-run" {
        return Some(("dry-run", ""));
    }
    if arg == "--replace" {
        return Some(("replace", ""));
    }
    if let Some(value) = arg.strip_prefix("--kind=") {
        return Some(("kind", value));
    }
    if let Some(value) = arg.strip_prefix("--old=") {
        return Some(("old", value));
    }
    if let Some(value) = arg.strip_prefix("--new=") {
        return Some(("new", value));
    }
    if let Some(value) = arg.strip_prefix("--count=") {
        return Some(("count", value));
    }
    if let Some(value) = arg.strip_prefix("--stdin=") {
        return Some(("stdin", value));
    }
    if let Some(value) = arg.strip_prefix("--reason=") {
        return Some(("reason", value));
    }
    None
}

fn bad_flag(arg: &str, flags: &str) -> String {
    format!("unknown option: {arg} (flags: {flags}) (ERR_INVALID_ARGUMENT)")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Spec<'static> {
        Spec {
            controls: &["after", "first", "remove", "id", "stdin", "dry-run"],
            fields: true,
            flags: "--id= --after= --first",
            aliases: &[("source", "sources")],
        }
    }

    #[test]
    fn controls_actions_and_positionals_split_as_the_shell_read_them() {
        let args = vec![
            "repo".to_string(),
            "slug".to_string(),
            "block".to_string(),
            "--first".to_string(),
            "--add-source=x/**".to_string(),
            "--unset=note".to_string(),
            "--severity=high".to_string(),
        ];
        let parsed = parse(&args, &spec()).expect("parse");
        assert_eq!(parsed.positionals, vec!["repo", "slug", "block"]);
        assert!(parsed.controls.first);
        assert_eq!(parsed.actions.len(), 3);
        assert_eq!(parsed.actions[0].kind, Act::Add);
        assert_eq!(parsed.actions[0].field, b"sources");
        assert_eq!(parsed.actions[1].kind, Act::Unset);
        assert_eq!(parsed.actions[2].kind, Act::Set);
        assert_eq!(parsed.actions[2].field, b"severity");
    }

    #[test]
    fn a_control_the_verb_does_not_take_reads_as_a_field_action() {
        let args = vec!["--kind=runtime".to_string()];
        let parsed = parse(&args, &spec()).expect("parse");
        assert!(parsed.controls.kind.is_empty());
        assert_eq!(parsed.actions[0].field, b"kind");
    }

    #[test]
    fn a_flag_on_a_fieldless_verb_and_a_malformed_flag_refuse() {
        let args = vec!["--severity=high".to_string()];
        let err = parse(
            &args,
            &Spec {
                controls: &[],
                fields: false,
                flags: "--dry-run",
                aliases: &[],
            },
        )
        .expect_err("flag");
        assert_eq!(
            err,
            "unknown option: --severity=high (flags: --dry-run) (ERR_INVALID_ARGUMENT)"
        );
        let args = vec!["--severity".to_string()];
        assert!(parse(&args, &spec()).is_err());
    }

    #[test]
    fn a_stdin_field_reads_dashes_as_underscores_and_an_empty_one_is_no_control() {
        let args = vec!["--stdin=data-flow".to_string()];
        let parsed = parse(&args, &spec()).expect("parse");
        assert_eq!(parsed.controls.stdin_field, Some("data_flow".to_string()));
        let args = vec!["--stdin=".to_string()];
        let parsed = parse(&args, &spec()).expect("parse");
        assert_eq!(parsed.controls.stdin_field, None);
    }

    #[test]
    fn the_empty_control_forms_read_as_the_shell_parses_them() {
        let args = vec!["--unset=".to_string()];
        assert_eq!(
            parse(&args, &spec()).expect_err("empty unset"),
            "unknown option: --unset= (flags: --id= --after= --first) (ERR_INVALID_ARGUMENT)"
        );
        for (given, field) in [("--add-=x", &b"add_"[..]), ("--remove-=x", &b"remove_"[..])] {
            let parsed = parse(&[given.to_string()], &spec()).expect("set");
            assert_eq!(parsed.actions[0].kind, Act::Set);
            assert_eq!(parsed.actions[0].field, field);
        }
    }
}
