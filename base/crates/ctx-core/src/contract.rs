//! The contract between the pure core and the app that runs it: what a decision lacks, the
//! refusal as data, the plan of writes and hooks and turns, the loop's report of the landing,
//! and the typed answer whose wire form is the record's data protocol. Every type here is plain
//! data; the core builds them, the loop carries them out, and the app renders them.

use crate::model::{self, Art, Closer, Kind, State};
use crate::model::{jstr_list, kv_json, str_list_json};
use crate::text::{jbool, jstr, jstr_opt, q_join};

/// A byte string of the data protocol.
pub type Bytes = Vec<u8>;

/// A constructor's refusal: a value that breaks its rule never becomes a newtype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractError {
    /// What the value broke, in one line.
    pub what: &'static str,
}

/// Whether an identifier the record addresses follows its rule: a first ASCII alphanumeric,
/// then ASCII alphanumerics, underscores, and dashes only.
pub fn ident_valid(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0].is_ascii_alphanumeric()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// The full address shape: an owner of lowercase letters, digits, dot, underscore, and dash
/// starting with a letter or digit, a non-empty path, and one token without blanks, control
/// characters, double quotes, or the Unicode blanks the storage library lists.
pub fn ref_shape_ok(r: &[u8]) -> bool {
    if r.iter().any(|&c| c <= 0x20 || c == 0x7f || c == b'"') {
        return false;
    }
    const BLANKS: &[&[u8]] = &[
        b"\xc2\x85",
        b"\xc2\xa0",
        b"\xe1\x9a\x80",
        b"\xe2\x80\x80",
        b"\xe2\x80\x81",
        b"\xe2\x80\x82",
        b"\xe2\x80\x83",
        b"\xe2\x80\x84",
        b"\xe2\x80\x85",
        b"\xe2\x80\x86",
        b"\xe2\x80\x87",
        b"\xe2\x80\x88",
        b"\xe2\x80\x89",
        b"\xe2\x80\x8a",
        b"\xe2\x80\xa8",
        b"\xe2\x80\xa9",
        b"\xe2\x80\xaf",
        b"\xe2\x81\x9f",
        b"\xe3\x80\x80",
    ];
    for b in BLANKS {
        if r.windows(b.len()).any(|w| w == *b) {
            return false;
        }
    }
    let Some(h) = r.iter().position(|&c| c == b'#') else {
        return false;
    };
    if h == 0 || h + 1 >= r.len() {
        return false;
    }
    let owner = &r[..h];
    owner
        .first()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && owner.iter().all(|&c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// A unit's slug: the record's identifier rule, checked once at construction.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Unit(Bytes);

impl Unit {
    /// # Errors
    ///
    /// Returns [`ContractError`] when the value breaks the identifier rule.
    pub fn new(b: &[u8]) -> Result<Unit, ContractError> {
        if ident_valid(b) {
            Ok(Unit(b.to_vec()))
        } else {
            Err(ContractError {
                what: "the unit's identifier rule",
            })
        }
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// One artifact a unit holds, by the record's part vocabulary.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Part(Bytes);

impl Part {
    /// # Errors
    ///
    /// Returns [`ContractError`] for a word outside the part vocabulary.
    pub fn new(b: &[u8]) -> Result<Part, ContractError> {
        match b {
            b"state" | b"backlog" | b"knowledge" | b"journal" => Ok(Part(b.to_vec())),
            _ => Err(ContractError {
                what: "the part vocabulary",
            }),
        }
    }
    pub fn state() -> Part {
        Part(b"state".to_vec())
    }
    pub fn backlog() -> Part {
        Part(b"backlog".to_vec())
    }
    pub fn knowledge() -> Part {
        Part(b"knowledge".to_vec())
    }
    pub fn journal() -> Part {
        Part(b"journal".to_vec())
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// A slug the record addresses: the identifier rule, checked once at construction.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slug(Bytes);

impl Slug {
    /// # Errors
    ///
    /// Returns [`ContractError`] when the value breaks the identifier rule.
    pub fn new(b: &[u8]) -> Result<Slug, ContractError> {
        if ident_valid(b) {
            Ok(Slug(b.to_vec()))
        } else {
            Err(ContractError {
                what: "the slug rule",
            })
        }
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// A full address `<owner>#<path>`, checked once at construction.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ref(Bytes);

impl Ref {
    /// # Errors
    ///
    /// Returns [`ContractError`] when the value breaks the full address shape.
    pub fn new(b: &[u8]) -> Result<Ref, ContractError> {
        if ref_shape_ok(b) {
            Ok(Ref(b.to_vec()))
        } else {
            Err(ContractError {
                what: "the full address shape",
            })
        }
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
    /// The owner before the hash, empty when the value holds none.
    pub fn owner(&self) -> &[u8] {
        self.0
            .iter()
            .position(|&c| c == b'#')
            .map_or(&[][..], |h| &self.0[..h])
    }
}

/// One storage key the loop maps to the placed resolver: `<unit>/<part>` in the record's
/// namespace, or one segment prefix for a promote. The core builds it; the loop reads it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(Bytes);

impl Key {
    pub fn new(b: Bytes) -> Key {
        Key(b)
    }
    pub fn unit_part(unit: &Unit, part: &Part) -> Key {
        Key(q_join(&[unit.as_bytes(), b"/", part.as_bytes()]))
    }
    /// The prefix every one of a unit's keys stands under: `<unit>/`, the listing a bootstrap
    /// reads for leftovers and a unit's parts are found under.
    pub fn unit_prefix(unit: &Unit) -> Key {
        Key(q_join(&[unit.as_bytes(), b"/"]))
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
    /// The key's first segment: for the record's keys, the unit the landing guard checks a plan
    /// against; the module namespace is the store handle's own, never the key's.
    pub fn first_segment(&self) -> &[u8] {
        self.0
            .iter()
            .position(|&c| c == b'/')
            .map_or(&self.0[..], |i| &self.0[..i])
    }
}

/// A stored value's fingerprint, the conditional write's expectation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fingerprint(Bytes);

impl Fingerprint {
    pub fn new(b: Bytes) -> Fingerprint {
        Fingerprint(b)
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// What one decision lacks, in the store contract's words over the core's own keys and, beside
/// storage, the text of a workspace file, standard input, and a question to an owner. A lack is a
/// request, never a failure; the loop answers it and calls the decision again from the top with
/// the grown data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lacked {
    /// Get these keys as one group, in this order: one call, answered whole.
    Group { keys: Vec<Key> },
    /// List this prefix: the keys the namespace holds under it, in the store's key order.
    Prefix { prefix: Key },
    /// Scan the namespace whole: every key it holds with its value.
    Scan,
    /// Search the namespace: the mode the driver registers, the limit the app canonicalized, and
    /// the query.
    Search {
        mode: Bytes,
        limit: Option<Bytes>,
        query: Bytes,
    },
    /// The capability probe: whether the driver declares this token.
    Capability { name: Bytes },
    /// The driver's search mode registry, one name and its description per mode.
    Modes,
    /// The text of a workspace file outside the store, by its workspace-relative path, absent
    /// when the folder holds none.
    File { path: Bytes },
    /// Standard input's bytes.
    Stdin,
    /// A question put to an owner: whether this full address exists.
    Address { address: Ref },
    /// A question put to an owner: the version-control state of the folder the loop works in.
    VersionControl,
}

/// What an address question answered: the owner and its get verb, or the exact miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressOutcome {
    /// The owner answered its get: the address exists.
    Seen,
    /// No installed module carries the owner's name.
    NoSuchOwner,
    /// The owner is installed and has no get verb.
    NoGetVerb,
    /// The owner answered and the target is absent.
    Missing,
}

/// A read the storage answered with a refusal: the exit code the call ended with and the line it
/// printed, byte for byte, as values. A failed answer is never read as absent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFailed {
    /// The exit code the call ended with: 2, 126, and 127 among them.
    pub code: i32,
    /// The line the call printed, the loop's bytes carried as a value.
    pub line: Bytes,
}

/// A group's answer: every key's value in the asked order, absent recorded as such, or the group
/// as a whole failed with the storage's exit code and line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupAnswer {
    Keys(Vec<Option<Bytes>>),
    Failed(ReadFailed),
}

/// A prefix's answer: its keys in the store's order, or the listing failed with the storage's
/// exit code and line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListAnswer {
    Keys(Vec<Bytes>),
    Failed(ReadFailed),
}

/// One fetched round's answer to one ask, one variant for each lack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The group's keys in the asked order; absence is recorded, a failed call is the group's.
    Group { keys: Vec<Key>, answer: GroupAnswer },
    /// The prefix's keys, or its listing's failure.
    Prefix { prefix: Key, answer: ListAnswer },
    /// The namespace's keys and values, in the store's key order.
    Scan { items: Vec<(Bytes, Bytes)> },
    /// The search's raw answer, the driver's own bytes.
    Search {
        mode: Bytes,
        limit: Option<Bytes>,
        query: Bytes,
        answer: Bytes,
    },
    /// The capability probe's answer: declared, or not.
    Capability { name: Bytes, declared: bool },
    /// The search mode registry, one name and its description per line.
    Modes { registry: Bytes },
    /// The workspace file's text, or `None` when the folder holds none.
    File { path: Bytes, text: Option<Bytes> },
    /// Standard input's bytes.
    Stdin { bytes: Bytes },
    /// One address's existence.
    Address {
        address: Ref,
        outcome: AddressOutcome,
    },
    /// The version-control state of the folder the loop works in: today's branch line, or `none`
    /// when no repository answers.
    VersionControl { branch: Bytes },
}

/// The data handed to a decision: every answer the loop gave, in ask order. A key never answered
/// reads as `None`, told apart from a key answered and absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Data {
    asks: Vec<Ask>,
}

/// One fetched artifact's bytes, or its recorded absence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetched<'a> {
    Absent,
    Value(&'a [u8]),
}

impl Data {
    pub fn new() -> Data {
        Data::default()
    }
    pub fn with(asks: Vec<Ask>) -> Data {
        Data { asks }
    }
    pub fn add(&mut self, ask: Ask) {
        self.asks.push(ask);
    }
    pub fn asks(&self) -> &[Ask] {
        &self.asks
    }
    /// The answer to exactly this group, when that group was asked: the whole ask, its failure
    /// included, so a failed group is never read as an absent key.
    pub fn group(&self, keys: &[Key]) -> Option<&GroupAnswer> {
        for ask in &self.asks {
            if let Ask::Group {
                keys: asked,
                answer,
            } = ask
            {
                if asked == keys {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The answer to exactly this prefix, when it was asked.
    pub fn prefix(&self, prefix: &Key) -> Option<&ListAnswer> {
        for ask in &self.asks {
            if let Ask::Prefix {
                prefix: asked,
                answer,
            } = ask
            {
                if asked == prefix {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// One key's answer from the first successful group that held it: `None` when no successful
    /// group asked it, which can never be confused with a key asked and absent.
    pub fn value(&self, key: &Key) -> Option<Fetched<'_>> {
        for ask in &self.asks {
            if let Ask::Group {
                keys,
                answer: GroupAnswer::Keys(vals),
            } = ask
            {
                for (i, k) in keys.iter().enumerate() {
                    if k == key {
                        return Some(
                            vals.get(i)
                                .and_then(|v| v.as_deref())
                                .map_or(Fetched::Absent, Fetched::Value),
                        );
                    }
                }
            }
        }
        None
    }
    /// One address's outcome, when it was asked.
    pub fn address(&self, r: &Ref) -> Option<AddressOutcome> {
        for ask in &self.asks {
            if let Ask::Address { address, outcome } = ask {
                if address == r {
                    return Some(*outcome);
                }
            }
        }
        None
    }
    /// The version-control branch line, when it was asked.
    pub fn branch(&self) -> Option<&[u8]> {
        for ask in &self.asks {
            if let Ask::VersionControl { branch } = ask {
                return Some(branch);
            }
        }
        None
    }
}

/// The layer that refuses, since two layers refuse in one verb with different prefixes today:
/// `task add` from the app's checks, `task.add` from the record's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Verb(TaskVerb),
    Function(Function),
}

/// The eight task verbs, by the app's word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskVerb {
    Add,
    Update,
    Start,
    Complete,
    Reopen,
    Drop,
    List,
    Show,
}

impl TaskVerb {
    pub fn name(&self) -> &'static [u8] {
        match self {
            TaskVerb::Add => b"add",
            TaskVerb::Update => b"update",
            TaskVerb::Start => b"start",
            TaskVerb::Complete => b"complete",
            TaskVerb::Reopen => b"reopen",
            TaskVerb::Drop => b"drop",
            TaskVerb::List => b"list",
            TaskVerb::Show => b"show",
        }
    }
}

/// The record's functions, by the name its data protocol prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    SessionCreate,
    TaskAdd,
    TaskUpdate,
    TaskStart,
    TaskComplete,
    TaskReopen,
    TaskDrop,
    TaskGet,
    TaskList,
}

impl Function {
    pub fn name(&self) -> &'static [u8] {
        match self {
            Function::SessionCreate => b"session.create",
            Function::TaskAdd => b"task.add",
            Function::TaskUpdate => b"task.update",
            Function::TaskStart => b"task.start",
            Function::TaskComplete => b"task.complete",
            Function::TaskReopen => b"task.reopen",
            Function::TaskDrop => b"task.drop",
            Function::TaskGet => b"task.get",
            Function::TaskList => b"task.list",
        }
    }
}

impl Label {
    /// The prefix a refusal line opens with, without its colon.
    pub fn bytes(&self) -> Bytes {
        match self {
            Label::Verb(v) => q_join(&[b"task ", v.name()]),
            Label::Function(f) => f.name().to_vec(),
        }
    }
}

/// A stable byte code the app maps to an exit class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code(&'static [u8]);

impl Code {
    pub const fn new(s: &'static [u8]) -> Code {
        Code(s)
    }
    pub fn as_bytes(&self) -> &'static [u8] {
        self.0
    }
}

pub const ERR_INVALID_ARGUMENT: Code = Code::new(b"ERR_INVALID_ARGUMENT");
pub const ERR_ENTITY_NOT_FOUND: Code = Code::new(b"ERR_ENTITY_NOT_FOUND");
pub const ERR_ENTITY_EXISTS: Code = Code::new(b"ERR_ENTITY_EXISTS");
pub const ERR_INVALID_TRANSITION: Code = Code::new(b"ERR_INVALID_TRANSITION");
pub const ERR_UNIT_CLOSED: Code = Code::new(b"ERR_UNIT_CLOSED");
pub const ERR_STORAGE_READ: Code = Code::new(b"ERR_STORAGE_READ");
pub const ERR_STORAGE_WRITE: Code = Code::new(b"ERR_STORAGE_WRITE");
pub const ERR_STORAGE_CORRUPT: Code = Code::new(b"ERR_STORAGE_CORRUPT");
pub const ERR_CAPABILITY_UNSUPPORTED: Code = Code::new(b"ERR_CAPABILITY_UNSUPPORTED");

/// A refusal returned instead of a plan: its label, its code, and the reason without either.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub label: Label,
    pub code: Code,
    pub reason: Bytes,
    /// The storage's own refusal of a read, when that is why this refusal stands: its exit code
    /// and its line as values. A failed read is never absent, and the command line ends with that
    /// code as today.
    pub read: Option<ReadFailed>,
}

impl Refusal {
    pub fn new(label: Label, code: Code, reason: &[u8]) -> Refusal {
        Refusal {
            label,
            code,
            reason: reason.to_vec(),
            read: None,
        }
    }
    /// The refusal of a read the storage failed: the call's exit code and its line travel as
    /// values, and no sentence is made here.
    pub fn unreadable(label: Label, failed: ReadFailed) -> Refusal {
        Refusal {
            label,
            code: ERR_STORAGE_READ,
            reason: Vec::new(),
            read: Some(failed),
        }
    }
    /// The record's lookup miss: `<kind> '<name>' not found in unit '<unit>'`.
    pub fn missing(label: Label, kind: &[u8], name: &[u8], unit: &[u8]) -> Refusal {
        Refusal::new(
            label,
            ERR_ENTITY_NOT_FOUND,
            &q_join(&[kind, b" '", name, b"' not found in unit '", unit, b"'"]),
        )
    }
    /// The record's status-move miss: `task '<slug>' is <status>; <verb> moves only from ...`.
    pub fn transition(
        label: Label,
        slug: &[u8],
        status: &[u8],
        allowed: &[&[u8]],
        verb: &[u8],
    ) -> Refusal {
        let words: Vec<&[u8]> = allowed.to_vec();
        let mut joined = Vec::new();
        for (i, w) in words.iter().enumerate() {
            if i > 0 {
                joined.extend_from_slice(b" or ");
            }
            joined.extend_from_slice(w);
        }
        Refusal::new(
            label,
            ERR_INVALID_TRANSITION,
            &q_join(&[
                b"task '",
                slug,
                b"' is ",
                status,
                b"; ",
                verb,
                b" moves only from ",
                &joined,
            ]),
        )
    }
}

/// What a decision returned: a lack, a refusal, or the plan to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Lacked(Lacked),
    Refused(Refusal),
    Planned(Plan),
}

/// The writes a decision means, in today's store contract's words: whole documents, one batch
/// per module namespace, all or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    Put {
        key: Key,
        value: Bytes,
    },
    Delete {
        key: Key,
    },
    Cond {
        key: Key,
        expect: Fingerprint,
        value: Bytes,
    },
    Promote {
        prefix: Key,
    },
}

/// The upkeep call a verb has, none among the eight task verbs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upkeep {
    Health,
    Leftovers,
    Sweep { args: Vec<Bytes> },
}

/// One hook point the app tells after its answer, through the loop's telling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookTell {
    pub point: HookPoint,
    pub pairs: Vec<(&'static [u8], Bytes)>,
}

/// A hook point of the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookPoint {
    TaskLanding,
}

