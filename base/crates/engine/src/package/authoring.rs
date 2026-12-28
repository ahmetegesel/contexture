//! ctx extension new and check: the authoring verbs of the extension group, answered before
//! discovery. new writes one embedded skeleton under the caller's working folder; check runs the
//! conformance checks over an extension source folder in check.rs.

use ctx_storage::flags::{value, Flag, Item, Reader};
use ctx_storage::sys::{dirname, lstat, mkdir_p, path_of, q, remove_tree, shell_pwd};

use super::install;
use crate::discovery;
use crate::stream::Output;

mod check;
pub use check::check;

const USAGE_NEW: &[u8] =
    b"extension new: usage: ctx extension new <name> [--lang=none|sh|python|go]";
const NAME_RULE: &[u8] = b"a module name is lowercase letters, digits, dot, underscore, and hyphen, starting with a letter or digit";

/// One file of a skeleton: its path under the new extension folder and its embedded text, both
/// carrying the @@NAME@@, @@SLUG@@, and @@CONTAINER@@ tokens.
struct Template {
    path: &'static str,
    body: &'static str,
    exec: bool,
}

const NONE: &[Template] = &[
    Template {
        path: "manifest",
        body: include_str!("../extension_templates/none/manifest"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/laws/@@NAME@@",
        body: include_str!("../extension_templates/none/laws"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/rhythms/@@SLUG@@-flow.md",
        body: include_str!("../extension_templates/none/rhythm"),
        exec: false,
    },
    Template {
        path: "containers/@@CONTAINER@@",
        body: include_str!("../extension_templates/none/container"),
        exec: false,
    },
];

const SH: &[Template] = &[
    Template {
        path: "manifest",
        body: include_str!("../extension_templates/sh/manifest"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/module",
        body: include_str!("../extension_templates/sh/module"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/laws",
        body: include_str!("../extension_templates/shared/laws"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/data",
        body: include_str!("../extension_templates/shared/data"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/declarations/greeting",
        body: include_str!("../extension_templates/shared/declaration"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/help/hello",
        body: include_str!("../extension_templates/shared/help"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/scripts/hello",
        body: include_str!("../extension_templates/sh/script"),
        exec: true,
    },
];

const PYTHON: &[Template] = &[
    Template {
        path: "manifest",
        body: include_str!("../extension_templates/python/manifest"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/module",
        body: include_str!("../extension_templates/python/module"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/laws",
        body: include_str!("../extension_templates/shared/laws"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/data",
        body: include_str!("../extension_templates/shared/data"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/declarations/greeting",
        body: include_str!("../extension_templates/shared/declaration"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/help/hello",
        body: include_str!("../extension_templates/shared/help"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/scripts/hello.py",
        body: include_str!("../extension_templates/python/script"),
        exec: true,
    },
];

const GO: &[Template] = &[
    Template {
        path: "manifest",
        body: include_str!("../extension_templates/go/manifest"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/module",
        body: include_str!("../extension_templates/go/module"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/laws",
        body: include_str!("../extension_templates/shared/laws"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/data",
        body: include_str!("../extension_templates/shared/data"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/declarations/greeting",
        body: include_str!("../extension_templates/shared/declaration"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/help/hello",
        body: include_str!("../extension_templates/shared/help"),
        exec: false,
    },
    Template {
        path: ".contexture/extensions/modules/@@NAME@@/main.go",
        body: include_str!("../extension_templates/go/main.go"),
        exec: false,
    },
];

fn templates(lang: &[u8]) -> Option<&'static [Template]> {
    if lang == b"none" {
        Some(NONE)
    } else if lang == b"sh" {
        Some(SH)
    } else if lang == b"python" {
        Some(PYTHON)
    } else if lang == b"go" {
        Some(GO)
    } else {
        None
    }
}

fn refuse(rc: i32, text: &[u8], sink: &mut Output) -> i32 {
    sink.err(&q(&[b"ctx: ", text, b"\n"]));
    rc
}

/// Every occurrence of the token replaced: the embedded templates carry no other use of it.
fn fill(body: &[u8], token: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut i = 0;
    while i < body.len() {
        if body[i..].starts_with(token) {
            out.extend_from_slice(with);
            i += token.len();
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    out
}

/// The name with every byte outside the law-slug and rhythm-name set replaced: a name may hold a
/// dot, a slug may not.
fn slug_of(name: &[u8]) -> Vec<u8> {
    name.iter()
        .map(|&c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-' {
                c
            } else {
                b'-'
            }
        })
        .collect()
}

/// The name with every byte outside the container word rule replaced, and the store's reserved
/// name moved aside.
fn container_of(name: &[u8]) -> Vec<u8> {
    let c: Vec<u8> = name
        .iter()
        .map(|&b| {
            if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-' {
                b
            } else {
                b'_'
            }
        })
        .collect();
    if c == b"containers" {
        q(&[&c, b"-data"])
    } else {
        c
    }
}

fn place(full: &[u8], body: &[u8]) -> bool {
    let dir = dirname(full);
    (dir.is_empty() || mkdir_p(&dir)) && std::fs::write(path_of(full), body).is_ok()
}

pub fn new(args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[value(b"lang")];
    let mut name: Option<Vec<u8>> = None;
    let mut lang = b"none".to_vec();
    let mut r = Reader::new(FLAGS, args);
    while let Some(item) = r.next_item() {
        match item {
            Ok(Item::Word(w)) if name.is_none() => name = Some(w.to_vec()),
            Ok(Item::Flag {
                name: b"lang",
                value: Some(v),
                ..
            }) => lang = v.to_vec(),
            Ok(_) => return refuse(1, USAGE_NEW, sink),
            Err(tok) => {
                return refuse(
                    1,
                    &q(&[
                        b"extension new: unexpected argument '",
                        tok,
                        b"' (ctx extension new <name> [--lang=none|sh|python|go])",
                    ]),
                    sink,
                )
            }
        }
    }
    let Some(name) = name else {
        return refuse(1, USAGE_NEW, sink);
    };
    if !discovery::name_ok(&name) {
        return refuse(
            1,
            &q(&[
                b"extension new: malformed name '",
                &name,
                b"' (",
                NAME_RULE,
                b")",
            ]),
            sink,
        );
    }
    let Some(files) = templates(&lang) else {
        return refuse(
            1,
            &q(&[
                b"extension new: unknown language '",
                &lang,
                b"' (none, sh, python, or go)",
            ]),
            sink,
        );
    };
    let pwd = shell_pwd();
    if pwd.is_empty() {
        return refuse(2, b"extension new: cannot read the working folder", sink);
    }
    let dest = q(&[&pwd, b"/", &name]);
    if lstat(&dest).is_some() {
        return refuse(
            1,
            &q(&[
                b"extension new: ./",
                &name,
                b" already exists; name a new folder",
            ]),
            sink,
        );
    }
    let slug = slug_of(&name);
    let container = container_of(&name);
    for f in files {
        let rel = fill(f.path.as_bytes(), b"@@NAME@@", &name);
        let rel = fill(&rel, b"@@SLUG@@", &slug);
        let rel = fill(&rel, b"@@CONTAINER@@", &container);
        let body = fill(f.body.as_bytes(), b"@@NAME@@", &name);
        let body = fill(&body, b"@@SLUG@@", &slug);
        let body = fill(&body, b"@@CONTAINER@@", &container);
        let full = q(&[&dest, b"/", &rel]);
        if !place(&full, &body) {
            let _ = remove_tree(&dest);
            return refuse(
                2,
                &q(&[b"extension new: cannot write ./", &name, b"/", &rel]),
                sink,
            );
        }
        if f.exec {
            install::executable(&full);
        }
    }
    let mut o = q(&[
        b"extension new: created ./",
        &name,
        b" (",
        &lang,
        b"), ",
        files.len().to_string().as_bytes(),
        b" files\n",
    ]);
    o.extend_from_slice(&q(&[
        b"extension new: next: ctx extension check ./",
        &name,
        b"\n",
    ]));
    super::answer(&o, sink)
}
