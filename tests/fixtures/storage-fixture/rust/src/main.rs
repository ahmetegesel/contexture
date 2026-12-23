//! The thin second driver: the test suite's second storage driver, which calls the product file
//! driver directly under another name at another place. Invoked under a hook's name the binary
//! runs the prepare, finish, or cleanup hook; a hidden direct-call argument runs the product
//! driver's named entry in this process for the scan flip's capture; every other call answers
//! the suite's switches and seams and hands the computed name and place to that entry.

mod forward;
mod hooks;
mod place;
mod seam;

/// The caller's entry state recorded before the runtime's start, for every entry: a constructor
/// runs before main and before the runtime touches a descriptor or a signal.
#[cfg(unix)]
#[used]
#[cfg_attr(target_vendor = "apple", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(not(target_vendor = "apple"), link_section = ".init_array")]
static RECORD_ENTRY: extern "C" fn() = ctx_storage::entry::record;

/// Restore the caller's SIGPIPE policy before any work, as every native entry does.
pub(crate) fn enter() {
    ctx_storage::entry::sigpipe();
}

fn main() {
    enter();
    let mut args = std::env::args_os();
    let argv0 = args.next().unwrap_or_default();
    let rest: Vec<std::ffi::OsString> = args.collect();
    if forward::is_direct_capture(&rest) {
        std::process::exit(forward::direct_capture(&rest[1..]));
    }
    let name = ctx_storage::sys::base_name(&argv0);
    let code = match name.as_slice() {
        b"prepare" => hooks::prepare(&argv0),
        b"finish" => hooks::finish(&argv0),
        b"cleanup" => hooks::cleanup(&argv0),
        _ => forward::main(&argv0, &rest),
    };
    std::process::exit(code);
}