impl HookPoint {
    pub fn name(&self) -> &'static [u8] {
        match self {
            HookPoint::TaskLanding => b"task-landing",
        }
    }
}

/// The plan the loop carries out: its writes, its one upkeep call where a verb has one, and the
/// hook points it hands back for the app to tell after its answer. The turn is never the plan's:
/// the job names the set the loop takes, and the loop refuses a write outside it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Plan {
    pub writes: Vec<Write>,
    pub upkeep: Option<Upkeep>,
    pub hooks: Vec<HookTell>,
}

impl Plan {
    /// A read's plan: no write, no hook.
    pub fn read() -> Plan {
        Plan::default()
    }
    /// A write's plan: the writes, in landing order.
    pub fn write(writes: Vec<Write>) -> Plan {
        Plan {
            writes,
            upkeep: None,
            hooks: Vec::new(),
        }
    }
    /// A write's value, when the plan puts one under this key.
    pub fn put(&self, key: &Key) -> Option<&[u8]> {
        for w in &self.writes {
            match w {
                Write::Put { key: k, value } if k == key => return Some(value),
                Write::Cond { key: k, value, .. } if k == key => return Some(value),
                _ => {}
            }
        }
        None
    }
}

/// What the storage answered to a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    All,
    NotAtAll { refusal: Refusal },
}

