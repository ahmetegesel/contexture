//! The widened renaming rule called directly: refused characters, leading dash or underscore,
//! trailing dot, the Windows reserved names, the segment and record caps with the short hash,
//! collisions with the lowest free counter and case-fold twins, and a valid free name unchanged.
//! Pure: no storage, file, process, or clock.

#![cfg(test)]

use ctx_core::record_write::rename::{
    name_ok, normalize_name, rename_name, RECORD_NAME_CAP, SEGMENT_CAP,
};

fn short_hash(bytes: &[u8]) -> String {
    let mut hex = String::from_utf8(ctx_core::sha256::hex(bytes)).expect("hex");
    hex.truncate(12);
    hex
}

#[test]
fn refused_character_becomes_dash() {
    assert_eq!(normalize_name(b"hello world"), b"hello-world");
    assert_eq!(normalize_name(b"a?b:c*d"), b"a-b-c-d");
    assert_eq!(normalize_name(b"caf\xc3\xa9"), b"caf--");
    assert_eq!(normalize_name(b"tab\there"), b"tab-here");
}

#[test]
fn leading_dash_or_underscore_becomes_x() {
    assert_eq!(normalize_name(b"-abc"), b"xabc");
    assert_eq!(normalize_name(b"_abc"), b"xabc");
    assert_eq!(normalize_name(b"a/-b"), b"a/xb");
    assert_eq!(normalize_name(b"a/_b"), b"a/xb");
    assert_eq!(normalize_name(b".hidden"), b"xhidden");
}

#[test]
fn trailing_dot_becomes_dash() {
    assert_eq!(normalize_name(b"abc."), b"abc-");
    assert_eq!(normalize_name(b"a/b."), b"a/b-");
    assert_eq!(normalize_name(b"."), b"x");
}

#[test]
fn windows_reserved_names_get_a_trailing_dash() {
    let reserved = [
        "con", "CON", "Con", "prn", "Prn", "aux", "AUX", "nul", "NUL", "com0", "COM1", "com9",
        "lpt0", "LPT1", "lPt9",
    ];
    for name in reserved {
        let out = normalize_name(name.as_bytes());
        assert!(
            out.ends_with(b"-"),
            "{name} -> {:?}",
            String::from_utf8_lossy(&out)
        );
        assert_eq!(out.len(), name.len() + 1, "{name}");
    }
    assert_eq!(normalize_name(b"con"), b"con-");
    assert_eq!(normalize_name(b"con.txt"), b"con-.txt");
    assert_eq!(normalize_name(b"a/nul"), b"a/nul-");
    for name in [
        "console",
        "printer",
        "auxiliary",
        "null",
        "com10",
        "lpt",
        "com",
    ] {
        assert_eq!(normalize_name(name.as_bytes()), name.as_bytes(), "{name}");
    }
}

#[test]
fn segment_cap_shortens_with_prefix_dash_and_twelve_hex() {
    let long = vec![b'a'; 250];
    let out = normalize_name(&long);
    assert_eq!(out.len(), SEGMENT_CAP);
    assert!(name_ok(&out));
    let want_tail = format!("-{}", short_hash(&long));
    assert!(out.ends_with(want_tail.as_bytes()));
    assert_eq!(&out[..SEGMENT_CAP - 13], &vec![b'a'; SEGMENT_CAP - 13]);
}

#[test]
fn record_cap_shortens_and_the_trace_key_still_fits() {
    let long = format!(
        "{}/{}/{}",
        "a".repeat(190),
        "b".repeat(190),
        "c".repeat(190)
    );
    assert!(long.len() > RECORD_NAME_CAP);
    let out = normalize_name(long.as_bytes());
    assert_eq!(out.len(), RECORD_NAME_CAP);
    assert!(name_ok(&out), "{:?}", String::from_utf8_lossy(&out));
    let want_tail = format!("-{}", short_hash(long.as_bytes()));
    assert!(out.ends_with(want_tail.as_bytes()));
    let mut trace = b"_trace/".to_vec();
    trace.extend_from_slice(&out);
    trace.extend_from_slice(b"/18446744073709551615");
    assert_eq!(trace.len(), 512);
    let worst = format!("{}/{}/{}", "z".repeat(200), "z".repeat(200), "z".repeat(83));
    assert_eq!(worst.len(), RECORD_NAME_CAP + 1);
    let out = normalize_name(worst.as_bytes());
    assert_eq!(out.len(), RECORD_NAME_CAP);
    assert!(name_ok(&out));
    let mut trace = b"_trace/".to_vec();
    trace.extend_from_slice(&out);
    trace.extend_from_slice(b"/18446744073709551615");
    assert_eq!(trace.len(), 512);
}

#[test]
fn collision_takes_the_lowest_free_counter_and_case_fold_twins_count() {
    assert_eq!(rename_name(b"alpha", &[b"alpha".to_vec()]), b"alpha-2");
    assert_eq!(
        rename_name(b"alpha", &[b"alpha".to_vec(), b"alpha-2".to_vec()]),
        b"alpha-3"
    );
    assert_eq!(
        rename_name(b"alpha", &[b"alpha".to_vec(), b"alpha-3".to_vec()]),
        b"alpha-2"
    );
    assert_eq!(rename_name(b"alpha", &[b"alpha-2".to_vec()]), b"alpha");
    assert_eq!(rename_name(b"alpha", &[b"Alpha".to_vec()]), b"alpha-2");
    assert_eq!(rename_name(b"ALPHA", &[b"alpha".to_vec()]), b"ALPHA-2");
    assert_eq!(
        rename_name(b"alpha", &[b"alpha".to_vec(), b"ALPHA-2".to_vec()]),
        b"alpha-3"
    );
}

#[test]
fn a_valid_free_name_returns_unchanged() {
    for name in [
        &b"alpha"[..],
        b"alpha/scope/begin-the-work",
        b"unit-1.scope_2",
        b"alpha/lane/l1/journal/e1",
    ] {
        assert!(name_ok(name), "{:?}", String::from_utf8_lossy(name));
        assert_eq!(normalize_name(name), name);
        assert_eq!(rename_name(name, &[]), name);
    }
    assert!(!name_ok(b"alpha/"));
    assert!(!name_ok(b"alpha//beta"));
    assert!(!name_ok(b"_alpha"));
    assert!(!name_ok(b"alpha."));
    assert!(!name_ok(b"con"));
    assert!(!name_ok(&vec![b'a'; 201]));
}

#[test]
fn a_taken_capped_name_keeps_its_counter_and_caps() {
    let long = vec![b'a'; 250];
    let base = normalize_name(&long);
    let out = rename_name(&long, &[base]);
    assert!(out.len() <= RECORD_NAME_CAP);
    assert!(name_ok(&out), "{:?}", String::from_utf8_lossy(&out));
    assert!(out.ends_with(b"-2"));
    let long_name = format!(
        "{}/{}/{}",
        "a".repeat(190),
        "b".repeat(190),
        "c".repeat(190)
    );
    let base = normalize_name(long_name.as_bytes());
    let out = rename_name(long_name.as_bytes(), &[base]);
    assert!(out.len() <= RECORD_NAME_CAP);
    assert!(name_ok(&out), "{:?}", String::from_utf8_lossy(&out));
    assert!(out.ends_with(b"-2"));
}
