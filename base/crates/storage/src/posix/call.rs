//! The call values: the answer's three parts, the workspace opened for a call, its waits, the
//! output sinks, the nonce, and the one entry function over the file driver's operations.

use std::io::{Read, Write};
use std::time::Duration;

use super::{batch, esc, q, read, sweep, write, Drv, Stop, INVALID};

/// The three values of one storage call: the exit code, the answer's bytes, and the error's bytes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    pub rc: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Every wait and retry bound of a call as a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waits {
    pub lock: Duration,
    pub poll: Duration,
    pub grace: usize,
    pub release_tries: usize,
    pub release_step: Duration,
    pub sweep_pause: Duration,
    pub test_stop_hold: Duration,
    pub sharing_budget: Duration,
    pub sharing_cap: Duration,
}

impl Waits {
    /// The product values the shell hands in.
    pub const fn product() -> Waits {
        Waits {
            lock: crate::LOCK_WAIT,
            poll: Duration::from_millis(100),
            grace: 10,
            release_tries: 100,
            release_step: Duration::from_millis(5),
            sweep_pause: Duration::from_millis(200),
            test_stop_hold: crate::TEST_STOP_HOLD,
            sharing_budget: Duration::from_secs(2),
            sharing_cap: Duration::from_millis(250),
        }
    }

    pub(crate) const fn lock_steps(&self) -> crate::lockdir::LockSteps {
        crate::lockdir::LockSteps {
            poll: self.poll,
            grace: self.grace,
            release_tries: self.release_tries,
            release_step: self.release_step,
        }
    }
}

/// What is opened for one call, with no environment read inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub root: Vec<u8>,
    pub drawer: Vec<u8>,
    pub fallback_tmp: Vec<u8>,
    pub waits: Waits,
}

/// A passed output value: bytes kept for the answer and, in the shell, the live stream they
/// were written to.
pub struct Sink {
    bytes: Vec<u8>,
    live: Option<std::io::Result<Box<dyn Write + Send>>>,
}

impl Sink {
    /// A byte sink that never fails.
    pub fn capture() -> Sink {
        Sink {
            bytes: Vec::new(),
            live: None,
        }
    }

    /// The shell's live output stream.
    pub fn live(w: std::io::Result<Box<dyn Write + Send>>) -> Sink {
        Sink {
            bytes: Vec::new(),
            live: Some(w),
        }
    }

    pub(crate) fn write_all(&mut self, b: &[u8]) -> std::io::Result<()> {
        match self.live.as_mut() {
            Some(Ok(w)) => w.write_all(b)?,
            Some(Err(e)) => return Err(std::io::Error::new(e.kind(), e.to_string())),
            None => {}
        }
        self.bytes.extend_from_slice(b);
        Ok(())
    }

    pub(crate) fn bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Whether this sink writes to a live stream that was opened; a live sink whose writer could
    /// not be taken is captured and refused like any closed output, never inheriting descriptors.
    pub(crate) fn is_live_writer(&self) -> bool {
        matches!(self.live, Some(Ok(_)))
    }
}

/// The temp-name value: six letters and digits from a plain xorshift step, no clock and no
/// static.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nonce {
    x: u64,
}

impl Nonce {
    /// The shell edge's seed: clock nanos, the process id, and an edge-only counter.
    pub fn edge(seed: u64) -> Nonce {
        Nonce { x: seed }
    }

    /// A fixed seed for direct calls.
    pub fn fixed(x: u64) -> Nonce {
        Nonce { x }
    }

    /// The next six letters and digits.
    pub fn tail(&mut self) -> Vec<u8> {
        const ABC: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let mut out = Vec::with_capacity(6);
        for _ in 0..6 {
            self.x ^= self.x << 13;
            self.x ^= self.x >> 7;
            self.x ^= self.x << 17;
            out.push(ABC[(self.x % ABC.len() as u64) as usize]);
        }
        out
    }
}

/// One call's values.
pub struct Call<'a> {
    pub workspace: Result<Workspace, crate::drawer::LookupError>,
    pub name: Vec<u8>,
    pub place: Vec<u8>,
    /// args[0] is the operation, args[1..] its operands
    pub args: &'a [Vec<u8>],
    /// today's standard input, read at today's point of each operation
    pub input: &'a mut dyn Read,
    /// CTX_HELP == "1"
    pub help: bool,
    /// CTX_STORAGE_MOVE, empty when unset
    pub move_token: Vec<u8>,
    /// CTX_SCRATCH_ROOT, the front door's staging root
    pub scratch_root: Vec<u8>,
    /// the stop value of the change: none in production
    pub stop: Stop,
    /// decimal process id bytes, read at the edge
    pub pid: Vec<u8>,
    /// this process's start time, read at the edge; none off Windows
    pub start_token: Option<u64>,
    pub nonce: Nonce,
    /// the clock of the sweep's default stamp
    pub local_time: fn(&str) -> Vec<u8>,
    /// the started shell's arm hook, called once at store_data; none for in-process callers
    pub arm: Option<&'a (dyn Fn() + Sync)>,
    pub out: Sink,
    pub err: Sink,
}

/// The storage moving freeze checked again after a memory wait and before the namespace lock
/// is taken on disk: the marker path, the call's method label, the move token, the driver this
/// call addresses, and whether the front door already accepted this batch as the move holder's
/// delete only source batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FreezeGate {
    pub marker: Vec<u8>,
    pub method: Vec<u8>,
    pub token: Vec<u8>,
    pub target: Vec<u8>,
    pub source_batch: bool,
}

/// The internal exit value every operation answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct End(pub i32);

pub(crate) fn dispatch(d: &mut Drv<'_>, cmd: &[u8], rest: &[Vec<u8>]) -> End {
    match cmd {
        b"capability" => {
            let card = q(&[
                b"{\"driver\":\"",
                &esc(&d.name),
                b"\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}",
            ]);
            if let Err(e) = d.answer(&card) {
                return e;
            }
            if let Err(e) = d.answer(b"\n") {
                return e;
            }
            d.done()
        }
        b"store.list" => read::list(d, rest),
        b"store.get" => read::get(d, rest),
        b"store.put" => write::put(d, rest),
        b"store.delete" => write::delete(d, rest),
        b"store.cond" => write::cond(d, rest),
        b"store.batch" => batch::batch(d, rest),
        b"store.scan" => read::scan(d, rest),
        b"store.promote" => write::promote(d, rest),
        b"storage.health" | b"storage.leftovers" | b"storage.place" => {
            if rest.is_empty() {
                return d.refuse(1, INVALID, &q(&[cmd, b" takes the namespace"]));
            }
            if rest.len() > 1 {
                return d.refuse(1, INVALID, &q(&[b"unexpected argument '", &rest[1], b"'"]));
            }
            match cmd {
                b"storage.health" => read::health(d, &rest[0]),
                b"storage.place" => read::place(d, &rest[0]),
                _ => sweep::leftovers(d, &rest[0]),
            }
        }
        b"storage.healths" => {
            if rest.is_empty() {
                return d.refuse(1, INVALID, &q(&[cmd, b" takes the namespaces"]));
            }
            read::healths(d, rest)
        }
        b"storage.sweep" => sweep::sweep(d, rest),
        _ => d.refuse(
            2,
            "ERR_CAPABILITY_UNSUPPORTED",
            &q(&[b"unknown function '", cmd, b"'"]),
        ),
    }
}
