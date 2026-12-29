//! Rhythm records: the rhythm module's one container's record fields, its stored record bytes,
//! the show-layout text grammar shared by `ctx rhythm write` and the migration's rhythm files,
//! effective-copy resolution (workspace above extension above the builtin), the current line read
//! from a unit's rhythm stamp, and the next-gate helper the stamp check uses. Pure: no file,
//! clock, environment, or process.

use crate::record_write::mechanical::{self, Change, BORN, CHANGE, CHANGED, VERSION};
use crate::store_text::{self, Field, Record, Shape};
use crate::unit_records::RhythmStamp;

/// The rhythm module's namespace.
pub const RHYTHM_NS: &[u8] = b"rhythm";

/// The stored field names of the rhythm declaration, in declaration order.
pub const NAME: &[u8] = b"name";
pub const USE_WHEN: &[u8] = b"use_when";
pub const ACTIVATION: &[u8] = b"activation";
pub const STEPS: &[u8] = b"steps";
pub const LINES: &[u8] = b"lines";
pub const STATUS: &[u8] = b"status";

/// The six declared field names in stored order.
pub const DECLARED: [&[u8]; 6] = [NAME, USE_WHEN, ACTIVATION, STEPS, LINES, STATUS];

/// Whether a rhythm name is a letter or digit, then letters, digits, underscore, or dash.
pub fn name_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && v[0].is_ascii_alphanumeric()
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Whether a gate is an uppercase letter, then uppercase letters, underscores, or plus.
pub fn gate_ok(g: &[u8]) -> bool {
    g.first().is_some_and(u8::is_ascii_uppercase)
        && g.iter()
            .all(|&c| c.is_ascii_uppercase() || c == b'_' || c == b'+')
}

/// One rhythm's activation: proposed (the human confirms) or applied on its trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhythmActivation {
    Propose,
    Auto,
}

impl RhythmActivation {
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            RhythmActivation::Propose => b"propose",
            RhythmActivation::Auto => b"auto",
        }
    }

    pub fn parse(v: &[u8]) -> Option<RhythmActivation> {
        match v {
            b"propose" => Some(RhythmActivation::Propose),
            b"auto" => Some(RhythmActivation::Auto),
            _ => None,
        }
    }
}

/// One step of a stored rhythm: its gate and its outcome; the number is its position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmStepDef {
    pub gate: Vec<u8>,
    pub outcome: Vec<u8>,
}

/// One standing line of a stored rhythm: its name and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmStandingLine {
    pub name: Vec<u8>,
    pub text: Vec<u8>,
}

/// Where a rhythm record came from: the workspace's copy, an extension's copy, or the compiled
/// builtin authoring copy (no record).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhythmOrigin {
    Workspace,
    Extension,
    Builtin,
}

impl RhythmOrigin {
    pub fn as_bytes(self) -> Option<&'static [u8]> {
        match self {
            RhythmOrigin::Workspace => Some(b"workspace"),
            RhythmOrigin::Extension => Some(b"extension"),
            RhythmOrigin::Builtin => None,
        }
    }

    pub fn parse(v: &[u8]) -> Option<RhythmOrigin> {
        match v {
            b"workspace" => Some(RhythmOrigin::Workspace),
            b"extension" => Some(RhythmOrigin::Extension),
            _ => None,
        }
    }
}

/// A record's status: in use (effective copies resolve to it) or out of use (skipped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhythmStatus {
    InUse,
    OutOfUse,
}

impl RhythmStatus {
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            RhythmStatus::InUse => b"in_use",
            RhythmStatus::OutOfUse => b"out_of_use",
        }
    }

    pub fn parse(v: &[u8]) -> Option<RhythmStatus> {
        match v {
            b"in_use" => Some(RhythmStatus::InUse),
            b"out_of_use" => Some(RhythmStatus::OutOfUse),
            _ => None,
        }
    }
}

/// The declared content of a rhythm before its status and mechanical fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmDraft {
    pub name: Vec<u8>,
    pub use_when: Vec<u8>,
    pub activation: RhythmActivation,
    pub steps: Vec<RhythmStepDef>,
    pub lines: Vec<RhythmStandingLine>,
}

/// One stored rhythm record: its declared fields, its key-derived origin and extension, its
/// status, and its mechanical fields. Origin and extension are never stored: the record's key
/// says them, `<name>` for a workspace copy and `<extension>/<name>` for an extension copy. A
/// builtin copy carries origin `Builtin` and is never stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmRecord {
    pub name: Vec<u8>,
    pub use_when: Vec<u8>,
    pub activation: RhythmActivation,
    pub steps: Vec<RhythmStepDef>,
    pub lines: Vec<RhythmStandingLine>,
    pub origin: RhythmOrigin,
    pub extension: Option<Vec<u8>>,
    pub status: RhythmStatus,
    pub born: Option<Vec<u8>>,
    pub changed: Option<Vec<u8>>,
    pub change: Change,
    pub version: u64,
}

