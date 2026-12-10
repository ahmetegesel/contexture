//! ctx unit diagnose: the workspace configuration, the resolved storage driver and its
//! descriptor, the storage backend health, the ACTIVE unit count, and with --leftovers what the
//! record's storage holds beyond its documents.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

use ctx_record::views::{self, Inputs};
use ctx_storage::sys::{path_of, placed, searchable};

use crate::inputs::ConfigText;

use super::wire::{self, cat, line};

/// The resolver's path under the drawer, or in the base mirror.
fn resolver(root: &[u8]) -> Option<Vec<u8>> {
    [
        placed(&cat(&[
            root,
            b"/.contexture/storage/scripts/driver-resolver",
        ])),
        placed(&cat(&[
            root,
            b"/base/.contexture/storage/scripts/driver-resolver",
        ])),
    ]
    .into_iter()
    .find(|p| searchable(p))
}

/// One resolver command from the workspace root: its rc, stdout, and stderr.
fn call(root: &[u8], prog: &[u8], args: &[&[u8]]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut c = Command::new(path_of(prog));
    for a in args {
        c.arg(path_of(a));
    }
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env_remove("CTX_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    ctx_storage::entry::child(&mut c);
    match c.output() {
        Ok(o) => (o.status.code().unwrap_or(2), o.stdout, o.stderr),
        Err(e) => (
            2,
            Vec::new(),
            cat(&[b"resolve: error: ", e.to_string().as_bytes(), b"\n"]),
        ),
    }
}

/// The first stderr line's message, the shell's `sub(/^[^ ]*: error: /, "")`.
fn first_msg(b: &[u8]) -> Vec<u8> {
    let l = b.split(|&c| c == b'\n').next().unwrap_or_default();
    match l.iter().position(|&c| c == b' ') {
        Some(p) if l[p + 1..].starts_with(b"error: ") => l[p + 8..].to_vec(),
        _ => l.to_vec(),
    }
}

/// One JSON string in the contract form: backslash, quote, tab, carriage return, newline.
fn jstr(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len() + 2);
    o.push(b'"');
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            b'\n' => o.extend_from_slice(b"\\n"),
            c => o.push(c),
        }
    }
    o.push(b'"');
    o
}

fn strip_nl(mut v: Vec<u8>) -> Vec<u8> {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}

