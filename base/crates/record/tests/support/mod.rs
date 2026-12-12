//! The moved record tables' one harness: a minimal drawer under the cargo target's temp folder,
//! the workspace's built ctx binary answering the storage resolver, and the engine called in
//! process, so a moved case proves the crate's own data path without a vitest sandbox.
//!
//! The moved cases carry their contract rule ids in their own comments or doc comments (the
//! golden table's TC60, the audit matrix's TC63 and TC77 and RA rows): the coverage reporter
//! (`tests/support/rules.ts`) reads vitest titles only today, so a Rust case's ids stay outside
//! its census until harden-test-instruments extends the reporter.

#![cfg(test)]
#![allow(
    dead_code,
    reason = "the shared harness serves three test files, each using its own subset"
)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Once;

use ctx_record::engine::Engine;
use ctx_record::store::{Fail, Store, Work};
use ctx_storage::sys::os_bytes;

static ONCE: Once = Once::new();
static NEXT: AtomicUsize = AtomicUsize::new(0);

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The committed compliance fixtures, overridable so a planted scratch tree can point at the
/// real fixtures without copying them.
pub fn fixtures() -> PathBuf {
    std::env::var_os("CTX_RECORD_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace().join("tests/fixtures/compliance"))
}

fn unit_data() -> PathBuf {
    workspace().join("base/.contexture/modules/unit/data")
}

/// The built ctx binary, whose `driver-resolver` entry answers the storage gates. Only the
/// workspace's own build is accepted: the sibling of the test profile (`cargo test --workspace`
/// builds it), `target/release`, or the explicit `CTX_RECORD_CTX`. A ctx found on the PATH is
/// refused, since an installed binary from another tree would answer for a storage change this
/// harness must prove (the review's F1); a run of the record crate alone names the build instead.
fn ctx_binary() -> PathBuf {
    if let Some(p) = std::env::var_os("CTX_RECORD_CTX") {
        let p = PathBuf::from(p);
        panic_unless_binary(&p, "CTX_RECORD_CTX names no ctx binary");
        return p;
    }
    let exe = std::env::current_exe().expect("the test executable's path");
    let profile = exe
        .parent()
        .and_then(Path::parent)
        .expect("the test executable's profile folder");
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let mut tried = Vec::new();
    for candidate in [
        profile.join(name),
        profile
            .parent()
            .map(|target| target.join("release").join(name))
            .unwrap_or_default(),
    ] {
        if candidate.is_file() {
            return candidate;
        }
        tried.push(candidate);
    }
    panic!(
        "the workspace's ctx binary is absent beside the test profile ({}), and CTX_RECORD_CTX \
         is unset: build it with `cargo build -p ctx` or `cargo test --workspace`, or name the \
         built binary in CTX_RECORD_CTX; a ctx on the PATH is never accepted, since it is not \
         the tree under test",
        tried
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// A named or defaulted candidate must be a file; the panic names the source, never a fallback.
fn panic_unless_binary(p: &Path, why: &str) {
    if !p.is_file() {
        panic!("{why}: {}", p.display());
    }
}

/// One hard link named `driver-resolver`, so the record store's resolver call reaches the same
/// binary with the entry name its dispatch reads.
fn resolver() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let src = ctx_binary();
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("resolver-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the resolver folder");
        let name = if cfg!(windows) {
            "driver-resolver.exe"
        } else {
            "driver-resolver"
        };
        let dest = dir.join(name);
        // The mode set below covers both the hard link and the copy, so the fresh check is
        // evaluated once and both steps key off it (the Windows target drops the mode block,
        // so a nested form would read as a collapsible_if there).
        let fresh = !dest.is_file();
        if fresh && fs::hard_link(&src, &dest).is_err() {
            fs::copy(&src, &dest).expect("the resolver copy");
        }
        #[cfg(unix)]
        if fresh {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))
                .expect("the resolver mode");
        }
        dest
    })
    .clone()
}

/// The process-wide resolver seam: one value, set before any engine call. The roots a case
/// makes stay per case, so the shared value carries no case state.
pub fn wire() {
    ONCE.call_once(|| {
        std::env::set_var("CTX_STORE_RESOLVER", resolver());
    });
}

