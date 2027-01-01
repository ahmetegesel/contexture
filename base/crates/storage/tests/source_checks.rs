//! Source checks over the file driver's call path: the process start token is a value handed in
//! from the shell edge, the sharing waits reach every write and lift helper, and no call path
//! reads own_start_token directly.

const LOCKDIR: &str = include_str!("../src/lockdir.rs");
const SYS: &str = include_str!("../src/sys.rs");
const POSIX_MOD: &str = include_str!("../src/posix/mod.rs");
const POSIX_CALL: &str = include_str!("../src/posix/call.rs");
const POSIX_WRITE: &str = include_str!("../src/posix/write.rs");
const POSIX_BATCH: &str = include_str!("../src/posix/batch.rs");
const POSIX_HELD: &str = include_str!("../src/posix/held.rs");
const POSIX_READ: &str = include_str!("../src/posix/read.rs");
const POSIX_SIGNAL: &str = include_str!("../src/posix/signal.rs");
const POSIX_SWEEP: &str = include_str!("../src/posix/sweep.rs");
const POSIX_UNDO: &str = include_str!("../src/posix/undo.rs");
const POSIX_WALK: &str = include_str!("../src/posix/walk.rs");
const REGISTRY: &str = include_str!("../src/registry.rs");
const STOP: &str = include_str!("../src/stop.rs");
const RESOLVER_MOD_SRC: &str = include_str!("../src/resolver/mod.rs");
const RESOLVER_CARD_SRC: &str = include_str!("../src/resolver/card.rs");
const RESOLVER_GATE_SRC: &str = include_str!("../src/resolver/gate.rs");
const RESOLVER_FREEZE_SRC: &str = include_str!("../src/resolver/freeze.rs");
const FRONT_SRC: &str = include_str!("../src/front.rs");
const ENGINE_INPUTS: &str = include_str!("../../engine/src/inputs.rs");
const RECORD_LIB: &str = include_str!("../../record/src/lib.rs");

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().unwrap_or(src)
}

fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
    let Some(i) = src.find(from) else {
        return "";
    };
    let rest = &src[i..];
    match rest.find(to) {
        Some(j) if j > 0 => &rest[..j],
        _ => rest,
    }
}

