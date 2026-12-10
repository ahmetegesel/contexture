//! The fetch: one lack answered by one of today's reads. A unit's state and named parts come as
//! today's one grouped get (the parts decoded the same way, with the one-get-per-key fallback
//! when the grouped read refuses); a unit's listing and every unit's state and journal are
//! today's listing and per-key reads; an address question is the walk through its owner.

use ctx_core::contract::{Ask, Key, Lacked, Part, Unit};
use ctx_storage::sys::q;

use crate::run::Unsupported;
use crate::store::{Fail, Store};

/// Why a lack was not answered: the storage refused, or this build answers the shape elsewhere.
#[derive(Debug)]
pub enum FetchError {
    Storage(Fail),
    Unsupported(Unsupported),
}

/// Answer one lack: the storage reads for a unit, or the address walk through its owner.
///
/// # Errors
///
/// Returns [`FetchError`] when a storage read refuses or the address cannot be answered.
pub fn answer(store: &Store, bin: &[u8], lack: &Lacked) -> Result<Ask, FetchError> {
    match lack {
        Lacked::Unit { unit, parts } => {
            answer_unit(unit, parts, |k| store.get_many(k), |k| store.get(k))
        }
        Lacked::Parts { unit } => answer_parts(store, unit),
        Lacked::Units { journals } => answer_units(store, *journals),
        Lacked::Address { address } => crate::address::answer(store, bin, address),
        Lacked::VersionControl => Ok(Ask::VersionControl {
            branch: crate::vcs::branch(&store.root),
        }),
        Lacked::UnitKeys { unit } => answer_unit_keys(store, unit),
    }
}

/// The malformed grouped read, as the store's own get_many refuses a short or unreadable answer.
fn malformed() -> Fail {
    Fail {
        rc: 2,
        stderr: b"store.get: error: the get answer is malformed (ERR_STORAGE_READ)\n".to_vec(),
    }
}

/// A unit's state and named parts: one grouped read in the asked order, state first, and the
/// one-get-per-key fallback when the grouped read refuses. Absence is recorded, never guessed.
///
/// # Errors
///
/// Returns [`FetchError`] when a read refuses or its answer is malformed.
pub fn answer_unit<G, O>(
    unit: &Unit,
    parts: &[Part],
    get_many: G,
    get: O,
) -> Result<Ask, FetchError>
where
    G: Fn(&[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail>,
    O: Fn(&[u8]) -> Result<Option<Vec<u8>>, Fail>,
{
    let mut asked: Vec<&Part> = Vec::new();
    for p in parts {
        if p.as_bytes() != b"state".as_slice() && !asked.iter().any(|a| a == &p) {
            asked.push(p);
        }
    }
    let mut keys: Vec<Vec<u8>> = Vec::with_capacity(asked.len() + 1);
    keys.push(Key::unit_part(unit, &Part::state()).as_bytes().to_vec());
    for p in &asked {
        keys.push(Key::unit_part(unit, p).as_bytes().to_vec());
    }
    let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_slice()).collect();
    let mut vals = match get_many(&refs) {
        Ok(v) => v,
        Err(_) => {
            // today's one get per key fallback: the state first, and a missing unit answered
            // before its parts are read, so an unreadable part never hides "unit not found"
            let state = get(&keys[0]).map_err(FetchError::Storage)?;
            let mut out = Vec::with_capacity(keys.len());
            let present = state.is_some();
            out.push(state);
            for k in &keys[1..] {
                if !present {
                    out.push(None);
                    continue;
                }
                out.push(get(k).map_err(FetchError::Storage)?);
            }
            out
        }
    };
    if vals.len() != keys.len() {
        return Err(FetchError::Storage(malformed()));
    }
    let state = vals.remove(0);
    let pairs = asked
        .into_iter()
        .map(|p| (p.clone(), vals.remove(0)))
        .collect();
    Ok(Ask::Unit {
        unit: unit.clone(),
        state,
        parts: pairs,
    })
}

/// A unit's artifact listing: the parts that exist under the unit, in the store's key order.
///
/// # Errors
///
/// Returns [`FetchError`] when the listing refuses.
pub fn answer_parts(store: &Store, unit: &Unit) -> Result<Ask, FetchError> {
    let prefix = q(&[unit.as_bytes(), b"/"]);
    let keys = store.list(&prefix).map_err(FetchError::Storage)?;
    let mut parts: Vec<Part> = Vec::new();
    for k in keys {
        let Some(rel) = k.strip_prefix(prefix.as_slice()) else {
            continue;
        };
        if rel.contains(&b'/') {
            continue;
        }
        let Ok(p) = Part::new(rel) else {
            continue;
        };
        if !parts.contains(&p) {
            parts.push(p);
        }
    }
    Ok(Ask::Parts {
        unit: unit.clone(),
        parts,
    })
}

/// Every unit's state, its journal when asked: today's listing, then one read per key.
///
/// # Errors
///
/// Returns [`FetchError`] when the listing or a per-key read refuses.
pub fn answer_units(store: &Store, journals: bool) -> Result<Ask, FetchError> {
    let keys = store.list(b"").map_err(FetchError::Storage)?;
    let mut units: Vec<Unit> = Vec::new();
    for k in keys {
        let Some(u) = k.strip_suffix(b"/state") else {
            continue;
        };
        if u.contains(&b'/') {
            continue;
        }
        let Ok(unit) = Unit::new(u) else {
            continue;
        };
        if !units.contains(&unit) {
            units.push(unit);
        }
    }
    let mut out = Vec::new();
    for u in units {
        let state = store
            .get(Key::unit_part(&u, &Part::state()).as_bytes())
            .map_err(FetchError::Storage)?;
        let journal = if journals {
            store
                .get(Key::unit_part(&u, &Part::journal()).as_bytes())
                .map_err(FetchError::Storage)?
        } else {
            None
        };
        out.push((u, state, journal));
    }
    Ok(Ask::Units {
        journals,
        units: out,
    })
}

/// The keys a unit's folder already holds, whichever kind: today's create listing refused any
/// key under the unit's prefix, a leftover lane artifact included.
///
/// # Errors
///
/// Returns [`FetchError`] when the listing refuses.
pub fn answer_unit_keys(store: &Store, unit: &Unit) -> Result<Ask, FetchError> {
    let prefix = q(&[unit.as_bytes(), b"/"]);
    let keys = store.list(&prefix).map_err(FetchError::Storage)?;
    Ok(Ask::UnitKeys {
        unit: unit.clone(),
        keys,
    })
}