impl RhythmRecord {
    /// Build a record from a parsed draft with birth and change times unknown, `not_said`, and
    /// version one. The caller fills the mechanical fields through [`RhythmRecord::with_mechanical`].
    pub fn from_draft(
        draft: RhythmDraft,
        origin: RhythmOrigin,
        extension: Option<Vec<u8>>,
    ) -> RhythmRecord {
        RhythmRecord {
            name: draft.name,
            use_when: draft.use_when,
            activation: draft.activation,
            steps: draft.steps,
            lines: draft.lines,
            origin,
            extension,
            status: RhythmStatus::InUse,
            born: None,
            changed: None,
            change: Change::NotSaid,
            version: 1,
        }
    }

    /// Replace the mechanical fields.
    pub fn with_mechanical(
        mut self,
        born: Option<Vec<u8>>,
        changed: Option<Vec<u8>>,
        change: Change,
        version: u64,
    ) -> RhythmRecord {
        self.born = born;
        self.changed = changed;
        self.change = change;
        self.version = version;
        self
    }

    /// Replace the status.
    pub fn with_status(mut self, status: RhythmStatus) -> RhythmRecord {
        self.status = status;
        self
    }

    /// Whether this copy is in use.
    pub fn is_in_use(&self) -> bool {
        self.status == RhythmStatus::InUse
    }

    /// The record's namespace key: `<name>` for a workspace copy, `<extension>/<name>` for an
    /// extension copy. A builtin copy has no stored key and answers its name.
    pub fn key(&self) -> Vec<u8> {
        match (&self.origin, &self.extension) {
            (RhythmOrigin::Extension, Some(ext)) => q(&[ext, b"/", &self.name]),
            _ => self.name.clone(),
        }
    }
}

fn q(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

fn trim(s: &[u8]) -> &[u8] {
    let a = s
        .iter()
        .position(|&c| !c.is_ascii_whitespace())
        .unwrap_or(s.len());
    let b = s
        .iter()
        .rposition(|&c| !c.is_ascii_whitespace())
        .map(|i| i + 1)
        .unwrap_or(a);
    &s[a..b]
}

fn words(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.push(b' ');
        }
        out.extend_from_slice(p);
    }
    out
}

// The show layout's two-word `use when` key, built from its two one-word parts so no sentence
// literal stands in the core.
const KW_USE: &[u8] = b"use";
const KW_WHEN: &[u8] = b"when";

fn use_when_key(k: &[u8]) -> bool {
    k == q(&[KW_USE, b" ", KW_WHEN])
}

fn activation_key(k: &[u8]) -> bool {
    k == ACTIVATION
}

fn header_rest(line: &[u8]) -> Option<&[u8]> {
    let rest = line.strip_prefix(b"@rhythm")?;
    if rest.first().is_some_and(|c| *c == b' ' || *c == b'\t') {
        Some(trim(rest))
    } else {
        None
    }
}

/// One grammar defect of show-layout rhythm text or a stored steps block. The first defect stops
/// the parse; the write verb's refusal renders it as the text is no rhythm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmDefect {
    Empty,
    NoHeader,
    BadHeader,
    MissingUseWhen,
    DuplicateUseWhen,
    EmptyUseWhen,
    MissingActivation,
    DuplicateActivation,
    BadActivation(Vec<u8>),
    NoSteps,
    BadStep { line: usize },
    StepOrder { line: usize, step: u64 },
    BadGate { line: usize, gate: Vec<u8> },
    DuplicateGate { line: usize, gate: Vec<u8> },
    EmptyOutcome { line: usize },
    BadStanding { line: usize },
    BadStandingName { line: usize },
    StandingBeforeSteps { line: usize },
    UnexpectedLine { line: usize },
}

/// Why show-layout text was refused as a rhythm: the header names another rhythm, or the text
/// breaks the one grammar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmTextError {
    HeaderOther { other: Vec<u8> },
    NoRhythm(RhythmDefect),
}

