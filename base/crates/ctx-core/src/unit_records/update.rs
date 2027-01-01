//! The shared update shape of the five kinds' updates: one labelled part, one granular form, and
//! one changed or wrong fact with its why. Pure: reads the job's flags and returns the parsed
//! shape or the pinned shape refusal.

use crate::contract::{Data, Decision, Function, ERR_INVALID_ARGUMENT};
use crate::job::RecordJob;
use crate::record_write::granular::match_positions;
use crate::record_write::mechanical::Change;
use crate::record_write::plan::GranularForm;
use crate::unit_records::{check_address_ref, refs_same, refuse_text, split_csv};
use crate::wire::unit_text;

/// One update's granular form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateForm<'a> {
    Replace { old: &'a [u8], with: &'a [u8] },
    Add(&'a [u8]),
    Set(&'a [u8]),
}

/// One update's changed or wrong fact with its why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateReason<'a> {
    Changed(&'a [u8]),
    Wrong(&'a [u8]),
    /// An old verb's quiet alias never took a changed or wrong fact: recorded as not_said.
    NotSaid,
}

impl UpdateReason<'_> {
    /// Whether the update says it was wrong rather than changed.
    pub fn wrong(&self) -> bool {
        matches!(self, UpdateReason::Wrong(_))
    }
    /// Whether the update records the reason as not_said.
    pub fn not_said(&self) -> bool {
        matches!(self, UpdateReason::NotSaid)
    }
    /// The why sentence; empty for not_said.
    pub fn why(&self) -> &[u8] {
        match self {
            UpdateReason::Changed(w) | UpdateReason::Wrong(w) => w,
            UpdateReason::NotSaid => b"",
        }
    }
    /// The change word the record and trace carry.
    pub fn change(&self) -> Change {
        match self {
            UpdateReason::Changed(_) => Change::Changed,
            UpdateReason::Wrong(_) => Change::Wrong,
            UpdateReason::NotSaid => Change::NotSaid,
        }
    }
}

/// One parsed update: its labelled part, an optional plan line number, its one granular form, and
/// its one reason with why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateSpec<'a> {
    pub part: &'a [u8],
    pub line: Option<&'a [u8]>,
    pub form: UpdateForm<'a>,
    pub reason: UpdateReason<'a>,
}

/// Parse and validate the shared update flags: one known part, exactly one granular form, and
/// exactly one of `--changed` or `--wrong` with a non-empty why.
///
/// # Errors
///
/// Returns the shape refusal naming the act and the problem.
pub fn parse_update<'a>(
    job: &'a RecordJob,
    function: Function,
    act: &[u8],
    parts: &[&[u8]],
) -> Result<UpdateSpec<'a>, Decision> {
    let Some(part) = job.flag(b"part").filter(|p| !p.is_empty()) else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_no_part(act),
        ));
    };
    if !parts.contains(&part) {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_unknown_part(act, part),
        ));
    }
    let replace = job.flag(b"replace");
    let with = job.flag(b"with");
    let add = job.flag(b"add");
    let set = job.flag(b"set");
    let has_replace = job.has_flag(b"replace") || job.has_flag(b"with");
    let forms = usize::from(has_replace)
        + usize::from(job.has_flag(b"add"))
        + usize::from(job.has_flag(b"set"));
    if forms != 1 {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_one_form(act),
        ));
    }
    let form = if has_replace {
        let (Some(old), Some(new)) = (replace, with) else {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_replace_pair(act),
            ));
        };
        if old.is_empty() || new.is_empty() {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_empty_value(act),
            ));
        }
        UpdateForm::Replace { old, with: new }
    } else if let Some(text) = add {
        if text.is_empty() {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_empty_value(act),
            ));
        }
        UpdateForm::Add(text)
    } else if let Some(value) = set {
        if value.is_empty() {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_empty_value(act),
            ));
        }
        UpdateForm::Set(value)
    } else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::update_one_form(act),
        ));
    };
    let changed = job.flag(b"changed");
    let wrong = job.flag(b"wrong");
    let alias = job.has_flag(crate::unit_records::ALIAS_NOT_SAID_FLAG);
    let reason = match (changed, wrong) {
        (Some(c), None) if !c.is_empty() => UpdateReason::Changed(c),
        (None, Some(w)) if !w.is_empty() => UpdateReason::Wrong(w),
        (None, None) if alias => UpdateReason::NotSaid,
        _ => {
            return Err(refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::update_reason(act),
            ))
        }
    };
    Ok(UpdateSpec {
        part,
        line: job.flag(b"line"),
        form,
        reason,
    })
}

