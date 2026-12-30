//! driver-behavior: the storage core's private differential driver behavior test, answering the
//! shell tool's calling convention byte for byte. It stages two scratch workspaces in one work
//! root under the drawer's scratch folder, the reference with the core posix driver and the
//! candidate with the driver part it is given as its configured driver at the extension tier,
//! runs the fixed step set through each workspace's own resolver under a cleared environment,
//! both sides at once, and compares every step: the exit code, the stdout bytes, and the
//! stderr shape. posix is the reference, so no answer is kept here; each step carries only its
//! intent (hold or refuse), and a reference that contradicts one proves nothing. The fixed set
//! holds 96 unconditional steps, three kept-apart writers w01 to w03 among them, plus eight
//! conditional write steps for a candidate whose capability card declares `store.cond`; a
//! candidate without it omits those eight, and the verdict line names the skip.
//!
//! Usage: driver-behavior `<driver part>` [--all]
//!   driver behavior: same: `<name>` answers the `<n>` steps as posix does         rc 0
//!   driver behavior: differs at step `<id>` (`<title>`): `<what differed>`           rc 1
//!   driver behavior: cannot run: `<reason>`                                      rc 2
//! A bad argument refuses rc 1 with one stderr line; a hangup, interrupt, or termination stops
//! both sides and each call in flight, removes the work root, and exits 129, 130, or 143.

use std::ffi::OsString;
#[cfg(unix)]
use std::fs::File;
use std::process::Command;

use crate::flags;
use crate::posix::b64;
use crate::sys::{
    dirname, env_bytes, is_dir, is_file, os_bytes, path_of, placed, q, same_dir, searchable,
    EXE_SUFFIX,
};
use crate::tool;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Intent {
    Hold,
    Refuse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Card,
    Full,
}

/// One step: its id, intent, compare mode, stdin fixture, title, and resolver call.
struct Step {
    id: &'static str,
    intent: Intent,
    mode: Mode,
    input: &'static str,
    title: &'static str,
    call: &'static str,
}

const fn s(
    id: &'static str,
    intent: Intent,
    mode: Mode,
    input: &'static str,
    title: &'static str,
    call: &'static str,
) -> Step {
    Step {
        id,
        intent,
        mode,
        input,
        title,
        call,
    }
}

use Intent::{Hold as H, Refuse as R};
use Mode::{Card as C, Full as F};

/// The fixture bytes the conditional fingerprints cover: the value of key `one`, the value of
/// `two`, and bytes no stored value holds.
const FIX_ONE: &[u8] = b"one\n";
const FIX_TWO: &[u8] = b"two";
const FIX_WRONG: &[u8] = b"old\n";

