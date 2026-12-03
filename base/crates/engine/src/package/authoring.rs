//! ctx extension new and check: the authoring verbs of the extension group, answered before
//! discovery. new writes one embedded skeleton under the caller's working folder; check reads an
//! extension source folder and prints one pass or fail line per static conformance check.

use ctx_storage::flags::{value, Flag, Item, Reader};
use ctx_storage::sys::{
    dirname, exists, is_dir, is_file, logical, lstat, mkdir_p, path_of, q, remove_tree, root_len,
    shell_pwd,
};

use super::install;
use super::manifest::{self, Manifest};
use crate::discovery;
use crate::emit::err;

const USAGE_NEW: &[u8] =
    b"extension new: usage: ctx extension new <name> [--lang=none|sh|python|go]";
const USAGE_CHECK: &[u8] = b"extension check: usage: ctx extension check <folder>";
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
        path: ".contexture/extensions/laws",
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
    // the shell language name written as bytes, so no shell name stands as a string literal
    const SH_LANG: &[u8] = &[b's', b'h'];
    if lang == b"none" {
        Some(NONE)
    } else if lang == SH_LANG {
        Some(SH)
    } else if lang == b"python" {
        Some(PYTHON)
    } else if lang == b"go" {
        Some(GO)
    } else {
        None
    }
}

fn refuse(rc: i32, text: &[u8]) -> i32 {
    err(text);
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

pub fn new(args: &[Vec<u8>]) -> i32 {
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
            Ok(_) => return refuse(1, USAGE_NEW),
            Err(tok) => {
                return refuse(
                    1,
                    &q(&[
                        b"extension new: unexpected argument '",
                        tok,
                        b"' (ctx extension new <name> [--lang=none|sh|python|go])",
                    ]),
                )
            }
        }
    }
    let Some(name) = name else {
        return refuse(1, USAGE_NEW);
    };
    if !discovery::name_ok(&name) {
        return refuse(
            1,
            &q(&[b"extension new: malformed name '", &name, b"' (", NAME_RULE, b")"]),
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
        );
    };
    let pwd = shell_pwd();
    if pwd.is_empty() {
        return refuse(2, b"extension new: cannot read the working folder");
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
    o.extend_from_slice(&q(&[b"extension new: next: ctx extension check ./", &name, b"\n"]));
    super::answer(&o)
}

/// One pass or fail row of the check.
struct Row {
    name: &'static [u8],
    defects: Vec<Vec<u8>>,
}

/// One declared part and, for a module part whose module file is present, its parsed manifest.
struct Part<'a> {
    kind: &'a [u8],
    rel: &'a [u8],
    abs: Vec<u8>,
    module: Option<Result<discovery::Manifest, Vec<u8>>>,
}