fn compact(src: &str) -> String {
    src.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn lockdir_call_path_takes_the_start_token_as_a_value() {
    let prod = production(LOCKDIR);
    let make = between(prod, "fn make(", "fn attempt(");
    let attempt = between(prod, "fn attempt(", "pub fn take(");
    let take_steps = between(prod, "pub fn take_steps(", "pub fn take_steps_owned(");
    let take_steps_owned = between(prod, "pub fn take_steps_owned(", "pub fn try_take(");
    let try_take = between(prod, "pub fn try_take(", "pub fn try_take_owned(");
    let try_take_owned = between(prod, "pub fn try_take_owned(", "pub fn release(");
    let release_steps = between(prod, "pub fn release_steps(", "#[cfg(test)]");
    for (name, body) in [
        ("make", make),
        ("attempt", attempt),
        ("take_steps", take_steps),
        ("take_steps_owned", take_steps_owned),
        ("try_take", try_take),
        ("try_take_owned", try_take_owned),
        ("release_steps", release_steps),
    ] {
        assert!(!body.is_empty(), "the {name} source slice is found");
        assert!(
            !body.contains("own_start_token"),
            "{name} reads own_start_token directly instead of the handed value"
        );
    }
    assert!(compact(make).contains("fnmake(lock:&[u8],pid:&[u8],start:Option<u64>)"));
    assert!(compact(attempt).contains(
        "fnattempt(lock:&[u8],pid:&[u8],start:Option<u64>,grace:usize,miss:&mutusize,own_pid:Option<&[u8]>,)"
    ));
    assert!(compact(attempt).contains("own_pid.is_some_and(|own|p.as_slice()==own)"));
    assert!(compact(take_steps).contains("take_steps_owned(lock,pid,start,wait,steps,None)"));
    assert!(compact(take_steps_owned).contains(
        "pubfntake_steps_owned(lock:&[u8],pid:&[u8],start:Option<u64>,wait:Duration,steps:LockSteps,own_pid:Option<&[u8]>,)"
    ));
    assert!(compact(try_take).contains("try_take_owned(lock,pid,start,None)"));
    assert!(compact(try_take_owned).contains(
        "pubfntry_take_owned(lock:&[u8],pid:&[u8],start:Option<u64>,own_pid:Option<&[u8]>)"
    ));
    let take_wrapper = between(prod, "pub fn take(", "pub fn take_steps(");
    assert!(
        !take_wrapper.is_empty(),
        "the take wrapper source slice is found"
    );
    assert!(compact(take_wrapper).contains("own_start_token()"));
    assert_eq!(
        prod.replace(take_wrapper, "")
            .matches("own_start_token")
            .count(),
        1,
        "only the sys import names own_start_token outside the take wrapper"
    );
}

#[test]
fn posix_call_path_hands_the_start_token_and_reads_it_only_at_the_edge() {
    let mod_prod = production(POSIX_MOD);
    assert_eq!(mod_prod.matches("own_start_token").count(), 1);
    let main_named = between(mod_prod, "pub fn main_named(", "call(c).rc");
    assert!(!main_named.is_empty());
    assert!(compact(main_named).contains("letstart_token=crate::sys::own_start_token();"));
    assert!(compact(main_named).contains("start_token,"));
    assert!(compact(production(POSIX_CALL)).contains("pubstart_token:Option<u64>,"));

    let write_prod = production(POSIX_WRITE);
    let recording = between(
        write_prod,
        "fn take_namespace_lock_recording(",
        "pub fn take_namespace_lock(",
    );
    let lock = between(write_prod, "pub fn lock(", "pub fn try_lock(");
    let try_lock = between(write_prod, "pub fn try_lock(", "pub fn unlock(");
    for (name, body) in [
        ("take_namespace_lock_recording", recording),
        ("lock", lock),
        ("try_lock", try_lock),
    ] {
        assert!(!body.is_empty(), "the {name} source slice is found");
        assert!(
            !body.contains("own_start_token"),
            "{name} reads own_start_token directly instead of the handed value"
        );
    }
    assert!(compact(recording)
        .contains("lock_step(crate::lockdir::take_steps(&lock,&pid,start,wait,steps))?;"));
    let lock_compact = compact(lock);
    assert!(lock_compact
        .contains("crate::registry::acquire(crate::registry::Floor::Driver,&lock,self.wait)"));
    assert!(lock_compact.contains("crate::lockdir::take_steps_owned("));
    assert!(lock_compact.contains("Some(&self.pid)"));
    assert!(lock_compact.contains("crate::resolver::freeze::recheck_passes(&gate)"));
    let acquire_at = lock.find("crate::registry::acquire(").unwrap_or(usize::MAX);
    let recheck_at = lock.find("recheck_passes(&gate)").unwrap_or(0);
    let disk_at = lock.find("take_steps_owned(").unwrap_or(0);
    assert!(
        acquire_at < recheck_at && recheck_at < disk_at,
        "the memory wait and freeze recheck come before the disk lock"
    );
    assert!(!lock_compact.contains("crate::lockdir::take_steps("));
    let try_lock_compact = compact(try_lock);
    assert!(try_lock_compact
        .contains("crate::registry::try_acquire(crate::registry::Floor::Driver,&lock)"));
    assert!(try_lock_compact.contains("crate::lockdir::try_take_owned("));
    assert!(try_lock_compact.contains("Some(&self.pid)"));
    let wrapper = between(write_prod, "pub fn take_namespace_lock(", "impl Drv");
    assert!(!wrapper.is_empty());
    assert!(compact(wrapper).contains("own_start_token()"));
    assert_eq!(write_prod.matches("own_start_token").count(), 1);

    for (name, src) in [
        ("batch.rs", POSIX_BATCH),
        ("held.rs", POSIX_HELD),
        ("read.rs", POSIX_READ),
        ("signal.rs", POSIX_SIGNAL),
        ("sweep.rs", POSIX_SWEEP),
        ("undo.rs", POSIX_UNDO),
        ("walk.rs", POSIX_WALK),
    ] {
        assert!(
            !production(src).contains("own_start_token"),
            "{name} names own_start_token in production code"
        );
    }
}

#[test]
fn write_lift_batch_commit_and_parse_pass_the_handed_sharing_waits() {
    let sys = compact(production(SYS));
    assert!(sys.contains("pubfnmove_entry_with(from:&[u8],to:&[u8],budget:std::time::Duration,cap:std::time::Duration,)->bool"));
    assert!(sys.contains("matchreplace_with(from,to,budget,cap)"));
    assert!(sys.contains("copy_tree(from,to)&&remove_tree_with(from,budget,cap)"));

    let write_prod = production(POSIX_WRITE);
    let lift = compact(between(write_prod, "pub fn lift(", "pub fn fallback_drop("));
    assert!(!lift.is_empty());
    assert!(lift.contains("letwaits=self.waits;"));
    assert!(lift
        .contains("crate::sys::move_entry_with(&from,&to,waits.sharing_budget,waits.sharing_cap)"));
    assert!(lift.contains("letmade=self.held.with(|_st|mkdir_p(&parent));"));
    assert!(!lift.contains("crate::sys::move_entry("));

    let batch = compact(production(POSIX_BATCH));
    for wrapper in [
        "crate::sys::move_entry(",
        "crate::sys::remove_file(",
        "crate::sys::replace(",
    ] {
        assert!(
            !batch.contains(wrapper),
            "the batch call path still calls the product wrapper {wrapper}"
        );
    }
    assert!(batch
        .contains("crate::sys::remove_file_with(&path,waits.sharing_budget,waits.sharing_cap)"));
    assert!(batch.contains(
        "crate::sys::move_entry_with(&s.src,&s.abs,waits.sharing_budget,waits.sharing_cap)"
    ));
    assert!(batch
        .contains("crate::sys::remove_file_with(&s.abs,waits.sharing_budget,waits.sharing_cap)"));
    assert!(batch.contains(
        "crate::sys::replace_with(&log,&q(&[stage,b\"/\",undo::DONE]),waits.sharing_budget,waits.sharing_cap,)"
    ));
}

#[test]
fn the_signal_drain_keeps_every_settled_cell_lock_across_the_exit_seam() {
    let held = production(POSIX_HELD);
    assert!(
        !held.contains("fn settle_cell("),
        "settle_cell is gone; the drain locks the cell and calls settle_state under the guard"
    );
    assert!(held.contains("pub(crate) fn settle_state("));
    assert!(held.contains("pub(crate) fn release_released("));

    let registry = production(REGISTRY);
    assert!(registry.contains("struct Drained<'a> {"));
    assert!(registry.contains("front: Vec<MutexGuard<'a, crate::front::Held>>,"));
    assert!(registry.contains("drivers: Vec<MutexGuard<'a, crate::posix::held::HeldState>>,"));
    assert!(registry.contains("released: Vec<crate::posix::held::Released>,"));
    assert!(registry
        .contains("fn drain_holds<'a>(holds: &'a [HoldSlot], state: &mut State) -> Drained<'a>"));
    assert!(!registry.contains("take_and_drain"));
    let drain_and_exit = between(
        registry,
        "pub fn drain_and_exit(",
        "/// The same drain with the exit handed in",
    );
    assert!(!drain_and_exit.is_empty());
    let drain_at = drain_and_exit
        .find("let _drained = drain_holds(&holds, &mut guard);")
        .unwrap_or(usize::MAX);
    let exit_at = drain_and_exit.find("exit(code)").unwrap_or(0);
    assert!(
        drain_at < exit_at,
        "drain_and_exit keeps Drained and the registry guard alive across the exit"
    );
    let seam = between(registry, "pub fn drain_and_exit_with(", "fn shell_drain(");
    assert!(!seam.is_empty());
    let exit_at = seam.find("exit(code);").unwrap_or(usize::MAX);
    let front_drop = seam.find("drop(front);").unwrap_or(0);
    let drivers_drop = seam.find("drop(drivers);").unwrap_or(0);
    let holds_drop = seam.find("drop(holds);").unwrap_or(0);
    let guard_drop = seam.find("drop(guard);").unwrap_or(0);
    let release_at = seam
        .find("crate::posix::held::release_released(r);")
        .unwrap_or(0);
    assert!(
        exit_at < front_drop
            && front_drop < drivers_drop
            && drivers_drop < holds_drop
            && holds_drop < guard_drop
            && guard_drop < release_at,
        "the returning seam releases front cells, driver cells, holds, the registry guard, then the memory registrations"
    );
    assert!(registry.contains("pub fn shell_on_signal_with(code: i32, exit: impl FnOnce(i32))"));
    let shell_seam = between(
        registry,
        "pub fn shell_on_signal_with(",
        "pub(crate) fn shell_on_signal(",
    );
    assert!(!shell_seam.is_empty());
    assert!(shell_seam.contains("shell_drain(code, |any, code|"));
    let shell = between(
        registry,
        "pub(crate) fn shell_on_signal(",
        "pub(crate) fn arm_shell_handler",
    );
    assert!(!shell.is_empty());
    assert!(shell.contains("crate::sys::exit_now(code)"));
    assert!(shell.contains("crate::sys::die_by(code - 128)"));
    assert_eq!(registry.matches("on_signals(").count(), 1);

    let front = production(FRONT_SRC);
    assert!(front.contains("pub(crate) fn held_cell(&self) -> Arc<Mutex<Held>>"));
    let gate = production(RESOLVER_GATE_SRC);
    for name in [
        "fn open_stage(",
        "pub(crate) fn clear_placeholder(",
        "fn kv_stage(",
        "pub fn kv_handoff(",
    ] {
        let body = between(gate, name, "\n    }");
        assert!(!body.is_empty(), "the {name} slice is found");
        assert!(
            body.contains("self.held_cell()"),
            "{name} takes the front cell handle"
        );
        assert!(
            body.contains("cell.lock()"),
            "{name} holds the front cell guard across its writes"
        );
    }
    let freeze = production(RESOLVER_FREEZE_SRC);
    assert!(freeze.contains("fn freeze_drain_inner<L, P>("));
    assert!(freeze.contains("pub fn freeze_drain<L, P>("));
    let wrapper = between(freeze, "pub fn freeze_drain<L, P>(", "const GRACE_POLLS");
    assert!(!wrapper.is_empty());
    assert!(wrapper.contains("freeze_drain_inner("));
    assert!(wrapper.contains("remove_tree(mark)"));
    let take = between(freeze, "pub fn move_take(", "fn move_drain(");
    assert!(!take.is_empty());
    assert!(take.contains("self.held_cell()"));
    assert!(take.contains("cell.lock()"));
    assert!(take.contains("remove_tree(&self.mark)"));
    let release = between(freeze, "pub fn move_release(", "pub fn move_state(");
    assert!(!release.is_empty());
    assert!(release.contains("self.held_cell()"));
    assert!(release.contains("remove_tree(&self.mark)"));
}

#[test]
fn registry_holds_the_poison_recovery_and_the_lists_without_a_panic_path() {
    let registry = production(REGISTRY);
    assert!(!registry.is_empty());
    for forbidden in [
        ".unwrap(",
        ".expect(",
        "panic!",
        "unreachable!",
        "todo!",
        "unimplemented!",
    ] {
        assert!(
            !registry.contains(forbidden),
            "registry.rs production code names {forbidden}"
        );
    }
    assert!(registry.contains("unwrap_or_else(|e| e.into_inner())"));
    assert!(registry.contains("wait_timeout"));
}

#[test]
fn batch_claims_stage_before_mkdir_and_the_guard_releases_the_lease_after_disk_unlock() {
    let batch = production(POSIX_BATCH);
    let stage_loop = between(batch, "let stage = {", "let mut headed = false;");
    assert!(
        !stage_loop.is_empty(),
        "the batch stage loop slice is found"
    );
    let claim_at = stage_loop
        .find("crate::registry::claim_batch(")
        .unwrap_or(usize::MAX);
    let mkdir_at = stage_loop.find("crate::sys::mkdir_private(").unwrap_or(0);
    assert!(
        claim_at < mkdir_at,
        "the batch claim is made before the stage folder is made"
    );
    assert!(
        stage_loop
            .matches("crate::registry::release_batch(&key)")
            .count()
            >= 2,
        "a failed candidate and a mkdir error release the claim"
    );
    let locked_stage = between(stage_loop, "d.held.with(|st|", "});");
    assert!(!locked_stage.is_empty(), "the locked stage slice is found");
    assert!(locked_stage.contains("crate::sys::mkdir_private(&s)"));
    assert!(locked_stage.contains("st.stage = Some(s.clone());"));
    assert!(locked_stage.contains("st.batch = Some(key.clone());"));

    let held = production(POSIX_HELD);
    let settle = between(held, "fn settle_state(", "/// The call's RAII guard");
    assert!(!settle.is_empty(), "the settle_state slice is found");
    let batch_at = settle.find("r.batch = st.batch.take()").unwrap_or(0);
    let lock_at = settle.find("take_lock(st, &mut r)").unwrap_or(0);
    let lease_at = settle.find("r.lease = st.lease.take()").unwrap_or(0);
    assert!(
        batch_at > 0 && lock_at > batch_at && lease_at > lock_at,
        "the batch claim is taken before the lock and the lock before the lease"
    );
    let release = between(
        held,
        "pub(crate) fn release_released(",
        "fn disk_unlock_parts(",
    );
    assert!(!release.is_empty(), "the release_released slice is found");
    let claim_at = release.find("release_batch(&key)").unwrap_or(0);
    let disk_at = release.find("release_disk(&mut r)").unwrap_or(0);
    let hold_at = release.find("drop(r.hold.take())").unwrap_or(0);
    let lease_at = release.find("drop(r.lease)").unwrap_or(0);
    assert!(
        claim_at > 0 && disk_at > claim_at && hold_at > disk_at && lease_at > hold_at,
        "the batch claim is released before the disk lock and the disk lock before the hold and lease"
    );
    let guard_settle = between(
        held,
        "pub(crate) fn settle(&self)",
        "pub(crate) fn take_notice",
    );
    assert!(!guard_settle.is_empty());
    let cell_at = guard_settle
        .find("with_cell(&self.cell, settle_state)")
        .unwrap_or(usize::MAX);
    let release_at = guard_settle.find("release_released(r)").unwrap_or(0);
    assert!(
        cell_at < release_at,
        "the lease and hold are released outside the cell lock"
    );

    let freeze = production(include_str!("../src/resolver/freeze.rs"));
    let recheck = between(
        freeze,
        "pub(crate) fn recheck_passes(",
        "/// The freeze drain refusal",
    );
    assert!(!recheck.is_empty());
    assert!(recheck.contains("gate.source_batch"));
    assert!(recheck.contains("alive_since"));
}

fn storage_sources() -> Vec<(String, String)> {
    fn visit(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                visit(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    visit(&root, &mut files);
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let rel = p.strip_prefix(&root).ok()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&p).ok()?;
            Some((rel, text))
        })
        .collect()
}