/// The fixed step set; `{S200}`, `{K512}`, `{D512}` stand for the longest keys, `{FP_ONE}`,
/// `{FP_TWO}`, `{FP_WRONG}` for the fingerprints of the fixture bytes.
const STEPS: &[Step] = &[
    s(
        "k01",
        H,
        C,
        "none",
        "the card through the resolver check",
        "check",
    ),
    s(
        "l01",
        H,
        F,
        "none",
        "list of the empty store",
        "store.list flat",
    ),
    s(
        "c00",
        H,
        F,
        "none",
        "scan of the empty store",
        "store.scan flat",
    ),
    s(
        "g00",
        R,
        F,
        "none",
        "get of an absent key",
        "store.get flat a/none",
    ),
    s("p01", H, F, "one", "put a value", "store.put flat a/k1"),
    s("g01", H, F, "none", "get the value", "store.get flat a/k1"),
    s(
        "p02",
        H,
        F,
        "two",
        "overwrite with a value without a final newline",
        "store.put flat a/k1",
    ),
    s(
        "g02",
        H,
        F,
        "none",
        "get the overwritten value",
        "store.get flat a/k1",
    ),
    s(
        "p03",
        H,
        F,
        "empty",
        "put an empty value",
        "store.put flat a/empty",
    ),
    s(
        "g03",
        H,
        F,
        "none",
        "get the empty value",
        "store.get flat a/empty",
    ),
    s(
        "p04",
        H,
        F,
        "nul",
        "put a value holding NUL bytes",
        "store.put flat a/nulbytes",
    ),
    s(
        "g04",
        H,
        F,
        "none",
        "get the value holding NUL bytes",
        "store.get flat a/nulbytes",
    ),
    s(
        "p05",
        H,
        F,
        "bad",
        "put a value of invalid UTF-8",
        "store.put flat a/bad",
    ),
    s(
        "g05",
        H,
        F,
        "none",
        "get the value of invalid UTF-8",
        "store.get flat a/bad",
    ),
    s(
        "p06",
        H,
        F,
        "all",
        "put every byte value",
        "store.put flat a/all",
    ),
    s(
        "g06",
        H,
        F,
        "none",
        "get every byte value",
        "store.get flat a/all",
    ),
    s(
        "p07",
        H,
        F,
        "one",
        "put a key of digits with a leading digit",
        "store.put flat k0/0123456789",
    ),
    s(
        "p08",
        H,
        F,
        "one",
        "put a key of every lower case letter",
        "store.put flat k1/abcdefghijklmnopqrstuvwxyz",
    ),
    s(
        "p09",
        H,
        F,
        "one",
        "put a key of every upper case letter",
        "store.put flat k2/ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    ),
    s(
        "p10",
        H,
        F,
        "one",
        "put a key holding dot, underscore, and dash",
        "store.put flat k3/x.y_z-w",
    ),
    s(
        "q01",
        H,
        F,
        "one",
        "put the order key o",
        "store.put deep o",
    ),
    s(
        "q02",
        H,
        F,
        "one",
        "put the order key o-a",
        "store.put deep o-a",
    ),
    s(
        "q03",
        H,
        F,
        "one",
        "put the order key o.a",
        "store.put deep o.a",
    ),
    s(
        "q04",
        H,
        F,
        "one",
        "put the order key o/a, a key below another key",
        "store.put deep o/a",
    ),
    s(
        "q05",
        H,
        F,
        "one",
        "put the order key o0",
        "store.put deep o0",
    ),
    s(
        "q06",
        H,
        F,
        "one",
        "put the order key oB",
        "store.put deep oB",
    ),
    s(
        "q07",
        H,
        F,
        "one",
        "put the order key o_a",
        "store.put deep o_a",
    ),
    s(
        "q08",
        H,
        F,
        "one",
        "put the order key oa",
        "store.put deep oa",
    ),
    s(
        "l02",
        H,
        F,
        "none",
        "list order across dash, dot, slash, digit, upper case, underscore, lower case",
        "store.list deep",
    ),
    s(
        "l03",
        H,
        F,
        "none",
        "list a prefix ending mid segment",
        "store.list deep o",
    ),
    s(
        "l04",
        H,
        F,
        "none",
        "list a prefix ending on a slash",
        "store.list deep o/",
    ),
    s(
        "l05",
        H,
        F,
        "none",
        "list a prefix ending on a dot",
        "store.list deep o.",
    ),
    s(
        "l06",
        H,
        F,
        "none",
        "list a prefix ending on an underscore, a literal",
        "store.list deep o_",
    ),
    s(
        "l07",
        H,
        F,
        "none",
        "list a prefix in the other case, nothing",
        "store.list deep O",
    ),
    s(
        "l08",
        H,
        F,
        "none",
        "list a prefix ending on a dash",
        "store.list deep o-",
    ),
    s(
        "l09",
        H,
        F,
        "none",
        "list a prefix naming a whole key",
        "store.list deep oa",
    ),
    s(
        "p20",
        H,
        F,
        "one",
        "put a 200 byte final segment",
        "store.put deep {S200}",
    ),
    s(
        "g20",
        H,
        F,
        "none",
        "get the 200 byte final segment",
        "store.get deep {S200}",
    ),
    s(
        "p21",
        H,
        F,
        "two",
        "put a 512 byte key of three segments",
        "store.put deep {K512}",
    ),
    s(
        "g21",
        H,
        F,
        "none",
        "get the 512 byte key of three segments",
        "store.get deep {K512}",
    ),
    s(
        "l10",
        H,
        F,
        "none",
        "list below the 200 byte segment",
        "store.list deep {S200}/",
    ),
    s(
        "p22",
        H,
        F,
        "three",
        "put a 512 byte key of 256 segments",
        "store.put deep {D512}",
    ),
    s(
        "g22",
        H,
        F,
        "none",
        "get the 512 byte key of 256 segments",
        "store.get deep {D512}",
    ),
    s(
        "l11",
        H,
        F,
        "none",
        "list below the deep folders",
        "store.list deep d/d/",
    ),
    s(
        "t01",
        H,
        F,
        "one",
        "put a mixed case key",
        "store.put flat t/Alpha",
    ),
    s(
        "t02",
        R,
        F,
        "two",
        "put a case twin of the whole key",
        "store.put flat t/alpha",
    ),
    s(
        "t03",
        R,
        F,
        "none",
        "get the key in another case",
        "store.get flat t/ALPHA",
    ),
    s(
        "t04",
        R,
        F,
        "two",
        "put a key whose leading segment is a case twin",
        "store.put flat T/beta",
    ),
    s(
        "t05",
        H,
        F,
        "none",
        "get the stored spelling",
        "store.get flat t/Alpha",
    ),
    s(
        "t06",
        R,
        F,
        "t06",
        "batch putting a case twin of a stored leading segment",
        "store.batch flat",
    ),
    s(
        "t07",
        H,
        F,
        "none",
        "list after the refused twin batch",
        "store.list flat u/",
    ),
    s(
        "t08",
        R,
        F,
        "t08",
        "batch putting two case twins",
        "store.batch flat",
    ),
    s(
        "t09",
        H,
        F,
        "none",
        "list after the batch of two twins",
        "store.list flat v/",
    ),
    s(
        "b01",
        H,
        F,
        "b01",
        "batch in order, a key put, deleted, and put again",
        "store.batch flat",
    ),
    s(
        "b02",
        H,
        F,
        "none",
        "get the key put again in the batch",
        "store.get flat b/1",
    ),
    s(
        "b03",
        H,
        F,
        "none",
        "get the other key of the batch",
        "store.get flat b/2",
    ),
    s(
        "b04",
        R,
        F,
        "b04",
        "batch whose third action fails",
        "store.batch flat",
    ),
    s(
        "b05",
        H,
        F,
        "none",
        "list after the batch whose third action failed",
        "store.list flat c/",
    ),
    s(
        "b06",
        R,
        F,
        "b06",
        "batch holding a case twin",
        "store.batch flat",
    ),
    s(
        "b07",
        H,
        F,
        "none",
        "list after the batch holding a case twin",
        "store.list flat d/",
    ),
    s(
        "b08",
        H,
        F,
        "b08",
        "batch putting and deleting one key",
        "store.batch flat",
    ),
    s(
        "b09",
        R,
        F,
        "none",
        "get the key the batch deleted",
        "store.get flat e/1",
    ),
    s(
        "b10",
        H,
        F,
        "b10",
        "batch of NUL, invalid UTF-8, and empty values",
        "store.batch flat",
    ),
    s(
        "b11",
        H,
        F,
        "none",
        "get the batch value holding NUL bytes",
        "store.get flat g/nulbytes",
    ),
    s(
        "b12",
        H,
        F,
        "none",
        "get the batch value of invalid UTF-8",
        "store.get flat g/bad",
    ),
    s(
        "b13",
        H,
        F,
        "none",
        "get the empty batch value",
        "store.get flat g/empty",
    ),
    s(
        "b14",
        R,
        F,
        "b14",
        "batch holding a malformed base64 value",
        "store.batch flat",
    ),
    s(
        "b15",
        H,
        F,
        "none",
        "list after the batch holding a malformed value",
        "store.list flat h/",
    ),
    s(
        "b16",
        R,
        F,
        "b16",
        "batch holding an unknown payload line",
        "store.batch flat",
    ),
    s(
        "b17",
        H,
        F,
        "none",
        "list after the batch holding an unknown line",
        "store.list flat i/",
    ),
    s(
        "b18",
        H,
        F,
        "b18",
        "batch putting one key twice",
        "store.batch flat",
    ),
    s(
        "b19",
        H,
        F,
        "none",
        "get the key the batch put twice",
        "store.get flat j/1",
    ),
    s(
        "m01",
        H,
        F,
        "none",
        "batched get: present, empty, NUL, invalid UTF-8, missing, repeated, in order",
        "store.get flat a/k1 a/empty a/nulbytes a/bad a/none a/k1 g/bad",
    ),
    s(
        "c01",
        H,
        F,
        "none",
        "scan of the flat namespace",
        "store.scan flat",
    ),
    s(
        "c02",
        H,
        F,
        "none",
        "scan of the deep namespace",
        "store.scan deep",
    ),
    s(
        "r03",
        R,
        F,
        "none",
        "an unknown function",
        "store.nosuch flat",
    ),
    s(
        "r04",
        R,
        F,
        "one",
        "put with an extra argument",
        "store.put flat a/k9 extra",
    ),
    s("r05", R, F, "none", "get with no key", "store.get flat"),
    s(
        "w01",
        H,
        F,
        "none",
        "eight concurrent writers, four keys apart and four the same",
        "store.put flat w/1",
    ),
    s(
        "w02",
        H,
        F,
        "none",
        "list the writer keys bytewise, each key once",
        "store.list flat w/",
    ),
    s(
        "w03",
        H,
        F,
        "none",
        "batched get of the writer keys, the same key once",
        "store.get flat w/1 w/2 w/3 w/4 w/same",
    ),
    s(
        "d01",
        H,
        F,
        "one",
        "conditional create of an absent key",
        "store.cond flat put d/1 absent",
    ),
    s(
        "d02",
        R,
        F,
        "two",
        "conditional create under absent refusing a stored key",
        "store.cond flat put d/1 absent",
    ),
    s(
        "d03",
        R,
        F,
        "two",
        "conditional put under a stale fingerprint",
        "store.cond flat put d/1 {FP_WRONG}",
    ),
    s(
        "d04",
        H,
        F,
        "two",
        "conditional put under the stored fingerprint",
        "store.cond flat put d/1 {FP_ONE}",
    ),
    s(
        "d05",
        H,
        F,
        "none",
        "conditional delete under the stored fingerprint",
        "store.cond flat delete d/1 {FP_TWO}",
    ),
    s(
        "d06",
        H,
        F,
        "d06",
        "conditioned batch creating two absent keys",
        "store.batch flat",
    ),
    s(
        "d07",
        R,
        F,
        "d07",
        "conditioned batch refused whole when an absent condition meets a stored key",
        "store.batch flat",
    ),
    s(
        "d08",
        H,
        F,
        "d08",
        "conditioned batch deleting the created keys under their fingerprints",
        "store.batch flat",
    ),
    s(
        "v01",
        H,
        F,
        "big",
        "put the 16 MiB value",
        "store.put flat z/big",
    ),
    s(
        "v02",
        H,
        F,
        "none",
        "get the 16 MiB value",
        "store.get flat z/big",
    ),
    s(
        "v03",
        H,
        F,
        "none",
        "delete the 16 MiB value",
        "store.delete flat z/big",
    ),
    s(
        "x01",
        H,
        F,
        "none",
        "delete a key",
        "store.delete flat a/k1",
    ),
    s(
        "x02",
        R,
        F,
        "none",
        "delete the deleted key again",
        "store.delete flat a/k1",
    ),
    s(
        "x03",
        R,
        F,
        "none",
        "get the deleted key",
        "store.get flat a/k1",
    ),
    s(
        "x04",
        H,
        F,
        "x04",
        "batch deleting every flat key the run wrote",
        "store.batch flat",
    ),
    s(
        "x05",
        H,
        F,
        "x05",
        "batch deleting every deep key the run wrote",
        "store.batch deep",
    ),
    s(
        "x06",
        H,
        F,
        "none",
        "list the flat namespace, empty",
        "store.list flat",
    ),
    s(
        "x07",
        H,
        F,
        "none",
        "list the deep namespace, empty",
        "store.list deep",
    ),
    s(
        "y01",
        H,
        F,
        "none",
        "list hides the reserved declaration and trace areas",
        "store.list flat",
    ),
    s(
        "y02",
        H,
        F,
        "none",
        "scan hides the reserved declaration and trace areas",
        "store.scan flat",
    ),
    s(
        "y03",
        H,
        F,
        "none",
        "list of a namespace holding only reserved files is empty",
        "store.list reserved",
    ),
    s(
        "y04",
        H,
        F,
        "none",
        "scan of a namespace holding only reserved files is empty",
        "store.scan reserved",
    ),
    s(
        "y05",
        H,
        F,
        "y05",
        "search over a namespace holding only reserved files finds nothing",
        "store.search reserved exact",
    ),
];

const SFX: &[u8] = b".sfx0123456789abcdefghijklmnopqrstuvwxyzABCDEFGH";
const PART_NEED: &[u8] =
    b"takes one driver part: a folder holding an executable driver, or the executable itself";

/// The longest keys and the fingerprints: a 200 byte segment cycling the key alphabet, a 512
/// byte key of three segments, a 512 byte key of 256 segments, and the hex fingerprints of the
/// three conditional fixture values.
struct Long {
    s200: Vec<u8>,
    k512: Vec<u8>,
    d512: Vec<u8>,
    fp_one: Vec<u8>,
    fp_two: Vec<u8>,
    fp_wrong: Vec<u8>,
}

impl Long {
    fn new() -> Self {
        let a = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ._-";
        let s200: Vec<u8> = (0..200).map(|i| a[i % a.len()]).collect();
        let k512 = q(&[&s200, b"/", &s200, b"/", &s200[..110]]);
        let d512 = q(&[&b"d/".repeat(255), b"dd"]);
        Long {
            s200,
            k512,
            d512,
            fp_one: crate::sha256::hex(FIX_ONE),
            fp_two: crate::sha256::hex(FIX_TWO),
            fp_wrong: crate::sha256::hex(FIX_WRONG),
        }
    }

    fn words(&self, call: &str) -> Vec<Vec<u8>> {
        call.split(' ')
            .map(|w| {
                let w = w.as_bytes();
                let mut o = w.to_vec();
                for (t, v) in [
                    (&b"{S200}"[..], &self.s200[..]),
                    (b"{K512}", &self.k512[..]),
                    (b"{D512}", &self.d512[..]),
                    (b"{FP_ONE}", &self.fp_one[..]),
                    (b"{FP_TWO}", &self.fp_two[..]),
                    (b"{FP_WRONG}", &self.fp_wrong[..]),
                ] {
                    if let Some(rest) = w.strip_prefix(t) {
                        o = q(&[v, rest]);
                    }
                }
                o
            })
            .collect()
    }
}

fn bh_bad(msg: &[u8]) -> ! {
    tool::warn(&q(&[
        b"driver-behavior: error: ",
        msg,
        b" (ERR_INVALID_ARGUMENT)\n",
    ]));
    std::process::exit(1)
}

fn bh_cannot(why: &[u8]) -> ! {
    tool::say(&q(&[b"driver behavior: cannot run: ", why]));
    tool::exit(2)
}

/// Whether the two file names are one name once the host's placed suffix is set aside: a
/// resolver answer naming `driver` and an expectation naming `driver.exe` are one driver on
/// Windows, and the unix spelling is unchanged.
fn bh_same_name(a: &[u8], b: &[u8], suffix: &[u8]) -> bool {
    let strip = |p: &[u8]| {
        let base = p.rsplit(|&c| c == b'/').next().unwrap_or_default();
        base.strip_suffix(suffix).unwrap_or(base).to_vec()
    };
    strip(a) == strip(b)
}

/// Whether the resolver's answer and the expected driver path name one driver file: the file
/// names are equal after the placed suffix is normalized and their folders are one folder by
/// identity, so a workspace reached by a second spelling (a POSIX symlink, a Windows substituted
/// drive) compares equal while another file, or the same name in another folder, does not.
fn bh_same_driver(resolved: &[u8], expected: &[u8]) -> bool {
    bh_same_name(resolved, expected, EXE_SUFFIX.as_bytes())
        && same_dir(&dirname(resolved), &dirname(expected))
}

/// Whether the test seam is on: the Windows case sets CTX_BEHAVIOR_DEBUG so a refusal names the
/// two driver paths in its captured output; the shipped default stays path-free.
fn bh_debug() -> bool {
    !env_bytes("CTX_BEHAVIOR_DEBUG").is_empty()
}

/// The posix reference check over one step's exit code and stderr: posix must hold what the
/// step holds and refuse what it refuses, with one function-and-code line on a refusal and
/// silence on a hold; the cannot-run reason when the reference contradicts the step, else none.
fn bh_reference_refusal(
    id: &str,
    title: &str,
    intent: Intent,
    rc: i32,
    err: &[u8],
) -> Option<Vec<u8>> {
    let at = q(&[b"step ", id.as_bytes(), b" (", title.as_bytes(), b")"]);
    if intent == Intent::Hold && rc != 0 {
        return Some(q(&[
            b"posix refused ",
            &at,
            b", which it must hold; nothing is proven",
        ]));
    }
    if intent == Intent::Refuse && rc == 0 {
        return Some(q(&[
            b"posix held ",
            &at,
            b", which it must refuse; nothing is proven",
        ]));
    }
    let (n, code, func) = bh_shape(err);
    if rc == 0 {
        if n != 0 {
            return Some(q(&[
                b"posix wrote to stderr while it held ",
                &at,
                b"; nothing is proven",
            ]));
        }
    } else if n != 1 || code.is_empty() || func.is_empty() {
        return Some(q(&[
            b"posix refused ",
            &at,
            b" without one line naming its function and code; nothing is proven",
        ]));
    }
    None
}

/// One step as the loop judges it: the step itself, the driver name, both sides' exit codes, and
/// the posix reference's stderr.
struct BhStepCheck<'a> {
    st: &'a Step,
    name: &'a [u8],
    xa: i32,
    xb: i32,
    err_a: &'a [u8],
}

