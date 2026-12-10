//! ctx store config: the storage configuration's one owner verb, the store's namespace being
//! the storage namespace its keys live under.

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    crate::config::assembly::owner_at(
        &inputs.drawer,
        b"storage",
        b"ctx store config",
        b"storage",
        args,
    )
}
