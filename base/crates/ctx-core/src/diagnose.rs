//! ctx unit diagnose: the workspace configuration the edge read, the resolved driver, the
//! resolver's capability handshake and health, the ACTIVE unit count from the whole listing, and
//! with --leftovers the leftovers probe. Every question is a lack the loop answers as today; a
//! failed probe is the answer's data, never a refusal. Nothing here reads a file, the clock, the
//! environment, or a stream, and nothing starts a program.

use crate::contract::{
    ActiveCount, Answer, Data, Decision, DriverSource, Function, Lacked, Landing, Plan,
    ResolverAnswer,
};
use crate::job::Diagnose;
use crate::units::ListingOutcome;

/// The unit module's namespace, the store the verb diagnoses.
const NAMESPACE: &[u8] = b"unit";

/// The driver the configuration names: the environment override first, the configuration's value
/// next, the default last, with where it came from.
fn resolved(job: &Diagnose) -> (Vec<u8>, DriverSource) {
    if let Some(d) = job.env_driver.as_ref().filter(|d| !d.is_empty()) {
        return (d.clone(), DriverSource::Environment);
    }
    if let Some(d) = job.config_driver.as_ref().filter(|d| !d.is_empty()) {
        return (d.clone(), DriverSource::Config);
    }
    (b"posix".to_vec(), DriverSource::Default)
}

/// The ACTIVE units the listing's wire names.
fn active_count(wire: &[u8]) -> u64 {
    wire.windows(17)
        .filter(|w| *w == b"\"status\":\"ACTIVE\"")
        .count() as u64
}

/// ctx unit diagnose's decision: the resolver's handshake, its health, the listing, the leftovers
/// probe, then the mode registry the human form names, each at today's place.
pub fn decide_diagnose(job: &Diagnose, data: &Data) -> Decision {
    if data.descriptor().is_none() {
        return Decision::Lacked(Lacked::Descriptor);
    }
    if data.health(NAMESPACE).is_none() {
        return Decision::Lacked(Lacked::Health {
            namespace: NAMESPACE.to_vec(),
        });
    }
    match crate::units::listed_wire(data, Function::Diagnose, job.record) {
        Ok(_) => {}
        Err(d) => return d,
    }
    if job.leftovers && data.leftovers(NAMESPACE).is_none() {
        return Decision::Lacked(Lacked::Leftovers {
            namespace: NAMESPACE.to_vec(),
        });
    }
    let ok = data
        .descriptor()
        .is_some_and(|d: &ResolverAnswer| d.code == 0);
    if ok && !job.json && data.modes().is_none() {
        return Decision::Lacked(Lacked::Modes);
    }
    Decision::Planned(Plan::read())
}

/// ctx unit diagnose's answer: the resolver's answers and the listing's count as data.
pub fn answer_diagnose(
    job: &Diagnose,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let descriptor = data.descriptor()?.clone();
    let health = data.health(NAMESPACE)?.clone();
    let active = match crate::units::listed_wire(data, Function::Diagnose, job.record).ok()? {
        ListingOutcome::Wire(wire) => ActiveCount::Count(active_count(&wire)),
        ListingOutcome::Count(n) => ActiveCount::Count(n),
        ListingOutcome::Failed(f) => ActiveCount::Unread(f.line),
    };
    let (driver_name, driver_source) = resolved(job);
    Some(Answer::Diagnosed {
        config_present: job.config_present,
        config_driver: job.config_driver.clone(),
        driver_name,
        driver_source,
        descriptor,
        health,
        active,
        modes: data.modes().map(<[u8]>::to_vec),
        leftovers: if job.leftovers {
            data.leftovers(NAMESPACE).cloned()
        } else {
            None
        },
    })
}
