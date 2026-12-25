//! The condition-shape check of a batch wire: the fingerprint the value was read at, or the word
//! `absent` for a create-only write. A condition line naming no fingerprint, a second one for the
//! same action, or one outside an action refuses with the built-in driver's exact batch line, so
//! one home answers at storage's resolver gate before the key rule for every caller and every
//! driver. The wire itself passes on unchanged: the condition is the driver's to check under its
//! namespace lock, and a driver that serves no condition refuses the line rather than landing the
//! batch without it. Pure: no file, clock, environment, or process.

use crate::text::{q_join, unescape};

/// The condition lines' shape refusal, worded as the built-in driver's batch line without its
/// trailing newline: `store.batch: error: action N (op 'key'): text (ERR_INVALID_ARGUMENT)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionRefusal {
    pub action: usize,
    pub op: Vec<u8>,
    pub key: Vec<u8>,
    pub text: Vec<u8>,
}

impl ConditionRefusal {
    /// The whole refusal line without its trailing newline, the one line every caller prints.
    pub fn line(&self) -> Vec<u8> {
        let op: &[u8] = if self.op.is_empty() { b"?" } else { &self.op };
        let key: &[u8] = if self.key.is_empty() { b"?" } else { &self.key };
        q_join(&[
            b"store.batch: error: action ",
            self.action.to_string().as_bytes(),
            b" (",
            op,
            b" '",
            key,
            b"'): ",
            &self.text,
            b" (ERR_INVALID_ARGUMENT)",
        ])
    }

    /// The whole refusal line with its trailing newline, for a caller's own line printer.
    pub fn line_nl(&self) -> Vec<u8> {
        let mut out = self.line();
        out.push(b'\n');
        out
    }
}

fn batch_fail(action: usize, op: &[u8], key: &[u8], text: &[u8]) -> ConditionRefusal {
    ConditionRefusal {
        action,
        op: op.to_vec(),
        key: key.to_vec(),
        text: text.to_vec(),
    }
}

/// Check the shape of a batch wire's condition lines before the key rule and the driver:
///
/// # Errors
///
/// Returns [`ConditionRefusal`] naming the malformed condition line: an empty `if-match=`, a
/// second `if-match=` in one action, or an `if-match=` outside any action.
pub fn wire_conditions(wire: &[u8]) -> Result<(), ConditionRefusal> {
    let (mut n, mut op, mut key) = (0usize, Vec::new(), Vec::new());
    let (mut open, mut seen) = (false, false);
    let body = wire.strip_suffix(b"\n").unwrap_or(wire);
    for raw in body.split(|&c| c == b'\n') {
        let l = raw.strip_suffix(b"\r").unwrap_or(raw);
        if l.is_empty() {
            continue;
        }
        if let Some(o) = l.strip_prefix(b"action=") {
            if open && !op.is_empty() {
                n += 1;
            }
            open = true;
            op = o.to_vec();
            key.clear();
            seen = false;
        } else if let Some(k) = l.strip_prefix(b"key=") {
            key = unescape(k);
            while key.last() == Some(&b'\n') {
                key.pop();
            }
        } else if let Some(f) = l.strip_prefix(b"if-match=") {
            if !open {
                return Err(batch_fail(1, b"", b"", b"a payload line outside an action"));
            }
            if seen {
                return Err(batch_fail(
                    n + 1,
                    &op,
                    &key,
                    b"duplicate payload line 'if-match='",
                ));
            }
            if f.is_empty() {
                return Err(batch_fail(
                    n + 1,
                    &op,
                    &key,
                    b"an empty if-match (name a fingerprint or absent)",
                ));
            }
            seen = true;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(wire: &[u8]) -> String {
        match wire_conditions(wire) {
            Ok(()) => panic!("expected a condition refusal"),
            Err(e) => String::from_utf8(e.line_nl()).expect("utf8"),
        }
    }

    #[test]
    fn a_well_shaped_conditioned_batch_passes_unchanged() {
        assert_eq!(
            wire_conditions(
                b"action=put\nkey=a\nvalue_b64=QQ==\nif-match=absent\naction=delete\nkey=b\nif-match=1234\n"
            ),
            Ok(())
        );
        assert_eq!(wire_conditions(b""), Ok(()));
        assert_eq!(wire_conditions(b"action=put\nkey=a\n"), Ok(()));
    }

    #[test]
    fn an_empty_duplicate_or_outside_condition_refuses_the_drivers_exact_line() {
        let bad = [
            (
                b"action=put\nkey=k\nvalue_b64=QQ==\nif-match=\n".as_slice(),
                "store.batch: error: action 1 (put 'k'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                b"action=put\nkey=k\nvalue_b64=QQ==\nif-match=absent\nif-match=absent\n".as_slice(),
                "store.batch: error: action 1 (put 'k'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                b"if-match=absent\naction=put\nkey=k\n".as_slice(),
                "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)\n",
            ),
            (
                b"action=put\nkey=k\nif-match=\naction=put\nkey=k2\nif-match=x\nif-match=x\n"
                    .as_slice(),
                "store.batch: error: action 1 (put 'k'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n",
            ),
        ];
        for (wire, want) in bad {
            assert_eq!(line(wire), want);
        }
        let second =
            b"action=put\nkey=a\nif-match=absent\naction=put\nkey=b\nif-match=x\nif-match=y\n";
        assert_eq!(
            wire_conditions(second).expect_err("second action").action,
            2
        );
    }
}
