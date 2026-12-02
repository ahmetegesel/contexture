//! The install record's lines and the state folder's records: the one reader the package layer
//! and the listing share, apart from the package module so a listing reads it without reaching
//! the installer.

use ctx_storage::sys::{is_file, names, path_of, q};

/// One line of an install record or a kept origin: its bytes, a carriage return before its
/// newline read away, and awk's default fields.
pub(crate) struct Rec {
    pub raw: Vec<u8>,
    pub f: Vec<Vec<u8>>,
}

pub(crate) fn rec_lines(b: &[u8]) -> Vec<Rec> {
    ctx_storage::datafile::records(b)
        .into_iter()
        .map(|l| {
            let raw = l.strip_suffix(b"\r").unwrap_or(l).to_vec();
            let f = ctx_storage::datafile::awk_fields(&raw)
                .into_iter()
                .map(<[u8]>::to_vec)
                .collect();
            Rec { raw, f }
        })
        .collect()
}

pub(crate) fn rec_file(p: &[u8]) -> Vec<Rec> {
    std::fs::read(path_of(p))
        .map(|b| rec_lines(&b))
        .unwrap_or_default()
}

/// The install records a glob `<state>/*.files` lists, in byte order, each a file.
pub(crate) fn state_records(state: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(state)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && n.ends_with(b".files"))
        .map(|n| q(&[state, b"/", &n]))
        .collect();
    v.sort();
    v.retain(|f| is_file(f));
    v
}