/// The upkeep call's answer, when one was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpkeepAnswer {
    pub ok: bool,
    pub answer: Bytes,
}

/// One hook point's fate from the loop's telling: told, or the hook refused the point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookOutcome {
    pub point: HookPoint,
    pub told: bool,
}

/// The storage layer's own notice, as a kind the app renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    DeprecatedRoot,
}

/// The loop's report of what happened to a plan: the writes' landing, the upkeep answer, and the
/// storage's notice. A hook's fate is not part of the landing: the app prints its answer first and
/// then calls the loop's telling, so the fates are [`HookOutcome`]s the telling answers with,
/// after no landing can change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    pub writes: Landed,
    pub upkeep: Option<UpkeepAnswer>,
    pub notice: Option<Notice>,
}

impl Landing {
    /// The batch landed whole with no upkeep and no hook told.
    pub fn all() -> Landing {
        Landing {
            writes: Landed::All,
            upkeep: None,
            notice: None,
        }
    }
    pub fn landed(&self) -> bool {
        matches!(self.writes, Landed::All)
    }
}

/// Which of today's two task JSON shapes an answer carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskShape {
    Full,
    Item,
}

/// One task as the record's data protocol prints it, every field the full shape holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub slug: Bytes,
    pub ordinal: usize,
    pub status: Bytes,
    pub objective: Bytes,
    pub refs: Vec<Bytes>,
    pub description: Option<Bytes>,
    pub criteria: Option<Bytes>,
    pub details: Option<Bytes>,
    pub extra_fields: Vec<(Bytes, Bytes)>,
    pub head_text: Option<Bytes>,
    pub extra_lines: Vec<Bytes>,
    pub next: Option<Kind>,
}

