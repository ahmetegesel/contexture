//! The thin second driver: the test suite's second storage driver, which runs the product file
//! driver under another name at another place. Invoked under a hook's name the binary runs the
//! prepare, finish, or cleanup hook; every other call goes through the forwarder, which answers
//! the suite's switches and seams and hands the name and place to the product file driver.

mod forward;
mod hooks;
mod place;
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
        _ => forward::main(&argv0, &rest),
    };
    std::process::exit(code);
}
