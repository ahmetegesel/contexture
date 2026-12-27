//! The pure conversion core of step five family two: old unit artifacts, store declarations and
//! records, details, ideas, lane artifacts, rhythm files, and old unit rhythm stamps become the
//! migrated record bytes and counts of the one wave's stored shape. Migrated data records carry
//! the migrated mechanical fields (`_born` and `_changed` omitted, `_change` not_said, `_version`
//! one) through the shared migrated path and never invent a time; declarations and the ideas and
//! rhythm declarations are born at the migration clock reading handed in. No traces are written.
//! Pure: no file, clock, environment, or process.

use std::collections::BTreeMap;

use crate::contract::Write;
use crate::model::{Art, BlockKind, Item, Kind, State};
use crate::record_write::declaration::DeclarationRecord;
use crate::record_write::mechanical::{self, fill_migrated, Change};
use crate::record_write::plan::{plan_migrated, Outcome};
use crate::record_write::rename::{name_ok, rename_name};
use crate::record_write::trace::{build_removal_record, removal_key};
use crate::rhythm_records::{
    self, emit_rhythm_record, parse_rhythm_text, RhythmDefect, RhythmOrigin, RhythmRecord,
    RhythmTextError,
};
use crate::store_rule::key::seg_ok;
use crate::store_text::{self, Decl, Field, Record};
use crate::unit_records::declarations;
use crate::unit_records::{
    emit_brief, emit_report, emit_stamp, BriefLine, ReportSection, RhythmStamp,
};

/// The unit module's namespace.
pub const UNIT_NS: &[u8] = b"unit";
/// The store module's namespace.
pub const STORE_NS: &[u8] = b"store";
/// The ideas module's namespace.
pub const IDEAS_NS: &[u8] = b"ideas";
/// The rhythm module's namespace.
pub const RHYTHM_NS: &[u8] = rhythm_records::RHYTHM_NS;

// A valid clock reading used only to obtain the typed declarations of ctx's own unit containers,
// whose field and move lines alone the migrated records are emitted against.
const DECL_REF_CLOCK: &[u8] = b"2000-01-01T00:00:00.000000Z";

/// One unit's kept original text tally: the non-empty original lines and the records carrying them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OriginalTally {
    pub pieces: u64,
    pub records: u64,
}

/// Counts of old content kept as original text on migrated records and declarations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OriginalCounts {
    pub pieces: u64,
    pub records: u64,
    pub by_unit: BTreeMap<Vec<u8>, OriginalTally>,
    pub by_kind: BTreeMap<Vec<u8>, u64>,
    pub store_declaration_lines: u64,
    pub store_retired_ids: u64,
}

impl OriginalCounts {
    /// Add another conversion's kept original text counts into this one.
    pub fn add(&mut self, other: &OriginalCounts) {
        self.pieces = self.pieces.saturating_add(other.pieces);
        self.records = self.records.saturating_add(other.records);
        for (unit, tally) in &other.by_unit {
            let t = self.by_unit.entry(unit.clone()).or_default();
            t.pieces = t.pieces.saturating_add(tally.pieces);
            t.records = t.records.saturating_add(tally.records);
        }
        add_map(&mut self.by_kind, &other.by_kind);
        self.store_declaration_lines = self
            .store_declaration_lines
            .saturating_add(other.store_declaration_lines);
        self.store_retired_ids = self
            .store_retired_ids
            .saturating_add(other.store_retired_ids);
    }
}

/// Counts of converted old shapes, in the shapes of the step-one census.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub records: u64,
    pub units: u64,
    pub units_active: u64,
    pub units_closed: u64,
    pub tasks: u64,
    pub tasks_todo: u64,
    pub tasks_in_progress: u64,
    pub tasks_done: u64,
    pub scopes_concluded: u64,
    pub scopes_dropped: u64,
    pub findings: u64,
    pub supersedes_links: u64,
    pub entries: u64,
    pub entries_live: u64,
    pub entries_closed: u64,
    pub period_markers_unit_journal: u64,
    pub period_markers_lane_journal: u64,
    pub lanes: u64,
    pub lane_recipes: u64,
    pub lane_journals: u64,
    pub lane_reports: u64,
    pub lane_entries: u64,
    pub lane_entries_live: u64,
    pub lane_entries_closed: u64,
    pub lane_anchors: u64,
    pub anchor_text_unit: u64,
    pub anchor_text_lane: u64,
    pub anchor_blocks_lane: u64,
    pub store_declarations: u64,
    pub store_declarations_by_name: BTreeMap<Vec<u8>, u64>,
    pub store_records: u64,
    pub store_records_by_container: BTreeMap<Vec<u8>, u64>,
    pub details: u64,
    pub ideas: u64,
    pub ideas_by_status: BTreeMap<Vec<u8>, u64>,
    pub rhythm_files_total: u64,
    pub rhythm_files_converted: u64,
    pub rhythm_files_no_rhythm: u64,
    pub original: OriginalCounts,
    pub unit_declarations: u64,
    pub rhythm_declarations: u64,
    pub idea_declarations: u64,
    pub stamps_carried: u64,
    pub stamps_failed: u64,
}

impl Counts {
    /// Add another conversion's counts into this one.
    pub fn add(&mut self, other: &Counts) {
        self.records = self.records.saturating_add(other.records);
        self.units = self.units.saturating_add(other.units);
        self.units_active = self.units_active.saturating_add(other.units_active);
        self.units_closed = self.units_closed.saturating_add(other.units_closed);
        self.tasks = self.tasks.saturating_add(other.tasks);
        self.tasks_todo = self.tasks_todo.saturating_add(other.tasks_todo);
        self.tasks_in_progress = self
            .tasks_in_progress
            .saturating_add(other.tasks_in_progress);
        self.tasks_done = self.tasks_done.saturating_add(other.tasks_done);
        self.scopes_concluded = self.scopes_concluded.saturating_add(other.scopes_concluded);
        self.scopes_dropped = self.scopes_dropped.saturating_add(other.scopes_dropped);
        self.findings = self.findings.saturating_add(other.findings);
        self.supersedes_links = self.supersedes_links.saturating_add(other.supersedes_links);
        self.entries = self.entries.saturating_add(other.entries);
        self.entries_live = self.entries_live.saturating_add(other.entries_live);
        self.entries_closed = self.entries_closed.saturating_add(other.entries_closed);
        self.period_markers_unit_journal = self
            .period_markers_unit_journal
            .saturating_add(other.period_markers_unit_journal);
        self.period_markers_lane_journal = self
            .period_markers_lane_journal
            .saturating_add(other.period_markers_lane_journal);
        self.lanes = self.lanes.saturating_add(other.lanes);
        self.lane_recipes = self.lane_recipes.saturating_add(other.lane_recipes);
        self.lane_journals = self.lane_journals.saturating_add(other.lane_journals);
        self.lane_reports = self.lane_reports.saturating_add(other.lane_reports);
        self.lane_entries = self.lane_entries.saturating_add(other.lane_entries);
        self.lane_entries_live = self
            .lane_entries_live
            .saturating_add(other.lane_entries_live);
        self.lane_entries_closed = self
            .lane_entries_closed
            .saturating_add(other.lane_entries_closed);
        self.lane_anchors = self.lane_anchors.saturating_add(other.lane_anchors);
        self.anchor_text_unit = self.anchor_text_unit.saturating_add(other.anchor_text_unit);
        self.anchor_text_lane = self.anchor_text_lane.saturating_add(other.anchor_text_lane);
        self.anchor_blocks_lane = self
            .anchor_blocks_lane
            .saturating_add(other.anchor_blocks_lane);
        self.store_declarations = self
            .store_declarations
            .saturating_add(other.store_declarations);
        add_map(
            &mut self.store_declarations_by_name,
            &other.store_declarations_by_name,
        );
        self.store_records = self.store_records.saturating_add(other.store_records);
        add_map(
            &mut self.store_records_by_container,
            &other.store_records_by_container,
        );
        self.details = self.details.saturating_add(other.details);
        self.ideas = self.ideas.saturating_add(other.ideas);
        add_map(&mut self.ideas_by_status, &other.ideas_by_status);
        self.rhythm_files_total = self
            .rhythm_files_total
            .saturating_add(other.rhythm_files_total);
        self.rhythm_files_converted = self
            .rhythm_files_converted
            .saturating_add(other.rhythm_files_converted);
        self.rhythm_files_no_rhythm = self
            .rhythm_files_no_rhythm
            .saturating_add(other.rhythm_files_no_rhythm);
        self.original.add(&other.original);
        self.unit_declarations = self
            .unit_declarations
            .saturating_add(other.unit_declarations);
        self.rhythm_declarations = self
            .rhythm_declarations
            .saturating_add(other.rhythm_declarations);
        self.idea_declarations = self
            .idea_declarations
            .saturating_add(other.idea_declarations);
        self.stamps_carried = self.stamps_carried.saturating_add(other.stamps_carried);
        self.stamps_failed = self.stamps_failed.saturating_add(other.stamps_failed);
    }

    /// The period markers dropped across both journals: the step-one census shape.
    pub fn period_markers(&self) -> u64 {
        self.period_markers_unit_journal
            .saturating_add(self.period_markers_lane_journal)
    }

    /// The live and closed old entries with their lane and unit counts added: the census shape.
    pub fn entries_live_and_closed(&self) -> (u64, u64) {
        (
            self.entries_live.saturating_add(self.lane_entries_live),
            self.entries_closed.saturating_add(self.lane_entries_closed),
        )
    }
}

fn add_map(into: &mut BTreeMap<Vec<u8>, u64>, from: &BTreeMap<Vec<u8>, u64>) {
    for (k, v) in from {
        let n = into.entry(k.clone()).or_insert(0);
        *n = n.saturating_add(*v);
    }
}

/// Counts of dropped old pieces: only the unit's period number and journal period markers, plus
/// rhythm files no record can keep (an unowned extension copy or a duplicate key).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DroppedCounts {
    pub unit_current_anchors: u64,
    pub period_markers_unit_journal: u64,
    pub period_markers_lane_journal: u64,
    pub rhythm_files_unowned: u64,
    pub duplicate_rhythms: u64,
}

impl DroppedCounts {
    /// Add another conversion's dropped counts into this one.
    pub fn add(&mut self, other: &DroppedCounts) {
        self.unit_current_anchors = self
            .unit_current_anchors
            .saturating_add(other.unit_current_anchors);
        self.period_markers_unit_journal = self
            .period_markers_unit_journal
            .saturating_add(other.period_markers_unit_journal);
        self.period_markers_lane_journal = self
            .period_markers_lane_journal
            .saturating_add(other.period_markers_lane_journal);
        self.rhythm_files_unowned = self
            .rhythm_files_unowned
            .saturating_add(other.rhythm_files_unowned);
        self.duplicate_rhythms = self
            .duplicate_rhythms
            .saturating_add(other.duplicate_rhythms);
    }

    /// The sum of every dropped count.
    pub fn total(&self) -> u64 {
        let mut n = 0u64;
        for v in [
            self.unit_current_anchors,
            self.period_markers_unit_journal,
            self.period_markers_lane_journal,
            self.rhythm_files_unowned,
            self.duplicate_rhythms,
        ] {
            n = n.saturating_add(v);
        }
        n
    }
}

/// One renamed record name: the old asked name and the name storage now admits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    pub namespace: Vec<u8>,
    pub unit: Vec<u8>,
    pub kind: Vec<u8>,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
}

/// One conversion warning, named by kind and the record or file it speaks of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarningKind {
    MissingRecipe,
    MissingReceipt,
    UndeclaredContainer,
    UndeclaredField,
    DuplicateRhythm,
    UnownedRhythm,
    UnknownOldField,
    UnknownStatus { word: Vec<u8> },
}

/// One conversion warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub namespace: Vec<u8>,
    pub key: Vec<u8>,
    pub kind: WarningKind,
}

impl Warning {
    /// The printed name of this warning's kind.
    pub fn kind_name(&self) -> &'static [u8] {
        crate::wire::convert_text::warning_kind_name(&self.kind)
    }

    /// This warning's printed line text: kind, namespace, key, and an unknown status word.
    pub fn text(&self) -> Vec<u8> {
        crate::wire::convert_text::warning_text(&self.kind, &self.namespace, &self.key)
    }
}

/// A conversion that cannot finish: a malformed rhythm file fails naming the file, a malformed
/// declaration or record names its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConvertError {
    MalformedRhythmFile { path: Vec<u8> },
    MalformedDeclaration { key: Vec<u8> },
    MalformedRecord { key: Vec<u8> },
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConvertError::MalformedRhythmFile { path } => {
                f.write_str("malformed ")?;
                f.write_str("rhythm ")?;
                f.write_str("file")?;
                f.write_str(": ")?;
                f.write_str(&String::from_utf8_lossy(path))
            }
            ConvertError::MalformedDeclaration { key } | ConvertError::MalformedRecord { key } => {
                f.write_str("malformed ")?;
                f.write_str("record")?;
                f.write_str(": ")?;
                f.write_str(&String::from_utf8_lossy(key))
            }
        }
    }
}

impl std::error::Error for ConvertError {}

/// One converted namespace's records and counts: `records` are `(key, bytes)` within the
/// namespace named here, declarations first and data records sorted by key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Converted {
    pub namespace: Vec<u8>,
    pub records: Vec<(Vec<u8>, Vec<u8>)>,
    pub counts: Counts,
    pub dropped: DroppedCounts,
    pub renames: Vec<Rename>,
    pub warnings: Vec<Warning>,
}

impl Converted {
    fn new(namespace: &[u8]) -> Converted {
        Converted {
            namespace: namespace.to_vec(),
            ..Converted::default()
        }
    }

    fn finish(mut self, records: Vec<(Vec<u8>, Vec<u8>)>) -> Converted {
        self.counts.records = records.len() as u64;
        self.records = records;
        self
    }
}

type KeyBytes = (Vec<u8>, Vec<u8>);

/// One converted record in its own namespace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MigratedRecord {
    pub namespace: Vec<u8>,
    pub key: Vec<u8>,
    pub bytes: Vec<u8>,
}

/// Every namespace's converted records and counts together, for the dry run and the migration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Migrated {
    pub records: Vec<MigratedRecord>,
    pub counts: Counts,
    pub dropped: DroppedCounts,
    pub renames: Vec<Rename>,
    pub warnings: Vec<Warning>,
}