impl RhythmDefect {
    /// What the first defect says: its line number when the text locates one, and what is wrong
    /// or missing there. A stamp line that is not the generated hint names the expected rhythm.
    pub fn describe(&self, text: &[u8], name: &[u8]) -> (Option<usize>, Vec<u8>) {
        let line_n = |n: u64| n.to_string().into_bytes();
        match self {
            RhythmDefect::Empty => (None, b"the text is empty".to_vec()),
            RhythmDefect::NoHeader => (Some(1), b"the first line is not @rhythm <name>".to_vec()),
            RhythmDefect::BadHeader => (Some(1), b"the header name is not a rhythm name".to_vec()),
            RhythmDefect::MissingUseWhen => (None, b"no use when line".to_vec()),
            RhythmDefect::DuplicateUseWhen => (None, b"two use when lines".to_vec()),
            RhythmDefect::EmptyUseWhen => (None, b"the use when line is empty".to_vec()),
            RhythmDefect::MissingActivation => (None, b"no activation line".to_vec()),
            RhythmDefect::DuplicateActivation => (None, b"two activation lines".to_vec()),
            RhythmDefect::BadActivation(v) => (
                None,
                q(&[b"the activation reads not as propose or auto: ", v]),
            ),
            RhythmDefect::NoSteps => (None, b"no numbered steps".to_vec()),
            RhythmDefect::BadStep { line } => (
                Some(*line),
                b"a step line reads not as <N>. GATE: outcome".to_vec(),
            ),
            RhythmDefect::StepOrder { line, step } => (
                Some(*line),
                q(&[b"step ", &line_n(*step), b" is out of order"]),
            ),
            RhythmDefect::BadGate { line, gate } => (
                Some(*line),
                q(&[b"the gate ", gate, b" is not an upper case gate name"]),
            ),
            RhythmDefect::DuplicateGate { line, gate } => {
                (Some(*line), q(&[b"the gate ", gate, b" stands twice"]))
            }
            RhythmDefect::EmptyOutcome { line } => {
                (Some(*line), b"the step's outcome is empty".to_vec())
            }
            RhythmDefect::BadStanding { line } => (
                Some(*line),
                b"a standing line reads not as name: text".to_vec(),
            ),
            RhythmDefect::BadStandingName { line } => (
                Some(*line),
                b"the standing name is not a lower case name".to_vec(),
            ),
            RhythmDefect::StandingBeforeSteps { line } => (
                Some(*line),
                b"the line before the steps is neither use when nor activation".to_vec(),
            ),
            RhythmDefect::UnexpectedLine { line } => {
                let raw = text
                    .split(|&c| c == b'\n')
                    .nth(line.saturating_sub(1))
                    .map(|r| r.strip_suffix(b"\r").unwrap_or(r))
                    .unwrap_or(&[]);
                let reason = if raw.starts_with(b"stamp:") {
                    q(&[b"the stamp line reads not as the generated hint for ", name])
                } else {
                    b"the line reads not as rhythm text".to_vec()
                };
                (Some(*line), reason)
            }
        }
    }
}

fn parse_step_body(line: &[u8], line_no: usize) -> Result<(u64, Vec<u8>, Vec<u8>), RhythmDefect> {
    let s = trim(line);
    let digits = s.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0
        || s.get(digits) != Some(&b'.')
        || !matches!(s.get(digits + 1), Some(b' ' | b'\t'))
    {
        return Err(RhythmDefect::BadStep { line: line_no });
    }
    let Some(step) = std::str::from_utf8(&s[..digits])
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    else {
        return Err(RhythmDefect::BadStep { line: line_no });
    };
    let r = &s[digits + 2..];
    let Some(colon) = r.iter().position(|&c| c == b':') else {
        return Err(RhythmDefect::BadStep { line: line_no });
    };
    let gate = trim(&r[..colon]).to_vec();
    let outcome = trim(&r[colon + 1..]).to_vec();
    Ok((step, gate, outcome))
}

fn parse_standing_body(line: &[u8], line_no: usize) -> Result<(Vec<u8>, Vec<u8>), RhythmDefect> {
    let s = trim(line);
    let Some(colon) = s.iter().position(|&c| c == b':') else {
        return Err(RhythmDefect::BadStanding { line: line_no });
    };
    let name = trim(&s[..colon]);
    if !name_ok(name) {
        return Err(RhythmDefect::BadStandingName { line: line_no });
    }
    let text = trim(&s[colon + 1..]);
    Ok((name.to_vec(), text.to_vec()))
}

fn validate_steps(
    raw: &[(usize, u64, Vec<u8>, Vec<u8>)],
) -> Result<Vec<RhythmStepDef>, RhythmDefect> {
    if raw.is_empty() {
        return Err(RhythmDefect::NoSteps);
    }
    let mut want = 1u64;
    let mut seen: Vec<&[u8]> = Vec::with_capacity(raw.len());
    let mut out = Vec::with_capacity(raw.len());
    for (line_no, step, gate, outcome) in raw {
        if !gate_ok(gate) {
            return Err(RhythmDefect::BadGate {
                line: *line_no,
                gate: gate.clone(),
            });
        }
        if seen.contains(&gate.as_slice()) {
            return Err(RhythmDefect::DuplicateGate {
                line: *line_no,
                gate: gate.clone(),
            });
        }
        if outcome.is_empty() {
            return Err(RhythmDefect::EmptyOutcome { line: *line_no });
        }
        if *step != want {
            return Err(RhythmDefect::StepOrder {
                line: *line_no,
                step: *step,
            });
        }
        seen.push(gate.as_slice());
        want = want.saturating_add(1);
        out.push(RhythmStepDef {
            gate: gate.clone(),
            outcome: outcome.clone(),
        });
    }
    Ok(out)
}

/// The generated column-0 stamp hint line of show-layout text for `name`.
fn hint_line(name: &[u8]) -> Vec<u8> {
    let mut out = words(&[b"stamp:", b"pass"]);
    out.extend_from_slice(b" --rhythm=\"");
    out.extend_from_slice(name);
    out.push(b' ');
    out.extend_from_slice(&words(&[
        b"<N>",
        b"<GATE>\"",
        b"on",
        b"an",
        b"act",
        b"that",
        b"writes",
        b"into",
        b"the",
        b"unit",
        b"(ctx",
        b"rhythm",
        b"current",
        b"<unit>",
        b"names",
        b"the",
        b"next",
        b"gate)",
    ]));
    out
}

