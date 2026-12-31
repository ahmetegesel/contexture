//! The three granular write forms over a stored record's text: set one labelled part whole,
//! replace an exact stretch of a part, and add text at a part's end. Each returns the new stored
//! content (checked by the declaration's rules through the shared write forms) and the label the
//! trace's `part` field carries: the labelled part for a set, and the part with its form for a
//! replaced stretch or added text. Pure: no file, clock, environment, or process.

use crate::entry_text::{add_part_label, replace_part_label};
use crate::store_text::{
    apply_with, parse, Action, ChangeFacts, Decl, StoreTextError, StoreTextKind,
    ERR_SCHEMA_VIOLATION,
};

/// One granular form's result: the new stored record content and the trace's `part` label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granular {
    pub content: Vec<u8>,
    pub part: Vec<u8>,
}

/// The three granular forms a write may take over the stored record text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form<'a> {
    /// Set one labelled part whole.
    Set { part: &'a [u8], value: &'a [u8] },
    /// Replace one exact stretch of a part.
    Replace {
        part: &'a [u8],
        old: &'a [u8],
        with: &'a [u8],
    },
    /// Add text at a part's end.
    Add { part: &'a [u8], text: &'a [u8] },
}

/// Why a granular form refused: a store grammar failure from the shared write forms, or a stretch
/// to replace that the part does not hold or that stands more than one place in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GranularError {
    Store(StoreTextError),
    StretchMissing { part: Vec<u8>, stretch: Vec<u8> },
    StretchRepeated { part: Vec<u8>, stretch: Vec<u8> },
}

fn part_label(part: &[u8], form: &Form<'_>) -> Vec<u8> {
    match form {
        Form::Set { .. } => part.to_vec(),
        Form::Replace { .. } => replace_part_label(part),
        Form::Add { .. } => add_part_label(part),
    }
}

/// The first place `needle` begins in `hay` and how many places it begins, counted by start
/// position so two overlapping matches count as two; `(None, 0)` when the needle is empty or
/// begins nowhere.
pub(crate) fn match_positions(hay: &[u8], needle: &[u8]) -> (Option<usize>, usize) {
    if needle.is_empty() || hay.len() < needle.len() {
        return (None, 0);
    }
    let mut first = None;
    let mut count = 0usize;
    for (at, window) in hay.windows(needle.len()).enumerate() {
        if window == needle {
            if first.is_none() {
                first = Some(at);
            }
            count += 1;
        }
    }
    (first, count)
}

fn not_declared(decl: &Decl, part: &[u8]) -> GranularError {
    let kind = if decl.container.is_empty() {
        StoreTextKind::FieldNotDeclared {
            field: part.to_vec(),
        }
    } else {
        StoreTextKind::FieldNotDeclaredInContainer {
            field: part.to_vec(),
            container: decl.container.clone(),
        }
    };
    GranularError::Store(StoreTextError::new(ERR_SCHEMA_VIOLATION, kind))
}

/// The value of a declared line or block part as it stands in `stored`, no part yet when absent.
fn part_value(stored: &[u8], part: &[u8]) -> Result<Vec<u8>, GranularError> {
    let rec = parse(stored).map_err(GranularError::Store)?;
    Ok(rec.value(part))
}

fn replace_in(
    old: &[u8],
    part: &[u8],
    stretch: &[u8],
    with: &[u8],
) -> Result<Vec<u8>, GranularError> {
    let (at, count) = match_positions(old, stretch);
    let Some(at) = at else {
        return Err(GranularError::StretchMissing {
            part: part.to_vec(),
            stretch: stretch.to_vec(),
        });
    };
    if count > 1 {
        return Err(GranularError::StretchRepeated {
            part: part.to_vec(),
            stretch: stretch.to_vec(),
        });
    }
    let mut out = Vec::with_capacity(old.len() + with.len());
    out.extend_from_slice(&old[..at]);
    out.extend_from_slice(with);
    out.extend_from_slice(&old[at + stretch.len()..]);
    Ok(out)
}

/// Apply one granular form to a stored record's text against its declaration, carrying the
/// write's update facts (`how` and `why`) into the declaration's move check: the new content and
/// the trace's part label, or the grammar's, a missing stretch's, or a repeated stretch's refusal.
///
/// # Errors
///
/// Returns [`GranularError::Store`] when the stored record is malformed, the part is not a
/// declared line or block field, the value breaks the declaration or its rules, or a status move
/// misses a needed fact; [`GranularError::StretchMissing`] when the exact stretch to replace is
/// not in the part; and [`GranularError::StretchRepeated`] when it stands more than once in it.
pub fn apply_form(
    stored: &[u8],
    decl: &Decl,
    form: Form<'_>,
    facts: ChangeFacts<'_>,
) -> Result<Granular, GranularError> {
    let part = match form {
        Form::Set { part, .. } | Form::Replace { part, .. } | Form::Add { part, .. } => part,
    };
    let Some(fd) = decl.field(part) else {
        return Err(not_declared(decl, part));
    };
    if fd.list {
        return Err(GranularError::Store(StoreTextError::new(
            ERR_SCHEMA_VIOLATION,
            StoreTextKind::FieldListSetRefused {
                field: part.to_vec(),
            },
        )));
    }
    let old = part_value(stored, part)?;
    let new_value = match form {
        Form::Set { value, .. } => value.to_vec(),
        Form::Replace {
            old: stretch, with, ..
        } => replace_in(&old, part, stretch, with)?,
        Form::Add { text, .. } => {
            let mut out = old;
            out.extend_from_slice(text);
            out
        }
    };
    let action = if fd.block {
        Action::Block(part.to_vec(), new_value)
    } else {
        Action::Set(part.to_vec(), new_value)
    };
    let content = apply_with(decl, stored, std::slice::from_ref(&action), b"", facts)
        .map_err(GranularError::Store)?;
    Ok(Granular {
        content,
        part: part_label(part, &form),
    })
}

/// Set one labelled part whole.
///
/// # Errors
///
/// As [`apply_form`].
pub fn set_part(
    stored: &[u8],
    decl: &Decl,
    part: &[u8],
    value: &[u8],
    facts: ChangeFacts<'_>,
) -> Result<Granular, GranularError> {
    apply_form(stored, decl, Form::Set { part, value }, facts)
}

/// Replace one exact stretch of a part.
///
/// # Errors
///
/// As [`apply_form`].
pub fn replace_stretch(
    stored: &[u8],
    decl: &Decl,
    part: &[u8],
    old: &[u8],
    with: &[u8],
    facts: ChangeFacts<'_>,
) -> Result<Granular, GranularError> {
    apply_form(stored, decl, Form::Replace { part, old, with }, facts)
}

/// Add text at a part's end.
///
/// # Errors
///
/// As [`apply_form`].
pub fn add_at_end(
    stored: &[u8],
    decl: &Decl,
    part: &[u8],
    text: &[u8],
    facts: ChangeFacts<'_>,
) -> Result<Granular, GranularError> {
    apply_form(stored, decl, Form::Add { part, text }, facts)
}
