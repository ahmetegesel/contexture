//! The data door's own no-hook policy, held in process on every platform: a door run tells no
//! hook, and an installed task-landing hook writes no marker when a data-door write lands. The
//! hook module's program is this test binary itself, so no shell script or unix-only mode is used.

#![cfg(test)]

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ctx_core::contract::Landed;
use ctx_core::job::{Add, Caller, Job};
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_storage::sys::os_bytes;

const U: &str = "dp";
const HOOK_MODULE: &str = "zz-task-hook";
const MARKER: &str = "door-policy-task-landing-marker";

/// The door policy's no-hook rule: a run under `Loop::door` answers with an empty tells list even
/// when the plan landed and named a task-landing hook point.
#[test]
fn a_door_run_tells_no_hook() {
    let sb = support::root("door-policy-tells");
    support::ok(
        &sb,
        "session.create",
        U,
        &[],
        &[
            ("objective", "door policy unit"),
            ("attention", "door policy test"),
        ],
    );
    let store = Store::open(&os_bytes(sb.as_os_str()), b"unit");
    let job = Job::Add(Add {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        slug: b"t1".to_vec(),
        objective: Some(b"the objective".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    });
    match Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered { landing, tells, .. } => {
            assert_eq!(
                landing.writes,
                Landed::All,
                "the door write must land for the no-hook assertion to mean anything"
            );
            assert!(
                tells.is_empty(),
                "the data door's run told hooks: {tells:?}"
            );
        }
        other => panic!("expected the answered door run, got {other:?}"),
    }
}

/// The installed hook's absence proof: the task-landing hook module is installed in the drawer,
/// a data-door `task.add` lands, and the hook writes no marker. The positive control then tells
/// the same installed hook through the real `_hooks` runner and reads its marker, proving the
/// installation and the marker path work.
#[test]
fn an_installed_task_landing_hook_writes_no_marker_on_a_door_write() {
    let sb = support::root("door-policy-hook");
    support::ok(
        &sb,
        "session.create",
        U,
        &[],
        &[
            ("objective", "door policy hook unit"),
            ("attention", "door policy hook test"),
        ],
    );
    install_task_landing_hook(&sb);
    let marker = sb.join(MARKER);
    assert!(!marker.exists(), "the marker starts absent");

    let answer = support::ok(&sb, "task.add", U, &["t1"], &[("objective", "one")]);
    assert!(
        answer.contains("\"slug\":\"t1\""),
        "the data-door write must land: {answer}"
    );
    assert!(
        !marker.exists(),
        "the data door told the installed task-landing hook and wrote its marker"
    );

    // Positive control: the same installed hook told through the real runner writes the marker.
    let out = Command::new(ctx_entry())
        .arg("_hooks")
        .arg("task-landing")
        .arg("CTX_UNIT")
        .arg(U)
        .arg("CTX_ACT")
        .arg("add")
        .arg("CTX_SLUGS")
        .arg("t1")
        .current_dir(&sb)
        .output()
        .expect("the hook runner starts");
    assert!(
        out.status.success(),
        "the hook runner refused: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_to_string(&marker).expect("the hooked marker"),
        "task-landing dp add t1\n",
        "the installed hook writes the marker only when told"
    );
}

/// The hook program: when the ctx hook runner starts this test binary on the task-landing hook,
/// it writes the marker under the drawer root the runner names. A normal test run starts without
/// `CTX_HOOK_POINT` and writes nothing.
#[test]
fn door_policy_hook_program_writes_marker_only_when_told() {
    let Ok(point) = std::env::var("CTX_HOOK_POINT") else {
        return;
    };
    let Ok(root) = std::env::var("CTX_ROOT") else {
        return;
    };
    if point != "task-landing" {
        return;
    }
    let field = |name: &str| std::env::var(name).unwrap_or_default();
    let line = format!(
        "{} {} {} {}\n",
        point,
        field("CTX_UNIT"),
        field("CTX_ACT"),
        field("CTX_SLUGS")
    );
    fs::write(PathBuf::from(root).join(MARKER), line).expect("the hook marker");
}

fn install_task_landing_hook(root: &Path) {
    let dir = root.join(".contexture/modules").join(HOOK_MODULE);
    let hooks = dir.join("hooks");
    fs::create_dir_all(&hooks).expect("the hook module folder");
    let program = if cfg!(windows) {
        "hooks/10-marker.exe"
    } else {
        "hooks/10-marker"
    };
    let manifest = format!(
        "# summary: a task-landing hook for the door policy test\n# hook: task-landing {program} --exact door_policy_hook_program_writes_marker_only_when_told\n"
    );
    fs::write(dir.join("module"), manifest).expect("the hook module manifest");
    let dest = dir.join(program);
    let src = std::env::current_exe().expect("the test executable's path");
    if fs::hard_link(&src, &dest).is_err() {
        fs::copy(&src, &dest).expect("the hook program copy");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))
            .expect("the hook program mode");
    }
}

/// The workspace's built ctx under its dispatch name, from the resolver hard link support placed
/// beside the drawer: the same binary serves as the real `_hooks` runner.
fn ctx_entry() -> PathBuf {
    let resolver =
        PathBuf::from(std::env::var_os("CTX_STORE_RESOLVER").expect("support wired the resolver"));
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let dest = resolver.with_file_name(name);
    if dest.is_file() {
        return dest;
    }
    if fs::hard_link(&resolver, &dest).is_err() {
        fs::copy(&resolver, &dest).expect("the ctx entry copy");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dest, fs::Permissions::from_mode(0o755)).expect("the ctx entry mode");
    }
    dest
}
