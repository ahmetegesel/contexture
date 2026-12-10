//! The hook telling: for one point after the landing, one child `ctx _hooks <point>` with the
//! point's pairs as `<NAME> <value>` arguments, started from the workspace root with stdin null
//! and stdout and stderr inherited, as today's write verb started it. Told is the child's
//! success; the rule over a point that was not told is the app's.

use std::process::{Command, Stdio};

use ctx_core::contract::{HookOutcome, HookTell};
use ctx_storage::sys::path_of;

/// Tell every point the plan names, one child each, in the plan's order.
pub fn tell(bin: &[u8], root: &[u8], tells: &[HookTell]) -> Vec<HookOutcome> {
    tells
        .iter()
        .map(|t| HookOutcome {
            point: t.point,
            told: tell_one(bin, root, t),
        })
        .collect()
}

/// One point's child: today's argument and folder, the caller's environment and streams, its
/// exit the fact.
fn tell_one(bin: &[u8], root: &[u8], t: &HookTell) -> bool {
    let mut c = Command::new(path_of(bin));
    ctx_storage::entry::child(&mut c);
    c.arg("_hooks")
        .arg(String::from_utf8_lossy(t.point.name()).as_ref());
    for (k, v) in &t.pairs {
        c.arg(String::from_utf8_lossy(k).as_ref())
            .arg(String::from_utf8_lossy(v).as_ref());
    }
    matches!(
        c.current_dir(path_of(root)).stdin(Stdio::null()).status(),
        Ok(s) if s.success()
    )
}