#[test]
fn the_storage_library_holds_no_constructor_or_link_section() {
    let sources = storage_sources();
    assert!(
        sources.len() > 10,
        "the storage sources are read from the crate"
    );
    for (path, src) in &sources {
        let prod = production(src);
        for forbidden in ["link_section", "__mod_init_func", ".init_array", "#[used]"] {
            assert!(
                !prod.contains(forbidden),
                "storage {path} carries the constructor token {forbidden}"
            );
        }
    }
    let ctx_main = include_str!("../../ctx/src/main.rs");
    assert!(ctx_main.contains("static RECORD_ENTRY"));
    assert!(ctx_main.contains("link_section = \"__DATA,__mod_init_func\""));
    assert!(ctx_main.contains("link_section = \".init_array\""));
}

#[test]
fn the_storage_library_arms_no_handler_outside_the_one_shell_arm_hook() {
    let sources = storage_sources();
    assert!(!sources.is_empty());
    let mut registry_source = String::new();
    for (path, src) in &sources {
        let prod = production(src);
        let calls = prod.matches("on_signals(").count();
        match path.as_str() {
            "sys.rs" => assert!(calls >= 2, "sys.rs defines on_signals on both targets"),
            "tool.rs" => assert_eq!(
                calls, 1,
                "the storage tools' own startup arm is the one existing shell arm"
            ),
            "registry.rs" => {
                assert_eq!(
                    calls, 1,
                    "the registry names on_signals once, in its shell arm"
                );
                registry_source = prod.to_string();
            }
            _ => assert_eq!(
                calls, 0,
                "storage {path} installs a signal handler on a direct or library path"
            ),
        }
    }
    let arm = between(
        &registry_source,
        "pub(crate) fn arm_shell_handler()",
        "/// Whether the registry's state guard",
    );
    assert!(!arm.is_empty());
    assert!(arm.contains("crate::sys::on_signals(shell_on_signal)"));
    assert!(arm.contains("SHELL_ARMED.call_once"));
}