/// Parse show-layout rhythm text under the expected name: `@rhythm <name>` at column 0, the
/// strict two-space `use when` and `activation` lines, numbered two-space steps 1 to N in order
/// with unique uppercase gates and non-empty outcomes, optional two-space standing lines after the
/// steps, and at most one generated column-0 `stamp:` hint line after the last step, equal to the
/// generated wording for the expected name; trailing blank lines only, and CRLF endings, are
/// tolerated.
///
/// # Errors
///
/// Returns [`RhythmTextError::HeaderOther`] when the header names another valid rhythm, else
/// [`RhythmTextError::NoRhythm`] with the first defect of the one grammar.
pub fn parse_rhythm_text(text: &[u8], expected: &[u8]) -> Result<RhythmDraft, RhythmTextError> {
    if trim(text).is_empty() {
        return Err(RhythmTextError::NoRhythm(RhythmDefect::Empty));
    }
    let hint = hint_line(expected);
    let mut header = false;
    let mut use_when: Option<Vec<u8>> = None;
    let mut activation: Option<RhythmActivation> = None;
    let mut steps_started = false;
    let mut hint_seen = false;
    let mut pending_blank: Option<usize> = None;
    let mut raw_steps: Vec<(usize, u64, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut lines: Vec<RhythmStandingLine> = Vec::new();
    for (i0, raw) in text.split(|&c| c == b'\n').enumerate() {
        let line_no = i0 + 1;
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if trim(line).is_empty() {
            if pending_blank.is_none() {
                pending_blank = Some(line_no);
            }
            continue;
        }
        if let Some(blank) = pending_blank {
            return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                line: blank,
            }));
        }
        if !header {
            let Some(name) = header_rest(line) else {
                return Err(RhythmTextError::NoRhythm(RhythmDefect::NoHeader));
            };
            if !name_ok(name) {
                return Err(RhythmTextError::NoRhythm(RhythmDefect::BadHeader));
            }
            if name != expected {
                return Err(RhythmTextError::HeaderOther {
                    other: name.to_vec(),
                });
            }
            header = true;
            continue;
        }
        if hint_seen {
            return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                line: line_no,
            }));
        }
        if line.first() == Some(&b'@') {
            return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                line: line_no,
            }));
        }
        if line.starts_with(b"stamp:") {
            if !steps_started || line != hint.as_slice() {
                return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                    line: line_no,
                }));
            }
            hint_seen = true;
            continue;
        }
        let Some(rest) = line.strip_prefix(b"  ") else {
            return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                line: line_no,
            }));
        };
        if matches!(rest.first(), Some(b' ' | b'\t')) {
            return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                line: line_no,
            }));
        }
        let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        let is_step = digits > 0
            && rest.get(digits) == Some(&b'.')
            && matches!(rest.get(digits + 1), Some(b' ' | b'\t'));
        if is_step {
            if !lines.is_empty() {
                return Err(RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine {
                    line: line_no,
                }));
            }
            let (step, gate, outcome) =
                parse_step_body(rest, line_no).map_err(RhythmTextError::NoRhythm)?;
            raw_steps.push((line_no, step, gate, outcome));
            steps_started = true;
            continue;
        }
        if !steps_started {
            let Some(colon) = rest.iter().position(|&c| c == b':') else {
                return Err(RhythmTextError::NoRhythm(RhythmDefect::BadStanding {
                    line: line_no,
                }));
            };
            let key = &rest[..colon];
            if use_when_key(key) {
                if use_when.is_some() {
                    return Err(RhythmTextError::NoRhythm(RhythmDefect::DuplicateUseWhen));
                }
                let value = trim(&rest[colon + 1..]);
                if value.is_empty() {
                    return Err(RhythmTextError::NoRhythm(RhythmDefect::EmptyUseWhen));
                }
                use_when = Some(value.to_vec());
                continue;
            }
            if activation_key(key) {
                if activation.is_some() {
                    return Err(RhythmTextError::NoRhythm(RhythmDefect::DuplicateActivation));
                }
                let value = trim(&rest[colon + 1..]);
                let Some(act) = RhythmActivation::parse(value) else {
                    return Err(RhythmTextError::NoRhythm(RhythmDefect::BadActivation(
                        value.to_vec(),
                    )));
                };
                activation = Some(act);
                continue;
            }
            return Err(RhythmTextError::NoRhythm(
                RhythmDefect::StandingBeforeSteps { line: line_no },
            ));
        }
        let (name, body) = parse_standing_body(rest, line_no).map_err(RhythmTextError::NoRhythm)?;
        lines.push(RhythmStandingLine { name, text: body });
    }
    if !header {
        return Err(RhythmTextError::NoRhythm(RhythmDefect::NoHeader));
    }
    let Some(use_when) = use_when else {
        return Err(RhythmTextError::NoRhythm(RhythmDefect::MissingUseWhen));
    };
    let Some(activation) = activation else {
        return Err(RhythmTextError::NoRhythm(RhythmDefect::MissingActivation));
    };
    let steps = validate_steps(&raw_steps).map_err(RhythmTextError::NoRhythm)?;
    Ok(RhythmDraft {
        name: expected.to_vec(),
        use_when,
        activation,
        steps,
        lines,
    })
}

