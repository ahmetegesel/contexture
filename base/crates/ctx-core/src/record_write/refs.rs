//! The shared reference check extracted from the task and finding decisions: the shape check of a
//! reference (the retired short owners refused by name, then the full address shape), the address
//! question a data set must answer, and the walk of each distinct target through its owner's get
//! verb. The record write planner calls it on every reference a write adds or changes; unchanged
//! old references are not re-walked. Pure: no storage, file, clock, environment, or process.

use crate::contract::ref_shape_ok;
use crate::contract::{
    AddressOutcome, Data, Function, Lacked, Ref, Refusal, RefusalKind, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT,
};

/// The retired short owner prefixes the shape check refuses by name.
pub const SHORT: &[&[u8]] = &[
    b"journal#",
    b"knowledge#",
    b"backlog#",
    b"lane#",
    b"task#",
    b"finding#",
    b"entry#",
    b"journal.md#",
    b"knowledge.md#",
    b"backlog.md#",
];

/// Why a reference check stopped: a refusal, or an address the data must answer first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefStop {
    Refused(Box<Refusal>),
    Lacked(Lacked),
}

/// The record's ref shape check: the retired short owners refused by name, then the full address
/// shape. The app's own shape and suggestion check runs before the call, as today.
///
/// # Errors
///
/// Returns `ERR_INVALID_ARGUMENT` with [`RefusalKind::RefShortForm`] or
/// [`RefusalKind::RefBrokenShape`] naming the first malformed reference.
pub fn check_shape(function: Function, refs: &[Vec<u8>]) -> Result<(), RefStop> {
    for r in refs {
        if SHORT.iter().any(|p| r.starts_with(p)) {
            return Err(RefStop::Refused(Box::new(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::RefShortForm {
                    reference: r.clone(),
                },
            ))));
        }
        if !ref_shape_ok(r) {
            return Err(RefStop::Refused(Box::new(Refusal::new(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::RefBrokenShape {
                    reference: r.clone(),
                },
            ))));
        }
    }
    Ok(())
}

/// The distinct refs whose shape lets the address question be asked, in first-occurrence order.
pub fn askable(refs: &[Vec<u8>]) -> Vec<Ref> {
    let mut out: Vec<Ref> = Vec::new();
    for r in refs {
        if let Ok(rf) = Ref::new(r) {
            if !out.contains(&rf) {
                out.push(rf);
            }
        }
    }
    out
}

/// One address question unanswered by this data: a lack; the refusals are examined after every
/// address has been answered, in value order, as the app examined them before its call.
pub fn address_lack(data: &Data, refs: &[Vec<u8>]) -> Option<Lacked> {
    for r in askable(refs) {
        if data.address(&r).is_none() {
            return Some(Lacked::Address { address: r });
        }
    }
    None
}

/// Walk every distinct target through its owner's get verb answer: a missing target, an owner no
/// module carries, and an installed owner with no get verb each refuse naming the reference.
///
/// # Errors
///
/// Returns `ERR_ENTITY_NOT_FOUND` with [`RefusalKind::RefTargetMissing`],
/// [`RefusalKind::RefOwnerNotInstalled`], or [`RefusalKind::RefOwnerNoGetVerb`].
pub fn check_walk(data: &Data, function: Function, refs: &[Vec<u8>]) -> Result<(), RefStop> {
    for r in askable(refs) {
        let owner = r.owner();
        let kind = match data.address(&r) {
            Some(Ok(AddressOutcome::Seen)) => continue,
            Some(Err(f)) => {
                return Err(RefStop::Refused(Box::new(Refusal::unreadable(
                    function,
                    f.call,
                    f.failed.clone(),
                ))))
            }
            Some(Ok(AddressOutcome::Missing)) => RefusalKind::RefTargetMissing {
                reference: r.as_bytes().to_vec(),
            },
            Some(Ok(AddressOutcome::NoSuchOwner)) => RefusalKind::RefOwnerNotInstalled {
                reference: r.as_bytes().to_vec(),
                owner: owner.to_vec(),
            },
            Some(Ok(AddressOutcome::NoGetVerb)) => RefusalKind::RefOwnerNoGetVerb {
                reference: r.as_bytes().to_vec(),
                owner: owner.to_vec(),
            },
            None => RefusalKind::RefTargetMissing {
                reference: r.as_bytes().to_vec(),
            },
        };
        return Err(RefStop::Refused(Box::new(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            kind,
        ))));
    }
    Ok(())
}

/// The references a write adds or changes: every proposed reference absent from the old list, in
/// proposed order. An unchanged old reference is not returned and so is not re-walked.
pub fn added_or_changed(old: &[Vec<u8>], new: &[Vec<u8>]) -> Vec<Vec<u8>> {
    new.iter()
        .filter(|r| !old.iter().any(|o| o == *r))
        .cloned()
        .collect()
}

/// The whole reference check over a write's proposed reference lines: shape, address question,
/// then the target walk of every reference the write adds or changes. An old reference the write
/// leaves unchanged is never re-walked.
///
/// # Errors
///
/// As [`check_shape`], returning `Lacked::Address` for an address the data does not answer, and
/// as [`check_walk`].
pub fn check_refs(
    data: &Data,
    function: Function,
    old: &[Vec<u8>],
    new: &[Vec<u8>],
) -> Result<(), RefStop> {
    let changed = added_or_changed(old, new);
    if changed.is_empty() {
        return Ok(());
    }
    check_shape(function, &changed)?;
    if let Some(lack) = address_lack(data, &changed) {
        return Err(RefStop::Lacked(lack));
    }
    check_walk(data, function, &changed)
}
