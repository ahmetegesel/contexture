//! The fixture storage driver: the storage core's posix driver carried as the test suite's
//! second driver, every namespace's declared root kept below the fixture's place, with the
//! prepare, finish, and cleanup hooks by the name the binary is invoked under. A part copied
//! under another driver name answers that name and its declared place, steered by the seam
//! module.

mod driver;
mod hooks;
mod lock;
mod seam;

fn main() {
    let mut args = std::env::args_os();
    let argv0 = args.next().unwrap_or_default();
    let rest: Vec<std::ffi::OsString> = args.collect();
    let name = ctx_storage::sys::base_name(&argv0);
    let code = match name.as_slice() {
        b"prepare" => hooks::prepare(&argv0),
        b"finish" => hooks::finish(&argv0),
        b"cleanup" => hooks::cleanup(&argv0),
        _ => driver::main(&argv0, &rest),
    };
    std::process::exit(code);
}