/// One step's verdict: the posix reference contradicted the step (cannot run with the reason),
/// the candidate differs (with the differs line), or both sides answer alike.
enum BhVerdict {
    CannotRun(Vec<u8>),
    Differs(Vec<u8>),
    Same,
}

/// The difference between the two stderr shapes as the loop words it: the line count, the
/// refusing function, or the refusal code, or none when they are alike.
fn bh_stderr_diff(err_a: &[u8], err_b: &[u8]) -> Option<Vec<u8>> {
    let (na, ca, fa) = bh_shape(err_a);
    let (nb, cb, fb) = bh_shape(err_b);
    if na != nb {
        Some(format!("stderr lines, {na} on posix, {nb} on ").into_bytes())
    } else if fa != fb {
        let fb = if fb.is_empty()
            || !fb
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        {
            b"another function".to_vec()
        } else {
            fb
        };
        Some(q(&[
            b"the refusal names ",
            &fa,
            b" on posix, ",
            &fb,
            b" on ",
        ]))
    } else if ca != cb {
        Some(q(&[
            b"the refusal code is ",
            &ca,
            b" on posix, ",
            if cb.is_empty() { b"none" } else { &cb },
            b" on ",
        ]))
    } else {
        None
    }
}

/// The loop's per-step guard and comparison: the posix reference must hold what the step holds
/// and refuse what it refuses, in the one line shape, before anything is compared. `compare` is
/// false after a first difference under a run without --all, when only that guard runs. The
/// candidate's stdout sizes and stderr are read through the closures only when the comparison
/// reaches them.
fn bh_step_verdict(
    check: &BhStepCheck<'_>,
    compare: bool,
    out_sizes: &dyn Fn() -> Option<(u64, u64)>,
    err_b: &dyn Fn() -> Vec<u8>,
) -> BhVerdict {
    let (st, xa, xb) = (check.st, check.xa, check.xb);
    if let Some(why) = bh_reference_refusal(st.id, st.title, st.intent, xa, check.err_a) {
        return BhVerdict::CannotRun(why);
    }
    if !compare {
        return BhVerdict::Same;
    }
    let what: Option<Vec<u8>> = if xa != xb {
        Some(format!("exit code {xa} on posix, {xb} on ").into_bytes())
    } else {
        let out_diff = if st.mode == Mode::Full {
            out_sizes()
        } else {
            None
        };
        if let Some((sa, sb)) = out_diff {
            Some(format!("stdout differs, {sa} bytes on posix, {sb} on ").into_bytes())
        } else {
            bh_stderr_diff(check.err_a, &err_b())
        }
    };
    match what {
        Some(what) => BhVerdict::Differs(q(&[
            b"driver behavior: differs at step ",
            st.id.as_bytes(),
            b" (",
            st.title.as_bytes(),
            b"): ",
            &what,
            check.name,
        ])),
        None => BhVerdict::Same,
    }
}