impl Migrated {
    /// Add one namespace conversion's records and counts.
    pub fn merge(&mut self, part: Converted) {
        for (key, bytes) in part.records {
            self.records.push(MigratedRecord {
                namespace: part.namespace.clone(),
                key,
                bytes,
            });
        }
        self.counts.add(&part.counts);
        self.dropped.add(&part.dropped);
        self.renames.extend(part.renames);
        self.warnings.extend(part.warnings);
    }
}

/// The names already taken in each container of a unit when migration starts.
#[derive(Clone, Debug, Default)]
pub struct TakenNames {
    pub units: Vec<Vec<u8>>,
    pub scopes: Vec<Vec<u8>>,
    pub findings: Vec<Vec<u8>>,
    pub entries: Vec<Vec<u8>>,
    pub lanes: Vec<Vec<u8>>,
}

/// One old lane's artifacts as stored today.
#[derive(Clone, Debug, Default)]
pub struct OldLane {
    pub name: Vec<u8>,
    pub recipe: Option<Vec<u8>>,
    pub report: Option<Vec<u8>>,
    pub journal: Option<Vec<u8>>,
}

/// One old unit's artifacts as stored today.
#[derive(Clone, Debug, Default)]
pub struct OldUnit {
    pub state: Vec<u8>,
    pub backlog: Vec<u8>,
    pub knowledge: Vec<u8>,
    pub journal: Vec<u8>,
    pub lanes: Vec<OldLane>,
}

/// One old stored record of a namespace: its key and its bytes.
#[derive(Clone, Debug, Default)]
pub struct OldArtifact {
    pub key: Vec<u8>,
    pub bytes: Vec<u8>,
}

/// Who owns one old rhythm file: the workspace, a named extension, or nobody known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmOwner {
    Workspace,
    Extension(Vec<u8>),
    Unowned,
}

/// One old rhythm file: its workspace-relative path, its text, and its resolved owner.
#[derive(Clone, Debug)]
pub struct OldRhythmFile {
    pub path: Vec<u8>,
    pub text: Vec<u8>,
    pub owner: RhythmOwner,
}

/// Every old artifact of one workspace handed to the conversion core.
#[derive(Clone, Debug, Default)]
pub struct WorkspaceInput {
    pub now: Vec<u8>,
    pub units: Vec<(Vec<u8>, OldUnit)>,
    pub store_declarations: Vec<OldArtifact>,
    pub store_records: Vec<OldArtifact>,
    pub ideas: Vec<OldArtifact>,
    pub ideas_present: bool,
    pub rhythms: Vec<OldRhythmFile>,
    pub taken: TakenNames,
}

/// Per-unit renamed child names, keyed by the old asked name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChildRenames {
    pub scopes: BTreeMap<Vec<u8>, Vec<u8>>,
    pub findings: BTreeMap<Vec<u8>, Vec<u8>>,
    pub entries: BTreeMap<Vec<u8>, Vec<u8>>,
    pub lanes: BTreeMap<Vec<u8>, Vec<u8>>,
    pub journals: BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, Vec<u8>>>,
}

/// The rename map old addresses resolve through: old unit names to new, and per unit the child
/// names renamed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RenameMap {
    pub unit_names: BTreeMap<Vec<u8>, Vec<u8>>,
    pub unit_children: BTreeMap<Vec<u8>, ChildRenames>,
}

fn text(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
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

fn field_line(name: &[u8], spec: &[&[u8]]) -> Vec<u8> {
    let mut out = name.to_vec();
    out.extend_from_slice(b": ");
    out.extend_from_slice(&words(spec));
    out
}

fn spec_line(spec: &[&[u8]]) -> Vec<u8> {
    words(spec)
}

fn trim_ascii(v: &[u8]) -> &[u8] {
    let a = v
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(v.len());
    let b = v
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map(|i| i.saturating_add(1))
        .unwrap_or(a);
    v.get(a..b).unwrap_or(&[])
}

fn unquote(v: &[u8]) -> Vec<u8> {
    let t = trim_ascii(v);
    if t.len() >= 2 && t.first() == Some(&b'"') && t.last() == Some(&b'"') {
        t.get(1..t.len() - 1).unwrap_or(&[]).to_vec()
    } else {
        t.to_vec()
    }
}

fn old_thread(item: &Item) -> Option<Vec<u8>> {
    let raw = item.thread.as_deref()?;
    let t = trim_ascii(raw);
    if t.is_empty() || t == b"none" {
        None
    } else {
        Some(t.to_vec())
    }
}

fn date_from_slug(slug: &[u8]) -> Vec<u8> {
    let Some(head) = slug.get(..10) else {
        return Vec::new();
    };
    let shape = head.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        _ => c.is_ascii_digit(),
    });
    if shape {
        head.to_vec()
    } else {
        Vec::new()
    }
}

fn timestamp_now_fields(now: &[u8]) -> Vec<Field> {
    vec![
        Field::line(b"_born", vec![now.to_vec()]),
        Field::line(b"_changed", vec![now.to_vec()]),
        Field::line(b"_change", vec![b"not_said".to_vec()]),
        Field::line(b"_version", vec![b"1".to_vec()]),
    ]
}

fn migrated_bytes(
    record_name: &[u8],
    decl: &Decl,
    fields: Vec<Field>,
) -> Result<Vec<u8>, ConvertError> {
    let rec = Record { fields };
    match plan_migrated(record_name, decl, &rec) {
        Outcome::Planned(plan) => {
            for a in plan.actions {
                if let Write::PutIf { value, .. } = a {
                    return Ok(value);
                }
            }
            Err(ConvertError::MalformedRecord {
                key: record_name.to_vec(),
            })
        }
        Outcome::Refused(_) | Outcome::Lacked(_) => Err(ConvertError::MalformedRecord {
            key: record_name.to_vec(),
        }),
    }
}

fn unit_decl(now: &[u8]) -> Result<Decl, ConvertError> {
    declarations::unit_declaration(now)
        .decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/unit".to_vec(),
        })
}

fn scope_decl() -> Result<Decl, ConvertError> {
    declarations::scope_declaration(DECL_REF_CLOCK)
        .decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/unit/scope".to_vec(),
        })
}

fn finding_decl() -> Result<Decl, ConvertError> {
    declarations::finding_declaration(DECL_REF_CLOCK)
        .decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/unit/finding".to_vec(),
        })
}

fn entry_decl() -> Result<Decl, ConvertError> {
    declarations::entry_declaration(DECL_REF_CLOCK)
        .decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/unit/entry".to_vec(),
        })
}

fn lane_decl() -> Result<Decl, ConvertError> {
    declarations::lane_declaration(DECL_REF_CLOCK)
        .decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/unit/lane".to_vec(),
        })
}

fn journal_decl() -> Result<Decl, ConvertError> {
    declarations::journal_declaration(DECL_REF_CLOCK)
        .decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/unit/lane/journal".to_vec(),
        })
}

fn opt_line(name: &[u8], value: Option<Vec<u8>>) -> Option<Field> {
    value
        .filter(|v| !v.is_empty())
        .map(|v| Field::line(name, vec![v]))
}

fn push_opt(fields: &mut Vec<Field>, f: Option<Field>) {
    if let Some(x) = f {
        fields.push(x);
    }
}

fn push_list(fields: &mut Vec<Field>, name: &[u8], values: &[Vec<u8>]) {
    if !values.is_empty() {
        fields.push(Field::line(name, values.to_vec()));
    }
}

/// Render one old field as original text lines: `LABEL: value` for a one-line field, or the
/// block head `LABEL ::` followed by its body lines indented two spaces.
fn push_original_field(out: &mut Vec<Vec<u8>>, label: &[u8], value: &[u8]) {
    if value.contains(&b'\n') {
        let mut head = label.to_vec();
        head.extend_from_slice(b" ::");
        out.push(head);
        for line in value.split(|&c| c == b'\n') {
            let mut body = b"  ".to_vec();
            body.extend_from_slice(line);
            out.push(body);
        }
    } else {
        let mut line = label.to_vec();
        line.extend_from_slice(b": ");
        line.extend_from_slice(value);
        out.push(line);
    }
}

/// Append an old multi-line text (a preamble or a whole odd item) as original text lines, keeping
/// internal blank lines and dropping leading and trailing blank lines.
fn push_original_text(out: &mut Vec<Vec<u8>>, text: &[u8]) {
    let lines: Vec<Vec<u8>> = text
        .split(|&c| c == b'\n')
        .map(|l| {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            let end = l
                .iter()
                .rposition(|c| !c.is_ascii_whitespace())
                .map(|i| i.saturating_add(1))
                .unwrap_or(0);
            l.get(..end).unwrap_or(&[]).to_vec()
        })
        .collect();
    let first = lines
        .iter()
        .position(|l| !l.is_empty())
        .unwrap_or(lines.len());
    let last = lines
        .iter()
        .rposition(|l| !l.is_empty())
        .map(|i| i.saturating_add(1))
        .unwrap_or(first);
    out.extend_from_slice(lines.get(first..last).unwrap_or(&[]));
}

/// Emit one record's `original` block field from its kept old lines and tally the non-empty lines
/// kept for the record's unit and kind. Returns `None` when no lines were kept.
fn original_field(
    mut lines: Vec<Vec<u8>>,
    counts: &mut Counts,
    unit: &[u8],
    kind: &[u8],
) -> Option<Field> {
    let first = lines
        .iter()
        .position(|l| !trim_ascii(l).is_empty())
        .unwrap_or(lines.len());
    let last = lines
        .iter()
        .rposition(|l| !trim_ascii(l).is_empty())
        .map(|i| i.saturating_add(1))
        .unwrap_or(first);
    lines = lines.get(first..last).unwrap_or(&[]).to_vec();
    if lines.is_empty() {
        return None;
    }
    let pieces = lines.iter().filter(|l| !trim_ascii(l).is_empty()).count() as u64;
    if !unit.is_empty() {
        let tally = counts.original.by_unit.entry(unit.to_vec()).or_default();
        tally.pieces = tally.pieces.saturating_add(pieces);
        tally.records = tally.records.saturating_add(1);
    }
    counts.original.pieces = counts.original.pieces.saturating_add(pieces);
    counts.original.records = counts.original.records.saturating_add(1);
    let by_kind = counts.original.by_kind.entry(kind.to_vec()).or_insert(0);
    *by_kind = by_kind.saturating_add(pieces);
    let body = lines.join(&b'\n');
    Some(Field::block(b"original", body))
}

/// The old state lines that fit no declared field: its unknown fields and lines plus every
/// `next_action` line as written.
fn state_original_lines(state: &State, state_art: &Art) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for (k, v) in &state.extra_fields {
        if matches!(k.as_slice(), b"title" | b"outcome" | b"part_of") {
            continue;
        }
        push_original_field(&mut out, k, v);
    }
    for line in &state.extra_lines {
        if !trim_ascii(line).is_empty() {
            out.push(line.clone());
        }
    }
    let mut at_next = false;
    for l in &state_art.lines {
        let body = l.body.as_slice();
        if body.starts_with(b"next_action:") {
            out.push(body.to_vec());
            at_next = true;
            continue;
        }
        if at_next && body.first().is_some_and(|&c| c == b' ' || c == b'\t') {
            out.push(body.to_vec());
            continue;
        }
        at_next = false;
    }
    out
}

/// The old preamble of one block artifact as original text lines.
fn artifact_preamble_lines(art: &Art) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    if let Some(p) = &art.preamble {
        push_original_text(&mut out, p);
    }
    out
}

/// One opaque item's full old text: its head line and every line after it.
fn opaque_item_text(it: &Item) -> Vec<u8> {
    let mut text: Vec<u8> = it.head.clone();
    for l in &it.extra_lines {
        text.push(b'\n');
        text.extend_from_slice(l);
    }
    text
}

/// One opaque item's full old text as original text lines.
fn opaque_item_lines(it: &Item) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    push_original_text(&mut out, &opaque_item_text(it));
    out
}

/// The old preamble and opaque items of one block artifact as original text lines.
fn artifact_original_lines(art: &Art) -> Vec<Vec<u8>> {
    let mut out = artifact_preamble_lines(art);
    for it in &art.items {
        if it.kind() != Kind::Opaque {
            continue;
        }
        out.extend(opaque_item_lines(it));
    }
    out
}

/// The rename map's old address normalization: task addresses become scope addresses, renamed
/// child names resolve to their new names, and the store's old declaration address resolves to
/// its `_decl` key.
pub fn normalize_old_address(addr: &[u8], map: &RenameMap) -> Vec<u8> {
    if let Some(rest) = addr.strip_prefix(b"store#containers/") {
        let mut out = b"store#_decl/".to_vec();
        out.extend_from_slice(rest);
        return out;
    }
    let Some(path) = addr.strip_prefix(b"unit#") else {
        return addr.to_vec();
    };
    let (old_unit, tail) = match path.iter().position(|&c| c == b'/') {
        Some(at) => (path.get(..at).unwrap_or(&[]), path.get(at..).unwrap_or(&[])),
        None => (path, &b""[..]),
    };
    let new_unit = map
        .unit_names
        .get(old_unit)
        .cloned()
        .unwrap_or_else(|| old_unit.to_vec());
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&new_unit);
    let Some(tail) = tail.strip_prefix(b"/") else {
        return out;
    };
    let children = map.unit_children.get(old_unit);
    let (kind, rest) = match tail.iter().position(|&c| c == b'/') {
        Some(at) => (
            tail.get(..at).unwrap_or(&[]),
            tail.get(at.saturating_add(1)..).unwrap_or(&[]),
        ),
        None => (tail, &b""[..]),
    };
    let map_name = |table: Option<&BTreeMap<Vec<u8>, Vec<u8>>>, name: &[u8]| -> Vec<u8> {
        table
            .and_then(|t| t.get(name))
            .cloned()
            .unwrap_or_else(|| name.to_vec())
    };
    match kind {
        b"task" | b"scope" => {
            let name = map_name(children.map(|c| &c.scopes), rest);
            out.extend_from_slice(b"/scope/");
            out.extend_from_slice(&name);
        }
        b"finding" => {
            let name = map_name(children.map(|c| &c.findings), rest);
            out.extend_from_slice(b"/finding/");
            out.extend_from_slice(&name);
        }
        b"entry" => {
            let name = map_name(children.map(|c| &c.entries), rest);
            out.extend_from_slice(b"/entry/");
            out.extend_from_slice(&name);
        }
        b"lane" => {
            let (lane_old, lane_rest) = match rest.iter().position(|&c| c == b'/') {
                Some(at) => (rest.get(..at).unwrap_or(&[]), rest.get(at..).unwrap_or(&[])),
                None => (rest, &b""[..]),
            };
            let lane_new = map_name(children.map(|c| &c.lanes), lane_old);
            out.extend_from_slice(b"/lane/");
            out.extend_from_slice(&lane_new);
            if let Some(j) = lane_rest.strip_prefix(b"/journal/") {
                let jnew = children
                    .and_then(|c| c.journals.get(lane_old))
                    .and_then(|t| t.get(j))
                    .cloned()
                    .unwrap_or_else(|| j.to_vec());
                out.extend_from_slice(b"/journal/");
                out.extend_from_slice(&jnew);
            } else if lane_rest == b"/recipe" || lane_rest.starts_with(b"/recipe/") {
                out.extend_from_slice(b"/brief");
            } else {
                out.extend_from_slice(lane_rest);
            }
        }
        _ => {
            out.push(b'/');
            out.extend_from_slice(kind);
            if !rest.is_empty() {
                out.push(b'/');
                out.extend_from_slice(rest);
            }
        }
    }
    out
}