/// vb_cleanup: the held warnings, one line each, unique in the order they were held.
fn relay(err: &[u8]) {
    let mut seen: Vec<&[u8]> = Vec::new();
    let mut out = Vec::new();
    for l in err.split(|&c| c == b'\n') {
        if l.is_empty() || seen.contains(&l) {
            continue;
        }
        seen.push(l);
        out.extend_from_slice(&cat(&[l, b"\n"]));
    }
    let _ = std::io::stderr().write_all(&out);
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let mut json = false;
    let mut leftovers = false;
    for a in args {
        match a.as_slice() {
            b"--json" => json = true,
            b"--leftovers" => leftovers = true,
            _ => {
                line(&cat(&[b"ctx unit diagnose: unrecognized option: ", a]));
                return 1;
            }
        }
    }
    let Some(rsv) = resolver(root) else {
        line(b"ctx unit diagnose: driver-resolver not found at ");
        return 2;
    };
    let root = root.to_vec();
    let mut held = Vec::new();

    // 1. Config status, over the configuration the command's edge read
    let mut config_status: &[u8] = b"absent";
    let mut config_driver = Vec::new();
    if !matches!(&inputs.config.text, ConfigText::Absent) {
        config_status = b"present";
        for key in [&b"storage.driver"[..], b"session.storage.driver"] {
            if let Ok(Some(v)) = crate::config::assembly::config_get(&inputs.config.text, key) {
                config_driver = v;
                break;
            }
        }
    }

    // 2. Driver resolution
    let env_driver = &inputs.storage_driver;
    let (driver_name, driver_source): (Vec<u8>, &[u8]) = if !env_driver.is_empty() {
        (env_driver.to_vec(), b"environment (CTX_STORAGE_DRIVER)")
    } else if !config_driver.is_empty() {
        (config_driver.clone(), b"config")
    } else {
        (b"posix".to_vec(), b"default (posix)")
    };

    // 3. The descriptor: the resolver's capability handshake
    let (drc, desc_out, desc_err) = call(&root, &rsv, &[b"capability"]);
    let driver_ok = drc == 0;
    // the shell read the handshake through $(cat), which strips the trailing newlines
    let driver_err = if driver_ok {
        Vec::new()
    } else {
        strip_nl(cat(&[&desc_err, &desc_out]))
    };

    // 4. Storage health and the ACTIVE count
    let (hrc, hout, herr) = call(&root, &rsv, &[b"storage.health", b"unit"]);
    let (health_status, health_detail, health_store): (Vec<u8>, Vec<u8>, Vec<u8>) = if hrc == 0 {
        held.extend_from_slice(&herr);
        let flat = ctx_storage::json::flatten(&hout).unwrap_or_default();
        let f = views::Flat::new(&flat);
        (f.field(b"health"), f.field(b"detail"), f.field(b"store"))
    } else {
        (
            b"error".to_vec(),
            b"the storage driver did not report its health".to_vec(),
            b"absent".to_vec(),
        )
    };
    let list = wire::call(&root, b"session.list", b"", &[], HashMap::new());
    let (active_count, active_err): (Option<i64>, Vec<u8>) = if list.rc == 0 {
        held.extend_from_slice(&list.err);
        (
            Some(
                list.out
                    .windows(17)
                    .filter(|w| *w == b"\"status\":\"ACTIVE\"")
                    .count() as i64,
            ),
            Vec::new(),
        )
    } else {
        let e = first_msg(&list.err);
        (
            None,
            if e.is_empty() {
                b"the record's listing did not answer".to_vec()
            } else {
                e
            },
        )
    };

    // 5. --leftovers
    let (mut lo_ans, mut lo_err, mut lo_text) = (Vec::new(), Vec::new(), Vec::new());
    if leftovers {
        let (lrc, lout, lerr) = call(&root, &rsv, &[b"storage.leftovers", b"unit"]);
        if lrc == 0 {
            lo_text =
                views::leftovers_summary(&ctx_storage::json::flatten(&lout).unwrap_or_default());
            // the shell read the probe answer through $(cat), which strips its trailing newlines
            lo_ans = strip_nl(lout);
        } else {
            let e = first_msg(&lerr);
            lo_err = if e.is_empty() {
                b"the storage layer did not answer the leftovers probe".to_vec()
            } else {
                e
            };
        }
    }

    if json {
        let mut o = cat(&[
            b"{\"workspace_root\":",
            &jstr(&root),
            b",\"config\":{\"status\":",
            &jstr(config_status),
            b",\"driver\":",
            &jstr(if config_driver.is_empty() {
                b"none"
            } else {
                &config_driver
            }),
            b"},\"driver\":{\"name\":",
            &jstr(&driver_name),
            b",\"source\":",
            &jstr(driver_source),
            b",\"status\":",
            &jstr(if driver_ok { b"ok" } else { b"error" }),
            b",\"descriptor\":",
        ]);
        if driver_ok {
            o.extend_from_slice(&strip_nl(desc_out));
        } else {
            o.extend_from_slice(b"null");
        }
        o.extend_from_slice(&cat(&[
            b"},\"storage\":{\"health\":",
            &jstr(&health_status),
            b",\"detail\":",
            &jstr(&health_detail),
            b",\"store\":",
            &jstr(&health_store),
            b",\"active_units\":",
        ]));
        match active_count {
            Some(n) => o.extend_from_slice(n.to_string().as_bytes()),
            None => o.extend_from_slice(b"null"),
        }
        if leftovers {
            o.extend_from_slice(b",\"leftovers\":");
            if lo_ans.is_empty() {
                o.extend_from_slice(b"null");
            } else {
                o.extend_from_slice(&lo_ans);
            }
        }
        o.extend_from_slice(b"}}\n");
        wire::out(&o);
        relay(&held);
        return 0;
    }

    let mut o = Vec::new();
    o.extend_from_slice(b"ctx unit: storage and configuration diagnostics\n");
    o.extend_from_slice(&cat(&[b"  workspace root:  ", &root, b"\n"]));
    o.extend_from_slice(&cat(&[b"  configuration:   ", config_status]));
    if config_driver.is_empty() {
        o.extend_from_slice(b"\n");
    } else {
        o.extend_from_slice(&cat(&[b" (storage.driver = ", &config_driver, b")\n"]));
    }
    o.extend_from_slice(&cat(&[
        b"  storage driver:  ",
        &driver_name,
        b" (source: ",
        driver_source,
        b")\n",
    ]));
    if driver_ok {
        o.extend_from_slice(b"  driver status:   ok\n");
        let (mrc, mout, _) = call(&root, &rsv, &[b"modes"]);
        let modes = if mrc == 0 {
            let names: Vec<Vec<u8>> = mout
                .split(|&c| c == b'\n')
                .filter(|l| !l.is_empty())
                .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
                .filter(|n| !n.is_empty())
                .collect();
            let refs: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
            refs.join(&b", "[..])
        } else {
            Vec::new()
        };
        let flat = ctx_storage::json::flatten(&desc_out).unwrap_or_default();
        match views::render(
            &flat,
            &Inputs {
                view: b"diagnose".to_vec(),
                modes,
                ..Inputs::default()
            },
        ) {
            Ok(r) => o.extend_from_slice(&r.out),
            Err(_) => return 1,
        }
    } else {
        o.extend_from_slice(&cat(&[b"  driver status:   error (", &driver_err, b")\n"]));
    }
    o.extend_from_slice(&cat(&[
        b"  storage health:  ",
        &health_status,
        b" (",
        &health_detail,
        b")\n",
    ]));
    match active_count {
        Some(n) => o.extend_from_slice(&cat(&[
            b"  active units:    ",
            n.to_string().as_bytes(),
            b"\n",
        ])),
        None => o.extend_from_slice(&cat(&[
            b"  active units:    unknown (",
            &active_err,
            b")\n",
        ])),
    }
    if leftovers {
        if lo_ans.is_empty() {
            o.extend_from_slice(&cat(&[b"  leftovers:       unknown (", &lo_err, b")\n"]));
        } else {
            o.extend_from_slice(b"  leftovers:\n");
            for l in lo_text.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
                o.extend_from_slice(&cat(&[b"    ", l, b"\n"]));
            }
        }
    }
    wire::out(&o);
    relay(&held);
    0
}