/// The record format the minimal drawer writes. The storage gate reads an absent or 1
/// `record.format` as the current format and refuses anything higher
/// (`ctx_storage::drawer::format` and `lookup`), so 1 is the only shape this binary serves. A
/// format bump moves this constant with that gate; `root` reads the drawer back through the same
/// gate below, so the fixture and the engine cannot drift without a red.
const RECORD_FORMAT: u64 = 1;

/// A fresh minimal drawer: the unit module's store declaration, the record root, the lock
/// folder, and the current record format. Every case owns its root and never shares one.
pub fn root(label: &str) -> PathBuf {
    wire();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for sub in [
        ".contexture/modules/unit",
        ".contexture/units",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
    ] {
        fs::create_dir_all(dir.join(sub)).expect("the scratch drawer");
    }
    fs::copy(unit_data(), dir.join(".contexture/modules/unit/data"))
        .expect("the unit module's data declaration");
    let config = format!("record.format: {RECORD_FORMAT}\n");
    fs::write(dir.join(".contexture/config"), config).expect("the drawer config");
    let read_back =
        ctx_storage::drawer::format(&bytes(&dir)).expect("the drawer's current record format");
    assert_eq!(
        read_back, RECORD_FORMAT,
        "the fixture's record format and the storage gate read one shape"
    );
    let driver = if cfg!(windows) {
        "driver.exe"
    } else {
        "driver"
    };
    link_ctx(&dir.join(".contexture/storage/drivers/posix").join(driver));
    dir
}

/// The built binary under the entry name a dispatch reads: `driver` answers the posix driver,
/// `driver-resolver` the storage gates.
fn link_ctx(dest: &Path) {
    let src = ctx_binary();
    if dest.is_file() {
        return;
    }
    if fs::hard_link(&src, dest).is_err() {
        fs::copy(&src, dest).expect("the ctx entry copy");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o755)).expect("the entry mode");
    }
}

/// A recursive copy of a committed fixture folder into the drawer's record root.
pub fn plant(root: &Path, unit: &str, fixture: &str) {
    let dst = root.join(".contexture/units").join(unit);
    let _ = fs::remove_dir_all(&dst);
    copy_dir(&fixtures().join("units").join(fixture), &dst);
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("the planted folder");
    for entry in fs::read_dir(src).expect("the fixture folder") {
        let entry = entry.expect("a fixture entry");
        let to = dst.join(entry.file_name());
        if entry.file_type().expect("a fixture entry type").is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), &to).expect("a fixture file");
        }
    }
}

/// The record's journal, backlog, or knowledge file of a unit.
pub fn artifact(root: &Path, unit: &str, artifact: &str) -> PathBuf {
    root.join(".contexture/units")
        .join(unit)
        .join(format!("{artifact}.md"))
}

/// Append one plant's text to a unit's artifact, as the outside audit cases do.
pub fn append(root: &Path, unit: &str, artifact: &str, text: &str) {
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .append(true)
        .open(self::artifact(root, unit, artifact))
        .expect("the planted artifact");
    f.write_all(text.as_bytes()).expect("the plant text");
}

fn bytes(p: &Path) -> Vec<u8> {
    os_bytes(p.as_os_str())
}