/// Assign the new unit names across every old unit name given, in order, against taken names.
pub fn assign_unit_names(units: &[Vec<u8>], taken: &[Vec<u8>]) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let mut taken_now = taken.to_vec();
    let mut map = BTreeMap::new();
    for u in units {
        let new = rename_name(u, &taken_now);
        taken_now.push(new.clone());
        map.insert(u.clone(), new);
    }
    map
}

// ---------------------------------------------------------------- unit declarations

/// The eight unit module container declarations of ctx's own unit module (`_decl/unit` and its
/// children), each carrying `remove: "never"` and born at the migration clock reading now.
pub fn convert_unit_declarations(now: &[u8]) -> Converted {
    let mut records = Vec::new();
    for d in declarations::unit_declarations(now) {
        if let Ok(key) = d.key() {
            records.push((key, d.emit()));
        }
    }
    let mut out = Converted::new(UNIT_NS);
    out.counts.unit_declarations = records.len() as u64;
    out.finish(records)
}

// ---------------------------------------------------------------- unit conversion

struct Assignments {
    new_unit: Vec<u8>,
    scopes: BTreeMap<Vec<u8>, Vec<u8>>,
    scope_order: Vec<Vec<u8>>,
    findings: BTreeMap<Vec<u8>, Vec<u8>>,
    finding_order: Vec<Vec<u8>>,
    entries: BTreeMap<Vec<u8>, Vec<u8>>,
    entry_order: Vec<Vec<u8>>,
    lanes: BTreeMap<Vec<u8>, Vec<u8>>,
    lane_order: Vec<Vec<u8>>,
    journals: BTreeMap<Vec<u8>, Vec<Vec<u8>>>,
}

fn assign_child(
    old: &[u8],
    unit: &[u8],
    taken: &mut Vec<Vec<u8>>,
    renames: &mut Vec<Rename>,
    kind: &[u8],
    map: &mut BTreeMap<Vec<u8>, Vec<u8>>,
) -> Vec<u8> {
    let new = rename_name(old, taken);
    taken.push(new.clone());
    if new != old {
        renames.push(Rename {
            namespace: UNIT_NS.to_vec(),
            unit: unit.to_vec(),
            kind: kind.to_vec(),
            old: old.to_vec(),
            new: new.clone(),
        });
    }
    map.entry(old.to_vec()).or_insert_with(|| new.clone());
    new
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn build_assignments(
    unit: &[u8],
    old: &OldUnit,
    backlog: &Art,
    knowledge: &Art,
    journal: &Art,
    taken: &TakenNames,
    unit_names: &BTreeMap<Vec<u8>, Vec<u8>>,
    renames: &mut Vec<Rename>,
) -> Assignments {
    let new_unit = match unit_names.get(unit) {
        Some(n) => n.clone(),
        None => rename_name(unit, &taken.units),
    };
    if new_unit != unit {
        renames.push(Rename {
            namespace: UNIT_NS.to_vec(),
            unit: unit.to_vec(),
            kind: b"unit".to_vec(),
            old: unit.to_vec(),
            new: new_unit.clone(),
        });
    }
    let mut t_scopes = taken.scopes.clone();
    let mut scopes = BTreeMap::new();
    let mut scope_order = Vec::new();
    for it in &backlog.items {
        if it.kind() != Kind::Task {
            continue;
        }
        let old_name = it.slug().to_vec();
        let new_name = assign_child(
            &old_name,
            unit,
            &mut t_scopes,
            renames,
            b"scope",
            &mut scopes,
        );
        scope_order.push(new_name);
    }
    let mut t_findings = taken.findings.clone();
    let mut findings = BTreeMap::new();
    let mut finding_order = Vec::new();
    for it in &knowledge.items {
        if it.kind() != Kind::Finding {
            continue;
        }
        let old_name = it.name().to_vec();
        let new_name = assign_child(
            &old_name,
            unit,
            &mut t_findings,
            renames,
            b"finding",
            &mut findings,
        );
        finding_order.push(new_name);
    }
    let mut t_entries = taken.entries.clone();
    let mut entries = BTreeMap::new();
    let mut entry_order = Vec::new();
    for it in &journal.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        let old_name = it.slug().to_vec();
        let new_name = assign_child(
            &old_name,
            unit,
            &mut t_entries,
            renames,
            b"entry",
            &mut entries,
        );
        entry_order.push(new_name);
    }
    let mut t_lanes = taken.lanes.clone();
    let mut lanes = BTreeMap::new();
    let mut lane_order = Vec::new();
    for lane in &old.lanes {
        let old_name = lane.name.clone();
        let new_name = assign_child(&old_name, unit, &mut t_lanes, renames, b"lane", &mut lanes);
        lane_order.push(new_name);
    }
    let mut journals = BTreeMap::new();
    for lane in &old.lanes {
        let Some(bytes) = lane.journal.as_deref() else {
            continue;
        };
        let art = Art::value(true, bytes, Some(BlockKind::LaneJournal));
        let mut t_journal: Vec<Vec<u8>> = Vec::new();
        let mut order = Vec::new();
        for it in &art.items {
            if it.kind() != Kind::Entry {
                continue;
            }
            let old_slug = it.slug().to_vec();
            let new_slug = rename_name(&old_slug, &t_journal);
            t_journal.push(new_slug.clone());
            if new_slug != old_slug {
                renames.push(Rename {
                    namespace: UNIT_NS.to_vec(),
                    unit: unit.to_vec(),
                    kind: b"journal".to_vec(),
                    old: old_slug,
                    new: new_slug.clone(),
                });
            }
            order.push(new_slug);
        }
        journals.insert(lane.name.clone(), order);
    }
    Assignments {
        new_unit,
        scopes,
        scope_order,
        findings,
        finding_order,
        entries,
        entry_order,
        lanes,
        lane_order,
        journals,
    }
}

fn parse_mark(mark: &[u8]) -> Option<RhythmStamp> {
    let t = trim_ascii(mark);
    let mut parts = t
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|p| !p.is_empty());
    let name = parts.next()?.to_vec();
    let step_raw = parts.next()?;
    let gate = parts.next()?.to_vec();
    if parts.next().is_some() {
        return None;
    }
    if !rhythm_records::name_ok(&name) || !rhythm_records::gate_ok(&gate) {
        return None;
    }
    let step_text = std::str::from_utf8(step_raw).ok()?;
    if step_text.is_empty() || !step_text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let step = step_text.parse::<u64>().ok()?;
    if step == 0 {
        return None;
    }
    Some(RhythmStamp { name, step, gate })
}

fn last_rhythm_mark(journal: &Art) -> Option<Vec<u8>> {
    let mut last = None;
    for it in &journal.items {
        if it.kind() == Kind::Entry {
            if let Some(r) = &it.rhythm {
                last = Some(r.clone());
            }
        }
    }
    last
}

/// Whether an old `@anchor` line carries more than its period's number and date (legacy boot
/// prose or trailing text), as opposed to a bare marker line.
fn anchor_carries_text(it: &Item) -> bool {
    it.cont.is_some() || it.att.is_some() || it.head_text.is_some()
}

/// One old task's completion receipt found in the old journal: done evidence or dropped reason.
enum Receipt {
    Done(Vec<u8>),
    Dropped(Vec<u8>),
}

fn parenthetical(v: &[u8]) -> Vec<u8> {
    if let Some(p) = v.iter().position(|&c| c == b'(') {
        if let Some(q) = v.iter().rposition(|&c| c == b')') {
            if q > p {
                return v.get(p.saturating_add(1)..q).unwrap_or(&[]).to_vec();
            }
        }
        return v.get(p.saturating_add(1)..).unwrap_or(&[]).to_vec();
    }
    trim_ascii(v).to_vec()
}

fn receipts(journal: &Art) -> BTreeMap<Vec<u8>, Receipt> {
    let mut out = BTreeMap::new();
    for it in &journal.items {
        if it.kind() != Kind::Entry {
            continue;
        }
        let Some(what) = it.what.as_deref() else {
            continue;
        };
        let t = trim_ascii(what);
        let Some(rest) = t.strip_prefix(b"backlog/") else {
            continue;
        };
        let Some(colon) = rest.iter().position(|&c| c == b':') else {
            continue;
        };
        let slug = rest.get(..colon).unwrap_or(&[]);
        let body = trim_ascii(rest.get(colon.saturating_add(1)..).unwrap_or(&[]));
        if let Some(after) = body.strip_prefix(b"DONE") {
            if after.is_empty() || after.first() == Some(&b' ') || after.first() == Some(&b'(') {
                out.insert(slug.to_vec(), Receipt::Done(parenthetical(after)));
                continue;
            }
        }
        if let Some(after) = body.strip_prefix(b"DROPPED") {
            if after.is_empty() || after.first() == Some(&b' ') || after.first() == Some(&b'(') {
                out.insert(slug.to_vec(), Receipt::Dropped(parenthetical(after)));
            }
        }
    }
    out
}