#[test]
fn the_stop_value_reads_no_environment_and_holds_no_static() {
    let stop = production(STOP);
    let code: String = stop
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for forbidden in [
        "env_bytes",
        "std::env",
        "env::var",
        "static ",
        "thread_local",
        "OnceLock",
        "LazyLock",
        "Command",
        "current_exe",
    ] {
        assert!(
            !code.contains(forbidden),
            "stop.rs production code names {forbidden}"
        );
    }
    assert!(compact(stop).contains("pubfnfrom_edge(raw:&[u8])->Stop"));
    assert!(stop.contains("strip_prefix(b\"action:\")"));
    assert!(stop.contains(".parse::<usize>()"));
    for (name, src) in [
        ("posix/mod.rs", POSIX_MOD),
        ("resolver/mod.rs", RESOLVER_MOD_SRC),
        ("engine/src/inputs.rs", ENGINE_INPUTS),
        ("record/src/lib.rs", RECORD_LIB),
    ] {
        let prod = production(src);
        assert!(
            prod.contains("Stop::from_edge(&env_bytes(\"CTX_BATCH_TEST_STOP\"))"),
            "{name} parses the stop selector through Stop::from_edge"
        );
        assert_eq!(
            prod.matches("CTX_BATCH_TEST_STOP").count(),
            1,
            "{name} reads the stop selector once"
        );
        assert!(
            !prod.contains("strip_prefix(b\"action:\")"),
            "{name} keeps the action parse out of the edge"
        );
        assert!(
            !prod.contains("test_stop:"),
            "{name} hands the stop value, not the old test stop field"
        );
    }
}