/// The refusal when the resolver's answer is not the configured driver. The default names no
/// path, so the install's message and the conformance check stay path-free; the test seam adds
/// both paths for the hosted log.
fn bh_driver_refusal(resolved: &[u8], expected: &[u8], debug: bool) -> Vec<u8> {
    if debug {
        q(&[
            b"the candidate resolves as '",
            resolved,
            b"', not as its scratch workspace's configured driver '",
            expected,
            b"'",
        ])
    } else {
        b"the candidate resolves as another driver file, not as its scratch workspace's configured driver"
            .to_vec()
    }
}

/// The refusal when the candidate's resolve fails. The default names no path; the test seam adds
/// the expected path and the resolver's first stderr line, so the hosted log carries the reason.
fn bh_resolve_refusal(rc: i32, expected: &[u8], err: &[u8], debug: bool) -> Vec<u8> {
    let mut m = q(&[
        b"the candidate's resolve failed (rc ",
        rc.to_string().as_bytes(),
        b") in its scratch workspace",
    ]);
    if debug {
        m = q(&[&m, b"; its configured driver is '", expected, b"'"]);
        if let Some(line) = err
            .split(|&c| c == b'\n')
            .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
            .find(|l| !l.is_empty())
        {
            m = q(&[&m, b"; it answered: ", line]);
        }
    }
    m
}

/// `${p%/*}`: the text before its last slash, the whole text when it holds none.
fn up(p: &[u8]) -> Vec<u8> {
    match p.iter().rposition(|&c| c == b'/') {
        Some(i) => p[..i].to_vec(),
        None => p.to_vec(),
    }
}

/// cp -R of one entry as BSD cp copies it: a folder with its entries and its own mode, a file
/// with its bytes and the source's mode less the umask, a link as a link.
fn cp_r(from: &[u8], to: &[u8]) -> bool {
    let Some(m) = crate::sys::lstat(from) else {
        return false;
    };
    let ft = m.file_type();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
        if ft.is_symlink() {
            return std::fs::read_link(path_of(from))
                .and_then(|t| std::os::unix::fs::symlink(t, path_of(to)))
                .is_ok();
        }
        let mode = m.permissions().mode() & 0o7777;
        if ft.is_dir() {
            // a folder that cannot be listed fails the copy, as cp -R fails it, before the copy
            // takes a mode the work root's removal could not get past
            let Some(names) = crate::sys::names(from) else {
                return false;
            };
            if std::fs::DirBuilder::new()
                .mode(0o700)
                .create(path_of(to))
                .is_err()
            {
                return false;
            }
            for n in names {
                if !cp_r(&q(&[from, b"/", &n]), &q(&[to, b"/", &n])) {
                    return false;
                }
            }
            return std::fs::set_permissions(path_of(to), std::fs::Permissions::from_mode(mode))
                .is_ok();
        }
        let (Ok(mut src), Ok(mut dst)) = (
            File::open(path_of(from)),
            std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(mode & !0o6000)
                .open(path_of(to)),
        ) else {
            return false;
        };
        std::io::copy(&mut src, &mut dst).is_ok()
    }
    #[cfg(not(unix))]
    {
        let _ = (ft, m);
        crate::sys::copy_tree(from, to)
    }
}

struct Bh {
    name: Vec<u8>,
    form: Vec<u8>,
    cand: Vec<u8>,
    storage: Vec<u8>,
    work: Vec<u8>,
    long: Long,
}

impl Bh {
    fn fx(&self, n: &str) -> Vec<u8> {
        q(&[&self.work, b"/x/", n.as_bytes()])
    }

    /// bh_fixtures: every step's stdin, made once and read by both sides; the value at the cap
    /// holds every byte value, a newline every 65281 bytes.
    fn bh_fixtures(&self) -> bool {
        if std::fs::create_dir(path_of(&q(&[&self.work, b"/x"]))).is_err() {
            return false;
        }
        let all: Vec<u8> = (0..=255u8).collect();
        let f: Vec<u8> = (0..=255u8)
            .filter(|&b| b != 10)
            .collect::<Vec<u8>>()
            .repeat(256);
        let u = q(&[&f, b"\n"]).repeat(256);
        let big = q(&[&all, &u, &f[..65024]]);
        let (one, two, three, nul, bad) = (
            FIX_ONE,
            FIX_TWO,
            &b"three\n"[..],
            &b"a\0b\0"[..],
            &b"\xff\xfe\x80\xc0\xaf\xed\xa0\x80x"[..],
        );
        let put =
            |k: &[u8], v: &[u8]| q(&[b"action=put\nkey=", k, b"\nvalue_b64=", &b64(v), b"\n"]);
        let raw = |k: &[u8], v: &[u8]| q(&[b"action=put\nkey=", k, b"\nvalue_b64=", v, b"\n"]);
        let cond_put = |k: &[u8], expect: &[u8], v: &[u8]| {
            q(&[
                b"action=put\nkey=",
                k,
                b"\nif-match=",
                expect,
                b"\nvalue_b64=",
                &b64(v),
                b"\n",
            ])
        };
        let cond_del = |k: &[u8], expect: &[u8]| {
            q(&[b"action=delete\nkey=", k, b"\nif-match=", expect, b"\n"])
        };
        let del = |ks: &[&[u8]]| {
            ks.iter()
                .flat_map(|k| q(&[b"action=delete\nkey=", k, b"\n"]))
                .collect::<Vec<u8>>()
        };
        let fp_one = crate::sha256::hex(one);
        let fp_two = crate::sha256::hex(two);
        let l = &self.long;
        let files: Vec<(&str, Vec<u8>)> = vec![
            ("none", Vec::new()),
            ("empty", Vec::new()),
            ("one", one.to_vec()),
            ("two", two.to_vec()),
            ("three", three.to_vec()),
            ("nul", nul.to_vec()),
            ("bad", bad.to_vec()),
            ("all", all.clone()),
            ("big", big),
            (
                "b01",
                q(&[
                    &put(b"b/1", one),
                    &put(b"b/2", two),
                    &del(&[b"b/1"]),
                    &put(b"b/1", three),
                ]),
            ),
            (
                "b04",
                q(&[&put(b"c/1", one), &put(b"c/2", two), &del(&[b"c/9"])]),
            ),
            ("b06", q(&[&put(b"d/Q", one), &put(b"d/q", two)])),
            ("b08", q(&[&put(b"e/1", one), &del(&[b"e/1"])])),
            (
                "b10",
                q(&[
                    &put(b"g/nulbytes", nul),
                    &put(b"g/bad", bad),
                    &raw(b"g/empty", b""),
                ]),
            ),
            ("b14", q(&[&put(b"h/1", one), &raw(b"h/2", b"***")])),
            ("b16", q(&[&put(b"i/1", one), b"head=none\n"])),
            ("b18", q(&[&put(b"j/1", one), &put(b"j/1", two)])),
            ("t06", q(&[&put(b"u/1", one), &put(b"T/gamma", two)])),
            ("t08", q(&[&put(b"v/1", one), &put(b"V/2", two)])),
            (
                "d06",
                q(&[
                    &cond_put(b"d/2", b"absent", one),
                    &cond_put(b"d/3", b"absent", two),
                ]),
            ),
            (
                "d07",
                q(&[
                    &cond_put(b"d/4", b"absent", one),
                    &cond_put(b"d/2", b"absent", two),
                ]),
            ),
            (
                "d08",
                q(&[&cond_del(b"d/2", &fp_one), &cond_del(b"d/3", &fp_two)]),
            ),
            (
                "x04",
                del(&[
                    b"a/all",
                    b"a/bad",
                    b"a/empty",
                    b"a/nulbytes",
                    b"b/1",
                    b"b/2",
                    b"g/bad",
                    b"g/empty",
                    b"g/nulbytes",
                    b"j/1",
                    b"k0/0123456789",
                    b"k1/abcdefghijklmnopqrstuvwxyz",
                    b"k2/ABCDEFGHIJKLMNOPQRSTUVWXYZ",
                    b"k3/x.y_z-w",
                    b"t/Alpha",
                    b"w/1",
                    b"w/2",
                    b"w/3",
                    b"w/4",
                    b"w/same",
                ]),
            ),
            (
                "x05",
                del(&[
                    b"o", b"o-a", b"o.a", b"o/a", b"o0", b"oB", b"o_a", b"oa", &l.s200, &l.k512,
                    &l.d512,
                ]),
            ),
            ("y05", b"query=reserved\n".to_vec()),
        ];
        files
            .into_iter()
            .all(|(n, b)| std::fs::write(path_of(&self.fx(n)), b).is_ok())
    }