/// One old entry's stored closer values, exactly as written (no pointed name rewritten).
fn closer_values(art: &Art, item: &Item, label: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut found = false;
    let start = item.head_line.saturating_add(1);
    for n in start..=item.end_line {
        if let Some(line) = art
            .lines
            .get(n.saturating_sub(1))
            .map(|l| l.body.as_slice())
        {
            let mut prefix = b"  ".to_vec();
            prefix.extend_from_slice(label);
            prefix.extend_from_slice(b": ");
            if let Some(rest) = line.strip_prefix(prefix.as_slice()) {
                found = true;
                out.push(rest.to_vec());
            }
        }
    }
    if !found {
        for c in &item.closers {
            if c.kind == label {
                let mut raw = c.targets.join(&b' ');
                if let Some(xt) = c.xt.as_deref().filter(|x| !x.is_empty()) {
                    if !raw.is_empty() {
                        raw.push(b' ');
                    }
                    raw.extend_from_slice(xt);
                }
                if let Some(v) = &c.verdict {
                    raw.extend_from_slice(b" (");
                    raw.extend_from_slice(v);
                    raw.extend_from_slice(b": ");
                    raw.extend_from_slice(c.reason.as_deref().unwrap_or_default());
                    raw.push(b')');
                } else if let Some(r) = &c.reason {
                    raw.extend_from_slice(b" (");
                    raw.extend_from_slice(r);
                    raw.push(b')');
                }
                out.push(raw);
            }
        }
    }
    out
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn convert_unit_record(
    unit: &[u8],
    new_unit: &[u8],
    state: &State,
    journal: &Art,
    mut unit_original: Vec<Vec<u8>>,
    dropped: &mut DroppedCounts,
    counts: &mut Counts,
    map: &RenameMap,
    warnings: &mut Vec<Warning>,
) -> Result<(Vec<u8>, Vec<u8>), ConvertError> {
    counts.units = counts.units.saturating_add(1);
    if state.active() {
        counts.units_active = counts.units_active.saturating_add(1);
    } else {
        counts.units_closed = counts.units_closed.saturating_add(1);
    }
    if state.has_anchor_line || !state.anchor.is_empty() {
        dropped.unit_current_anchors = dropped.unit_current_anchors.saturating_add(1);
    }
    let status_word = trim_ascii(&state.status).to_vec();
    if !status_word.is_empty() && status_word != b"ACTIVE" && status_word != b"CLOSED" {
        push_original_field(&mut unit_original, b"status", &status_word);
        warnings.push(Warning {
            namespace: UNIT_NS.to_vec(),
            key: unit.to_vec(),
            kind: WarningKind::UnknownStatus { word: status_word },
        });
    }
    let mut fields: Vec<Field> = Vec::new();
    let mut title: Option<Vec<u8>> = None;
    let mut outcome: Option<Vec<u8>> = None;
    let mut part_of: Option<Vec<u8>> = None;
    for (k, v) in &state.extra_fields {
        match k.as_slice() {
            b"title" => title = Some(unquote(v)),
            b"outcome" => outcome = Some(unquote(v)),
            b"part_of" => {
                let raw = unquote(v);
                part_of = Some(if raw.starts_with(b"unit#") {
                    normalize_old_address(&raw, map)
                } else {
                    raw
                });
            }
            _ => {}
        }
    }
    let title = title
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| unit.to_vec());
    fields.push(Field::line(b"title", vec![title]));
    fields.push(Field::line(b"objective", vec![state.objective.clone()]));
    fields.push(Field::line(
        b"status",
        vec![if state.active() {
            b"active".to_vec()
        } else {
            b"closed".to_vec()
        }],
    ));
    push_opt(&mut fields, opt_line(b"outcome", outcome));
    push_opt(&mut fields, opt_line(b"part_of", part_of));
    push_list(&mut fields, b"repos", &state.repos);
    if let Some(rs) = &state.ref_sessions {
        let mut ref_units = Vec::new();
        for r in rs {
            let mapped = if r.starts_with(b"unit#") {
                normalize_old_address(r, map)
            } else {
                let new = map.unit_names.get(r).cloned().unwrap_or_else(|| r.clone());
                let mut addr = b"unit#".to_vec();
                addr.extend_from_slice(&new);
                addr
            };
            ref_units.push(mapped);
        }
        push_list(&mut fields, b"ref_units", &ref_units);
    }
    if let Some(mark) = last_rhythm_mark(journal) {
        match parse_mark(&mark) {
            Some(stamp) => {
                fields.push(Field::block(b"rhythm_stamp", emit_stamp(&stamp)));
                counts.stamps_carried = counts.stamps_carried.saturating_add(1);
            }
            None => {
                counts.stamps_failed = counts.stamps_failed.saturating_add(1);
            }
        }
    }
    if let Some(f) = original_field(unit_original, counts, new_unit, b"unit") {
        fields.push(f);
    }
    let decl = unit_decl(DECL_REF_CLOCK)?;
    let bytes = migrated_bytes(new_unit, &decl, fields)?;
    Ok((new_unit.to_vec(), bytes))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn convert_task(
    new_unit: &[u8],
    item: &Item,
    new_name: &[u8],
    receipts_map: &BTreeMap<Vec<u8>, Receipt>,
    _map: &RenameMap,
    _dropped: &mut DroppedCounts,
    counts: &mut Counts,
    warnings: &mut Vec<Warning>,
) -> Result<(Vec<u8>, Vec<u8>), ConvertError> {
    counts.tasks = counts.tasks.saturating_add(1);
    let status = item.status();
    match status {
        b"IN_PROGRESS" => counts.tasks_in_progress = counts.tasks_in_progress.saturating_add(1),
        b"DONE" => counts.tasks_done = counts.tasks_done.saturating_add(1),
        _ => counts.tasks_todo = counts.tasks_todo.saturating_add(1),
    }
    let mut fields: Vec<Field> = Vec::new();
    let mut title = item
        .head_text
        .as_deref()
        .filter(|t| !t.is_empty())
        .map(<[u8]>::to_vec);
    let mut original: Vec<Vec<u8>> = Vec::new();
    if !matches!(status, b"TODO" | b"IN_PROGRESS" | b"DONE" | b"DROPPED") {
        push_original_field(&mut original, b"STATUS", status);
        warnings.push(Warning {
            namespace: UNIT_NS.to_vec(),
            key: item.slug().to_vec(),
            kind: WarningKind::UnknownStatus {
                word: status.to_vec(),
            },
        });
    }
    for (k, v) in &item.extra_fields {
        if k.eq_ignore_ascii_case(b"TITLE") {
            title = Some(unquote(v));
        } else {
            push_original_field(&mut original, k, v);
        }
    }
    for line in &item.extra_lines {
        if !trim_ascii(line).is_empty() {
            original.push(line.clone());
        }
    }
    let title = title.unwrap_or_else(|| item.slug().to_vec());
    fields.push(Field::line(b"title", vec![title]));
    fields.push(Field::line(
        b"objective",
        vec![item.objective.clone().unwrap_or_default()],
    ));
    push_opt(&mut fields, opt_line(b"criteria", item.crit.clone()));
    let receipt = receipts_map.get(item.slug());
    let mut scope_status: &[u8] = b"waiting";
    let mut outcome: Option<Vec<u8>> = None;
    let mut dropped_why: Option<Vec<u8>> = None;
    match status {
        b"IN_PROGRESS" => scope_status = b"in_hand",
        b"DONE" => match receipt {
            Some(Receipt::Dropped(reason)) => {
                scope_status = b"dropped";
                dropped_why = Some(reason.clone());
            }
            Some(Receipt::Done(evidence)) => {
                scope_status = b"concluded";
                outcome = Some(evidence.clone());
            }
            None => {
                scope_status = b"concluded";
                warnings.push(Warning {
                    namespace: UNIT_NS.to_vec(),
                    key: item.slug().to_vec(),
                    kind: WarningKind::MissingReceipt,
                });
            }
        },
        b"DROPPED" => {
            scope_status = b"dropped";
            if let Some(Receipt::Dropped(reason)) = receipt {
                dropped_why = Some(reason.clone());
            }
        }
        _ => {}
    }
    if scope_status == b"concluded" {
        counts.scopes_concluded = counts.scopes_concluded.saturating_add(1);
    } else if scope_status == b"dropped" {
        counts.scopes_dropped = counts.scopes_dropped.saturating_add(1);
    }
    fields.push(Field::line(b"status", vec![scope_status.to_vec()]));
    let mut unit_addr = b"unit#".to_vec();
    unit_addr.extend_from_slice(new_unit);
    fields.push(Field::line(b"part_of", vec![unit_addr]));
    push_opt(&mut fields, opt_line(b"outcome", outcome));
    push_opt(&mut fields, opt_line(b"dropped_why", dropped_why));
    push_opt(&mut fields, opt_line(b"description", item.desc.clone()));
    push_opt(&mut fields, opt_line(b"details", item.det.clone()));
    push_list(&mut fields, b"ref", &item.refs);
    if let Some(f) = original_field(original, counts, new_unit, b"scope") {
        fields.push(f);
    }
    let decl = scope_decl()?;
    let key = crate::unit_records::record_name(&[new_unit, b"scope", new_name]);
    let bytes = migrated_bytes(&key, &decl, fields)?;
    Ok((key, bytes))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn convert_finding(
    unit: &[u8],
    new_unit: &[u8],
    knowledge: &Art,
    item: &Item,
    new_name: &[u8],
    map: &RenameMap,
    _dropped: &mut DroppedCounts,
    counts: &mut Counts,
) -> Result<(Vec<u8>, Vec<u8>), ConvertError> {
    counts.findings = counts.findings.saturating_add(1);
    if item.sup_name.is_some() {
        counts.supersedes_links = counts.supersedes_links.saturating_add(1);
    }
    let mut fields: Vec<Field> = Vec::new();
    let mut reason: Option<Vec<u8>> = None;
    let mut ruled_out: Option<Vec<u8>> = None;
    let mut settled_in: Option<Vec<u8>> = None;
    let mut original: Vec<Vec<u8>> = Vec::new();
    if let Some(t) = item.head_text.as_deref().filter(|t| !t.is_empty()) {
        push_original_field(&mut original, b"head", t);
    }
    for (k, v) in &item.extra_fields {
        let upper: Vec<u8> = k.iter().map(u8::to_ascii_uppercase).collect();
        match upper.as_slice() {
            b"TITLE" => push_original_field(&mut original, k, v),
            b"REASON" => reason = Some(unquote(v)),
            upper if upper == words(&[b"RULED", b"OUT"]).as_slice() || upper == b"RULED_OUT" => {
                ruled_out = Some(unquote(v));
            }
            b"SCOPE" => {
                let raw = unquote(v);
                let t = trim_ascii(&raw);
                if !t.is_empty() && t != b"none" && t != b"unit" {
                    settled_in = Some(t.to_vec());
                }
            }
            _ => push_original_field(&mut original, k, v),
        }
    }
    for line in &item.extra_lines {
        if !trim_ascii(line).is_empty() {
            original.push(line.clone());
        }
    }
    fields.push(Field::line(
        b"statement",
        vec![item.summary.clone().unwrap_or_default()],
    ));
    if let Some(rs) = item.sup_reason.as_deref().filter(|r| !r.is_empty()) {
        if reason.is_none() && item.sup_name.is_some() {
            reason = Some(rs.to_vec());
        }
    }
    push_opt(&mut fields, opt_line(b"reason", reason));
    push_opt(&mut fields, opt_line(b"ruled_out", ruled_out));
    push_opt(&mut fields, opt_line(b"settled_in", settled_in));
    let successor_old = knowledge.successor(item.name());
    let (status, successor) = match successor_old {
        Some(s) => {
            let new_s = map
                .unit_children
                .get(unit)
                .and_then(|c| c.findings.get(s))
                .cloned()
                .unwrap_or_else(|| s.to_vec());
            let mut addr = b"unit#".to_vec();
            addr.extend_from_slice(new_unit);
            addr.extend_from_slice(b"/finding/");
            addr.extend_from_slice(&new_s);
            (b"replaced".to_vec(), Some(addr))
        }
        None => (b"stands".to_vec(), None),
    };
    fields.push(Field::line(b"status", vec![status]));
    push_opt(&mut fields, opt_line(b"successor", successor));
    push_list(&mut fields, b"ref", &item.refs);
    if let Some(f) = original_field(original, counts, new_unit, b"finding") {
        fields.push(f);
    }
    let decl = finding_decl()?;
    let key = crate::unit_records::record_name(&[new_unit, b"finding", new_name]);
    let bytes = migrated_bytes(&key, &decl, fields)?;
    Ok((key, bytes))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn convert_entry(
    new_unit: &[u8],
    journal: &Art,
    item: &Item,
    new_name: &[u8],
    names: &BTreeMap<Vec<u8>, Vec<u8>>,
    _map: &RenameMap,
    _dropped: &mut DroppedCounts,
    counts: &mut Counts,
) -> Result<(Vec<u8>, Vec<u8>), ConvertError> {
    counts.entries = counts.entries.saturating_add(1);
    let mut fields: Vec<Field> = Vec::new();
    fields.push(Field::line(
        b"what",
        vec![item.what.clone().unwrap_or_default()],
    ));
    let date = date_from_slug(item.slug());
    fields.push(Field::line(b"date", vec![date]));
    push_opt(&mut fields, opt_line(b"period", item.anchor.clone()));
    push_opt(&mut fields, opt_line(b"group", item.group.clone()));
    push_opt(&mut fields, opt_line(b"thread", old_thread(item)));
    fields.push(Field::line(
        b"knowledge",
        vec![if item.know {
            b"true".to_vec()
        } else {
            b"false".to_vec()
        }],
    ));
    push_opt(&mut fields, opt_line(b"rhythm", item.rhythm.clone()));
    let closes = closer_values(journal, item, b"CLOSES");
    let supersedes = closer_values(journal, item, b"SUPERSEDES");
    push_list(&mut fields, b"closes", &closes);
    push_list(&mut fields, b"supersedes", &supersedes);
    let closed = item.closed_by != 0;
    if closed {
        counts.entries_closed = counts.entries_closed.saturating_add(1);
        let closer_old = journal
            .items
            .get(item.closed_by.saturating_sub(1))
            .map(|it| it.slug().to_vec())
            .unwrap_or_default();
        let closer_new = names.get(&closer_old).cloned().unwrap_or(closer_old);
        fields.push(Field::line(b"status", vec![b"digested".to_vec()]));
        let left = text(&[b"closed ", b"by ", &closer_new]);
        fields.push(Field::line(b"left_why", vec![left]));
    } else {
        counts.entries_live = counts.entries_live.saturating_add(1);
        fields.push(Field::line(b"status", vec![b"in_front".to_vec()]));
    }
    push_list(&mut fields, b"ref", &item.refs);
    let mut original: Vec<Vec<u8>> = Vec::new();
    if let Some(s) = &item.legacy_status {
        push_original_field(&mut original, b"STATUS", s);
    }
    for (k, v) in &item.extra_fields {
        push_original_field(&mut original, k, v);
    }
    for line in &item.extra_lines {
        if !trim_ascii(line).is_empty() {
            original.push(line.clone());
        }
    }
    if let Some(f) = original_field(original, counts, new_unit, b"entry") {
        fields.push(f);
    }
    let decl = entry_decl()?;
    let key = crate::unit_records::record_name(&[new_unit, b"entry", new_name]);
    let bytes = migrated_bytes(&key, &decl, fields)?;
    Ok((key, bytes))
}

fn strip_number_prefix(line: &[u8]) -> &[u8] {
    let digits = line.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return line;
    }
    let Some(rest) = line.get(digits..) else {
        return line;
    };
    if let Some(after) = rest.strip_prefix(b". ") {
        after
    } else {
        line
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecipeSection {
    Headers,
    Goal,
    Refs,
    Scope,
    Tasks,
    Facts,
    Writes,
    Substrate,
    Boundary,
    Boot,
    Journal,
    Report,
    Unknown,
}

fn recipe_section_of(line: &[u8]) -> Option<RecipeSection> {
    let name = line
        .strip_suffix(b" ::")
        .unwrap_or_else(|| line.split(|&c| c == b' ').next().unwrap_or(line));
    let upper: Vec<u8> = name.iter().map(u8::to_ascii_uppercase).collect();
    let head = upper
        .split(|&c| c == b' ' || c == b'(')
        .next()
        .unwrap_or(&upper);
    match head {
        b"GOAL" | b"BRIEF" => Some(RecipeSection::Goal),
        b"REFS" => Some(RecipeSection::Refs),
        b"SCOPE" => Some(RecipeSection::Scope),
        b"TASKS" => Some(RecipeSection::Tasks),
        b"FACTS" => Some(RecipeSection::Facts),
        b"SUBSTRATE" => Some(RecipeSection::Substrate),
        b"BOUNDARY" => Some(RecipeSection::Boundary),
        b"BOOT" => Some(RecipeSection::Boot),
        b"JOURNAL" => Some(RecipeSection::Journal),
        b"REPORT" => Some(RecipeSection::Report),
        b"WRITE_SCOPE" | b"WRITES" => Some(RecipeSection::Writes),
        _ => None,
    }
}

fn legacy_container(line: &[u8]) -> bool {
    let t = trim_ascii(line);
    let upper: Vec<u8> = t.iter().map(u8::to_ascii_uppercase).collect();
    let head = upper.split(|&c| c == b' ').next().unwrap_or(&upper);
    let _ = upper;
    matches!(
        head,
        b"MISSION" | b"GROUND_AND_REFS" | b"OUTPUTS" | b"HEADERS"
    )
}

fn header_key(label: &[u8]) -> Option<RecipeSection> {
    let upper: Vec<u8> = trim_ascii(label)
        .iter()
        .map(u8::to_ascii_uppercase)
        .collect();
    let head = upper
        .split(|&c| c == b' ' || c == b'(')
        .next()
        .unwrap_or(&upper);
    match head {
        b"GOAL" | b"OBJECTIVE" | b"BRIEF" => Some(RecipeSection::Goal),
        b"REFS" | b"REF" => Some(RecipeSection::Refs),
        b"WRITE_SCOPE" | b"WRITES" => Some(RecipeSection::Writes),
        b"FACTS" | b"FACT" => Some(RecipeSection::Facts),
        b"TASKS" | b"TASK" => Some(RecipeSection::Tasks),
        b"DECISION" | b"DECISIONS" => Some(RecipeSection::Unknown),
        b"BRANCH" | b"WORKTREE" => Some(RecipeSection::Headers),
        b"SCOPE" => Some(RecipeSection::Scope),
        b"SUBSTRATE" => Some(RecipeSection::Substrate),
        b"BOUNDARY" => Some(RecipeSection::Boundary),
        b"REPORT" => Some(RecipeSection::Report),
        b"RHYTHM" | b"RHYTHM_STAMP" => Some(RecipeSection::Journal),
        _ => None,
    }
}

fn split_list_brackets(value: &[u8]) -> Vec<Vec<u8>> {
    let t = trim_ascii(value);
    let inner = t
        .strip_prefix(b"[")
        .unwrap_or(t)
        .strip_suffix(b"]")
        .unwrap_or_else(|| t.strip_prefix(b"[").unwrap_or(t));
    let mut out = Vec::new();
    for part in inner.split(|&c| c == b',') {
        let p = trim_ascii(part);
        let p = p.strip_prefix(b"- ").unwrap_or(p);
        let p = trim_ascii(p);
        if !p.is_empty() {
            out.push(p.to_vec());
        }
    }
    out
}

fn flatten_recipe(recipe: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for raw in recipe.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let t = trim_ascii(line);
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(b' ');
        }
        out.extend_from_slice(t);
    }
    out
}

#[expect(
    clippy::too_many_lines,
    reason = "one parser reads the standard and legacy recipe shapes together"
)]
fn brief_from_recipe(
    recipe: &[u8],
    warnings: &mut Vec<Warning>,
    key: &[u8],
) -> (Vec<BriefLine>, Vec<Vec<u8>>) {
    let lines: Vec<&[u8]> = recipe
        .split(|&c| c == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .collect();
    let mut goal: Vec<Vec<u8>> = Vec::new();
    let mut branch: Option<Vec<u8>> = None;
    let mut tasks: Vec<Vec<u8>> = Vec::new();
    let mut decisions: Vec<Vec<u8>> = Vec::new();
    let mut refs: Vec<Vec<u8>> = Vec::new();
    let mut scopes: Vec<Vec<u8>> = Vec::new();
    let mut facts: Vec<Vec<u8>> = Vec::new();
    let mut substrate: Vec<Vec<u8>> = Vec::new();
    let mut boundaries: Vec<Vec<u8>> = Vec::new();
    let mut writes: Vec<Vec<u8>> = Vec::new();
    let mut report: Vec<Vec<u8>> = Vec::new();
    let mut report_seen: Vec<Vec<u8>> = Vec::new();
    let mut section: Option<RecipeSection> = None;
    let mut block: Option<(RecipeSection, usize)> = None;
    let mut pending: Option<(RecipeSection, Vec<u8>)> = None;
    let mut original: Vec<Vec<u8>> = Vec::new();
    let mut mapped = false;

    let push_block_line = |kind: RecipeSection,
                           body: &[u8],
                           tasks: &mut Vec<Vec<u8>>,
                           facts: &mut Vec<Vec<u8>>,
                           refs: &mut Vec<Vec<u8>>,
                           scopes: &mut Vec<Vec<u8>>,
                           writes: &mut Vec<Vec<u8>>,
                           boundaries: &mut Vec<Vec<u8>>,
                           goal: &mut Vec<Vec<u8>>,
                           substrate: &mut Vec<Vec<u8>>| {
        let t = trim_ascii(body);
        if t.is_empty() {
            return;
        }
        let t = t.strip_prefix(b"- ").unwrap_or(t);
        match kind {
            RecipeSection::Tasks => {
                let starts = t.first().is_some_and(u8::is_ascii_digit) || t.starts_with(b"- ");
                if starts || tasks.is_empty() {
                    tasks.push(strip_number_prefix(trim_ascii(t)).to_vec());
                } else if let Some(last) = tasks.last_mut() {
                    last.push(b' ');
                    last.extend_from_slice(trim_ascii(t));
                }
            }
            RecipeSection::Scope => scopes.push(strip_number_prefix(trim_ascii(t)).to_vec()),
            RecipeSection::Facts => facts.push(trim_ascii(t).to_vec()),
            RecipeSection::Refs => refs.push(trim_ascii(t).to_vec()),
            RecipeSection::Writes => writes.push(trim_ascii(t).to_vec()),
            RecipeSection::Boundary => boundaries.push(trim_ascii(t).to_vec()),
            RecipeSection::Goal => goal.push(body.to_vec()),
            RecipeSection::Substrate => substrate.push(trim_ascii(t).to_vec()),
            _ => {}
        }
    };

    for line in lines {
        if let Some((kind, mut buf)) = pending.take() {
            let t = trim_ascii(line);
            if !buf.is_empty() {
                buf.push(b' ');
            }
            buf.extend_from_slice(t);
            let closed = buf.contains(&b']');
            if closed {
                let items = split_list_brackets(&buf);
                match kind {
                    RecipeSection::Refs => {
                        if !items.is_empty() {
                            mapped = true;
                        }
                        refs.extend(items);
                    }
                    RecipeSection::Writes => {
                        if !items.is_empty() {
                            mapped = true;
                            writes.push(items.join(&b", "[..]));
                        }
                    }
                    _ => {}
                }
            } else {
                pending = Some((kind, buf));
            }
            continue;
        }
        let indent = line.iter().take_while(|&&c| c == b' ').count();
        let trimmed = trim_ascii(line);
        if trimmed.is_empty() {
            continue;
        }
        // A body line of an active indented block continues while deeper than its header.
        if let Some((kind, block_indent)) = block {
            if indent > block_indent {
                if matches!(
                    kind,
                    RecipeSection::Boot
                        | RecipeSection::Journal
                        | RecipeSection::Report
                        | RecipeSection::Unknown
                ) {
                    let body = line.strip_prefix(b"  ").unwrap_or(line);
                    let body_trim = trim_ascii(body);
                    if !body_trim.is_empty() {
                        if kind == RecipeSection::Report {
                            if let Some(name) = crate::lanes::section_head(body_trim) {
                                if !report_seen.iter().any(|n| n == name) {
                                    report_seen.push(name.to_vec());
                                    report.push(body_trim.to_vec());
                                    continue;
                                }
                            }
                        }
                        original.push(body_trim.to_vec());
                    }
                    continue;
                }
                push_block_line(
                    kind,
                    line,
                    &mut tasks,
                    &mut facts,
                    &mut refs,
                    &mut scopes,
                    &mut writes,
                    &mut boundaries,
                    &mut goal,
                    &mut substrate,
                );
                mapped = true;
                continue;
            }
            block = None;
        }
        // Column-0 lines open sections or structural containers.
        if indent == 0 {
            if trimmed.starts_with(b"@context:") || trimmed.starts_with(b"@context ") {
                original.push(trimmed.to_vec());
                continue;
            }
            if trimmed.starts_with(b"@recipe ") || trimmed.starts_with(b"@lane ") {
                continue;
            }
            if trimmed.starts_with(b"## ") {
                let upper: Vec<u8> = trimmed[3..].iter().map(u8::to_ascii_uppercase).collect();
                if upper.starts_with(b"FACTS") {
                    original.push(trimmed.to_vec());
                    section = Some(RecipeSection::Headers);
                } else {
                    original.push(trimmed.to_vec());
                    section = Some(RecipeSection::Unknown);
                }
                continue;
            }
            if trimmed.starts_with(b"#") {
                original.push(trimmed.to_vec());
                continue;
            }
            if let Some(sec) = recipe_section_of(line) {
                original.push(trimmed.to_vec());
                section = Some(sec);
                continue;
            }
            if legacy_container(line) {
                original.push(trimmed.to_vec());
                section = Some(RecipeSection::Headers);
                continue;
            }
            if trimmed.ends_with(b"::") && trimmed.contains(&b':') {
                original.push(trimmed.to_vec());
                section = Some(RecipeSection::Unknown);
                continue;
            }
        }
        let in_header_mode = matches!(section, None | Some(RecipeSection::Headers));
        if in_header_mode {
            // A legacy header or section block line: `KEY: value`, `KEY ::`, or `- FACTS: ...`.
            let t = trimmed.strip_prefix(b"- ").unwrap_or(trimmed);
            let is_header = if let Some(colon) = t.iter().position(|&c| c == b':') {
                let label = trim_ascii(t.get(..colon).unwrap_or(&[]));
                let after = trim_ascii(t.get(colon.saturating_add(1)..).unwrap_or(&[]));
                let label_ok = !label.is_empty()
                    && label.iter().all(|&c| {
                        c.is_ascii_alphanumeric()
                            || c == b'_'
                            || c == b' '
                            || c == b'/'
                            || c == b'('
                            || c == b')'
                            || c == b'-'
                    });
                label_ok && (after.is_empty() || after == b":" || !label.starts_with(b"@"))
            } else {
                false
            };
            if is_header {
                let colon = t.iter().position(|&c| c == b':').unwrap_or(0);
                let label = trim_ascii(t.get(..colon).unwrap_or(&[]));
                let raw_value = trim_ascii(t.get(colon.saturating_add(1)..).unwrap_or(&[]));
                let value = if raw_value == b":" {
                    &b""[..]
                } else {
                    raw_value
                };
                let upper: Vec<u8> = label.iter().map(u8::to_ascii_uppercase).collect();
                if upper == b"UNIT" || upper == b"LANE" {
                    original.push(trimmed.to_vec());
                    continue;
                }
                if upper == b"RHYTHM" {
                    original.push(trimmed.to_vec());
                    continue;
                }
                if upper.starts_with(b"BRANCH") || upper.starts_with(b"WORKTREE") {
                    if !value.is_empty() {
                        branch = Some(unquote(value));
                        mapped = true;
                    }
                    continue;
                }
                if upper.starts_with(b"DECISION") {
                    if value.is_empty() {
                        original.push(trimmed.to_vec());
                        block = Some((RecipeSection::Unknown, indent));
                    } else if upper == b"DECISIONS" {
                        let items = split_list_brackets(value);
                        if !items.is_empty() {
                            mapped = true;
                        }
                        decisions.extend(items);
                    } else {
                        decisions.push(unquote(value));
                        mapped = true;
                    }
                    continue;
                }
                if upper.starts_with(b"RHYTHM") {
                    original.push(trimmed.to_vec());
                    continue;
                }
                if matches!(
                    header_key(label),
                    Some(
                        RecipeSection::Goal
                            | RecipeSection::Refs
                            | RecipeSection::Writes
                            | RecipeSection::Facts
                            | RecipeSection::Tasks
                            | RecipeSection::Scope
                            | RecipeSection::Substrate
                            | RecipeSection::Boundary
                            | RecipeSection::Report
                    )
                ) {
                    original.push(trimmed.to_vec());
                }
                match header_key(label) {
                    Some(RecipeSection::Goal) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Goal, indent));
                        } else {
                            goal.push(unquote(value));
                            mapped = true;
                        }
                    }
                    Some(RecipeSection::Refs) => {
                        let v = trim_ascii(value);
                        if v.is_empty() {
                            block = Some((RecipeSection::Refs, indent));
                        } else if v.starts_with(b"[") && !v.contains(&b']') {
                            pending = Some((RecipeSection::Refs, v.to_vec()));
                        } else {
                            let items = split_list_brackets(v);
                            if !items.is_empty() {
                                mapped = true;
                            }
                            refs.extend(items);
                        }
                    }
                    Some(RecipeSection::Writes) => {
                        let v = trim_ascii(value);
                        if v.is_empty() {
                            block = Some((RecipeSection::Writes, indent));
                        } else if v.starts_with(b"[") && !v.contains(&b']') {
                            pending = Some((RecipeSection::Writes, v.to_vec()));
                        } else {
                            let items = split_list_brackets(v);
                            if !items.is_empty() {
                                writes.push(items.join(&b", "[..]));
                                mapped = true;
                            }
                        }
                    }
                    Some(RecipeSection::Facts) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Facts, indent));
                        } else {
                            facts.push(unquote(value));
                            mapped = true;
                        }
                    }
                    Some(RecipeSection::Tasks) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Tasks, indent));
                        } else {
                            let items = split_list_brackets(value);
                            if !items.is_empty() {
                                mapped = true;
                            }
                            tasks.extend(items);
                        }
                    }
                    Some(RecipeSection::Scope) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Scope, indent));
                        } else {
                            let items = split_list_brackets(value);
                            if !items.is_empty() {
                                mapped = true;
                            }
                            scopes.extend(items);
                        }
                    }
                    Some(RecipeSection::Substrate) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Substrate, indent));
                        } else {
                            substrate.push(unquote(value));
                            mapped = true;
                        }
                    }
                    Some(RecipeSection::Boundary) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Boundary, indent));
                        } else {
                            boundaries.push(unquote(value));
                            mapped = true;
                        }
                    }
                    Some(RecipeSection::Report) => {
                        if value.is_empty() {
                            block = Some((RecipeSection::Report, indent));
                        } else {
                            report.push(unquote(value));
                            mapped = true;
                        }
                    }
                    Some(RecipeSection::Boot) | Some(RecipeSection::Journal) => {
                        original.push(trimmed.to_vec());
                    }
                    Some(RecipeSection::Headers) | Some(RecipeSection::Unknown) | None => {
                        original.push(trimmed.to_vec());
                    }
                }
                continue;
            }
            // A legacy indented block header such as `  FACTS ::` or `  TASKS:`.
            if trimmed.ends_with(b"::") {
                let label = trim_ascii(&trimmed[..trimmed.len().saturating_sub(3)]);
                match header_key(label) {
                    Some(
                        kind @ (RecipeSection::Facts
                        | RecipeSection::Tasks
                        | RecipeSection::Refs
                        | RecipeSection::Writes
                        | RecipeSection::Goal
                        | RecipeSection::Scope
                        | RecipeSection::Boundary
                        | RecipeSection::Substrate),
                    ) => {
                        block = Some((kind, indent));
                        continue;
                    }
                    _ => {
                        original.push(trimmed.to_vec());
                        block = Some((RecipeSection::Unknown, indent));
                        continue;
                    }
                }
            }
            original.push(trimmed.to_vec());
            continue;
        }
        // A body line of a named section.
        let Some(sec) = section else {
            continue;
        };
        let body = line.strip_prefix(b"  ").unwrap_or(line);
        let body_trim = trim_ascii(body);
        if body_trim.is_empty() {
            continue;
        }
        match sec {
            RecipeSection::Goal => {
                goal.push(body.to_vec());
                mapped = true;
            }
            RecipeSection::Refs => {
                refs.push(body_trim.to_vec());
                mapped = true;
            }
            RecipeSection::Scope => {
                scopes.push(strip_number_prefix(body_trim).to_vec());
                mapped = true;
            }
            RecipeSection::Tasks => {
                let starts = body_trim.first().is_some_and(u8::is_ascii_digit);
                if starts || tasks.is_empty() {
                    tasks.push(strip_number_prefix(body_trim).to_vec());
                } else if let Some(last) = tasks.last_mut() {
                    last.push(b' ');
                    last.extend_from_slice(body_trim);
                }
                mapped = true;
            }
            RecipeSection::Facts => {
                facts.push(body_trim.to_vec());
                mapped = true;
            }
            RecipeSection::Writes => {
                writes.push(body_trim.to_vec());
                mapped = true;
            }
            RecipeSection::Substrate => {
                substrate.push(body_trim.to_vec());
                mapped = true;
            }
            RecipeSection::Boundary => {
                boundaries.push(body_trim.to_vec());
                mapped = true;
            }
            RecipeSection::Boot | RecipeSection::Journal => {
                original.push(body_trim.to_vec());
            }
            RecipeSection::Unknown => {
                original.push(body_trim.to_vec());
            }
            RecipeSection::Report => {
                if let Some(name) = crate::lanes::section_head(body_trim) {
                    if !report_seen.iter().any(|n| n == name) {
                        report_seen.push(name.to_vec());
                        report.push(body_trim.to_vec());
                        continue;
                    }
                }
                original.push(body_trim.to_vec());
            }
            RecipeSection::Headers => {}
        }
    }
    if goal.is_empty() && !trim_ascii(recipe).is_empty() {
        goal.push(flatten_recipe(recipe));
        let _ = mapped;
    }
    let mut out: Vec<BriefLine> = Vec::new();
    if goal.is_empty() {
        out.push(BriefLine {
            key: b"goal".to_vec(),
            value: Vec::new(),
        });
    } else {
        for g in goal {
            out.push(BriefLine {
                key: b"goal".to_vec(),
                value: g,
            });
        }
    }
    if let Some(b) = branch {
        out.push(BriefLine {
            key: b"branch".to_vec(),
            value: b,
        });
    }
    for w in writes {
        out.push(BriefLine {
            key: b"writes".to_vec(),
            value: w,
        });
    }
    for (key, values) in [
        (&b"task"[..], tasks),
        (&b"decision"[..], decisions),
        (&b"ref"[..], refs),
        (&b"scope"[..], scopes),
        (&b"fact"[..], facts),
        (&b"substrate"[..], substrate),
        (&b"boundary"[..], boundaries),
        (&b"report"[..], report),
    ] {
        for v in values {
            out.push(BriefLine {
                key: key.to_vec(),
                value: v,
            });
        }
    }
    if recipe.is_empty() {
        warnings.push(Warning {
            namespace: UNIT_NS.to_vec(),
            key: key.to_vec(),
            kind: WarningKind::MissingRecipe,
        });
    }
    (out, original)
}