#[test]
fn the_posix_driver_is_called_by_name_and_consulted_by_no_placed_file() {
    let resolver = production(RESOLVER_MOD_SRC);
    for forbidden in ["starts_with_shebang", "File::open", "base/.contexture"] {
        assert!(
            !resolver.contains(forbidden),
            "resolver/mod.rs production code names {forbidden}"
        );
    }
    assert_eq!(
        resolver.matches("self.target == b\"posix\"").count(),
        3,
        "run_driver, probe, and exec call the posix driver in process by name alone"
    );
    let nominal = between(
        resolver,
        "fn posix_driver_path(",
        "fn find_driver_executable(",
    );
    assert!(!nominal.is_empty(), "the posix nominal path slice is found");
    for forbidden in ["is_file", "searchable", "File::open"] {
        assert!(
            !nominal.contains(forbidden),
            "the posix nominal path consults {forbidden} on disk"
        );
    }
    let card = production(RESOLVER_CARD_SRC);
    for forbidden in ["path == placed", "driver executable '"] {
        assert!(
            !card.contains(forbidden),
            "resolver/card.rs production code names {forbidden}"
        );
    }
    assert!(card.contains("if name == b\"posix\" {"));
    let verify = between(
        card,
        "pub fn verify_capabilities(",
        "pub fn handshake_at_dispatch(",
    );
    assert!(!verify.is_empty());
    assert!(verify.contains("if name != b\"posix\" && !searchable(path) {"));
    assert!(verify.contains("missing_executable_line(name)"));
    let require = between(card, "pub fn require_caps(", "#[cfg(test)]");
    assert!(!require.is_empty());
    assert!(require.contains("let posix = name == b\"posix\";"));
    assert!(require.contains("if !quiet && !posix {"));
    let handshake = between(
        card,
        "pub fn handshake_at_dispatch(",
        "pub fn require_caps(",
    );
    assert!(!handshake.is_empty());
    assert!(handshake.contains("if name == b\"posix\" {"));
    assert!(!handshake.contains("placed("));
}