    /// bh_stage: a scratch workspace holding a copy of the storage core and the two synthetic
    /// namespaces; a candidate is copied to the extension tier and named as the workspace's
    /// configured driver.
    fn bh_stage(&self, root: &[u8], candidate: bool) -> bool {
        let d = |p: &[u8]| q(&[root, p]);
        for p in [
            &b""[..],
            b"/.contexture",
            b"/.contexture/tmp",
            b"/.contexture/modules",
            b"/.contexture/modules/flat",
            b"/.contexture/modules/deep",
            b"/.contexture/modules/reserved",
            b"/flat/_decl",
            b"/flat/_trace/flat",
            b"/deep/_decl",
            b"/deep/_trace/deep",
            b"/reserved/_decl",
            b"/reserved/_trace/reserved",
        ] {
            if crate::sys::mkdir_p(&d(p)) {
                continue;
            }
            return false;
        }
        if !cp_r(&self.storage, &d(b"/.contexture/storage")) {
            return false;
        }
        // the scratch workspace's runtime anchor: the storage core's entries are links relative
        // to the drawer's `.contexture/runtime`, so a copy needs the anchor to run (the machine
        // drawer's shape, never a copied binary; a Windows storage copy holds its own files)
        #[cfg(unix)]
        if std::env::current_exe().map_or(true, |me| {
            std::os::unix::fs::symlink(me, path_of(&d(b"/.contexture/runtime"))).is_err()
        }) {
            return false;
        }
        if std::fs::write(
            path_of(&d(b"/.contexture/modules/flat/data")),
            b"key: <a>/<b>\n",
        )
        .is_err()
            || std::fs::write(
                path_of(&d(b"/.contexture/modules/deep/data")),
                q(&[b"key: <p...>\nsuffix: ", SFX, b"\n"]),
            )
            .is_err()
            || std::fs::write(
                path_of(&d(b"/.contexture/modules/reserved/data")),
                b"key: <id>\n",
            )
            .is_err()
        {
            return false;
        }
        // The reserved files are planted under the workspace root, and under the candidate's
        // place when one is given (the fixture driver's `.contexture/<name>`).
        let bases: Vec<Vec<u8>> = if candidate {
            vec![root.to_vec(), q(&[root, b"/.contexture/", &self.name])]
        } else {
            vec![root.to_vec()]
        };
        for base in &bases {
            for (ns, rel) in [
                ("flat", "_decl/flat"),
                ("flat", "_trace/flat/1"),
                ("deep", "_decl/deep"),
                ("deep", "_trace/deep/1"),
                ("reserved", "_decl/reserved"),
                ("reserved", "_trace/reserved/1"),
            ] {
                let p = q(&[base, b"/", ns.as_bytes(), b"/", rel.as_bytes()]);
                let dir = match p.iter().rposition(|&c| c == b'/') {
                    Some(i) => &p[..i],
                    None => p.as_slice(),
                };
                if !crate::sys::mkdir_p(dir) || std::fs::write(path_of(&p), b"reserved\n").is_err()
                {
                    return false;
                }
            }
        }
        let config = if candidate {
            q(&[b"record.format: 1\nstorage.driver: ", &self.name, b"\n"])
        } else {
            b"record.format: 1\n".to_vec()
        };
        if std::fs::write(path_of(&d(b"/.contexture/config")), config).is_err() {
            return false;
        }
        if !candidate {
            return true;
        }
        crate::sys::mkdir_p(&d(b"/.contexture/extensions/storage/drivers"))
            && cp_r(
                &self.cand,
                &d(&q(&[
                    b"/.contexture/extensions/storage/drivers/",
                    &self.name,
                ])),
            )
    }