/// One data-wire call in process: the function, unit, arguments, payload and document the
/// record engine's dispatch reads, over the case's drawer.
pub fn call(
    root: &Path,
    fn_name: &str,
    unit: &str,
    args: &[&str],
    payload: &[(&str, &str)],
    doc: &[u8],
) -> Result<Vec<u8>, Fail> {
    wire();
    let mut p: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    for (k, v) in payload {
        p.insert(k.as_bytes().to_vec(), v.as_bytes().to_vec());
    }
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    if ctx_record::tasks_door::is_task(fn_name.as_bytes()) {
        return ctx_record::tasks_door::task_call(
            Store::open(&bytes(root), b"unit"),
            fn_name.as_bytes(),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.units" {
        return ctx_record::sessions_door::units_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "lane.create" {
        return ctx_record::lanes_door::create_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            doc,
        )
        .map(|a| a.out);
    }
    if fn_name == "lane.record" {
        return ctx_record::lanes_door::record_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "lane.get" {
        return ctx_record::lanes_door::get_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "lane.write_report" {
        return ctx_record::lanes_door::write_report_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            doc,
        )
        .map(|a| a.out);
    }
    if fn_name == "unit.transfer" {
        return ctx_record::transfer_door::transfer_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.create" {
        return ctx_record::sessions_door::create_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.close" {
        return ctx_record::sessions_door::close_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "entry.record" {
        return ctx_record::entries_door::record_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "entry.get" || fn_name == "entry.list" || fn_name == "entry.closure" {
        let read = if fn_name == "entry.get" {
            ctx_record::entries_door::get_call(
                Store::open(&bytes(root), b"unit"),
                unit.as_bytes(),
                &args,
            )
        } else if fn_name == "entry.list" {
            ctx_record::entries_door::list_call(
                Store::open(&bytes(root), b"unit"),
                unit.as_bytes(),
                &args,
            )
        } else {
            ctx_record::entries_door::closure_call(
                Store::open(&bytes(root), b"unit"),
                unit.as_bytes(),
                &args,
            )
        };
        return read.map(|a| a.out);
    }
    if fn_name == "session.reopen" {
        return ctx_record::sessions_door::reopen_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
            &p,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.load" {
        return ctx_record::sessions_door::load_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.refload" {
        return ctx_record::sessions_door::refload_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.board" {
        return ctx_record::sessions_door::board_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.audit" {
        return ctx_record::sessions_door::audit_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "session.refs_to" {
        return ctx_record::sessions_door::refs_to_call(
            Store::open(&bytes(root), b"unit"),
            unit.as_bytes(),
            &args,
        )
        .map(|a| a.out);
    }
    if fn_name == "finding.add"
        || fn_name == "finding.update"
        || fn_name == "finding.supersede"
        || fn_name == "finding.drop"
    {
        let store = Store::open(&bytes(root), b"unit");
        let wrote = if fn_name == "finding.add" {
            ctx_record::findings_door::add_call(store, unit.as_bytes(), &args, &p)
        } else if fn_name == "finding.update" {
            ctx_record::findings_door::update_call(store, unit.as_bytes(), &args, &p)
        } else if fn_name == "finding.supersede" {
            ctx_record::findings_door::supersede_call(store, unit.as_bytes(), &args, &p)
        } else {
            ctx_record::findings_door::drop_call(store, unit.as_bytes(), &args, &p)
        };
        return wrote.map(|a| a.out);
    }
    if fn_name == "finding.get" || fn_name == "finding.list" {
        let store = Store::open(&bytes(root), b"unit");
        let read = if fn_name == "finding.get" {
            ctx_record::findings_door::get_call(store, unit.as_bytes(), &args)
        } else {
            ctx_record::findings_door::list_call(store, unit.as_bytes(), &args)
        };
        return read.map(|a| a.out);
    }
    let mut e = Engine {
        fn_name: fn_name.as_bytes().to_vec(),
        unit: unit.as_bytes().to_vec(),
        args,
        payload: p,
        store: Store::open(&bytes(root), b"unit"),
        work: Work::new(&bytes(root)),
        arts: HashMap::new(),
        units: Vec::new(),
        lanes: Vec::new(),
        staged: Vec::new(),
        notice: Vec::new(),
        doc_size: doc.len(),
        capture: false,
        captured: Vec::new(),
        doc: doc.to_vec(),
    };
    e.dispatch()
}

/// A call that must answer: its raw JSON, with the one newline the data script prints.
pub fn ok(
    root: &Path,
    fn_name: &str,
    unit: &str,
    args: &[&str],
    payload: &[(&str, &str)],
) -> String {
    let out = call(root, fn_name, unit, args, payload, b"")
        .unwrap_or_else(|f| panic!("{fn_name} refused: {}", line(&f.stderr)));
    let mut s = String::from_utf8(out).expect("a utf8 answer");
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// A call that must refuse exactly: its one stderr line and exit code, as the wire prints them.
pub fn refused(
    root: &Path,
    fn_name: &str,
    unit: &str,
    args: &[&str],
    payload: &[(&str, &str)],
    code: &str,
    message: &str,
) {
    let f = match call(root, fn_name, unit, args, payload, b"") {
        Ok(_) => panic!("{fn_name} answered where it must refuse"),
        Err(f) => f,
    };
    let want = format!("{fn_name}: error: {message} ({code})\n");
    assert_eq!(line(&f.stderr), want, "{fn_name} stderr");
    assert_eq!(f.rc, 1, "{fn_name} rc");
}

fn line(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}