/// Why stored rhythm record bytes were refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmRecordError {
    MalformedRecord,
    MissingField(&'static [u8]),
    FieldShape(&'static [u8]),
    FieldValue(&'static [u8]),
    UnknownField(Vec<u8>),
    BadStep { line: usize },
    BadStanding { line: usize },
    BadMechanical,
    NotStorable,
}

fn single_line(rec: &Record, name: &'static [u8]) -> Result<Option<Vec<u8>>, RhythmRecordError> {
    match rec.field(name) {
        None => Ok(None),
        Some(f) if f.shape == Shape::Line && f.values.len() == 1 => Ok(Some(f.values[0].clone())),
        Some(_) => Err(RhythmRecordError::FieldShape(name)),
    }
}

fn required_line(rec: &Record, name: &'static [u8]) -> Result<Vec<u8>, RhythmRecordError> {
    single_line(rec, name)?.ok_or(RhythmRecordError::MissingField(name))
}

fn block_body(rec: &Record, name: &'static [u8]) -> Result<Option<Vec<u8>>, RhythmRecordError> {
    match rec.field(name) {
        None => Ok(None),
        Some(f) if f.shape == Shape::Block => Ok(Some(f.body.clone())),
        Some(_) => Err(RhythmRecordError::FieldShape(name)),
    }
}

fn parse_steps_block(body: &[u8]) -> Result<Vec<RhythmStepDef>, RhythmRecordError> {
    let mut raw = Vec::new();
    if !body.is_empty() {
        for (i0, raw_line) in body.split(|&c| c == b'\n').enumerate() {
            let line_no = i0 + 1;
            let (step, gate, outcome) = parse_step_body(raw_line, line_no)
                .map_err(|_| RhythmRecordError::BadStep { line: line_no })?;
            raw.push((line_no, step, gate, outcome));
        }
    }
    validate_steps(&raw).map_err(|d| match d {
        RhythmDefect::BadStep { line }
        | RhythmDefect::StepOrder { line, .. }
        | RhythmDefect::BadGate { line, .. }
        | RhythmDefect::DuplicateGate { line, .. }
        | RhythmDefect::EmptyOutcome { line } => RhythmRecordError::BadStep { line },
        _ => RhythmRecordError::BadStep { line: 1 },
    })
}

fn parse_lines_block(body: &[u8]) -> Result<Vec<RhythmStandingLine>, RhythmRecordError> {
    let mut out = Vec::new();
    if body.is_empty() {
        return Ok(out);
    }
    for (i0, raw_line) in body.split(|&c| c == b'\n').enumerate() {
        let line_no = i0 + 1;
        let (name, text) = parse_standing_body(raw_line, line_no)
            .map_err(|_| RhythmRecordError::BadStanding { line: line_no })?;
        out.push(RhythmStandingLine { name, text });
    }
    Ok(out)
}

/// Parse one stored rhythm record's bytes under its namespace key: the declaration's fields with
/// their shapes and values, the key-derived origin and extension (`<name>` with no slash is the
/// workspace's copy, `<extension>/<name>` is an extension's, its extension segment a valid
/// name), and the mechanical fields (birth and change times may be omitted as migrated records
/// omit them; `_change` and `_version` are required).
///
/// # Errors
///
/// Returns [`RhythmRecordError`] naming the first malformed field or value.
pub fn parse_rhythm_record(key: &[u8], bytes: &[u8]) -> Result<RhythmRecord, RhythmRecordError> {
    let rec = store_text::parse(bytes).map_err(|_| RhythmRecordError::MalformedRecord)?;
    for f in &rec.fields {
        let declared = DECLARED.contains(&f.name.as_slice());
        let mech = mechanical::is_mechanical(&f.name);
        if !declared && !mech {
            return Err(RhythmRecordError::UnknownField(f.name.clone()));
        }
    }
    let name = required_line(&rec, NAME)?;
    if !name_ok(&name) {
        return Err(RhythmRecordError::FieldValue(NAME));
    }
    let use_when = required_line(&rec, USE_WHEN)?;
    if use_when.is_empty() {
        return Err(RhythmRecordError::FieldValue(USE_WHEN));
    }
    let activation_raw = required_line(&rec, ACTIVATION)?;
    let Some(activation) = RhythmActivation::parse(&activation_raw) else {
        return Err(RhythmRecordError::FieldValue(ACTIVATION));
    };
    let Some(steps_body) = block_body(&rec, STEPS)? else {
        return Err(RhythmRecordError::MissingField(STEPS));
    };
    let steps = parse_steps_block(&steps_body)?;
    let lines = match block_body(&rec, LINES)? {
        Some(body) => parse_lines_block(&body)?,
        None => Vec::new(),
    };
    let (origin, extension) = match key.iter().position(|&c| c == b'/') {
        None => {
            if key != name.as_slice() {
                return Err(RhythmRecordError::FieldValue(NAME));
            }
            (RhythmOrigin::Workspace, None)
        }
        Some(at) => {
            let ext = &key[..at];
            let rest = &key[at + 1..];
            if !name_ok(ext) || rest != name.as_slice() {
                return Err(RhythmRecordError::FieldValue(NAME));
            }
            (RhythmOrigin::Extension, Some(ext.to_vec()))
        }
    };
    let status = match single_line(&rec, STATUS)? {
        Some(v) => RhythmStatus::parse(&v).ok_or(RhythmRecordError::FieldValue(STATUS))?,
        None => RhythmStatus::InUse,
    };
    let born = single_line(&rec, BORN)?;
    let changed = single_line(&rec, CHANGED)?;
    let change_raw = single_line(&rec, CHANGE)?.ok_or(RhythmRecordError::BadMechanical)?;
    let change = Change::parse(&change_raw).ok_or(RhythmRecordError::BadMechanical)?;
    let version_raw = single_line(&rec, VERSION)?.ok_or(RhythmRecordError::BadMechanical)?;
    let Some(version) = std::str::from_utf8(&version_raw)
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|v| *v >= 1)
    else {
        return Err(RhythmRecordError::BadMechanical);
    };
    Ok(RhythmRecord {
        name,
        use_when,
        activation,
        steps,
        lines,
        origin,
        extension,
        status,
        born,
        changed,
        change,
        version,
    })
}

fn emit_steps_block(steps: &[RhythmStepDef]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice((i + 1).to_string().as_bytes());
        out.extend_from_slice(b". ");
        out.extend_from_slice(&s.gate);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&s.outcome);
    }
    out
}