fn trim_trailing_newlines(mut v: Vec<u8>) -> Vec<u8> {
    while matches!(v.last(), Some(b'\n' | b'\r')) {
        v.pop();
    }
    v
}

/// Parse an old lane report into its stored sections, returning also the lines of any earlier
/// duplicate section that the last-head-wins rule discards, kept as original text.
fn parse_old_report(report: &[u8]) -> (Vec<ReportSection>, Vec<Vec<u8>>) {
    let mut names: Vec<Vec<u8>> = Vec::new();
    let mut bodies: Vec<Vec<Vec<u8>>> = Vec::new();
    let mut preamble: Vec<Vec<u8>> = Vec::new();
    let mut lost: Vec<Vec<u8>> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in report.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if current.is_none() && line.starts_with(b"@report ") {
            continue;
        }
        if current.is_none() && trim_ascii(line).is_empty() {
            continue;
        }
        if !line.starts_with(b" ") && !line.starts_with(b"\t") && !line.is_empty() {
            if let Some(head) = crate::lanes::section_head(line) {
                let tail = line.get(head.len().saturating_add(3)..).unwrap_or(&[]);
                let inline = trim_ascii(tail);
                let idx = if let Some(pos) = names.iter().position(|n| n == head) {
                    if !bodies[pos].is_empty() {
                        let mut h = names[pos].clone();
                        h.extend_from_slice(b" ::");
                        lost.push(h);
                        for l in &bodies[pos] {
                            if l.is_empty() {
                                lost.push(Vec::new());
                            } else {
                                let mut body = b"  ".to_vec();
                                body.extend_from_slice(l);
                                lost.push(body);
                            }
                        }
                    }
                    bodies[pos].clear();
                    pos
                } else {
                    names.push(head.to_vec());
                    bodies.push(Vec::new());
                    names.len().saturating_sub(1)
                };
                if !inline.is_empty() {
                    bodies[idx].push(inline.to_vec());
                }
                current = Some(idx);
                continue;
            }
        }
        if let Some(idx) = current {
            let body = line
                .strip_prefix(b"  ")
                .or_else(|| line.strip_prefix(b"\t"))
                .unwrap_or(line);
            if let Some(lines) = bodies.get_mut(idx) {
                lines.push(body.to_vec());
            }
        } else if !trim_ascii(line).is_empty() {
            preamble.push(line.to_vec());
        }
    }
    if names.is_empty() {
        if trim_ascii(report).is_empty() {
            return (Vec::new(), lost);
        }
        return (
            vec![ReportSection {
                name: b"REPORT".to_vec(),
                text: trim_trailing_newlines(report.to_vec()),
            }],
            lost,
        );
    }
    let mut out = Vec::new();
    if !preamble.is_empty() {
        let name = if names.iter().any(|n| n == b"REPORT") {
            b"BODY".to_vec()
        } else {
            b"REPORT".to_vec()
        };
        out.push(ReportSection {
            name,
            text: preamble.join(&b'\n'),
        });
    }
    for (name, mut lines) in names.into_iter().zip(bodies.into_iter()) {
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let text = lines.join(&b'\n');
        out.push(ReportSection { name, text });
    }
    (out, lost)
}