/// The text a granular form produces over one old field value, checking an exact stretch exists
/// and stands only once.
///
/// # Errors
///
/// Returns the stretch-missing or repeated-stretch refusal naming the act, the part, the record
/// described, and its address.
pub fn apply_text_form(
    old: &[u8],
    spec: &UpdateSpec<'_>,
    function: Function,
    act: &[u8],
    of: &[u8],
    address: &[u8],
) -> Result<Vec<u8>, Decision> {
    match spec.form {
        UpdateForm::Set(v) => Ok(v.to_vec()),
        UpdateForm::Add(text) => {
            let mut out = old.to_vec();
            out.extend_from_slice(text);
            Ok(out)
        }
        UpdateForm::Replace { old: stretch, with } => {
            let (at, count) = match_positions(old, stretch);
            let Some(at) = at else {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_stretch_missing(act, spec.part, of, address),
                ));
            };
            if count > 1 {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_stretch_repeated(act, spec.part, of, address),
                ));
            }
            let mut out = Vec::with_capacity(old.len() + with.len());
            out.extend_from_slice(&old[..at]);
            out.extend_from_slice(with);
            out.extend_from_slice(&old[at + stretch.len()..]);
            Ok(out)
        }
    }
}

/// One refs part's new list with no address twice, in the order each address first appears.
fn dedupe_refs(list: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for r in list {
        if !out.iter().any(|x| refs_same(x, &r)) {
            out.push(r);
        }
    }
    out
}

/// One refs part's new list from its granular form: `--set` takes the whole list (comma
/// separated, or `none`), `--add` appends one checked address, and `--replace` swaps one checked
/// address for another (`--with`). Every address given is checked as a reference, and a
/// replacement whose old address is not in the list refuses naming the part and the record. The
/// result never holds one address twice: duplicates fold to their first place in the list.
///
/// # Errors
///
/// Returns the reference or shape refusal naming the act and the next step.
pub fn refs_value(
    current: &[Vec<u8>],
    spec: &UpdateSpec<'_>,
    data: &Data,
    function: Function,
    act: &[u8],
    set_next: &[u8],
    address: &[u8],
) -> Result<Vec<Vec<u8>>, Decision> {
    match spec.form {
        UpdateForm::Set(v) => {
            let raw_refs = if v == b"none" {
                Vec::new()
            } else {
                split_csv(v)
            };
            let mut canon_refs: Vec<Vec<u8>> = Vec::new();
            for r in &raw_refs {
                let canon = check_address_ref(data, r, function, act, b"--set", set_next)?;
                canon_refs.push(canon);
            }
            Ok(dedupe_refs(canon_refs))
        }
        UpdateForm::Add(v) => {
            let canon = check_address_ref(
                data,
                v,
                function,
                act,
                b"--add",
                unit_text::NEXT_ADD_ADDRESS,
            )?;
            if current.iter().any(|r| refs_same(r, &canon)) {
                return Ok(dedupe_refs(current.to_vec()));
            }
            let mut out = current.to_vec();
            out.push(canon);
            Ok(dedupe_refs(out))
        }
        UpdateForm::Replace { old, with } => {
            let old_canon = check_address_ref(
                data,
                old,
                function,
                act,
                b"--replace",
                unit_text::NEXT_REPLACE_ADDRESS,
            )?;
            let with_canon = check_address_ref(
                data,
                with,
                function,
                act,
                b"--with",
                unit_text::NEXT_WITH_ADDRESS,
            )?;
            if !current.iter().any(|r| refs_same(r, &old_canon)) {
                return Err(refuse_text(
                    function,
                    ERR_INVALID_ARGUMENT,
                    unit_text::update_stretch_missing(act, b"refs", address, address),
                ));
            }
            let mut out = current.to_vec();
            for r in &mut out {
                if refs_same(r, &old_canon) {
                    *r = with_canon.clone();
                }
            }
            Ok(dedupe_refs(out))
        }
    }
}

/// The granular form a line part's update carries into the shared planner.
pub fn granular_of<'a>(form: UpdateForm<'a>, part: &'a [u8]) -> GranularForm<'a> {
    match form {
        UpdateForm::Set(value) => GranularForm::Set { part, value },
        UpdateForm::Add(text) => GranularForm::Add { part, text },
        UpdateForm::Replace { old, with } => GranularForm::Replace { part, old, with },
    }
}
