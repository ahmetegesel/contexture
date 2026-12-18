//! Bounded children: a child the engine starts in a process group of its own, its group noted
//! in a scratch folder of the run while it runs (the group id and its leader's start time), and
//! stopped TERM then KILL 0.2 s later past its bound or on a signal to the engine; the per verb
//! scratch root and the dead root sweep, which stops a dead run's noted group before its folder
//! goes, only while the group's leader is still the noted process, so a reused id is never
//! killed: a group whose leader is gone is left and said. A run holding the terminal starts its
//! wrapped command in the caller's group instead, stopped by pid, since a group of its own is not
//! the terminal's foreground group and a read would stop on SIGTTIN.

use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

use ctx_storage::sys::{
    alive_since, is_dir, kill_group, mkdir_p, names, path_of, q, remove_scratch, remove_tree,
};

use crate::stream::Output;

/// The shell's $? of a waited child, the platform layer's one definition.
pub use ctx_storage::sys::status_rc;

const TERM: i32 = 15;
const KILL: i32 = 9;

/// The leader's process group and its start time, read from the system's process table.
#[cfg(target_os = "macos")]
fn leader(pid: i32) -> Option<(i32, Vec<u8>)> {
    use std::os::raw::{c_int, c_void};
    extern "C" {
        fn proc_pidinfo(
            pid: c_int,
            flavor: c_int,
            arg: u64,
            buffer: *mut c_void,
            size: c_int,
        ) -> c_int;
    }
    const PROC_PIDTBSDINFO: c_int = 3;
    const SIZE: usize = 136;
    let mut b = [0u8; SIZE];
    // SAFETY: the buffer holds the proc_bsdinfo record the flavor fills, its size given
    let n = unsafe {
        proc_pidinfo(
            pid,
            PROC_PIDTBSDINFO,
            0,
            b.as_mut_ptr() as *mut c_void,
            SIZE as c_int,
        )
    };
    if n != SIZE as c_int {
        return None;
    }
    let u32_at = |o: usize| u32::from_ne_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let u64_at = |o: usize| {
        u64::from_ne_bytes([
            b[o],
            b[o + 1],
            b[o + 2],
            b[o + 3],
            b[o + 4],
            b[o + 5],
            b[o + 6],
            b[o + 7],
        ])
    };
    if u32_at(12) as i32 != pid {
        return None;
    }
    Some((
        u32_at(100) as i32,
        format!("{}.{:06}", u64_at(120), u64_at(128)).into_bytes(),
    ))
}

