//! The store health verdict table: the plain facts a driver reports of a namespace's store
//! turn into the state, store presence, and detail kind every app prints.

/// The plain facts of one namespace's store a driver reports.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HealthFacts {
    pub made: bool,
    pub readable: bool,
    pub writable: bool,
    pub present: bool,
    pub locked: bool,
}

/// The health state the table decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthState {
    Ok,
    Degraded,
    ErrorNotReadable,
    ErrorNotWritable,
    Locked,
}

/// The detail kind of a verdict; the storage layer renders today's exact sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthDetail {
    NotMade,
    NotReadable,
    NotWritable,
    Locked,
    WritableUnlocked,
    WritableHoldsNoKey,
}

/// The verdict of one health table lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthVerdict {
    pub health: HealthState,
    pub detail: HealthDetail,
    pub store_present: bool,
}

/// The ordered health table: not made reads degraded with store absent; made but unreadable
/// reads error with store absent; otherwise presence is carried, then unwritable reads error
/// with that presence; otherwise a held lock reads locked over ok; else ok, present or absent.
pub fn health_verdict(facts: &HealthFacts) -> HealthVerdict {
    if !facts.made {
        return HealthVerdict {
            health: HealthState::Degraded,
            detail: HealthDetail::NotMade,
            store_present: false,
        };
    }
    if !facts.readable {
        return HealthVerdict {
            health: HealthState::ErrorNotReadable,
            detail: HealthDetail::NotReadable,
            store_present: false,
        };
    }
    if !facts.writable {
        return HealthVerdict {
            health: HealthState::ErrorNotWritable,
            detail: HealthDetail::NotWritable,
            store_present: facts.present,
        };
    }
    if facts.locked {
        return HealthVerdict {
            health: HealthState::Locked,
            detail: HealthDetail::Locked,
            store_present: facts.present,
        };
    }
    if facts.present {
        HealthVerdict {
            health: HealthState::Ok,
            detail: HealthDetail::WritableUnlocked,
            store_present: true,
        }
    } else {
        HealthVerdict {
            health: HealthState::Ok,
            detail: HealthDetail::WritableHoldsNoKey,
            store_present: false,
        }
    }
}
