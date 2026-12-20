//! The store health verdict table called directly: every branch, store presence, detail kinds,
//! and the precedence of degraded and error over locked over ok. No storage, no process.

#![cfg(test)]

use ctx_core::store_rule::{health_verdict, HealthDetail, HealthFacts, HealthState, HealthVerdict};

fn verdict(facts: HealthFacts) -> HealthVerdict {
    health_verdict(&facts)
}

// HLTH-01 [the-engine-r24]
#[test]
fn not_made_reads_degraded_absent_over_every_other_fact() {
    let base = HealthFacts {
        made: false,
        readable: true,
        writable: true,
        present: true,
        locked: true,
    };
    assert_eq!(
        verdict(base),
        HealthVerdict {
            health: HealthState::Degraded,
            detail: HealthDetail::NotMade,
            store_present: false,
        }
    );
    assert_eq!(
        verdict(HealthFacts::default()),
        HealthVerdict {
            health: HealthState::Degraded,
            detail: HealthDetail::NotMade,
            store_present: false,
        }
    );
}

// HLTH-02 [the-engine-r24]
#[test]
fn unreadable_reads_error_absent_over_locked_and_presence() {
    let facts = HealthFacts {
        made: true,
        readable: false,
        writable: true,
        present: true,
        locked: true,
    };
    assert_eq!(
        verdict(facts),
        HealthVerdict {
            health: HealthState::ErrorNotReadable,
            detail: HealthDetail::NotReadable,
            store_present: false,
        }
    );
    let unwritable = HealthFacts {
        made: true,
        readable: false,
        writable: false,
        present: false,
        locked: true,
    };
    assert_eq!(
        verdict(unwritable),
        HealthVerdict {
            health: HealthState::ErrorNotReadable,
            detail: HealthDetail::NotReadable,
            store_present: false,
        }
    );
}

// HLTH-03 [the-engine-r24]
#[test]
fn unwritable_reads_error_with_presence_and_outranks_locked() {
    let present = HealthFacts {
        made: true,
        readable: true,
        writable: false,
        present: true,
        locked: true,
    };
    assert_eq!(
        verdict(present),
        HealthVerdict {
            health: HealthState::ErrorNotWritable,
            detail: HealthDetail::NotWritable,
            store_present: true,
        }
    );
    let absent = HealthFacts {
        made: true,
        readable: true,
        writable: false,
        present: false,
        locked: true,
    };
    assert_eq!(
        verdict(absent),
        HealthVerdict {
            health: HealthState::ErrorNotWritable,
            detail: HealthDetail::NotWritable,
            store_present: false,
        }
    );
}

// HLTH-04 [the-engine-r24]
#[test]
fn locked_outranks_ok_and_carries_presence() {
    let present = HealthFacts {
        made: true,
        readable: true,
        writable: true,
        present: true,
        locked: true,
    };
    assert_eq!(
        verdict(present),
        HealthVerdict {
            health: HealthState::Locked,
            detail: HealthDetail::Locked,
            store_present: true,
        }
    );
    let absent = HealthFacts {
        made: true,
        readable: true,
        writable: true,
        present: false,
        locked: true,
    };
    assert_eq!(
        verdict(absent),
        HealthVerdict {
            health: HealthState::Locked,
            detail: HealthDetail::Locked,
            store_present: false,
        }
    );
}

// HLTH-05 [the-engine-r24]
#[test]
fn ok_reads_present_or_absent_when_writable_unlocked() {
    let present = HealthFacts {
        made: true,
        readable: true,
        writable: true,
        present: true,
        locked: false,
    };
    assert_eq!(
        verdict(present),
        HealthVerdict {
            health: HealthState::Ok,
            detail: HealthDetail::WritableUnlocked,
            store_present: true,
        }
    );
    let absent = HealthFacts {
        made: true,
        readable: true,
        writable: true,
        present: false,
        locked: false,
    };
    assert_eq!(
        verdict(absent),
        HealthVerdict {
            health: HealthState::Ok,
            detail: HealthDetail::WritableHoldsNoKey,
            store_present: false,
        }
    );
    assert_eq!(
        verdict(HealthFacts {
            made: true,
            readable: true,
            writable: true,
            ..HealthFacts::default()
        }),
        HealthVerdict {
            health: HealthState::Ok,
            detail: HealthDetail::WritableHoldsNoKey,
            store_present: false,
        }
    );
}