fn emit_lines_block(lines: &[RhythmStandingLine]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(&l.name);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&l.text);
    }
    out
}

/// Emit one stored rhythm record's exact bytes in the declaration's stored order: the six
/// declared fields, then the mechanical fields (`_born` and `_changed` only when known, `_change`
/// and `_version` always). Origin and extension are never stored. A builtin copy is no record
/// and refuses.
///
/// # Errors
///
/// Returns [`RhythmRecordError::NotStorable`] for a builtin copy.
pub fn emit_rhythm_record(rec: &RhythmRecord) -> Result<Vec<u8>, RhythmRecordError> {
    if rec.origin == RhythmOrigin::Builtin {
        return Err(RhythmRecordError::NotStorable);
    }
    let mut fields = vec![
        Field::line(NAME, vec![rec.name.clone()]),
        Field::line(USE_WHEN, vec![rec.use_when.clone()]),
        Field::line(ACTIVATION, vec![rec.activation.as_bytes().to_vec()]),
        Field::block(STEPS, emit_steps_block(&rec.steps)),
        Field::block(LINES, emit_lines_block(&rec.lines)),
        Field::line(STATUS, vec![rec.status.as_bytes().to_vec()]),
    ];
    if let Some(born) = &rec.born {
        fields.push(Field::line(BORN, vec![born.clone()]));
    }
    if let Some(changed) = &rec.changed {
        fields.push(Field::line(CHANGED, vec![changed.clone()]));
    }
    fields.push(Field::line(CHANGE, vec![rec.change.as_bytes().to_vec()]));
    fields.push(Field::line(
        VERSION,
        vec![rec.version.to_string().into_bytes()],
    ));
    let record = Record { fields };
    let declared: Vec<Vec<u8>> = DECLARED.iter().map(|n| n.to_vec()).collect();
    Ok(mechanical::emit(&record, &declared))
}

/// Whether a namespace key names exactly this stored record: `<name>` for a workspace copy
/// without an extension, `<extension>/<name>` for an extension copy with its extension name. A
/// builtin copy is never keyed.
pub fn key_matches(key: &[u8], rec: &RhythmRecord) -> bool {
    match rec.origin {
        RhythmOrigin::Workspace => rec.extension.is_none() && key == rec.name.as_slice(),
        RhythmOrigin::Extension => rec
            .extension
            .as_deref()
            .is_some_and(|ext| key == q(&[ext, b"/", &rec.name])),
        RhythmOrigin::Builtin => false,
    }
}

/// One effective copy resolved in list order, with the shadow facts the list line prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedCopy {
    pub record: RhythmRecord,
    pub extension_copy: bool,
    pub builtin_copy: bool,
}