#[cfg(target_os = "linux")]
fn leader(pid: i32) -> Option<(i32, Vec<u8>)> {
    let b = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    let close = b.iter().rposition(|&c| c == b')')?;
    let f: Vec<&[u8]> = b[close + 1..]
        .split(|&c| c == b' ')
        .filter(|w| !w.is_empty())
        .collect();
    let group = std::str::from_utf8(f.get(2)?).ok()?.parse::<i32>().ok()?;
    Some((group, f.get(19)?.to_vec()))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn leader(_pid: i32) -> Option<(i32, Vec<u8>)> {
    None
}

/// The start time of a process, as the held group note writes it; none when the system cannot
/// read it.
pub fn start_of(pid: i32) -> Option<Vec<u8>> {
    leader(pid).map(|(_, s)| s)
}

/// The group's note in the folder: `<group> <leader start>`, '-' when the leader's start could
/// not be read.
pub fn note(folder: &[u8], group: i32) {
    let start = leader(group)
        .filter(|(g, _)| *g == group)
        .map(|(_, s)| s)
        .unwrap_or_else(|| b"-".to_vec());
    let _ = std::fs::write(
        path_of(&q(&[folder, b"/held"])),
        q(&[group.to_string().as_bytes(), b" ", &start, b"\n"]),
    );
}

/// A dead run's noted group stopped by KILL only while its leader is still the noted process: a
/// live leader of another start time is a reused id, a live leader whose start the note could
/// not carry cannot be told from one, and neither can a group whose leader is gone (its id may
/// name a later group whose own leader exited), so each is left running and said; a group no
/// process holds any more needs nothing.
pub fn stop_noted(folder: &[u8]) {
    let mut sink = Output::live();
    stop_noted_in(folder, &mut sink);
}

fn stop_noted_in(folder: &[u8], sink: &mut Output) {
    let Ok(b) = std::fs::read(path_of(&q(&[folder, b"/held"]))) else {
        return;
    };
    let mut w = b
        .split(|&c| c == b' ' || c == b'\n' || c == b'\r')
        .filter(|w| !w.is_empty());
    let Some(group) = w
        .next()
        .and_then(|g| std::str::from_utf8(g).ok()?.parse::<i32>().ok())
        .filter(|&g| g > 1)
    else {
        return;
    };
    let noted = w.next().unwrap_or(b"-");
    let mut left = |why: &str| {
        sink.err(format!("ctx: left process group {group} running: {why}\n").as_bytes());
    };
    match leader(group) {
        Some((_, start)) if noted != b"-" && start == noted => kill_group(group, KILL),
        Some(_) if noted == b"-" => left("its leader's start was unreadable when a dead run noted it, so it cannot be told from a reused id"),
        Some(_) => left("its leader is not the process a dead run noted (a reused id)"),
        None if group_lives(group) => left("its leader is gone, so it cannot be told from a reused id"),
        None => {}
    }
}

/// Whether any process still holds the group id (kill -0 -<group>, a group of another user
/// included).
#[cfg(unix)]
fn group_lives(group: i32) -> bool {
    extern "C" {
        fn kill(pid: i32, sig: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    const EPERM: i32 = 1;
    // SAFETY: signal 0 only probes the group, it delivers nothing
    unsafe { kill(-group, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(EPERM) }
}

#[cfg(not(unix))]
fn group_lives(_group: i32) -> bool {
    false
}

/// child_stop: the group sent TERM, then KILL 0.2 s later.
pub fn stop_group(group: i32) {
    kill_group(group, TERM);
    std::thread::sleep(Duration::from_millis(200));
    kill_group(group, KILL);
}

/// One process sent TERM, then KILL 0.2 s later: a child sharing the runner's group, which must
/// not be signalled as a group (that group is the caller's own).
#[cfg(unix)]
fn stop_pid(pid: i32) {
    kill_pid(pid, TERM);
    std::thread::sleep(Duration::from_millis(200));
    kill_pid(pid, KILL);
}

#[cfg(unix)]
fn kill_pid(pid: i32, sig: i32) {
    extern "C" {
        fn kill(pid: i32, sig: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    // SAFETY: a positive pid names one process; nothing else is touched
    unsafe {
        kill(pid, sig);
    }
}

/// The scratch names a run leaves under the drawer's tmp carrying its pid: the per verb roots
/// (verb.<pid>.*) and the package installer's and uninstaller's (pkg-install.<pid>.*,
/// pkg-uninstall.<pid>.*); the pid of a name, when it is one.
fn run_pid(name: &[u8]) -> Option<&[u8]> {
    let rest = [&b"verb."[..], b"pkg-install.", b"pkg-uninstall."]
        .iter()
        .find_map(|p| name.strip_prefix(*p))?;
    let pid = rest.split(|&c| c == b'.').next().unwrap_or_default();
    (!pid.is_empty() && pid.iter().all(u8::is_ascii_digit)).then_some(pid)
}

/// The dead root sweep: every run folder whose pid is gone has its noted group stopped, then
/// goes; a live run's folder and a name carrying no pid stay.
pub fn sweep(tmp: &[u8]) {
    let mut sink = Output::live();
    sweep_in(tmp, &mut sink);
}

fn sweep_in(tmp: &[u8], sink: &mut Output) {
    for n in names(tmp).unwrap_or_default() {
        let Some(pid) = run_pid(&n) else { continue };
        let f = q(&[tmp, b"/", &n]);
        if !is_dir(&f) || alive_since(pid, &f) {
            continue;
        }
        stop_noted_in(&f, sink);
        remove_tree(&f);
    }
}

/// verb_scratch: the dead roots swept, then this run's root named `verb.<pid>.<epoch>` (not
/// made); none when the drawer's tmp cannot be made.
pub fn scratch_root(tmp: &[u8], sink: &mut Output) -> Option<Vec<u8>> {
    if !mkdir_p(tmp) {
        return None;
    }
    sweep_in(tmp, sink);
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some(q(&[
        tmp,
        b"/verb.",
        std::process::id().to_string().as_bytes(),
        b".",
        epoch.to_string().as_bytes(),
    ]))
}

/// What a signal to the engine stops and removes: the running child (its group or job, or the
/// child alone when it shares the runner's group) and the run's scratch.
struct Current {
    pid: i32,
    group: i32,
    job: usize,
    clean: Vec<Vec<u8>>,
}

static CURRENT: Mutex<Current> = Mutex::new(Current {
    pid: 0,
    group: 0,
    job: 0,
    clean: Vec::new(),
});
static TRAPS: Once = Once::new();

fn current() -> MutexGuard<'static, Current> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The running child ended: its job handle (Windows) closed, the group and the pid cleared.
fn stopped() {
    let mut c = current();
    close_job(c.job);
    c.pid = 0;
    c.group = 0;
    c.job = 0;
}

/// The running child stopped now: its group TERMed and KILLed on unix when it leads one, else the
/// child alone; its job terminated on Windows.
fn stop_current(c: &Current) {
    #[cfg(unix)]
    {
        if c.group > 0 {
            stop_group(c.group);
        } else if c.pid > 1 {
            stop_pid(c.pid);
        }
    }
    #[cfg(windows)]
    {
        terminate_job(c.job);
    }
}

fn on_signal(code: i32) -> ! {
    let c = current();
    if c.group > 0 || c.pid > 1 {
        stop_current(&c);
    }
    for p in &c.clean {
        remove_scratch(p);
    }
    ctx_storage::sys::exit_now(code)
}

/// The traps set: from here a hangup, interrupt, or termination stops the running child's group,
/// removes the scratch held, and exits 129, 130, or 143.
pub fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::on_signals(on_signal));
}

/// A scratch folder a signal removes.
pub fn hold(p: &[u8]) {
    current().clean.push(p.to_vec());
}

/// A scratch folder no longer held.
pub fn release(p: &[u8]) {
    current().clean.retain(|x| x != p);
}

/// How a bounded child ended: its exit code, or past its bound (stopped).
pub enum End {
    Rc(i32),
    Over,
}

/// A bounded child: started in a process group of its own through the start's child state (a
/// job of its own on Windows), its group noted in the note folder while it runs, waited for up
/// to the bound, and past it stopped with its group (its job); a signal meanwhile stops it
/// through the traps.
///
/// # Errors
///
/// The child cannot be started, its group cannot be noted, or its exit cannot be read.
pub fn bounded(c: &mut Command, note_dir: &[u8], bound: Option<Duration>) -> std::io::Result<End> {
    wait(c, note_dir, bound, false)
}

/// The wrapped command's start: a bounded child as above, except that a run holding the
/// terminal keeps its caller's process group. A group of its own is not the terminal's
/// foreground group, so a command reading the terminal would stop on SIGTTIN; there the child is
/// noted only by its pid and stopped alone, the run keeping the terminal's signals as it had
/// them.
///
/// # Errors
///
/// The child cannot be started, its pid cannot be noted, or its exit cannot be read.
pub fn bounded_foreground(c: &mut Command, note_dir: &[u8]) -> std::io::Result<End> {
    wait(c, note_dir, None, true)
}

/// Whether this process holds the terminal's foreground group: stdin is a terminal and its
/// foreground group is this process's own.
#[cfg(unix)]
fn foreground_terminal() -> bool {
    use std::os::raw::c_int;
    extern "C" {
        fn isatty(fd: c_int) -> c_int;
        fn tcgetpgrp(fd: c_int) -> i32;
        fn getpgrp() -> i32;
    }
    // SAFETY: reads the descriptor's terminal state; nothing is written
    if unsafe { isatty(0) } != 1 {
        return false;
    }
    // SAFETY: reads the terminal's foreground group; nothing is written
    let fg = unsafe { tcgetpgrp(0) };
    // SAFETY: reads this process's group; nothing is written
    let pg = unsafe { getpgrp() };
    fg == pg
}

#[cfg(not(unix))]
fn foreground_terminal() -> bool {
    false
}

fn wait(
    c: &mut Command,
    note_dir: &[u8],
    bound: Option<Duration>,
    terminal: bool,
) -> std::io::Result<End> {
    let solo = terminal && foreground_terminal();
    let mut child = {
        let mut cur = current();
        let (child, job) = spawn(c, !solo)?;
        cur.pid = child.id() as i32;
        cur.group = if solo { 0 } else { child.id() as i32 };
        cur.job = job;
        child
    };
    let pid = child.id() as i32;
    let group = if solo { 0 } else { pid };
    if group > 0 {
        note(note_dir, group);
    }
    let deadline = bound.and_then(|b| Instant::now().checked_add(b));
    let end = loop {
        match child.try_wait() {
            Ok(Some(s)) => break End::Rc(status_rc(s)),
            Ok(None) => {}
            Err(_) => break End::Rc(2),
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            #[cfg(unix)]
            {
                if group > 0 {
                    stop_group(group);
                } else {
                    stop_pid(pid);
                }
            }
            #[cfg(windows)]
            terminate_job(current().job);
            let _ = child.wait();
            break End::Over;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if group > 0 {
        let _ = std::fs::remove_file(path_of(&q(&[note_dir, b"/held"])));
    }
    stopped();
    Ok(end)
}

/// A child of its own group (or job) whose streams the caller drives: started through the
/// start's child state, its group noted while it runs, and stopped from the traps like a
/// bounded one; the caller waits it, then calls piped_end to remove the note and clear it.
///
/// # Errors
///
/// The child cannot be started or its group cannot be noted.
pub fn piped(c: &mut Command, note_dir: &[u8]) -> std::io::Result<Child> {
    let child = {
        let mut cur = current();
        let (child, job) = spawn(c, true)?;
        cur.pid = child.id() as i32;
        cur.group = child.id() as i32;
        cur.job = job;
        child
    };
    note(note_dir, child.id() as i32);
    Ok(child)
}

/// The piped child ended: its note removed, its job handle closed, its group cleared.
pub fn piped_end(note_dir: &[u8]) {
    let _ = std::fs::remove_file(path_of(&q(&[note_dir, b"/held"])));
    stopped();
}

/// The one start of a bounded child: a process group of its own (a job of its own on Windows)
/// unless the run holds the terminal and keeps its caller's group, the caller's entry signal
/// state. The job handle is returned so the wait can end the job.
#[cfg(unix)]
fn spawn(c: &mut Command, own_group: bool) -> std::io::Result<(Child, usize)> {
    use std::os::unix::process::CommandExt;
    if own_group {
        c.process_group(0);
    }
    ctx_storage::entry::child(c);
    c.spawn().map(|child| (child, 0))
}

#[cfg(windows)]
fn spawn(c: &mut Command, _own_group: bool) -> std::io::Result<(Child, usize)> {
    let job = new_job()?;
    ctx_storage::entry::child(c);
    let mut child = match c.spawn() {
        Ok(child) => child,
        Err(e) => {
            close_job(job);
            return Err(e);
        }
    };
    if !assign_job(job, &child) {
        let e = std::io::Error::last_os_error();
        close_job(job);
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    Ok((child, job))
}

#[cfg(windows)]
fn new_job() -> std::io::Result<usize> {
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    // SAFETY: CreateJobObjectW makes a new job handle; null is checked below
    let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the limit record is plain old data, so zeroing it is valid
    let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let info_ptr: *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION = &info;
    // SAFETY: the job handle is live; the record and its size match the information class
    let ok = unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            info_ptr.cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    if ok == 0 {
        let e = std::io::Error::last_os_error();
        // SAFETY: the job handle is live and closed once here
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(job);
        }
        return Err(e);
    }
    Ok(job as usize)
}

#[cfg(windows)]
fn assign_job(job: usize, child: &Child) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
    // SAFETY: both handles are live: the job held by Current, the child just spawned
    unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle() as _) != 0 }
}

/// The job's every process ended; a handle closed with KILL_ON_JOB_CLOSE would end them anyway.
#[cfg(windows)]
fn terminate_job(job: usize) {
    use windows_sys::Win32::System::JobObjects::TerminateJobObject;
    if job != 0 {
        // SAFETY: the job handle is the one this run made and has not closed
        unsafe {
            TerminateJobObject(job as _, 1);
        }
    }
}

#[cfg(windows)]
fn close_job(job: usize) {
    if job != 0 {
        // SAFETY: the job handle is the one this run made and is closing once
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(job as _);
        }
    }
}

#[cfg(not(windows))]
fn close_job(_job: usize) {}

#[cfg(test)]
mod tests {
    use super::run_pid;

    #[cfg(windows)]
    #[test]
    fn a_bounded_child_and_its_grandchild_stop_at_the_bound() {
        use std::time::{Duration, Instant};

        let dir = std::env::temp_dir().join("ctx-windows-jobs");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let helper = dir.join("helper.cmd");
        std::fs::write(
            &helper,
            "@echo off\r\nstart /b ping -n 20 127.0.0.1 >nul\r\nping -n 20 127.0.0.1 >nul\r\n",
        )
        .unwrap();
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", helper.to_str().unwrap()]);
        let note = ctx_storage::sys::os_bytes(dir.as_os_str());
        let t = Instant::now();
        let end =
            crate::children::bounded(&mut c, &note, Some(Duration::from_millis(300))).unwrap();
        assert!(matches!(end, crate::children::End::Over));
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "the child and its grandchild stopped in {:?}",
            t.elapsed()
        );
    }

    #[test]
    fn run_names_carry_their_pid() {
        assert_eq!(run_pid(b"verb.123.1700000000"), Some(&b"123"[..]));
        assert_eq!(run_pid(b"verb.123"), Some(&b"123"[..]));
        assert_eq!(run_pid(b"verb.123.search-1.io"), Some(&b"123"[..]));
        assert_eq!(run_pid(b"pkg-install.77.AbC123"), Some(&b"77"[..]));
        assert_eq!(run_pid(b"pkg-uninstall.8.x"), Some(&b"8"[..]));
        assert_eq!(run_pid(b"verb.abc.1"), None);
        assert_eq!(run_pid(b"verb..1"), None);
        assert_eq!(run_pid(b"pkg-install.AbC123"), None);
        assert_eq!(run_pid(b"pkg-probe.1.x"), None);
    }
}