impl Task {
    /// The task at one item of a parsed backlog.
    pub fn of(a: &Art, i: usize) -> Option<Task> {
        let it = a.items.get(i)?;
        Some(Task {
            slug: it.slug().to_vec(),
            ordinal: i + 1,
            status: it.status().to_vec(),
            objective: it.objective.clone().unwrap_or_default(),
            refs: it.refs.clone(),
            description: it.desc.clone(),
            criteria: it.crit.clone(),
            details: it.det.clone(),
            extra_fields: it.extra_fields.clone(),
            head_text: it.head_text.clone(),
            extra_lines: it.extra_lines.clone(),
            next: model::next_kind(a, i),
        })
    }
    fn wire(&self, shape: TaskShape) -> Bytes {
        let item = q_join(&[
            b"{\"slug\":",
            &jstr(&self.slug),
            b",\"status\":",
            &jstr(&self.status),
            b",\"objective\":",
            &jstr(&self.objective),
            b"}",
        ]);
        if shape == TaskShape::Item {
            return item;
        }
        let mut o = q_join(&[
            b"{\"slug\":",
            &jstr(&self.slug),
            b",\"ordinal\":",
            self.ordinal.to_string().as_bytes(),
            b",\"status\":",
            &jstr(&self.status),
            b",\"objective\":",
            &jstr(&self.objective),
            b",\"refs\":[",
            &jstr_list(&self.refs),
            b"]",
            b",\"description\":",
            &jstr_opt(self.description.as_deref()),
            b",\"criteria\":",
            &jstr_opt(self.criteria.as_deref()),
            b",\"details\":",
            &jstr_opt(self.details.as_deref()),
            b",\"extra_fields\":",
            &kv_json(&self.extra_fields),
            b",\"head_text\":",
            &jstr_opt(self.head_text.as_deref()),
            b",\"extra_lines\":",
            &str_list_json(&self.extra_lines),
            b",\"next\":",
            &kind_json(self.next),
        ]);
        o.push(b'}');
        o
    }
}