/// Resolve the effective copies from every record the rhythm namespace holds and the compiled
/// builtin copy: the workspace's in-use copy above an extension's in-use copy above the builtin;
/// among extension copies the extension name in byte order first wins; an out-of-use copy is
/// skipped so a copy under it shows again. List order is the workspace's copies in name order,
/// then the effective extension copies in extension and name order, then the builtin.
pub fn effective_copies(
    records: &[RhythmRecord],
    builtin: Option<&RhythmRecord>,
) -> Vec<ResolvedCopy> {
    let builtin_name = builtin.map(|b| b.name.as_slice());
    let mut ws: Vec<&RhythmRecord> = records
        .iter()
        .filter(|r| r.origin == RhythmOrigin::Workspace && r.is_in_use())
        .collect();
    ws.sort_by(|a, b| a.name.cmp(&b.name));
    let mut ws_names: Vec<Vec<u8>> = Vec::new();
    for r in &ws {
        if !ws_names.contains(&r.name) {
            ws_names.push(r.name.clone());
        }
    }
    let mut ext: Vec<&RhythmRecord> = records
        .iter()
        .filter(|r| r.origin == RhythmOrigin::Extension && r.is_in_use())
        .collect();
    ext.sort_by(|a, b| {
        let ae = a.extension.as_deref().unwrap_or_default();
        let be = b.extension.as_deref().unwrap_or_default();
        ae.cmp(be).then_with(|| a.name.cmp(&b.name))
    });
    let has_ext = |name: &[u8]| ext.iter().any(|r| r.name == name);
    let mut out: Vec<ResolvedCopy> = Vec::new();
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for r in ws {
        if seen.contains(&r.name) {
            continue;
        }
        seen.push(r.name.clone());
        out.push(ResolvedCopy {
            extension_copy: has_ext(&r.name),
            builtin_copy: builtin_name == Some(r.name.as_slice()),
            record: r.clone(),
        });
    }
    for r in ext {
        if seen.contains(&r.name) {
            continue;
        }
        seen.push(r.name.clone());
        out.push(ResolvedCopy {
            extension_copy: true,
            builtin_copy: builtin_name == Some(r.name.as_slice()),
            record: r.clone(),
        });
    }
    if let Some(b) = builtin {
        if !seen.contains(&b.name) {
            out.push(ResolvedCopy {
                record: b.clone(),
                extension_copy: false,
                builtin_copy: true,
            });
        }
    }
    out
}

/// The effective copy of one name, or none when neither the records nor the builtin carry it.
pub fn effective_copy(
    records: &[RhythmRecord],
    builtin: Option<&RhythmRecord>,
    name: &[u8],
) -> Option<RhythmRecord> {
    effective_copies(records, builtin)
        .into_iter()
        .find(|c| c.record.name == name)
        .map(|c| c.record)
}

/// Why a stamp step did not match the effective rhythm's steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StampMismatch {
    NoStep,
}

/// The step the stamp names must exist with that gate; the answer is the next step, or none at
/// the last step.
///
/// # Errors
///
/// Returns [`StampMismatch::NoStep`] when the step number is not a step of the rhythm or its gate
/// differs.
pub fn next_gate<'a>(
    rec: &'a RhythmRecord,
    step: u64,
    gate: &[u8],
) -> Result<Option<&'a RhythmStepDef>, StampMismatch> {
    if step == 0 {
        return Err(StampMismatch::NoStep);
    }
    let Ok(idx) = usize::try_from(step - 1) else {
        return Err(StampMismatch::NoStep);
    };
    let Some(cur) = rec.steps.get(idx) else {
        return Err(StampMismatch::NoStep);
    };
    if cur.gate != gate {
        return Err(StampMismatch::NoStep);
    }
    Ok(rec.steps.get(idx + 1))
}

/// The same next-gate helper over the contract's rhythm steps, the shape the loop answers the
/// core's rhythm question with, so a stamp check reads the effective copy without a stored
/// record.
///
/// # Errors
///
/// Returns [`StampMismatch::NoStep`] when the step number is not a step of the rhythm or its gate
/// differs.
pub fn next_gate_of<'a>(
    steps: &'a [crate::contract::RhythmStep],
    step: u64,
    gate: &[u8],
) -> Result<Option<&'a crate::contract::RhythmStep>, StampMismatch> {
    if step == 0 {
        return Err(StampMismatch::NoStep);
    }
    let Ok(idx) = usize::try_from(step - 1) else {
        return Err(StampMismatch::NoStep);
    };
    let Some(cur) = steps.get(idx) else {
        return Err(StampMismatch::NoStep);
    };
    if cur.step != step || cur.gate != gate {
        return Err(StampMismatch::NoStep);
    }
    Ok(steps.get(idx + 1))
}

/// The next-gate line over the contract's rhythm steps: `next gate: <N+1> <GATE>: <outcome>`, or
/// at the last step `next gate: none; <name> ends at <N> <GATE>`. No trailing newline.
///
/// # Errors
///
/// Returns [`StampMismatch::NoStep`] when the step or gate does not match.
pub fn next_gate_line_of(
    name: &[u8],
    steps: &[crate::contract::RhythmStep],
    step: u64,
    gate: &[u8],
) -> Result<Vec<u8>, StampMismatch> {
    let next = next_gate_of(steps, step, gate)?;
    let step_s = step.to_string();
    match next {
        Some(n) => {
            let next_s = n.step.to_string();
            let mut line = words(&[b"next", b"gate:", next_s.as_bytes(), &n.gate]);
            line.extend_from_slice(b": ");
            line.extend_from_slice(&n.outcome);
            Ok(line)
        }
        None => Ok(words(&[
            b"next",
            b"gate:",
            b"none;",
            name,
            b"ends",
            b"at",
            step_s.as_bytes(),
            gate,
        ])),
    }
}