    /// bh_call: the root's own resolver from the root, with only PATH, HOME, USER, TZ, the C
    /// locale, and a TMPDIR, a CTX_ROOT, and a CTX_SCRATCH_ROOT inside the root.
    fn bh_call(&self, root: &[u8], words: &[Vec<u8>], input: &[u8], out: &[u8], err: &[u8]) -> i32 {
        let mut c = Command::new(path_of(&placed(&q(&[
            root,
            b"/.contexture/storage/scripts/driver-resolver",
        ]))));
        c.args(words.iter().map(|w| path_of(w).into_os_string()));
        c.env_clear();
        let path = std::env::var_os("PATH")
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "/usr/bin:/bin".into());
        c.env("PATH", path);
        for k in ["HOME", "USER", "TZ"] {
            if let Some(v) = std::env::var_os(k) {
                c.env(k, v);
            }
        }
        c.env("LC_ALL", "C")
            .env("TMPDIR", path_of(&q(&[root, b"/.contexture/tmp"])))
            .env("CTX_ROOT", path_of(root))
            .env(
                "CTX_SCRATCH_ROOT",
                path_of(&q(&[root, b"/.contexture/tmp/v"])),
            );
        c.current_dir(path_of(root));
        tool::run_files(&mut c, input, out, err)
    }

    /// bh_side: every active step through the root's resolver; each step's exit code, or none
    /// when the side could not run.
    fn bh_side(&self, root: &[u8], out: &[u8], steps: &[&Step]) -> Option<Vec<i32>> {
        tool::locked(|| std::fs::create_dir(path_of(out))).ok()?;
        let mut rcs = Vec::new();
        for st in steps {
            if st.id == "w01" {
                rcs.push(self.bh_writers(root, out)?);
                continue;
            }
            let o = q(&[out, b"/", st.id.as_bytes()]);
            rcs.push(self.bh_call(
                root,
                &self.long.words(st.call),
                &self.fx(st.input),
                &q(&[&o, b".out"]),
                &q(&[&o, b".err"]),
            ));
        }
        Some(rcs)
    }

    /// bh_writers: step w01's eight resolver children started at once, each with its own stdin,
    /// stdout, and stderr files under the side's output folder: four distinct keys and four
    /// writers of the same key with the same value. Their exit codes answer in one deterministic
    /// line, and their stderr bytes go to the step's stderr file so a silent posix side shows
    /// empty and a noisy candidate differs.
    fn bh_writers(&self, root: &[u8], out: &[u8]) -> Option<i32> {
        let calls: [(&str, &str); 8] = [
            ("store.put flat w/1", "one"),
            ("store.put flat w/2", "two"),
            ("store.put flat w/3", "three"),
            ("store.put flat w/4", "all"),
            ("store.put flat w/same", "one"),
            ("store.put flat w/same", "one"),
            ("store.put flat w/same", "one"),
            ("store.put flat w/same", "one"),
        ];
        let mut files: Vec<WriterCall> = Vec::new();
        for (i, (call, fixture)) in calls.iter().enumerate() {
            let base = q(&[out, b"/w01.c", i.to_string().as_bytes()]);
            let input = q(&[&base, b".in"]);
            let output = q(&[&base, b".out"]);
            let stderr = q(&[&base, b".err"]);
            let bytes = std::fs::read(path_of(&self.fx(fixture))).ok()?;
            std::fs::write(path_of(&input), bytes).ok()?;
            files.push(WriterCall {
                words: self.long.words(call),
                input,
                output,
                stderr,
            });
        }
        let barrier = std::sync::Barrier::new(files.len());
        let rcs: Vec<i32> = std::thread::scope(|sc| {
            let handles: Vec<_> = files
                .iter()
                .map(|f| {
                    let barrier = &barrier;
                    let (words, input, output, stderr) = (&f.words, &f.input, &f.output, &f.stderr);
                    sc.spawn(move || {
                        barrier.wait();
                        self.bh_call(root, words, input, output, stderr)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap_or(2)).collect()
        });
        let mut errs = Vec::new();
        for f in &files {
            errs.extend_from_slice(&tool::slurp(&f.stderr));
        }
        std::fs::write(path_of(&q(&[out, b"/w01.err"])), &errs).ok()?;
        std::fs::write(path_of(&q(&[out, b"/w01.out"])), bh_writers_answer(&rcs)).ok()?;
        Some(0)
    }
}

/// One concurrent writer child of step w01 and the three files it runs from.
struct WriterCall {
    words: Vec<Vec<u8>>,
    input: Vec<u8>,
    output: Vec<u8>,
    stderr: Vec<u8>,
}

/// bh_writers_answer: the deterministic answer line of step w01: `writers 8 rc 0` when every
/// writer exited 0, else the writer count and the exit codes in child order.
fn bh_writers_answer(rcs: &[i32]) -> Vec<u8> {
    if rcs.iter().all(|&r| r == 0) {
        format!("writers {} rc 0\n", rcs.len()).into_bytes()
    } else {
        let mut a = format!("writers {} rc", rcs.len());
        for r in rcs {
            a.push_str(&format!(" {r}"));
        }
        a.push('\n');
        a.into_bytes()
    }
}

/// bh_card_has: whether the capability card's optional list names the capability token exactly.
fn bh_card_has(card: &[u8], token: &[u8]) -> bool {
    let key = b"\"optional\"";
    let Some(at) = crate::sys::find(card, key) else {
        return false;
    };
    let rest = &card[at + key.len()..];
    let Some(open) = rest.iter().position(|&c| c == b'[') else {
        return false;
    };
    let after = &rest[open + 1..];
    let Some(close) = after.iter().position(|&c| c == b']') else {
        return false;
    };
    let mut inner = &after[..close];
    while let Some(a) = inner.iter().position(|&c| c == b'"') {
        let tail = &inner[a + 1..];
        let Some(b) = tail.iter().position(|&c| c == b'"') else {
            break;
        };
        if &tail[..b] == token {
            return true;
        }
        inner = &tail[b + 1..];
    }
    false
}

/// bh_shape: the stderr file's line count, the code in the last parentheses ending its first
/// line, and the function before its `: error: ` (the resolver's own line before `: ERROR: `).
fn bh_shape(err: &[u8]) -> (usize, Vec<u8>, Vec<u8>) {
    let recs: Vec<&[u8]> = crate::json::lines(err).collect();
    let l = recs.first().copied().unwrap_or_default();
    let find = |n: &[u8]| crate::sys::find(l, n);
    let f = find(b": error: ")
        .or_else(|| find(b": ERROR: "))
        .map_or(Vec::new(), |i| l[..i].to_vec());
    let c = match (l.last(), l.iter().rposition(|&c| c == b'(')) {
        (Some(b')'), Some(i)) => {
            let inner = &l[i + 1..l.len() - 1];
            let ok = inner.first().is_some_and(u8::is_ascii_uppercase)
                && inner
                    .iter()
                    .all(|&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_');
            if ok {
                inner.to_vec()
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    };
    (recs.len(), c, f)
}

/// The driver-behavior entry: the candidate driver part, or every part under --all, against
/// the posix reference over the fixed step set. Returns 0 same, 1 differs, 2 cannot run.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let mut all = false;
    let mut part: Option<Vec<u8>> = None;
    for a in args.iter().map(|s| os_bytes(s)) {
        match flags::classify(&a) {
            flags::Kind::Flag {
                name: b"all",
                value: None,
            } => all = true,
            flags::Kind::Word(w) => {
                if part.is_some() {
                    bh_bad(PART_NEED);
                }
                part = Some(w.to_vec());
            }
            flags::Kind::Short(_) | flags::Kind::Flag { .. } => {
                bh_bad(&q(&[b"unknown option '", &a, b"'"]));
            }
        }
    }
    let mut part = part.unwrap_or_default();
    while part.last() == Some(&b'/') {
        part.pop();
    }
    if part.is_empty() {
        bh_bad(PART_NEED);
    }
    let (pd, name) = match part.iter().rposition(|&c| c == b'/') {
        Some(i) => (part[..i].to_vec(), part[i + 1..].to_vec()),
        None => (b".".to_vec(), part.clone()),
    };
    let pd = if pd.is_empty() { b"/".to_vec() } else { pd };
    if name.first() == Some(&b'.')
        || !name
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    {
        bh_bad(b"the driver part's name is not a driver name (letters, digits, dot, underscore, dash, not opening with a dot)");
    }
    if name == b"posix" {
        bh_bad(b"the driver part takes the reference driver's name, posix");
    }
    let Some(pd) = tool::enter(&pd) else {
        bh_bad(PART_NEED)
    };
    let cand = if pd.ends_with(b"/") {
        q(&[&pd, &name])
    } else {
        q(&[&pd, b"/", &name])
    };
    let form = if is_dir(&cand) {
        let d = placed(&q(&[&cand, b"/driver"]));
        if !(is_file(&d) && searchable(&d)) {
            bh_bad(PART_NEED);
        }
        placed(&q(&[&name, b"/driver"]))
    } else if is_file(&cand) && searchable(&cand) {
        name.clone()
    } else {
        bh_bad(PART_NEED)
    };

    let Some(home) = tool::home(argv0) else {
        tool::say(b"driver behavior: cannot run: the storage core cannot be found");
        std::process::exit(2)
    };
    let storage = up(&home);
    let drawer = up(&storage);
    if !searchable(&placed(&q(&[&home, b"/driver-resolver"]))) {
        tool::say(b"driver behavior: cannot run: the storage core is not installed");
        std::process::exit(2)
    }
    tool::arm();

    let tmp = q(&[&drawer, b"/tmp"]);
    let work = {
        let mut h = tool::held();
        if !is_dir(&tmp) && std::fs::create_dir(path_of(&tmp)).is_ok() {
            h.made(&tmp);
        }
        let w = crate::sys::mktemp_dir(&q(&[&tmp, b"/bt."]));
        if let Some(w) = &w {
            h.hold(w);
        }
        w
    };
    let Some(work) = work.filter(|w| is_dir(w)) else {
        bh_cannot(b"the drawer's scratch folder cannot hold the work root")
    };
    let bh = Bh {
        name,
        form,
        cand,
        storage,
        work,
        long: Long::new(),
    };

    if !{
        let _h = tool::held();
        bh.bh_fixtures()
    } {
        bh_cannot(b"the step fixtures cannot be made");
    }
    let (a, b) = (q(&[&bh.work, b"/a"]), q(&[&bh.work, b"/b"]));
    if !{
        let _h = tool::held();
        bh.bh_stage(&a, false) && bh.bh_stage(&b, true)
    } {
        bh_cannot(b"the scratch workspaces cannot be staged");
    }
    let res = q(&[&bh.work, b"/resolved"]);
    // the empty fixture bh_fixtures made is the probe's stdin: a real file, never /dev/null,
    // which a native Windows process cannot open
    let empty = bh.fx("none");
    let err = q(&[&bh.work, b"/resolve.err"]);
    let rc = bh.bh_call(&b, &[b"resolve".to_vec()], &empty, &res, &err);
    let expected = q(&[&b, b"/.contexture/extensions/storage/drivers/", &bh.form]);
    if rc != 0 {
        bh_cannot(&bh_resolve_refusal(
            rc,
            &expected,
            &tool::slurp(&err),
            bh_debug(),
        ));
    }
    let resolved = tool::slurp(&res);
    let mut end = resolved.len();
    while end > 0 && resolved[end - 1] == b'\n' {
        end -= 1;
    }
    if !bh_same_driver(&resolved[..end], &expected) {
        bh_cannot(&bh_driver_refusal(&resolved[..end], &expected, bh_debug()));
    }
    let cap_out = q(&[&bh.work, b"/capability"]);
    let cap_err = q(&[&bh.work, b"/capability.err"]);
    let cond = bh.bh_call(&b, &[b"capability".to_vec()], &empty, &cap_out, &cap_err) == 0
        && bh_card_has(&tool::slurp(&cap_out), b"store.cond");
    let steps: Vec<&Step> = STEPS
        .iter()
        .filter(|st| cond || !st.id.starts_with('d'))
        .collect();

    let (oa, ob) = (q(&[&bh.work, b"/oa"]), q(&[&bh.work, b"/ob"]));
    let steps_ref: &[&Step] = &steps;
    let (ra, rb) = std::thread::scope(|sc| {
        let side = |root: &'_ [u8], out: &'_ [u8]| {
            let (root, out) = (root.to_vec(), out.to_vec());
            let bh = &bh;
            let steps = steps_ref;
            std::thread::Builder::new()
                .stack_size(crate::sys::THREAD_STACK)
                .spawn_scoped(sc, move || bh.bh_side(&root, &out, steps))
        };
        let (ta, tb) = (side(&a, &oa), side(&b, &ob));
        let joined = |t: std::io::Result<std::thread::ScopedJoinHandle<'_, Option<Vec<i32>>>>| {
            t.ok().and_then(|h| h.join().ok()).flatten()
        };
        (joined(ta), joined(tb))
    });
    let (Some(ra), Some(rb)) = (ra, rb) else {
        bh_cannot(b"a scratch workspace could not run its steps")
    };

    let mut n = 0;
    let mut first: Option<Vec<u8>> = None;
    let mut lines: Vec<u8> = Vec::new();
    for (k, st) in steps.iter().enumerate() {
        n += 1;
        let at = q(&[b"step ", st.id.as_bytes(), b" (", st.title.as_bytes(), b")"]);
        let (Some(&xa), Some(&xb)) = (ra.get(k), rb.get(k)) else {
            bh_cannot(&q(&[b"a scratch workspace did not answer ", &at]))
        };
        let file = |o: &[u8], ext: &[u8]| q(&[o, b"/", st.id.as_bytes(), ext]);
        let err_a = tool::slurp(&file(&oa, b".err"));
        let compare = first.is_none() || all;
        let out_sizes = || -> Option<(u64, u64)> {
            let read = |p: &[u8]| std::fs::read(path_of(p));
            let size = |p: &[u8]| std::fs::metadata(path_of(p)).map(|m| m.len()).unwrap_or(0);
            let (outa, outb) = (file(&oa, b".out"), file(&ob, b".out"));
            if matches!((read(&outa), read(&outb)), (Ok(x), Ok(y)) if x == y) {
                None
            } else {
                Some((size(&outa), size(&outb)))
            }
        };
        let err_b = || tool::slurp(&file(&ob, b".err"));
        let check = BhStepCheck {
            st,
            name: &bh.name,
            xa,
            xb,
            err_a: &err_a,
        };
        match bh_step_verdict(&check, compare, &out_sizes, &err_b) {
            BhVerdict::CannotRun(why) => bh_cannot(&why),
            BhVerdict::Same => continue,
            BhVerdict::Differs(line) => {
                if first.is_none() {
                    first = Some(line.clone());
                }
                if all {
                    lines.extend_from_slice(&line);
                    lines.push(b'\n');
                }
            }
        }
    }
    let Some(first) = first else {
        let skip: &[u8] = if cond {
            b""
        } else {
            b" (skipped d01-d08: store.cond not declared)"
        };
        tool::say(&q(&[
            b"driver behavior: same: ",
            &bh.name,
            format!(" answers the {n} steps as posix does").as_bytes(),
            skip,
        ]));
        tool::exit(0)
    };
    tool::emit(&lines);
    tool::say(&first);
    tool::exit(1)
}

#[cfg(test)]
mod tests {
    use super::{
        bh_card_has, bh_reference_refusal, bh_shape, bh_step_verdict, bh_writers_answer,
        BhStepCheck, BhVerdict, Intent, Long, STEPS,
    };

    #[test]
    fn the_reference_guard_answers_cannot_run_for_a_refusing_or_noisy_reference() {
        let refusal = b"store.list: error: refused (ERR_STORAGE_READ)\n";
        assert_eq!(
            bh_reference_refusal("h01", "a hold step", Intent::Hold, 2, refusal).as_deref(),
            Some(
                &b"posix refused step h01 (a hold step), which it must hold; nothing is proven"[..]
            )
        );
        assert_eq!(
            bh_reference_refusal("l01", "a refuse step", Intent::Refuse, 0, b"").as_deref(),
            Some(
                &b"posix held step l01 (a refuse step), which it must refuse; nothing is proven"[..]
            )
        );
        assert_eq!(
            bh_reference_refusal("h01", "a hold step", Intent::Hold, 0, b"noise\n").as_deref(),
            Some(
                &b"posix wrote to stderr while it held step h01 (a hold step); nothing is proven"[..]
            )
        );
        assert_eq!(
            bh_reference_refusal("l01", "a refuse step", Intent::Refuse, 2, b"no code\n").as_deref(),
            Some(
                &b"posix refused step l01 (a refuse step) without one line naming its function and code; nothing is proven"[..]
            )
        );
        assert!(bh_reference_refusal("h01", "a hold step", Intent::Hold, 0, b"").is_none());
        assert!(bh_reference_refusal("l01", "a refuse step", Intent::Refuse, 2, refusal).is_none());
    }

    #[test]
    fn the_step_verdict_turns_a_refusing_or_holding_reference_into_cannot_run() {
        let step = |id: &str| STEPS.iter().find(|st| st.id == id).unwrap();
        let refusal = b"store.put: error: refused (ERR_STORAGE_READ)\n";
        let none = || -> Option<(u64, u64)> { None };
        let empty = || -> Vec<u8> { Vec::new() };
        let hold = step("p01");
        let check = BhStepCheck {
            st: hold,
            name: b"probe",
            xa: 2,
            xb: 0,
            err_a: refusal,
        };
        let BhVerdict::CannotRun(why) = bh_step_verdict(&check, true, &none, &empty) else {
            panic!("a refusing hold reference must read cannot run");
        };
        assert_eq!(
            why,
            b"posix refused step p01 (put a value), which it must hold; nothing is proven"
        );
        let BhVerdict::CannotRun(why) = bh_step_verdict(&check, false, &none, &empty) else {
            panic!("the reference guard must run after a first difference too");
        };
        assert_eq!(
            why,
            b"posix refused step p01 (put a value), which it must hold; nothing is proven"
        );
        let refuse = step("g00");
        let check = BhStepCheck {
            st: refuse,
            name: b"probe",
            xa: 0,
            xb: 0,
            err_a: b"",
        };
        let BhVerdict::CannotRun(why) = bh_step_verdict(&check, true, &none, &empty) else {
            panic!("a holding refuse reference must read cannot run");
        };
        assert_eq!(
            why,
            b"posix held step g00 (get of an absent key), which it must refuse; nothing is proven"
        );
        let check = BhStepCheck {
            st: hold,
            name: b"probe",
            xa: 0,
            xb: 0,
            err_a: b"",
        };
        assert!(matches!(
            bh_step_verdict(&check, true, &none, &empty),
            BhVerdict::Same
        ));
    }

    #[test]
    fn the_step_set_holds_96_unconditional_and_8_conditional_steps_with_unique_ids() {
        let ids: Vec<&str> = STEPS.iter().map(|s| s.id).collect();
        let uncond: Vec<&str> = ids
            .iter()
            .copied()
            .filter(|i| !i.starts_with('d'))
            .collect();
        let cond: Vec<&str> = ids.iter().copied().filter(|i| i.starts_with('d')).collect();
        assert_eq!(ids.len(), 104);
        assert_eq!(uncond.len(), 96);
        assert_eq!(
            cond,
            ["d01", "d02", "d03", "d04", "d05", "d06", "d07", "d08"]
        );
        let mut u = ids.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), 104);
        assert!(!ids.iter().any(|i| i.starts_with('@')));
        for gone in [
            "h01", "h02", "h03", "h04", "s01", "s02", "s03", "s04", "s05", "s06", "r01", "r02",
        ] {
            assert!(!ids.contains(&gone), "retired step {gone} is absent");
        }
        for kept in [
            "k01", "l01", "c00", "g00", "w01", "w02", "w03", "r03", "r04", "r05", "y01", "y02",
            "y03", "y04", "y05",
        ] {
            assert!(ids.contains(&kept), "step {kept} is present");
        }
    }

    #[test]
    fn the_longest_keys_and_fingerprints_meet_their_caps() {
        let l = Long::new();
        assert_eq!((l.s200.len(), l.k512.len(), l.d512.len()), (200, 512, 512));
        assert_eq!(
            l.words("store.list deep {S200}/")[2],
            [&l.s200[..], b"/"].concat()
        );
        assert_eq!(
            l.words("store.cond flat put d/1 {FP_ONE}")[4],
            crate::sha256::hex(super::FIX_ONE)
        );
        assert_eq!(
            l.words("store.cond flat delete d/1 {FP_TWO}")[4],
            crate::sha256::hex(super::FIX_TWO)
        );
        assert_eq!(
            l.words("store.cond flat put d/1 {FP_WRONG}")[4],
            crate::sha256::hex(super::FIX_WRONG)
        );
        assert_ne!(l.fp_one, l.fp_two);
        assert_ne!(l.fp_one, l.fp_wrong);
    }

    #[test]
    fn reads_the_card_optional_list() {
        let full = br#"{"driver":"posix","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"d"}],"optional":["store","store.promote","store.cond"]}"#;
        assert!(bh_card_has(full, b"store.cond"));
        assert!(bh_card_has(full, b"store.promote"));
        assert!(!bh_card_has(full, b"store.other"));
        let without = br#"{"driver":"w","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"d"}],"optional":["store"]}"#;
        assert!(!bh_card_has(without, b"store.cond"));
        let unrelated = br#"{"optional":["store.condx"]}"#;
        assert!(!bh_card_has(unrelated, b"store.cond"));
        assert!(!bh_card_has(br#"{"driver":"w"}"#, b"store.cond"));
        assert!(!bh_card_has(br#"{"optional":"store.cond"}"#, b"store.cond"));
    }

    #[test]
    fn formats_the_writers_answer() {
        assert_eq!(
            bh_writers_answer(&[0, 0, 0, 0, 0, 0, 0, 0]),
            b"writers 8 rc 0\n"
        );
        assert_eq!(
            bh_writers_answer(&[0, 2, 0, 0, 0, 1, 0, 0]),
            b"writers 8 rc 0 2 0 0 0 1 0 0\n"
        );
    }

    #[test]
    fn reads_the_stderr_shape() {
        assert_eq!(bh_shape(b""), (0, Vec::new(), Vec::new()));
        assert_eq!(
            bh_shape(b"store.get: error: key 'a' (ERR_ENTITY_NOT_FOUND)\n"),
            (1, b"ERR_ENTITY_NOT_FOUND".to_vec(), b"store.get".to_vec())
        );
        assert_eq!(
            bh_shape(b"driver-resolver: ERROR: x (ERR_A)\nmore"),
            (2, b"ERR_A".to_vec(), b"driver-resolver".to_vec())
        );
        assert_eq!(
            bh_shape(b"f: error: no code (lower)\n"),
            (1, Vec::new(), b"f".to_vec())
        );
    }

    #[test]
    fn the_placed_suffix_is_one_driver_name() {
        use super::bh_same_name;
        assert!(bh_same_name(
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver.exe",
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver",
            b".exe"
        ));
        assert!(bh_same_name(
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver.exe",
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver.exe",
            b".exe"
        ));
        assert!(!bh_same_name(
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver.exe",
            b"X:/w/.contexture/extensions/storage/drivers/walk/other.exe",
            b".exe"
        ));
        assert!(!bh_same_name(
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver.exe",
            b"X:/w/.contexture/extensions/storage/drivers/walk/driver",
            b""
        ));
    }

    #[test]
    fn the_driver_refusal_names_paths_only_at_the_test_seam() {
        use super::{bh_driver_refusal, bh_resolve_refusal};
        let (resolved, expected) = (b"/a/walk/driver", b"/b/walk/driver");
        let quiet = bh_driver_refusal(resolved, expected, false);
        assert!(!quiet.contains(&b'/'));
        assert!(!quiet.windows(resolved.len()).any(|w| w == resolved));
        let named = bh_driver_refusal(resolved, expected, true);
        assert!(named.windows(resolved.len()).any(|w| w == resolved));
        assert!(named.windows(expected.len()).any(|w| w == expected));
        let quiet = bh_resolve_refusal(2, expected, b"driver-resolver: ERROR: at /b\n", false);
        assert!(!quiet.contains(&b'/'));
        let named = bh_resolve_refusal(2, expected, b"driver-resolver: ERROR: at /b\n", true);
        assert!(named.windows(expected.len()).any(|w| w == expected));
        assert!(named.windows(b"/b".len()).any(|w| w == b"/b"));
    }

    #[cfg(unix)]
    #[test]
    fn one_driver_file_reached_by_two_spellings_is_one_driver() {
        use super::{bh_driver_refusal, bh_same_driver};
        use crate::sys::os_bytes;
        let root =
            std::env::temp_dir().join(format!("ctx-behavior-spellings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("real");
        std::fs::create_dir_all(&real).expect("the test folder is creatable");
        std::fs::write(real.join("driver"), b"driver\n").expect("the driver is writable");
        std::fs::write(real.join("other"), b"other\n").expect("the other file is writable");
        let link = root.join("link");
        std::os::unix::fs::symlink(&real, &link).expect("the symlink is creatable");
        let resolved = os_bytes(link.join("driver").as_os_str());
        let expected = os_bytes(real.join("driver").as_os_str());
        assert_ne!(resolved, expected, "the two spellings are different bytes");
        assert!(
            bh_same_driver(&resolved, &expected),
            "one file under a symlinked spelling is one driver"
        );
        let refusal = bh_driver_refusal(&resolved, &expected, true);
        assert!(refusal.windows(resolved.len()).any(|w| w == resolved));
        assert!(refusal.windows(expected.len()).any(|w| w == expected));
        let quiet = bh_driver_refusal(&resolved, &expected, false);
        assert!(!quiet.contains(&b'/'));
        assert!(!bh_same_driver(
            &os_bytes(real.join("other").as_os_str()),
            &expected
        ));
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).expect("the other folder is creatable");
        std::fs::write(elsewhere.join("driver"), b"driver\n").expect("the twin is writable");
        assert!(!bh_same_driver(
            &os_bytes(elsewhere.join("driver").as_os_str()),
            &expected
        ));
        let _ = std::fs::remove_dir_all(&root);
    }
}
