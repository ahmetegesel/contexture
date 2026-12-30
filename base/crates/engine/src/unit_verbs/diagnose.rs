//! ctx unit diagnose: the workspace configuration, the resolved storage driver and its
//! descriptor, the storage backend health, the ACTIVE unit count, and with --leftovers what the
//! record's storage holds beyond its records. The app reads the edge and makes the bytes; the
//! core decides the resolver's questions and the listing, and the loop answers them as today.

use ctx_core::contract::{ActiveCount, Answer, DriverSource};
use ctx_core::job::{Caller, Diagnose, Job};
use ctx_storage::sys::{placed, searchable};

use crate::inputs::ConfigText;
use crate::stream::Output;
use crate::views::{self, Inputs};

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
fn relay(err: &[u8], sink: &mut Output) {
    let mut seen: Vec<&[u8]> = Vec::new();
    let mut out = Vec::new();
    for l in err.split(|&c| c == b'\n') {
        if l.is_empty() || seen.contains(&l) {
            continue;
        }
        seen.push(l);
        out.extend_from_slice(&cat(&[l, b"\n"]));
    }
    sink.err(&out);
}

/// The mode registry's names, one comma-separated list.
fn mode_names(registry: &[u8]) -> Vec<u8> {
    let names: Vec<Vec<u8>> = registry
        .split(|&c| c == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
        .filter(|n| !n.is_empty())
        .collect();
    let refs: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
    refs.join(&b", "[..])
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let mut json = false;
    let mut leftovers = false;
    for a in args {
        match a.as_slice() {
            b"--json" => json = true,
            b"--leftovers" => leftovers = true,
            _ => {
                line(
                    &cat(&[b"ctx unit diagnose: unrecognized option: ", a]),
                    sink,
                );
                return 1;
            }
        }
    }
    let Some(_rsv) = resolver(root) else {
        line(b"ctx unit diagnose: driver-resolver not found at ", sink);
        return 2;
    };

    // 1. Config status, over the configuration the command's edge read
    let mut config_present = false;
    let mut config_driver = Vec::new();
    if !matches!(&inputs.config.text, ConfigText::Absent) {
        config_present = true;
        for key in [&b"storage.driver"[..], b"session.storage.driver"] {
            if let Ok(Some(v)) = crate::config::assembly::config_get(&inputs.config.text, key) {
                config_driver = v;
                break;
            }
        }
    }
    let env_driver = if inputs.storage_driver.is_empty() {
        None
    } else {
        Some(inputs.storage_driver.clone())
    };
    let config_value = if config_driver.is_empty() {
        None
    } else {
        Some(config_driver.clone())
    };
    let job = Job::Diagnose(Diagnose {
        caller: Caller::default(),
        config_present,
        config_driver: config_value,
        env_driver,
        leftovers,
        json,
        record: super::records_wire::record_world(inputs),
    });
    let (answer, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => (*answer, notice),
        wire::Ran::Refused(r) => return wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    let Answer::Diagnosed {
        config_present: present,
        config_driver: driver,
        driver_name,
        driver_source,
        descriptor,
        health,
        active,
        modes,
        leftovers: leftover_answer,
    } = answer
    else {
        return 2;
    };

    // 2. Driver resolution
    let driver_source: &[u8] = match driver_source {
        DriverSource::Environment => b"environment (CTX_STORAGE_DRIVER)",
        DriverSource::Config => b"config",
        DriverSource::Default => b"default (posix)",
    };

    // 3. The descriptor: the resolver's capability handshake
    let driver_ok = descriptor.code == 0;
    let driver_err = if driver_ok {
        Vec::new()
    } else {
        strip_nl(cat(&[&descriptor.err, &descriptor.out]))
    };

    // 4. Storage health and the ACTIVE count
    let (health_status, health_detail, health_store): (Vec<u8>, Vec<u8>, Vec<u8>) =
        if health.code == 0 {
            let flat = ctx_storage::json::flatten(&health.out).unwrap_or_default();
            let f = views::Flat::new(&flat);
            (f.field(b"health"), f.field(b"detail"), f.field(b"store"))
        } else {
            (
                b"error".to_vec(),
                b"the storage driver did not report its health".to_vec(),
                b"absent".to_vec(),
            )
        };
    let (active_count, active_err): (Option<i64>, Vec<u8>) = match active {
        ActiveCount::Count(n) => (Some(n as i64), Vec::new()),
        ActiveCount::Unread(line) => {
            let e = first_msg(&line);
            (
                None,
                if e.is_empty() {
                    b"the record's listing did not answer".to_vec()
                } else {
                    e
                },
            )
        }
    };

    // 5. --leftovers
    let (mut lo_ans, mut lo_err, mut lo_text) = (Vec::new(), Vec::new(), Vec::new());
    if leftovers {
        if let Some(l) = leftover_answer {
            if l.code == 0 {
                match super::migrate::merged_unit_leftovers_raw(inputs, &l.out) {
                    Ok((flat, count, bytes)) => {
                        lo_text = views::leftovers_summary(&flat);
                        // the shell read the probe answer through $(cat), which strips its trailing newlines
                        lo_ans = views::with_record_leftovers_json(
                            &strip_nl(l.out.clone()),
                            count,
                            bytes,
                        );
                    }
                    Err(()) => {
                        lo_err =
                            b"the records of no declared container could not be listed".to_vec();
                    }
                }
            } else {
                let e = first_msg(&l.err);
                lo_err = if e.is_empty() {
                    b"the storage layer did not answer the leftovers probe".to_vec()
                } else {
                    e
                };
            }
        }
    }

    // the human form names the driver's mode registry; the JSON form never asks it
    let modes = modes.map(|m| mode_names(&m)).unwrap_or_default();

    // the held warnings, then the storage's notice, one relay at the end as today
    let mut held = Vec::new();
    if health.code == 0 {
        held.extend_from_slice(&health.err);
    }
    held.extend_from_slice(&wire::warning(notice));

    let config_status: &[u8] = if present { b"present" } else { b"absent" };
    let config_driver = driver.unwrap_or_default();

    if json {
        let mut o = cat(&[
            b"{\"workspace_root\":",
            &jstr(root),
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
            o.extend_from_slice(&strip_nl(descriptor.out));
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
        wire::out(&o, sink);
        relay(&held, sink);
        return 0;
    }

    let mut o = Vec::new();
    o.extend_from_slice(b"ctx unit: storage and configuration diagnostics\n");
    o.extend_from_slice(&cat(&[b"  workspace root:  ", root, b"\n"]));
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
        let flat = ctx_storage::json::flatten(&descriptor.out).unwrap_or_default();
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
    wire::out(&o, sink);
    relay(&held, sink);
    0
}