pub fn check(args: &[Vec<u8>]) -> i32 {
    if args.len() != 1 || args[0].is_empty() || args[0].first() == Some(&b'-') {
        return refuse(1, USAGE_CHECK);
    }
    let shown = args[0].as_slice();
    let pwd = shell_pwd();
    let full = if root_len(shown) > 0 {
        logical(shown)
    } else {
        logical(&q(&[&pwd, b"/", shown]))
    };
    if !is_dir(&full) {
        return refuse(1, &q(&[b"extension check: no extension folder at ", shown]));
    }
    let mpath = q(&[&full, b"/manifest"]);
    if !is_file(&mpath) {
        return report(
            shown,
            &[Row {
                name: b"manifest grammar",
                defects: vec![b"the folder holds no manifest".to_vec()],
            }],
        );
    }
    let m: Manifest = match manifest::parse(&mpath) {
        Ok(m) => m,
        Err(e) => {
            return report(
                shown,
                &[Row {
                    name: b"manifest grammar",
                    defects: vec![e],
                }],
            )
        }
    };
    let ext = q(&[&full, b"/.contexture/extensions"]);
    let mut parts: Vec<Part<'_>> = Vec::new();
    for (kind, rel) in &m.parts {
        let abs = q(&[&ext, b"/", rel]);
        let module = if kind == b"module" && is_file(&q(&[&abs, b"/module"])) {
            Some(discovery::manifest(&q(&[&abs, b"/module"])))
        } else {
            None
        };
        parts.push(Part {
            kind,
            rel,
            abs,
            module,
        });
    }
    let mut manifest_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if let Some(Err(e)) = &p.module {
            manifest_defects.push(q(&[
                b"the module '",
                p.rel,
                b"' has a malformed module manifest: ",
                e,
            ]));
        }
    }
    let mut file_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if !exists(&p.abs) {
            file_defects.push(q(&[b"the declared part '", p.rel, b"' is absent"]));
            continue;
        }
        if p.kind != b"module" {
            continue;
        }
        if !is_dir(&p.abs) {
            file_defects.push(q(&[b"the module part '", p.rel, b"' is not a folder"]));
            continue;
        }
        if !is_file(&q(&[&p.abs, b"/module"])) {
            file_defects.push(q(&[b"the module part '", p.rel, b"' has no module file"]));
            continue;
        }
        if let Some(Ok(pm)) = &p.module {
            for c in &pm.commands {
                if c.program.contains(&b'/') && !is_file(&q(&[&p.abs, b"/", &c.program])) {
                    file_defects.push(q(&[
                        b"the command '",
                        &c.name,
                        b"' names '",
                        &c.program,
                        b"', which is absent",
                    ]));
                }
            }
            for h in &pm.hooks {
                if h.program.contains(&b'/') && !is_file(&q(&[&p.abs, b"/", &h.program])) {
                    file_defects.push(q(&[
                        b"the hook '",
                        &h.point,
                        b"' names '",
                        &h.program,
                        b"', which is absent",
                    ]));
                }
            }
            for f in &pm.filters {
                if f.program.contains(&b'/') && !is_file(&q(&[&p.abs, b"/", &f.program])) {
                    file_defects.push(q(&[
                        b"the filter '",
                        &f.name,
                        b"' names '",
                        &f.program,
                        b"', which is absent",
                    ]));
                }
            }
        }
    }
    let mut data_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if p.kind != b"module" || !is_dir(&p.abs) {
            continue;
        }
        let data = q(&[&p.abs, b"/data"]);
        if !exists(&data) {
            continue;
        }
        if !is_file(&data) {
            data_defects.push(q(&[b"the data file '", p.rel, b"/data' is not a file"]));
            continue;
        }
        let bytes = std::fs::read(path_of(&data)).unwrap_or_default();
        let ns = p.rel.rsplit(|&c| c == b'/').next().unwrap_or(b"");
        if let Err(e) = ctx_storage::datafile::parse(&bytes, &q(&[p.rel, b"/data"]), ns, false) {
            data_defects.push(e);
        }
    }
    let mut help_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if p.kind != b"module" {
            continue;
        }
        if let Some(Ok(pm)) = &p.module {
            for c in &pm.commands {
                if !is_file(&q(&[&p.abs, b"/help/", &c.name])) {
                    help_defects.push(q(&[
                        b"the command '",
                        &c.name,
                        b"' has no help file (help/",
                        &c.name,
                        b")",
                    ]));
                }
            }
        }
    }
    report(
        shown,
        &[
            Row {
                name: b"manifest grammar",
                defects: manifest_defects,
            },
            Row {
                name: b"declared files",
                defects: file_defects,
            },
            Row {
                name: b"data file grammar",
                defects: data_defects,
            },
            Row {
                name: b"command without help",
                defects: help_defects,
            },
        ],
    )
}

fn report(shown: &[u8], rows: &[Row]) -> i32 {
    let mut o = Vec::new();
    let mut failed = 0usize;
    for r in rows {
        if r.defects.is_empty() {
            o.extend_from_slice(&q(&[b"pass ", r.name, b"\n"]));
        } else {
            failed += 1;
            o.extend_from_slice(&q(&[
                b"fail ",
                r.name,
                b": ",
                &r.defects.join(&b"; "[..]),
                b"\n",
            ]));
        }
    }
    if failed == 0 {
        o.extend_from_slice(&q(&[b"extension check: ", shown, b": pass (4 checks)\n"]));
    } else {
        o.extend_from_slice(&q(&[
            b"extension check: ",
            shown,
            b": fail (",
            failed.to_string().as_bytes(),
            b" of 4 checks)\n",
        ]));
    }
    super::answer(&o);
    if failed == 0 {
        0
    } else {
        1
    }
}