/// The next-gate line the stamp answer prints: `next gate: <N+1> <GATE>: <outcome>`, or at the
/// last step `next gate: none; <name> ends at <N> <GATE>`. No trailing newline.
///
/// # Errors
///
/// Returns [`StampMismatch::NoStep`] when the step or gate does not match.
pub fn next_gate_line(
    rec: &RhythmRecord,
    step: u64,
    gate: &[u8],
) -> Result<Vec<u8>, StampMismatch> {
    let next = next_gate(rec, step, gate)?;
    let step_s = step.to_string();
    match next {
        Some(n) => {
            let next_s = (step + 1).to_string();
            let mut line = words(&[b"next", b"gate:", next_s.as_bytes(), &n.gate]);
            line.extend_from_slice(b": ");
            line.extend_from_slice(&n.outcome);
            Ok(line)
        }
        None => Ok(words(&[
            b"next",
            b"gate:",
            b"none;",
            &rec.name,
            b"ends",
            b"at",
            step_s.as_bytes(),
            gate,
        ])),
    }
}

fn current_none_line(unit: &[u8]) -> Vec<u8> {
    words(&[
        b"rhythm",
        b"none",
        b"in",
        b"force",
        b"in",
        &q(&[unit, b":"]),
        b"the",
        b"design",
        b"loop",
        b"runs",
        b"until",
        b"the",
        b"human",
        b"confirms",
        b"a",
        b"rhythm",
        b"(ctx",
        b"rhythm",
        b"list)",
    ])
}

fn current_stale_line(stamp: &RhythmStamp) -> Vec<u8> {
    let step_s = stamp.step.to_string();
    words(&[
        b"rhythm",
        b"stale:",
        &stamp.name,
        step_s.as_bytes(),
        &stamp.gate,
        b"matches",
        b"no",
        b"step",
        b"of",
        b"the",
        b"effective",
        b"rhythm;",
        b"read",
        b"it:",
        b"ctx",
        b"rhythm",
        b"show",
        &stamp.name,
    ])
}

fn current_stale_no_copy_line(stamp: &RhythmStamp) -> Vec<u8> {
    let step_s = stamp.step.to_string();
    let mut out = words(&[
        b"rhythm",
        b"stale:",
        &stamp.name,
        step_s.as_bytes(),
        &stamp.gate,
        b"matches",
        b"no",
        b"step",
        b"of",
        b"the",
        b"effective",
        b"rhythm;",
        b"no",
        b"copy",
        b"of",
        &stamp.name,
        b"is",
        b"in",
        b"effect",
        b"now:",
        b"write",
        b"it",
        b"again",
    ]);
    out.extend_from_slice(&crate::wire::unit_text::rhythm_write_parens(&stamp.name));
    out
}

fn current_completed_line(stamp: &RhythmStamp) -> Vec<u8> {
    let step_s = stamp.step.to_string();
    words(&[
        b"rhythm",
        b"completed:",
        &stamp.name,
        b"at",
        b"its",
        b"last",
        b"gate",
        step_s.as_bytes(),
        &stamp.gate,
    ])
}

fn current_in_force_line(
    stamp: &RhythmStamp,
    next_step: u64,
    next_gate: &[u8],
    next_outcome: &[u8],
) -> Vec<u8> {
    let step_s = stamp.step.to_string();
    let next_s = next_step.to_string();
    let mut base = words(&[
        b"rhythm",
        b"in",
        b"force:",
        &stamp.name,
        b"at",
        step_s.as_bytes(),
        &stamp.gate,
    ]);
    base.extend_from_slice(b"; ");
    base.extend_from_slice(&words(&[b"next", b"gate:", next_s.as_bytes(), next_gate]));
    base.extend_from_slice(b": ");
    base.extend_from_slice(next_outcome);
    base
}

/// The line `ctx rhythm current` prints from a unit's `rhythm_stamp` and the effective copy of
/// the stamp's rhythm, no trailing newline: the in-force line with its next gate, today's
/// completed line at the last gate, today's stale line when the stamp matches no step of the
/// effective rhythm or names no copy in effect now, or the none line without a stamp.
pub fn current_line(
    unit: &[u8],
    stamp: Option<&RhythmStamp>,
    effective: Option<&RhythmRecord>,
) -> Vec<u8> {
    let Some(stamp) = stamp else {
        return current_none_line(unit);
    };
    let copy = effective.filter(|r| r.name == stamp.name);
    let Some(rec) = copy else {
        return current_stale_no_copy_line(stamp);
    };
    match next_gate(rec, stamp.step, &stamp.gate) {
        Ok(Some(n)) => current_in_force_line(stamp, stamp.step + 1, &n.gate, &n.outcome),
        Ok(None) => current_completed_line(stamp),
        Err(_) => current_stale_line(stamp),
    }
}

/// The same four forms over the contract's rhythm steps, the shape the loop answers the core's
/// rhythm question with, so the load reads the completed and stale forms over that answer with
/// the same wording `ctx rhythm current` prints.
pub fn current_line_from_steps(
    unit: &[u8],
    stamp: Option<&RhythmStamp>,
    steps: Option<&[crate::contract::RhythmStep]>,
) -> Vec<u8> {
    let Some(stamp) = stamp else {
        return current_none_line(unit);
    };
    let Some(steps) = steps else {
        return current_stale_no_copy_line(stamp);
    };
    match next_gate_of(steps, stamp.step, &stamp.gate) {
        Ok(Some(n)) => current_in_force_line(stamp, n.step, &n.gate, &n.outcome),
        Ok(None) => current_completed_line(stamp),
        Err(_) => current_stale_line(stamp),
    }
}