/// One journal entry as the record's data protocol prints it without its closure fields.
#[derive(Clone, Debug)]
pub struct Entry {
    pub slug: Bytes,
    pub occurrence: usize,
    pub seq: usize,
    pub anchor: Option<Bytes>,
    pub what: Option<Bytes>,
    pub group: Option<Bytes>,
    pub rhythm: Option<Bytes>,
    pub knowledge: bool,
    pub thread: Option<Bytes>,
    pub legacy_status: Option<Bytes>,
    pub refs: Vec<Bytes>,
    pub closers: Vec<Closer>,
    pub extra_fields: Vec<(Bytes, Bytes)>,
    pub head_text: Option<Bytes>,
    pub extra_lines: Vec<Bytes>,
    pub next: Option<Kind>,
}

impl Entry {
    pub fn of(a: &Art, i: usize) -> Option<Entry> {
        let it = a.items.get(i)?;
        Some(Entry {
            slug: it.slug().to_vec(),
            occurrence: it.occurrence,
            seq: i + 1,
            anchor: it.anchor.clone(),
            what: it.what.clone(),
            group: it.group.clone(),
            rhythm: it.rhythm.clone(),
            knowledge: it.know,
            thread: it.thread.clone(),
            legacy_status: it.legacy_status.clone(),
            refs: it.refs.clone(),
            closers: it.closers.clone(),
            extra_fields: it.extra_fields.clone(),
            head_text: it.head_text.clone(),
            extra_lines: it.extra_lines.clone(),
            next: model::next_kind(a, i),
        })
    }
    /// The record's data protocol bytes for this entry, without its closure fields.
    pub fn wire(&self) -> Bytes {
        let mut closers = vec![b'['];
        for (i, c) in self.closers.iter().enumerate() {
            if i > 0 {
                closers.push(b',');
            }
            closers.extend_from_slice(&model::closer_json(c));
        }
        closers.push(b']');
        let mut o = q_join(&[
            b"{\"kind\":\"entry\",\"slug\":",
            &jstr(&self.slug),
            b",\"occurrence\":",
            self.occurrence.to_string().as_bytes(),
            b",\"seq\":",
            self.seq.to_string().as_bytes(),
            b",\"anchor\":",
            &jstr_opt(self.anchor.as_deref()),
            b",\"what\":",
            &jstr_opt(self.what.as_deref()),
            b",\"group\":",
            &jstr_opt(self.group.as_deref()),
            b",\"rhythm\":",
            &jstr_opt(self.rhythm.as_deref()),
            b",\"knowledge\":",
            jbool(self.knowledge),
            b",\"thread\":",
            &jstr_opt(self.thread.as_deref()),
            b",\"legacy_status\":",
            &jstr_opt(self.legacy_status.as_deref()),
            b",\"refs\":[",
            &jstr_list(&self.refs),
            b"]",
            b",\"closers\":",
            &closers,
            b",\"extra_fields\":",
            &kv_json(&self.extra_fields),
            b",\"head_text\":",
            &jstr_opt(self.head_text.as_deref()),
            b",\"extra_lines\":",
            &str_list_json(&self.extra_lines),
            b",\"next\":",
            &kind_json(self.next),
        ]);
        o.push(b'}');
        o
    }
}