/// The deterministic date a generated opaque lane-journal record's name and date field carry.
const OPAQUE_JOURNAL_DATE: &[u8] = b"1970-01-01";

/// One opaque item of a lane's journal as its own journal record: the generated deterministic
/// name under `unit/lane/<lane>/journal/`, `what` from the item's head, its date from the
/// generated slug, its full old text in `original`, and the migrated mechanical fields. The
/// generated name is listed as a rename and taken for later items of the same lane.
fn opaque_lane_journal_record(
    new_unit: &[u8],
    new_lane: &[u8],
    it: &Item,
    decl: &Decl,
    taken_journal: &mut Vec<Vec<u8>>,
    renames: &mut Vec<Rename>,
    counts: &mut Counts,
) -> Result<(Vec<u8>, Vec<u8>), ConvertError> {
    let full = opaque_item_text(it);
    let hex = crate::sha256::hex(&full);
    let short = hex.get(..12).unwrap_or(&hex);
    let mut base = OPAQUE_JOURNAL_DATE.to_vec();
    base.extend_from_slice(b"-opaque-");
    base.extend_from_slice(short);
    let new_slug = rename_name(&base, taken_journal);
    taken_journal.push(new_slug.clone());
    renames.push(Rename {
        namespace: UNIT_NS.to_vec(),
        unit: new_unit.to_vec(),
        kind: b"journal".to_vec(),
        old: it.head.clone(),
        new: new_slug.clone(),
    });
    let mut jf: Vec<Field> = Vec::new();
    jf.push(Field::line(b"what", vec![it.head.clone()]));
    jf.push(Field::line(b"date", vec![date_from_slug(&new_slug)]));
    if let Some(f) = original_field(opaque_item_lines(it), counts, new_unit, b"journal") {
        jf.push(f);
    }
    let key =
        crate::unit_records::record_name(&[new_unit, b"lane", new_lane, b"journal", &new_slug]);
    let bytes = migrated_bytes(&key, decl, jf)?;
    Ok((key, bytes))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn convert_lane(
    new_unit: &[u8],
    lane: &OldLane,
    new_lane: &[u8],
    journal_entries: &[Vec<u8>],
    renames: &mut Vec<Rename>,
    dropped: &mut DroppedCounts,
    counts: &mut Counts,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<KeyBytes>, ConvertError> {
    counts.lanes = counts.lanes.saturating_add(1);
    if lane.recipe.is_some() {
        counts.lane_recipes = counts.lane_recipes.saturating_add(1);
    }
    if lane.journal.is_some() {
        counts.lane_journals = counts.lane_journals.saturating_add(1);
    }
    if lane.report.is_some() {
        counts.lane_reports = counts.lane_reports.saturating_add(1);
    }
    let journal_art = lane
        .journal
        .as_deref()
        .map(|b| Art::value(true, b, Some(BlockKind::LaneJournal)));
    convert_lane_parts(
        new_unit,
        lane.recipe.as_deref().unwrap_or(&[]),
        lane.report.as_deref(),
        journal_art.as_ref(),
        new_lane,
        journal_entries,
        renames,
        dropped,
        counts,
        warnings,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "the conversion helpers thread the unit context and output counters directly"
)]
fn convert_lane_parts(
    new_unit: &[u8],
    recipe: &[u8],
    report: Option<&[u8]>,
    journal_art: Option<&Art>,
    new_lane: &[u8],
    journal_entries: &[Vec<u8>],
    renames: &mut Vec<Rename>,
    dropped: &mut DroppedCounts,
    counts: &mut Counts,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<KeyBytes>, ConvertError> {
    let mut out = Vec::new();
    let lane_key = crate::unit_records::record_name(&[new_unit, b"lane", new_lane]);
    let (brief_lines, mut lane_original): (Vec<BriefLine>, Vec<Vec<u8>>) =
        brief_from_recipe(recipe, warnings, &lane_key);
    let brief_body = emit_brief(&brief_lines);
    let mut fields: Vec<Field> = Vec::new();
    fields.push(Field::block(b"brief", brief_body));
    if let Some(report_bytes) = report {
        let (mut sections, lost) = parse_old_report(report_bytes);
        lane_original.extend(lost);
        if sections.is_empty() && !report_bytes.is_empty() {
            sections.push(ReportSection {
                name: b"REPORT".to_vec(),
                text: trim_trailing_newlines(report_bytes.to_vec()),
            });
        }
        if !sections.is_empty() {
            fields.push(Field::block(b"report", emit_report(&sections)));
        }
    }
    if let Some(art) = journal_art {
        lane_original.extend(artifact_preamble_lines(art));
        for it in &art.items {
            if it.kind() == Kind::Anchor && anchor_carries_text(it) {
                lane_original.push(art.line(it.head_line).to_vec());
            }
        }
    }
    if let Some(f) = original_field(lane_original, counts, new_unit, b"lane") {
        fields.push(f);
    }
    let mut handed = b"unit#".to_vec();
    handed.extend_from_slice(new_unit);
    fields.push(Field::line(b"handed_from", vec![handed]));
    let lane_decl = lane_decl()?;
    let lane_bytes = migrated_bytes(&lane_key, &lane_decl, fields)?;
    out.push((lane_key, lane_bytes));

    if let Some(art) = journal_art {
        let decl = journal_decl()?;
        let mut taken_journal: Vec<Vec<u8>> = journal_entries.to_vec();
        let mut j_idx = 0usize;
        for it in &art.items {
            match it.kind() {
                Kind::Anchor => {
                    if anchor_carries_text(it) {
                        counts.anchor_text_lane = counts.anchor_text_lane.saturating_add(1);
                    } else {
                        counts.lane_anchors = counts.lane_anchors.saturating_add(1);
                        counts.period_markers_lane_journal =
                            counts.period_markers_lane_journal.saturating_add(1);
                        dropped.period_markers_lane_journal =
                            dropped.period_markers_lane_journal.saturating_add(1);
                    }
                    if let Some((head, rest)) = it.extra_lines.split_first() {
                        counts.anchor_blocks_lane = counts.anchor_blocks_lane.saturating_add(1);
                        let block = Item {
                            kind: Some(Kind::Opaque),
                            head: head.clone(),
                            extra_lines: rest.to_vec(),
                            ..Item::default()
                        };
                        out.push(opaque_lane_journal_record(
                            new_unit,
                            new_lane,
                            &block,
                            &decl,
                            &mut taken_journal,
                            renames,
                            counts,
                        )?);
                    }
                }
                Kind::Opaque => {
                    out.push(opaque_lane_journal_record(
                        new_unit,
                        new_lane,
                        it,
                        &decl,
                        &mut taken_journal,
                        renames,
                        counts,
                    )?);
                }
                Kind::Entry => {
                    let Some(new_slug) = journal_entries.get(j_idx) else {
                        j_idx = j_idx.saturating_add(1);
                        continue;
                    };
                    j_idx = j_idx.saturating_add(1);
                    counts.lane_entries = counts.lane_entries.saturating_add(1);
                    if it.closed_by != 0 {
                        counts.lane_entries_closed = counts.lane_entries_closed.saturating_add(1);
                    } else {
                        counts.lane_entries_live = counts.lane_entries_live.saturating_add(1);
                    }
                    let mut jf: Vec<Field> = Vec::new();
                    jf.push(Field::line(
                        b"what",
                        vec![it.what.clone().unwrap_or_default()],
                    ));
                    jf.push(Field::line(b"date", vec![date_from_slug(it.slug())]));
                    push_opt(&mut jf, opt_line(b"period", it.anchor.clone()));
                    push_opt(&mut jf, opt_line(b"group", it.group.clone()));
                    push_opt(&mut jf, opt_line(b"thread", old_thread(it)));
                    push_list(&mut jf, b"ref", &it.refs);
                    let mut original: Vec<Vec<u8>> = Vec::new();
                    if let Some(mark) = &it.rhythm {
                        original.push(field_line(b"RHYTHM", &[mark]));
                    }
                    if it.know {
                        original.push(b"KNOWLEDGE: true".to_vec());
                    }
                    for label in [b"CLOSES".as_slice(), b"SUPERSEDES".as_slice()] {
                        for v in closer_values(art, it, label) {
                            original.push(field_line(label, &[&v]));
                        }
                    }
                    if let Some(s) = &it.legacy_status {
                        push_original_field(&mut original, b"STATUS", s);
                    }
                    for (k, v) in &it.extra_fields {
                        push_original_field(&mut original, k, v);
                    }
                    for line in &it.extra_lines {
                        if !trim_ascii(line).is_empty() {
                            original.push(line.clone());
                        }
                    }
                    if let Some(f) = original_field(original, counts, new_unit, b"journal") {
                        jf.push(f);
                    }
                    let key = crate::unit_records::record_name(&[
                        new_unit, b"lane", new_lane, b"journal", new_slug,
                    ]);
                    let bytes = migrated_bytes(&key, &decl, jf)?;
                    out.push((key, bytes));
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

/// Convert one old unit's artifacts into its unit namespace records: the unit record, its scopes
/// from tasks, findings, old entries, lane records, and lane journal entries, with every renamed
/// name listed and old addresses normalized. Declarations are not emitted here; call
/// [`convert_unit_declarations`] once.
///
/// # Errors
///
/// Returns [`ConvertError::MalformedRecord`] when a migrated record cannot be emitted against
/// its container's declaration.
pub fn convert_unit(
    unit: &[u8],
    old: &OldUnit,
    taken: &TakenNames,
    unit_names: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> Result<Converted, ConvertError> {
    convert_unit_mapped(unit, old, taken, unit_names).map(|(converted, _)| converted)
}

/// The unit conversion with the rename map it built, so the whole workspace shares one map.
fn convert_unit_mapped(
    unit: &[u8],
    old: &OldUnit,
    taken: &TakenNames,
    unit_names: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> Result<(Converted, RenameMap), ConvertError> {
    let state_art = Art::value(true, &old.state, None);
    let state = State::from_art(&state_art);
    let backlog = Art::value(true, &old.backlog, Some(BlockKind::Backlog));
    let knowledge = Art::value(true, &old.knowledge, Some(BlockKind::Knowledge));
    let journal = Art::value(true, &old.journal, Some(BlockKind::Journal));
    let mut renames = Vec::new();
    let a = build_assignments(
        unit,
        old,
        &backlog,
        &knowledge,
        &journal,
        taken,
        unit_names,
        &mut renames,
    );
    let map = build_rename_map(unit, old, &a, unit_names);
    let mut out = Converted::new(UNIT_NS);
    out.renames = renames;
    let mut records: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut unit_original = state_original_lines(&state, &state_art);
    unit_original.extend(artifact_original_lines(&backlog));
    unit_original.extend(artifact_original_lines(&knowledge));
    for it in &journal.items {
        if it.kind() != Kind::Anchor {
            continue;
        }
        if anchor_carries_text(it) {
            out.counts.anchor_text_unit = out.counts.anchor_text_unit.saturating_add(1);
            unit_original.push(journal.line(it.head_line).to_vec());
        } else {
            out.counts.period_markers_unit_journal =
                out.counts.period_markers_unit_journal.saturating_add(1);
            out.dropped.period_markers_unit_journal =
                out.dropped.period_markers_unit_journal.saturating_add(1);
        }
        for line in &it.extra_lines {
            if !trim_ascii(line).is_empty() {
                unit_original.push(line.clone());
            }
        }
    }
    unit_original.extend(artifact_original_lines(&journal));

    let unit_rec = convert_unit_record(
        unit,
        &a.new_unit,
        &state,
        &journal,
        unit_original,
        &mut out.dropped,
        &mut out.counts,
        &map,
        &mut out.warnings,
    )?;
    records.push(unit_rec);

    let receipts_map = receipts(&journal);
    let mut task_idx = 0usize;
    for item in &backlog.items {
        match item.kind() {
            Kind::Task => {
                let Some(new_name) = a.scope_order.get(task_idx) else {
                    task_idx = task_idx.saturating_add(1);
                    continue;
                };
                task_idx = task_idx.saturating_add(1);
                records.push(convert_task(
                    &a.new_unit,
                    item,
                    new_name,
                    &receipts_map,
                    &map,
                    &mut out.dropped,
                    &mut out.counts,
                    &mut out.warnings,
                )?);
            }
            Kind::Opaque => {}
            _ => {}
        }
    }

    let mut find_idx = 0usize;
    for item in &knowledge.items {
        match item.kind() {
            Kind::Finding => {
                let Some(new_name) = a.finding_order.get(find_idx) else {
                    find_idx = find_idx.saturating_add(1);
                    continue;
                };
                find_idx = find_idx.saturating_add(1);
                records.push(convert_finding(
                    unit,
                    &a.new_unit,
                    &knowledge,
                    item,
                    new_name,
                    &map,
                    &mut out.dropped,
                    &mut out.counts,
                )?);
            }
            Kind::Opaque => {}
            _ => {}
        }
    }

    let mut entry_idx = 0usize;
    for item in &journal.items {
        match item.kind() {
            Kind::Anchor => {}
            Kind::Entry => {
                let Some(new_name) = a.entry_order.get(entry_idx) else {
                    entry_idx = entry_idx.saturating_add(1);
                    continue;
                };
                entry_idx = entry_idx.saturating_add(1);
                records.push(convert_entry(
                    &a.new_unit,
                    &journal,
                    item,
                    new_name,
                    &a.entries,
                    &map,
                    &mut out.dropped,
                    &mut out.counts,
                )?);
            }
            Kind::Opaque => {}
            _ => {}
        }
    }

    let mut lane_idx = 0usize;
    for lane in &old.lanes {
        let Some(new_lane) = a.lane_order.get(lane_idx) else {
            lane_idx = lane_idx.saturating_add(1);
            continue;
        };
        lane_idx = lane_idx.saturating_add(1);
        let empty: Vec<Vec<u8>> = Vec::new();
        let journal_entries = a.journals.get(&lane.name).unwrap_or(&empty);
        let lane_records = convert_lane(
            &a.new_unit,
            lane,
            new_lane,
            journal_entries,
            &mut out.renames,
            &mut out.dropped,
            &mut out.counts,
            &mut out.warnings,
        )?;
        records.extend(lane_records);
    }

    records.sort_by(|x, y| x.0.cmp(&y.0));
    Ok((out.finish(records), map))
}

fn build_rename_map(
    unit: &[u8],
    old: &OldUnit,
    a: &Assignments,
    unit_names: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> RenameMap {
    let mut journals: BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, Vec<u8>>> = BTreeMap::new();
    for lane in &old.lanes {
        let Some(bytes) = lane.journal.as_deref() else {
            continue;
        };
        let art = Art::value(true, bytes, Some(BlockKind::LaneJournal));
        let mut table = BTreeMap::new();
        let mut idx = 0usize;
        let order = a.journals.get(&lane.name);
        for it in &art.items {
            if it.kind() != Kind::Entry {
                continue;
            }
            if let Some(new_slug) = order.and_then(|o| o.get(idx)) {
                table
                    .entry(it.slug().to_vec())
                    .or_insert_with(|| new_slug.clone());
            }
            idx = idx.saturating_add(1);
        }
        journals.insert(lane.name.clone(), table);
    }
    let mut unit_names_full = unit_names.clone();
    unit_names_full.insert(unit.to_vec(), a.new_unit.clone());
    let mut map = RenameMap {
        unit_names: unit_names_full,
        ..RenameMap::default()
    };
    map.unit_children.insert(
        unit.to_vec(),
        ChildRenames {
            scopes: a.scopes.clone(),
            findings: a.findings.clone(),
            entries: a.entries.clone(),
            lanes: a.lanes.clone(),
            journals,
        },
    );
    map
}

// ---------------------------------------------------------------- store conversion

fn mechanical_at(now: &[u8]) -> Vec<Field> {
    timestamp_now_fields(now)
}

/// The reason carried on a fixed removal record for an old declaration's retired id.
const RETIRED_WHY: &[u8] = crate::wire::RETIRED_BEFORE_MIGRATION;

/// Convert the store module's old declarations (`containers/<name>`) into `_decl/<name>` store
/// declaration records, and its old records (`<container>/<id>`, details included) into records
/// in declaration order with migrated mechanical fields. Retired ids are carried as fixed removal
/// records under `_trace` so a retired id stays refused; a declaration's owner and state lines are
/// carried on its declaration record, and any other old declaration line lands in its `original`
/// block. No built-in `_decl/containers` declaration is emitted.
///
/// # Errors
///
/// Returns [`ConvertError::MalformedDeclaration`] or [`ConvertError::MalformedRecord`] naming
/// the old key.
pub fn convert_store(
    declarations_in: &[OldArtifact],
    records_in: &[OldArtifact],
    now: &[u8],
    _map: &RenameMap,
) -> Result<Converted, ConvertError> {
    let mut out = Converted::new(STORE_NS);
    let mut decl_records: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut removal_records: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut decls: BTreeMap<Vec<u8>, Decl> = BTreeMap::new();

    for art in declarations_in {
        let name = art
            .key
            .strip_prefix(b"containers/")
            .or_else(|| {
                if art.key.contains(&b'/') {
                    None
                } else {
                    Some(art.key.as_slice())
                }
            })
            .ok_or_else(|| ConvertError::MalformedDeclaration {
                key: art.key.clone(),
            })?
            .to_vec();
        let rec =
            store_text::parse(&art.bytes).map_err(|_| ConvertError::MalformedDeclaration {
                key: art.key.clone(),
            })?;
        let description = rec.value(b"description");
        let minting = rec.value(b"minting");
        if description.is_empty() || minting.is_empty() {
            return Err(ConvertError::MalformedDeclaration {
                key: art.key.clone(),
            });
        }
        let fields = rec.values(b"fields");
        let moves = rec.values(b"moves");
        let remove = rec.value(b"remove");
        if !remove.is_empty() && remove != b"never" && remove != b"free" {
            return Err(ConvertError::MalformedDeclaration {
                key: art.key.clone(),
            });
        }
        let mut retired_ids: Vec<Vec<u8>> = Vec::new();
        let mut owner: Option<Vec<u8>> = None;
        let mut state: Option<Vec<u8>> = None;
        let mut original: Vec<Vec<u8>> = Vec::new();
        for f in &rec.fields {
            match f.name.as_slice() {
                b"description" | b"minting" | b"fields" | b"moves" | b"remove" => {}
                b"retired" => {
                    for v in &f.values {
                        retired_ids.push(v.clone());
                    }
                }
                b"owner" => {
                    for (i, v) in f.values.iter().enumerate() {
                        if i == 0 && owner.is_none() {
                            owner = Some(v.clone());
                        } else {
                            let mut line = b"owner: ".to_vec();
                            line.extend_from_slice(v);
                            original.push(line);
                        }
                    }
                }
                b"state" => {
                    for (i, v) in f.values.iter().enumerate() {
                        if i == 0 && state.is_none() {
                            state = Some(v.clone());
                        } else {
                            let mut line = b"state: ".to_vec();
                            line.extend_from_slice(v);
                            original.push(line);
                        }
                    }
                }
                _ => {
                    if f.shape == store_text::Shape::Block {
                        let mut head = f.name.clone();
                        head.extend_from_slice(b" ::");
                        original.push(head);
                        for line in f.body.split(|&c| c == b'\n') {
                            let mut body = b"  ".to_vec();
                            body.extend_from_slice(line);
                            original.push(body);
                        }
                    } else {
                        for v in &f.values {
                            let mut line = f.name.clone();
                            line.extend_from_slice(b": ");
                            line.extend_from_slice(v);
                            original.push(line);
                        }
                    }
                }
            }
        }
        for id in &retired_ids {
            if !seg_ok(id) {
                let mut line = b"retired: ".to_vec();
                line.extend_from_slice(id);
                original.push(line);
                continue;
            }
            let mut record_name = name.clone();
            record_name.push(b'/');
            record_name.extend_from_slice(id);
            removal_records.push((
                removal_key(&record_name),
                build_removal_record(RETIRED_WHY, now),
            ));
        }
        let carried = out
            .counts
            .original
            .store_retired_ids
            .saturating_add(retired_ids.len() as u64);
        out.counts.original.store_retired_ids = carried;
        let mut declaration_lines = 0u64;
        if owner.is_some() {
            declaration_lines = declaration_lines.saturating_add(1);
        }
        if state.is_some() {
            declaration_lines = declaration_lines.saturating_add(1);
        }
        declaration_lines = declaration_lines.saturating_add(
            original
                .iter()
                .filter(|l| !trim_ascii(l).is_empty())
                .count() as u64,
        );
        out.counts.original.store_declaration_lines = out
            .counts
            .original
            .store_declaration_lines
            .saturating_add(declaration_lines);
        let mut d = DeclarationRecord::new(b"store", b"", &name, &description, &minting)
            .with_fields(fields.clone())
            .with_moves(moves.clone());
        if remove == b"never" {
            d = d.with_remove_never();
        } else if remove == b"free" {
            d = d.with_remove_free();
        }
        if let Some(o) = &owner {
            d = d.with_owner(o.clone());
        }
        if let Some(s) = &state {
            d = d.with_state(s.clone());
        }
        if !original.is_empty() {
            d = d.with_original(original.join(&b'\n'));
        }
        let d = d.with_mechanical(mechanical_at(now));
        let key = d.key().map_err(|_| ConvertError::MalformedDeclaration {
            key: art.key.clone(),
        })?;
        let typed = d.decl().map_err(|_| ConvertError::MalformedDeclaration {
            key: art.key.clone(),
        })?;
        // Validate the converted declaration record parses at its namespace and key.
        let bytes = d.emit();
        DeclarationRecord::parse_at(b"store", &key, &bytes).map_err(|_| {
            ConvertError::MalformedDeclaration {
                key: art.key.clone(),
            }
        })?;
        decls.insert(name.clone(), typed);
        decl_records.push((key, bytes));
        out.counts.store_declarations = out.counts.store_declarations.saturating_add(1);
        let n = out
            .counts
            .store_declarations_by_name
            .entry(name)
            .or_insert(0);
        *n = n.saturating_add(1);
    }
    decl_records.sort_by(|x, y| x.0.cmp(&y.0));
    removal_records.sort_by(|x, y| x.0.cmp(&y.0));

    let mut data_records: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for art in records_in {
        if art.key.starts_with(b"containers/") {
            continue;
        }
        let rec = store_text::parse(&art.bytes).map_err(|_| ConvertError::MalformedRecord {
            key: art.key.clone(),
        })?;
        let container = art.key.split(|&c| c == b'/').next().unwrap_or(&[]).to_vec();
        let bytes = match decls.get(&container) {
            Some(decl) => match plan_migrated(&art.key, decl, &rec) {
                Outcome::Planned(plan) => {
                    let mut got = None;
                    for a in plan.actions {
                        if let Write::PutIf { value, .. } = a {
                            got = Some(value);
                            break;
                        }
                    }
                    match got {
                        Some(v) => v,
                        None => {
                            return Err(ConvertError::MalformedRecord {
                                key: art.key.clone(),
                            })
                        }
                    }
                }
                Outcome::Refused(_) | Outcome::Lacked(_) => {
                    out.warnings.push(Warning {
                        namespace: STORE_NS.to_vec(),
                        key: art.key.clone(),
                        kind: WarningKind::UndeclaredField,
                    });
                    let mut r = rec.clone();
                    fill_migrated(&mut r);
                    mechanical::emit(&r, &decl.names())
                }
            },
            None => {
                out.warnings.push(Warning {
                    namespace: STORE_NS.to_vec(),
                    key: art.key.clone(),
                    kind: WarningKind::UndeclaredContainer,
                });
                let mut r = rec.clone();
                fill_migrated(&mut r);
                r.emit(&[])
            }
        };
        if !name_ok(&art.key) {
            out.warnings.push(Warning {
                namespace: STORE_NS.to_vec(),
                key: art.key.clone(),
                kind: WarningKind::UnknownOldField,
            });
        }
        data_records.push((art.key.clone(), bytes));
        out.counts.store_records = out.counts.store_records.saturating_add(1);
        let n = out
            .counts
            .store_records_by_container
            .entry(container.clone())
            .or_insert(0);
        *n = n.saturating_add(1);
        if container == b"detail" {
            out.counts.details = out.counts.details.saturating_add(1);
        }
    }
    data_records.sort_by(|x, y| x.0.cmp(&y.0));
    decl_records.extend(data_records);
    decl_records.extend(removal_records);
    Ok(out.finish(decl_records))
}

// ---------------------------------------------------------------- ideas conversion

fn idea_description() -> Vec<u8> {
    words(&[
        b"one", b"idea", b"in", b"the", b"dump,", b"kept", b"until", b"a", b"unit", b"picks",
        b"it", b"up", b"or", b"the", b"human", b"drops", b"it",
    ])
}

fn idea_field_lines() -> Vec<Vec<u8>> {
    vec![
        field_line(b"what", &[b"required", b"block"]),
        field_line(b"why", &[b"optional", b"block"]),
        field_line(
            b"status",
            &[
                b"optional",
                b"line",
                b"one-of",
                b"OPEN|PICKED|DROPPED",
                b"default",
                b"OPEN",
            ],
        ),
        field_line(
            b"dumped",
            &[b"optional", b"line", b"default", b"today", b"never"],
        ),
        field_line(b"picked_by", &[b"optional", b"line"]),
        field_line(b"reason", &[b"optional", b"line"]),
        field_line(b"note", &[b"optional", b"block"]),
    ]
}

fn idea_move_lines() -> Vec<Vec<u8>> {
    vec![
        spec_line(&[b"add", b"from", b"none", b"to", b"OPEN", b"needs", b"what"]),
        spec_line(&[
            b"pick",
            b"from",
            b"OPEN",
            b"to",
            b"PICKED",
            b"needs",
            b"picked_by",
        ]),
        spec_line(&[
            b"drop", b"from", b"OPEN", b"to", b"DROPPED", b"needs", b"reason",
        ]),
        spec_line(&[
            b"reopen",
            b"from",
            b"PICKED|DROPPED",
            b"to",
            b"OPEN",
            b"needs",
            b"how,",
            b"why",
        ]),
    ]
}

fn idea_declaration_record(now: &[u8]) -> Result<DeclarationRecord, ConvertError> {
    let d = DeclarationRecord::new(b"ideas", b"", b"idea", &idea_description(), b"given")
        .with_fields(idea_field_lines())
        .with_moves(idea_move_lines())
        .with_remove_never()
        .with_mechanical(mechanical_at(now));
    d.key().map_err(|_| ConvertError::MalformedDeclaration {
        key: b"_decl/idea".to_vec(),
    })?;
    Ok(d)
}

/// Convert the ideas module's old records (`<id>`) against the embedded idea schema, writing the
/// `_decl/idea` declaration record first from the pinned table 3 section 4.4 bytes born at now.
///
/// # Errors
///
/// Returns [`ConvertError::MalformedRecord`] naming an unreadable old idea record.
pub fn convert_ideas(
    records_in: &[OldArtifact],
    now: &[u8],
    _map: &RenameMap,
) -> Result<Converted, ConvertError> {
    let mut out = Converted::new(IDEAS_NS);
    let decl = idea_declaration_record(now)?;
    let bytes = decl.emit();
    let key = decl.key().map_err(|_| ConvertError::MalformedDeclaration {
        key: b"_decl/idea".to_vec(),
    })?;
    DeclarationRecord::parse_at(b"ideas", &key, &bytes).map_err(|_| {
        ConvertError::MalformedDeclaration {
            key: b"_decl/idea".to_vec(),
        }
    })?;
    decl.decl()
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/idea".to_vec(),
        })?;
    let mut decl_records = vec![(key, bytes)];
    out.counts.idea_declarations = out.counts.idea_declarations.saturating_add(1);

    let field_lines = idea_field_lines();
    let move_lines = idea_move_lines();
    let field_refs: Vec<&[u8]> = field_lines.iter().map(Vec::as_slice).collect();
    let move_refs: Vec<&[u8]> = move_lines.iter().map(Vec::as_slice).collect();
    let idea_decl = Decl::parse_declaration(&field_refs, &move_refs, Some(b"never"))
        .map(|d| d.with_container(b"idea"))
        .map_err(|_| ConvertError::MalformedDeclaration {
            key: b"_decl/idea".to_vec(),
        })?;

    let mut data_records: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for art in records_in {
        let rec = store_text::parse(&art.bytes).map_err(|_| ConvertError::MalformedRecord {
            key: art.key.clone(),
        })?;
        let status = {
            let raw = rec.value(b"status");
            if raw.is_empty() {
                b"OPEN".to_vec()
            } else {
                raw
            }
        };
        let bytes = match plan_migrated(&art.key, &idea_decl, &rec) {
            Outcome::Planned(plan) => {
                let mut got = None;
                for a in plan.actions {
                    if let Write::PutIf { value, .. } = a {
                        got = Some(value);
                        break;
                    }
                }
                match got {
                    Some(v) => v,
                    None => {
                        return Err(ConvertError::MalformedRecord {
                            key: art.key.clone(),
                        })
                    }
                }
            }
            Outcome::Refused(_) | Outcome::Lacked(_) => {
                out.warnings.push(Warning {
                    namespace: IDEAS_NS.to_vec(),
                    key: art.key.clone(),
                    kind: WarningKind::UndeclaredField,
                });
                let mut r = rec.clone();
                fill_migrated(&mut r);
                mechanical::emit(&r, &idea_decl.names())
            }
        };
        data_records.push((art.key.clone(), bytes));
        out.counts.ideas = out.counts.ideas.saturating_add(1);
        let n = out.counts.ideas_by_status.entry(status).or_insert(0);
        *n = n.saturating_add(1);
    }
    data_records.sort_by(|x, y| x.0.cmp(&y.0));
    decl_records.extend(data_records);
    Ok(out.finish(decl_records))
}

// ---------------------------------------------------------------- rhythm conversion

fn rhythm_file_name(path: &[u8]) -> Vec<u8> {
    let last = path.rsplit(|&c| c == b'/').next().unwrap_or(path);
    last.strip_suffix(b".md").unwrap_or(last).to_vec()
}

/// Convert old rhythm files into rhythm namespace records: the workspace's copies keyed `<name>`
/// and an extension's copies keyed `<extension>/<name>`, with the `_decl/rhythm` declaration
/// written first born at now. A file without `@rhythm` counts as no rhythm and writes no record
/// (the cleanup leaves it in place and the dry run names it, workspace and extension copies
/// alike); a malformed file fails naming the file; builtin authoring is not migrated.
///
/// # Errors
///
/// Returns [`ConvertError::MalformedRhythmFile`] naming the file for any malformed rhythm text.
pub fn convert_rhythms(files: &[OldRhythmFile], now: &[u8]) -> Result<Converted, ConvertError> {
    let mut out = Converted::new(RHYTHM_NS);
    let decl = declarations::rhythm_declaration(now);
    let decl_key = decl.key().map_err(|_| ConvertError::MalformedDeclaration {
        key: b"_decl/rhythm".to_vec(),
    })?;
    let decl_bytes = decl.emit();
    out.counts.rhythm_declarations = out.counts.rhythm_declarations.saturating_add(1);
    let mut decl_records = vec![(decl_key, decl_bytes)];

    let mut seen_keys: Vec<Vec<u8>> = Vec::new();
    let mut data_records: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for file in files {
        out.counts.rhythm_files_total = out.counts.rhythm_files_total.saturating_add(1);
        let (origin, extension) = match &file.owner {
            RhythmOwner::Workspace => (RhythmOrigin::Workspace, None),
            RhythmOwner::Extension(ext) => (RhythmOrigin::Extension, Some(ext.clone())),
            RhythmOwner::Unowned => {
                out.dropped.rhythm_files_unowned =
                    out.dropped.rhythm_files_unowned.saturating_add(1);
                out.warnings.push(Warning {
                    namespace: RHYTHM_NS.to_vec(),
                    key: file.path.clone(),
                    kind: WarningKind::UnownedRhythm,
                });
                continue;
            }
        };
        let name = rhythm_file_name(&file.path);
        let draft = match parse_rhythm_text(&file.text, &name) {
            Ok(d) => d,
            Err(RhythmTextError::NoRhythm(RhythmDefect::Empty))
            | Err(RhythmTextError::NoRhythm(RhythmDefect::NoHeader)) => {
                out.counts.rhythm_files_no_rhythm =
                    out.counts.rhythm_files_no_rhythm.saturating_add(1);
                continue;
            }
            Err(_) => {
                return Err(ConvertError::MalformedRhythmFile {
                    path: file.path.clone(),
                })
            }
        };
        let rec: RhythmRecord = RhythmRecord::from_draft(draft, origin, extension).with_mechanical(
            None,
            None,
            Change::NotSaid,
            1,
        );
        let key = rec.key();
        if seen_keys.iter().any(|k| k == &key) {
            out.dropped.duplicate_rhythms = out.dropped.duplicate_rhythms.saturating_add(1);
            out.warnings.push(Warning {
                namespace: RHYTHM_NS.to_vec(),
                key: key.clone(),
                kind: WarningKind::DuplicateRhythm,
            });
            continue;
        }
        seen_keys.push(key.clone());
        let bytes = emit_rhythm_record(&rec).map_err(|_| ConvertError::MalformedRhythmFile {
            path: file.path.clone(),
        })?;
        data_records.push((key, bytes));
        out.counts.rhythm_files_converted = out.counts.rhythm_files_converted.saturating_add(1);
    }
    data_records.sort_by(|x, y| x.0.cmp(&y.0));
    decl_records.extend(data_records);
    Ok(out.finish(decl_records))
}

// ---------------------------------------------------------------- whole workspace

/// Convert a workspace's old units, store declarations and records, details, ideas, and rhythm
/// files together: declarations first per namespace, then data records sorted by key.
///
/// # Errors
///
/// Returns the first [`ConvertError`] any part yields.
pub fn convert_workspace(input: &WorkspaceInput) -> Result<Migrated, ConvertError> {
    let mut migrated = Migrated::default();
    migrated.merge(convert_unit_declarations(&input.now));
    let unit_names = assign_unit_names(
        &input
            .units
            .iter()
            .map(|(u, _)| u.clone())
            .collect::<Vec<_>>(),
        &input.taken.units,
    );
    let mut workspace_map = RenameMap {
        unit_names: unit_names.clone(),
        unit_children: BTreeMap::new(),
    };
    for (unit, old) in &input.units {
        let (converted, map) = convert_unit_mapped(unit, old, &input.taken, &unit_names)?;
        for (k, v) in map.unit_names {
            workspace_map.unit_names.entry(k).or_insert(v);
        }
        workspace_map.unit_children.extend(map.unit_children);
        migrated.merge(converted);
    }
    migrated.merge(convert_store(
        &input.store_declarations,
        &input.store_records,
        &input.now,
        &workspace_map,
    )?);
    if input.ideas_present {
        migrated.merge(convert_ideas(&input.ideas, &input.now, &workspace_map)?);
    }
    migrated.merge(convert_rhythms(&input.rhythms, &input.now)?);
    Ok(migrated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn opaque_lane_journal_item_gets_its_own_record_and_preamble_stays_on_lane() {
        let item = Item {
            kind: Some(Kind::Opaque),
            head: b"@odd note".to_vec(),
            extra_lines: vec![b"  detail line".to_vec(), b"  second detail".to_vec()],
            ..Item::default()
        };
        let art = Art {
            present: true,
            lines: Vec::new(),
            eofnl: true,
            block: Some(BlockKind::LaneJournal),
            preamble: Some(b"# lane journal notes\nkept before entries\n".to_vec()),
            items: vec![item.clone(), item],
            superseded_by: HashMap::new(),
        };
        let preamble = artifact_preamble_lines(&art);
        assert_eq!(
            preamble,
            vec![
                b"# lane journal notes".to_vec(),
                b"kept before entries".to_vec()
            ]
        );
        let recipe = b"@recipe l1\n  BRANCH: main\n\nGOAL ::\n  g\n";
        let mut renames: Vec<Rename> = Vec::new();
        let mut dropped = DroppedCounts::default();
        let mut counts = Counts::default();
        let mut warnings: Vec<Warning> = Vec::new();
        let records = convert_lane_parts(
            b"u1",
            recipe,
            None,
            Some(&art),
            b"l1",
            &[],
            &mut renames,
            &mut dropped,
            &mut counts,
            &mut warnings,
        )
        .expect("lane parts");
        assert_eq!(records.len(), 3);
        let lane = String::from_utf8_lossy(&records[0].1).into_owned();
        assert!(lane.contains("# lane journal notes"), "{lane}");
        assert!(lane.contains("kept before entries"), "{lane}");
        for needle in ["@odd note", "detail line", "second detail"] {
            assert!(
                !lane.contains(needle),
                "lane original took {needle}: {lane}"
            );
        }
        let hex = crate::sha256::hex(b"@odd note\n  detail line\n  second detail");
        let mut expected_slug = b"1970-01-01-opaque-".to_vec();
        expected_slug.extend_from_slice(&hex[..12]);
        let mut expected_key = b"u1/lane/l1/journal/".to_vec();
        expected_key.extend_from_slice(&expected_slug);
        assert_eq!(records[1].0, expected_key);
        let s = String::from_utf8_lossy(&records[1].1).into_owned();
        assert!(s.contains("what: \"@odd note\""), "{s}");
        assert!(s.contains("date: \"1970-01-01\""), "{s}");
        let orig = s
            .find("original ::")
            .map(|at| &s[at..])
            .expect("original block");
        for needle in ["@odd note", "detail line", "second detail"] {
            assert!(orig.contains(needle), "original missing {needle}: {s}");
        }
        assert!(s.contains("_change: \"not_said\""), "{s}");
        assert!(s.contains("_version: \"1\""), "{s}");
        assert!(!s.contains("_born"), "{s}");
        let mut second_key = expected_key;
        second_key.extend_from_slice(b"-2");
        assert_eq!(records[2].0, second_key);
        assert_eq!(counts.original.by_kind.get(b"journal".as_slice()), Some(&6));
        assert!(counts.original.pieces >= 6);
        assert!(counts.original.records >= 3);
        assert_eq!(renames.len(), 2);
        assert_eq!(renames[0].old, b"@odd note");
        assert_eq!(renames[0].new, expected_slug);
        assert!(renames[1].new.ends_with(b"-2"));
    }
}
