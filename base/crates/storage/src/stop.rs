//! The stop value of a change: none in production, a hold at one batch action, or a callback
//! called on the change's own thread at a named point with the change's locks held and the
//! registry mutex free. A callback must not call storage or wait on the registry.

use std::sync::Arc;
use std::time::Duration;

/// Where a change has reached: after its namespace lock is held and dead batches are settled,
/// after its staged value is ready, at one action boundary of a batch, before a batch commits,
/// and after its effect landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopPoint {
    Locked,
    Staged,
    BatchAction(usize),
    BeforeCommit,
    Committed,
}

/// The stop handed in with a change: none, the shell selector's hold at one batch action, or a
/// callback invoked with each point the change reaches.
#[derive(Clone, Default)]
pub enum Stop {
    #[default]
    None,
    HoldAction {
        action: usize,
    },
    Callback(Arc<dyn Fn(StopPoint) + Send + Sync>),
}

impl std::fmt::Debug for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stop::None => f.write_str("Stop::None"),
            Stop::HoldAction { action } => f
                .debug_struct("Stop::HoldAction")
                .field("action", action)
                .finish(),
            Stop::Callback(_) => f.write_str("Stop::Callback"),
        }
    }
}

impl Stop {
    /// No stop: production's value, no branch taken and no byte changed.
    pub fn none() -> Stop {
        Stop::None
    }

    /// The shell selector's stop: hold at action n for the hold handed to [`Stop::hit`].
    pub fn hold_action(action: usize) -> Stop {
        Stop::HoldAction { action }
    }

    /// A callback called with each point reached, on the change's own thread with the change's
    /// locks held and the registry mutex free.
    pub fn callback(f: impl Fn(StopPoint) + Send + Sync + 'static) -> Stop {
        Stop::Callback(Arc::new(f))
    }

    /// The shell edge's selector value: `action:<n>` parses to a hold at that batch action,
    /// anything else to none. Reads no environment value and holds no static.
    pub fn from_edge(raw: &[u8]) -> Stop {
        raw.strip_prefix(b"action:")
            .and_then(|r| std::str::from_utf8(r).ok())
            .and_then(|r| r.parse::<usize>().ok())
            .map(Stop::hold_action)
            .unwrap_or(Stop::None)
    }

    /// Reaches one point: none does nothing; a hold blocks at its batch action for the handed
    /// hold by the wall clock; a callback is called with the point.
    pub fn hit(&self, point: StopPoint, hold: Duration) {
        match self {
            Stop::None => {}
            Stop::HoldAction { action } => {
                if point == StopPoint::BatchAction(*action) {
                    crate::sys::hold_by_clock(hold, std::time::Instant::now, std::thread::sleep);
                }
            }
            Stop::Callback(f) => f(point),
        }
    }
}
