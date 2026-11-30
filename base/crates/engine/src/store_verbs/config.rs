//! ctx store config: the storage configuration's one owner verb, the store's namespace being
//! the storage namespace its keys live under.

pub fn run(_root: &[u8], args: &[Vec<u8>]) -> i32 {
    crate::config::assembly::owner(b"storage", b"ctx store config", b"storage", args)
}
