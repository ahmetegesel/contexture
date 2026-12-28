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
    let take_steps = between(prod, "pub fn take_steps(", "pub fn try_take(");
    let try_take = between(prod, "pub fn try_take(", "pub fn release(");
    let release_steps = between(prod, "pub fn release_steps(", "#[cfg(test)]");
    for (name, body) in [
        ("make", make),
        ("attempt", attempt),
        ("take_steps", take_steps),
        ("try_take", try_take),
        ("release_steps", release_steps),
    ] {
        assert!(!body.is_empty(), "the {name} source slice is found");
        assert!(
            !body.contains("own_start_token"),
            "{name} reads own_start_token directly instead of the handed value"
        );
    }
    assert!(compact(make).contains("fnmake(lock:&[u8],pid:&[u8],start:Option<u64>)"));
    assert!(compact(attempt)
        .contains("fnattempt(lock:&[u8],pid:&[u8],start:Option<u64>,grace:usize,miss:&mutusize,)"));
    assert!(compact(take_steps).contains(
        "pubfntake_steps(lock:&[u8],pid:&[u8],start:Option<u64>,wait:Duration,steps:LockSteps,)"
    ));
    assert!(compact(try_take).contains("pubfntry_take(lock:&[u8],pid:&[u8],start:Option<u64>)"));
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
    assert!(compact(lock).contains("(self.pid.clone(),self.start_token)"));
    assert!(
        compact(try_lock).contains("crate::lockdir::try_take(&lock,&self.pid,self.start_token)")
    );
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
    assert!(lift.contains(
        "crate::sys::move_entry_with(&from,&to,self.waits.sharing_budget,self.waits.sharing_cap,)"
    ));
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
    assert!(batch.contains(
        "crate::sys::remove_file_with(&path,d.waits.sharing_budget,d.waits.sharing_cap,)"
    ));
    assert!(batch.contains(
        "crate::sys::move_entry_with(&s.src,&s.abs,waits.sharing_budget,waits.sharing_cap)"
    ));
    assert!(batch
        .contains("crate::sys::remove_file_with(&s.abs,waits.sharing_budget,waits.sharing_cap)"));
    assert!(batch.contains(
        "crate::sys::replace_with(&log,&q(&[stage,b\"/\",undo::DONE]),waits.sharing_budget,waits.sharing_cap,)"
    ));
}
