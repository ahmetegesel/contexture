//! The native ctx: one binary placed at .contexture/ctx and at each replaced file's path,
//! answering that file's calling convention by the base name it is invoked under.

use std::ffi::OsString;
use std::io::Write;

const ENTRIES: &[&str] = &[
    "ctx",
    "store-data",
    "driver",
    "driver-resolver",
    "store-clear",
    "store-move",
    "driver-behavior",
    "data",
];

/// The caller's entry state recorded before the runtime's start, for every entry: a
/// constructor runs before main and before the runtime touches a descriptor or a signal.
#[cfg(unix)]
#[used]
#[cfg_attr(target_vendor = "apple", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(not(target_vendor = "apple"), link_section = ".init_array")]
static RECORD_ENTRY: extern "C" fn() = ctx_storage::entry::record;

fn main() {
    ctx_storage::entry::sigpipe();
    let mut args = std::env::args_os();
    let argv0 = args.next().unwrap_or_default();
    let rest: Vec<OsString> = args.collect();
    let name = ctx_storage::sys::base_name(&argv0);
    let code = match name.as_slice() {
        b"ctx" => {
            let mut out = ctx_engine::stream::Output::live();
            ctx_engine::ctx::main(&argv0, &rest, &mut out)
        }
        b"store-data" => ctx_storage::store_data::main(&rest),
        b"driver" => ctx_storage::posix::main(&rest),
        b"driver-resolver" => ctx_storage::resolver::main(&argv0, &rest),
        b"store-clear" => ctx_storage::clear::main(&argv0, &rest),
        b"store-move" => ctx_storage::mover::main(&argv0, &rest),
        b"driver-behavior" => ctx_storage::behavior::main(&argv0, &rest),
        b"data" => match ctx_engine::builtin::program(b"data").and_then(|p| p.native) {
            Some(f) => f(&argv0, &rest),
            None => 2,
        },
        _ => {
            let _ = writeln!(
                std::io::stderr(),
                "ctx: no native entry is named '{}' (the entries: {})",
                String::from_utf8_lossy(&name),
                ENTRIES.join(", ")
            );
            2
        }
    };
    std::process::exit(code);
}
