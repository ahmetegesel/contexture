//! The command line's output sink: the one place the engine writes the process's two streams.
//! The outermost entry creates a live sink writing each call straight to standard output or
//! standard error; tests create a capture sink recording the ordered events for a verb's text
//! and exit code. The per-site broken-pipe policies stay named methods: `out` dies by SIGPIPE
//! when the caller keeps the signal, `out_quiet` passes over a refused write, `out_checked`
//! returns the write's result (Ok when it landed) so its caller keeps today's refusal by kind,
//! and `err` writes standard error passing over a refusal.

use std::io::Write;

/// The signal handler's own stderr line: the handler runs outside the verb's flow and keeps
/// writing its one stop line before the process ends.
pub fn emergency_err(b: &[u8]) {
    let _ = std::io::stderr().write_all(b);
}

/// The stream a table goes to, standard output or standard error, chosen for `put`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum To {
    Out,
    Err,
}

/// One write in a capture sink, in the order the calls were made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Out(Vec<u8>),
    Err(Vec<u8>),
}

struct Capture {
    events: Vec<Event>,
    out: Vec<u8>,
    err: Vec<u8>,
}

enum Mode {
    Live,
    Capture(Capture),
}

/// The command line's output sink: live over the process streams, or capture for tests.
pub struct Output {
    mode: Mode,
}

impl Output {
    /// A sink writing straight to the process's standard output and standard error.
    pub fn live() -> Output {
        Output { mode: Mode::Live }
    }

    /// A sink recording every write in order, never failing.
    pub fn capture() -> Output {
        Output {
            mode: Mode::Capture(Capture {
                events: Vec::new(),
                out: Vec::new(),
                err: Vec::new(),
            }),
        }
    }

    /// Bytes on stdout; a broken pipe ends the run by SIGPIPE unless the caller ignored or
    /// blocked it.
    pub fn out(&mut self, b: &[u8]) {
        match &mut self.mode {
            Mode::Live => {
                if let Err(e) = ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
                    if e.kind() == std::io::ErrorKind::BrokenPipe
                        && ctx_storage::entry::pipe_kills()
                    {
                        ctx_storage::sys::die_by(13);
                    }
                }
            }
            Mode::Capture(c) => {
                c.events.push(Event::Out(b.to_vec()));
                c.out.extend_from_slice(b);
            }
        }
    }

    /// Bytes on stdout passing over a refused write, as the shell's printf was passed over.
    pub fn out_quiet(&mut self, b: &[u8]) {
        match &mut self.mode {
            Mode::Live => {
                if let Ok(mut o) = ctx_storage::sys::stdout_writer() {
                    let _ = o.write_all(b);
                }
            }
            Mode::Capture(c) => {
                c.events.push(Event::Out(b.to_vec()));
                c.out.extend_from_slice(b);
            }
        }
    }

    /// Bytes on stdout, reporting the write's result: a failed write returns its error so the
    /// caller keeps today's refusal by kind (the configuration emit answers rc 2 on any failure,
    /// the package answer ends by SIGPIPE only on a broken pipe the caller keeps, passing over
    /// any other refused write); a capture sink always lands.
    pub fn out_checked(&mut self, b: &[u8]) -> std::io::Result<()> {
        match &mut self.mode {
            Mode::Live => ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)),
            Mode::Capture(c) => {
                c.events.push(Event::Out(b.to_vec()));
                c.out.extend_from_slice(b);
                Ok(())
            }
        }
    }

    /// Bytes on stderr, a refused write passed over.
    pub fn err(&mut self, b: &[u8]) {
        match &mut self.mode {
            Mode::Live => {
                let _ = std::io::stderr().write_all(b);
            }
            Mode::Capture(c) => {
                c.events.push(Event::Err(b.to_vec()));
                c.err.extend_from_slice(b);
            }
        }
    }

    /// Bytes on the stream a table goes to, a refused write passed over.
    pub fn put(&mut self, to: To, b: &[u8]) {
        match to {
            To::Out => self.out_quiet(b),
            To::Err => self.err(b),
        }
    }

    /// The broken pipe a package answer ends a run with once its scratch is removed: in a live
    /// sink, when the caller keeps SIGPIPE, the process ends by signal 13.
    pub fn die_broken_pipe(&mut self) {
        if matches!(self.mode, Mode::Live) && ctx_storage::entry::pipe_kills() {
            ctx_storage::sys::die_by(13);
        }
    }

    /// Every captured stdout write, concatenated.
    pub fn out_text(&self) -> &[u8] {
        match &self.mode {
            Mode::Capture(c) => &c.out,
            Mode::Live => &[],
        }
    }

    /// Every captured stderr write, concatenated.
    pub fn err_text(&self) -> &[u8] {
        match &self.mode {
            Mode::Capture(c) => &c.err,
            Mode::Live => &[],
        }
    }

    /// The captured writes in call order; empty for a live sink.
    pub fn events(&self) -> &[Event] {
        match &self.mode {
            Mode::Capture(c) => &c.events,
            Mode::Live => &[],
        }
    }
}