fn kind_json(k: Option<Kind>) -> Bytes {
    match k {
        Some(Kind::Task) => jstr(b"task"),
        Some(Kind::Finding) => jstr(b"finding"),
        Some(Kind::Entry) => jstr(b"entry"),
        Some(Kind::Anchor) => jstr(b"anchor"),
        Some(Kind::Opaque) => jstr(b"opaque"),
        None => b"null".to_vec(),
    }
}

/// The answer as data. `wire` is its record data protocol form, the only bytes the core makes;
/// every human byte and every exit code is the app's.
#[expect(
    clippy::large_enum_variant,
    reason = "one answer is built per verb and moved once to the app, never held in a collection or a loop; boxing a variant would only hide the plain data the app destructures"
)]
#[derive(Clone, Debug)]
pub enum Answer {
    Bootstrapped {
        unit: Unit,
        state: State,
    },
    Task {
        unit: Unit,
        task: Task,
        shape: TaskShape,
    },
    TaskCompleted {
        unit: Unit,
        task: Task,
        receipt: Entry,
    },
    TaskDropped {
        unit: Unit,
        slug: Bytes,
        receipt: Entry,
    },
    TaskList {
        unit: Unit,
        tasks: Vec<Task>,
    },
}

impl Answer {
    /// The record's data protocol bytes, no trailing newline: the app's line is its own.
    pub fn wire(&self) -> Bytes {
        match self {
            Answer::Bootstrapped { unit, state } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"state\":",
                &model::state_json(unit.as_bytes(), state),
                b"}",
            ]),
            Answer::Task { unit, task, shape } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"task\":",
                &task.wire(*shape),
                b"}",
            ]),
            Answer::TaskCompleted {
                unit,
                task,
                receipt,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"task\":",
                &task.wire(TaskShape::Item),
                b",\"receipt\":",
                &receipt.wire(),
                b"}",
            ]),
            Answer::TaskDropped {
                unit,
                slug,
                receipt,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"slug\":",
                &jstr(slug),
                b",\"receipt\":",
                &receipt.wire(),
                b"}",
            ]),
            Answer::TaskList { unit, tasks } => {
                let mut list = vec![b'['];
                for (i, t) in tasks.iter().enumerate() {
                    if i > 0 {
                        list.push(b',');
                    }
                    list.extend_from_slice(&t.wire(TaskShape::Item));
                }
                list.push(b']');
                q_join(&[
                    b"{\"unit\":",
                    &jstr(unit.as_bytes()),
                    b",\"tasks\":",
                    &list,
                    b"}",
                ])
            }
        }
    }
}
