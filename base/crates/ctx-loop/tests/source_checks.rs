//! Source checks over the harness way-in test: it imports only ctx-core, ctx-storage, and
//! ctx-loop public surfaces, reaches no engine or record crate or crate-internal module path,
//! reads no environment value and holds no static, and every seam it uses stays public in its
//! crate.

const HARNESS: &str = include_str!("harness_way_in.rs");
const LOOP_STORE: &str = include_str!("../src/store.rs");
const LOOP_TURN: &str = include_str!("../src/turn.rs");
const LOOP_RUN: &str = include_str!("../src/run.rs");
const LOOP_FILE: &str = include_str!("../src/file.rs");
const STORAGE_FRONT: &str = include_str!("../../storage/src/front.rs");
const STORAGE_STOP: &str = include_str!("../../storage/src/stop.rs");
const STORAGE_REGISTRY: &str = include_str!("../../storage/src/registry.rs");
const CORE_JOB: &str = include_str!("../../ctx-core/src/job.rs");

fn compact(src: &str) -> String {
    src.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn harness_test_imports_only_public_core_storage_and_loop_surfaces() {
    for forbidden in [
        "ctx_engine",
        "ctx_record",
        "crate::",
        "super::",
        "include_str!",
        "include_bytes!",
        "std::env",
        "env_bytes",
        "env::var",
        "Command::new",
        "thread_local!",
        "OnceLock",
        "LazyLock",
        "unsafe",
        "declare_app_handler",
        "static ",
    ] {
        assert!(
            !HARNESS.contains(forbidden),
            "harness_way_in.rs names {forbidden}"
        );
    }
    let mut uses = Vec::new();
    for line in HARNESS.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("use ") {
            let allowed = trimmed.starts_with("use std::")
                || trimmed.starts_with("use ctx_core::")
                || trimmed.starts_with("use ctx_loop::")
                || trimmed.starts_with("use ctx_storage::");
            assert!(
                allowed,
                "harness_way_in.rs imports only std and the three public crates: {trimmed}"
            );
            uses.push(trimmed);
        }
    }
    for expected in [
        "use ctx_core::job::",
        "use ctx_loop::run::",
        "use ctx_loop::store::",
        "use ctx_loop::turn::",
        "use ctx_storage::front::",
        "use ctx_storage::registry::",
        "use ctx_storage::stop::",
    ] {
        assert!(
            uses.iter().any(|u| u.starts_with(expected)),
            "harness_way_in.rs names the public surface {expected}"
        );
    }
    for seam in [
        "Opened::new",
        "opened.call(",
        "FrontCall {",
        "FrontWorkspace {",
        "Store::open(",
        ".with_stop(",
        ".lock(",
        "Loop::new(",
        "Loop::record_door(",
        "Loop::door(",
        "Caller::harness(",
        "Turn::take_waiting(",
        "LibLock::take_waiting(",
        "FileTurn::take(",
        "file::write(",
        "Stop::callback(",
        "StopPoint::Locked",
        "StopPoint::Staged",
        "registry::occupancy()",
        "env!(\"CARGO_TARGET_TMPDIR\")",
    ] {
        assert!(
            HARNESS.contains(seam),
            "harness_way_in.rs uses the public seam {seam}"
        );
    }
    assert!(HARNESS.contains("#[test]"));
}

#[test]
fn used_public_seams_stay_public_in_their_crates() {
    let store = compact(LOOP_STORE);
    for sig in [
        "pubfnopen(opened:&Opened,edge:&FrontEdge,ns:&[u8])->Store",
        "pubfnwith_stop(&self,stop:Stop)->Store",
        "pubfnlock(&self,who:u32,wait:Duration)->Result<LibLock,Fail>",
    ] {
        assert!(
            store.contains(sig),
            "store.rs keeps the public signature {sig}"
        );
    }
    let turn = compact(LOOP_TURN);
    for sig in [
        "pubfntake_waiting(root:&[u8],unit:&[u8],who:u32,wait:Duration)->Result<Turn,Fail>",
        "pubfntake_waiting(root:&[u8],namespace:&[u8],who:u32,wait:Duration,)->Result<LibLock,Fail>",
        "pubfntake(root:&[u8],path:&[u8],who:u32,wait:Duration)->Result<FileTurn,Fail>",
    ] {
        assert!(turn.contains(sig), "turn.rs keeps the public signature {sig}");
    }
    let run = compact(LOOP_RUN);
    for sig in [
        "pubfnnew(store:Store,who:u32,bin:Vec<u8>,wait:Duration)->Loop",
        "pubfndoor(store:Store,who:u32,wait:Duration)->Loop",
        "pubfnrecord_door(store:Store,who:u32,bin:Vec<u8>,wait:Duration)->Loop",
        "pubfnrun(&self,job:&Job)->Outcome",
    ] {
        assert!(run.contains(sig), "run.rs keeps the public signature {sig}");
    }
    let file = compact(LOOP_FILE);
    assert!(
        file.contains("pubfnwrite(root:&[u8],path:&[u8],text:&[u8],who:u32)->Result<(),Fail>"),
        "file.rs keeps the public write signature"
    );
    let front = compact(STORAGE_FRONT);
    for sig in [
        "pubstructFrontWorkspace{",
        "pubstructOpened{",
        "pubstructFrontEdge{",
        "pubstructOpenedCall<'a>{",
        "pubstructFrontCall<'a>{",
        "pubfnnew(root:Vec<u8>,drawer:Vec<u8>,fallback_tmp:Vec<u8>,waits:Waits,place:Vec<u8>,)->Opened",
        "pubfncall(&self,edge:&FrontEdge,values:OpenedCall<'_>)->Answer",
        "pubfncall(call:FrontCall<'_>)->Answer",
    ] {
        assert!(
            front.contains(sig),
            "front.rs keeps the public signature {sig}"
        );
    }
    let stop = compact(STORAGE_STOP);
    for sig in [
        "pubenumStop{",
        "pubenumStopPoint{",
        "pubfncallback(f:implFn(StopPoint)+Send+Sync+'static)->Stop",
        "pubfnhit(&self,point:StopPoint,hold:Duration)",
    ] {
        assert!(
            stop.contains(sig),
            "stop.rs keeps the public signature {sig}"
        );
    }
    let registry = compact(STORAGE_REGISTRY);
    for sig in [
        "pubfnoccupancy()->Occupancy",
        "pubfnwaiters(floor:Floor,path:&[u8])->usize",
    ] {
        assert!(
            registry.contains(sig),
            "registry.rs keeps the public signature {sig}"
        );
    }
    let job = compact(CORE_JOB);
    for sig in [
        "pubstructCaller{",
        "pubfnharness(id:implInto<Bytes>)->Caller",
    ] {
        assert!(job.contains(sig), "job.rs keeps the public signature {sig}");
    }
}