#[test]
fn the_sigpipe_guard_is_counted_through_the_registry() {
    let sys = production(SYS);
    let guarded = between(
        sys,
        "pub fn ignore_sigpipe_guarded()",
        "impl Drop for SigpipeGuard",
    );
    assert!(!guarded.is_empty());
    assert!(guarded.contains("crate::registry::acquire_sigpipe_guard()"));
    let drop_impl = between(sys, "impl Drop for SigpipeGuard", "#[cfg(test)]");
    assert!(!drop_impl.is_empty());
    assert!(drop_impl.contains("crate::registry::release_sigpipe_guard()"));
    let registry = production(REGISTRY);
    assert!(registry.contains("sigpipe_count"));
    assert!(registry.contains("sigpipe_ignore()"));
    assert!(registry.contains("sigpipe_restore(st.sigpipe_prev)"));
    assert!(registry.contains("pub(crate) fn acquire_sigpipe_guard()"));
    assert!(registry.contains("pub(crate) fn release_sigpipe_guard()"));
}

const THREADS_MATRIX: &str = include_str!("threads_matrix.rs");
const THREADS_CHANGES: &str = include_str!("../../ctx-loop/tests/threads_changes.rs");

fn thread_test_source(name: &str, src: &str, allowed_crates: &[&str]) {
    for forbidden in [
        "std::env::",
        "env_bytes",
        "env::var",
        "Command::new",
        "thread_local!",
        "OnceLock",
        "LazyLock",
        "unsafe",
        "declare_app_handler",
    ] {
        assert!(
            !src.contains(forbidden),
            "{name} reads no environment, starts no child, and holds no static hook: {forbidden}"
        );
    }
    for line in src.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("static ") {
            assert_eq!(
                trimmed, "static SERIAL: Mutex<()> = Mutex::new(());",
                "{name} holds no static beyond the serial guard: {trimmed}"
            );
        }
        if trimmed.starts_with("use ") {
            let public = trimmed.starts_with("use std::")
                || allowed_crates
                    .iter()
                    .any(|krate| trimmed.starts_with(&format!("use {krate}::")));
            assert!(
                public,
                "{name} imports only public crates and std: {trimmed}"
            );
        }
    }
    assert!(
        !src.contains("crate::") && !src.contains("super::"),
        "{name} reaches no crate-internal or parent module path"
    );
    assert!(
        !src.contains("include_str!"),
        "{name} embeds no source text"
    );
    assert!(
        src.contains("env!(\"CARGO_TARGET_TMPDIR\")"),
        "{name} roots its scratch at the cargo target tmpdir"
    );
    assert!(src.contains("#[test]"), "{name} declares tests");
    assert!(
        src.contains("registry::occupancy()"),
        "{name} asserts the process lists read empty"
    );
    assert!(src.contains("StopPoint::"), "{name} uses the stop points");
}

#[test]
fn new_thread_tests_hand_their_values_and_touch_only_public_crates() {
    assert!(THREADS_MATRIX.contains("Opened::new"));
    assert!(THREADS_MATRIX.contains("opened.call("));
    assert!(THREADS_MATRIX.contains("posix::call("));
    assert!(THREADS_MATRIX.contains("StopPoint::BatchAction(1)"));
    assert!(THREADS_MATRIX.contains("StopPoint::BeforeCommit"));
    thread_test_source("threads_matrix.rs", THREADS_MATRIX, &["ctx_storage"]);
    assert!(
        !THREADS_MATRIX.contains("ctx_core")
            && !THREADS_MATRIX.contains("ctx_loop")
            && !THREADS_MATRIX.contains("ctx_engine"),
        "threads_matrix.rs imports no crate beyond ctx_storage"
    );

    assert!(THREADS_CHANGES.contains("Loop::record_door("));
    assert!(THREADS_CHANGES.contains("with_stop("));
    assert!(THREADS_CHANGES.contains("Caller::harness("));
    assert!(THREADS_CHANGES.contains("record_put("));
    thread_test_source(
        "threads_changes.rs",
        THREADS_CHANGES,
        &["ctx_core", "ctx_loop", "ctx_storage"],
    );
    assert!(
        !THREADS_CHANGES.contains("ctx_engine") && !THREADS_CHANGES.contains("ctx_record"),
        "threads_changes.rs imports no crate beyond the public core, storage, and loop"
    );
}
