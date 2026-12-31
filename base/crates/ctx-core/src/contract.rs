//! The contract between the pure core and the app that runs it: what a decision lacks, the
//! refusal as data, the plan of writes and hooks and turns, the loop's report of the landing,
//! and the typed answer whose wire form is the record's data protocol. Every type here is plain
//! data; the core builds them, the loop carries them out, and the app renders them.

use std::collections::HashMap;

use crate::model::{self, Art, Closer, Kind, State};
use crate::text::q_join;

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
                what: "malformed-unit",
            })
        }
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// The named set a write job's turn needs before its first read: the units its plan writes, or
/// the one namespace the store handle answers for, whose library lock is the turn's second kind
/// of filling. A read names no set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnSet {
    /// The units, taken in name order, each once.
    Units(Vec<Unit>),
    /// The one namespace the job's storage answers for: its library lock is the set's filling,
    /// and a plan cannot widen it, every key lying in the handle's own namespace.
    Namespace(Bytes),
    /// The door's own namespace: guarded as the library set is, its writes held inside the handle's
    /// namespace, and no lock taken above the driver, whose own call is the only turn the doorway
    /// ever took.
    Door(Bytes),
    /// One workspace file outside the store, by its workspace-relative path: the drawer's
    /// configuration lock is taken at the file's folder before the first read, held through the
    /// landing, and the plan writes that one file.
    File(Bytes),
}

impl TurnSet {
    /// A read's set: no turn is taken.
    pub fn none() -> TurnSet {
        TurnSet::Units(Vec::new())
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
                what: "part-vocabulary",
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
            Err(ContractError { what: "slug-rule" })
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
                what: "address-shape",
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
    /// A module's own data read, in the store contract's words: the whole call the doorway hands
    /// the resolver, answered with the driver's own bytes.
    Data { call: DataCall },
    /// Get these keys as one group, in this order: one call, answered whole.
    Group { keys: Vec<Key> },
    /// Get each of these groups in this order, each its own call as a lone group is asked, and
    /// each answered as one: a set named at once, so the decision is not run again for every
    /// group while the storage calls stay the same. The loop stops at the first group that
    /// fails, as a decision that reads one at a time stops at its refusal.
    Groups { groups: Vec<Vec<Key>> },
    /// List this prefix: the keys the namespace holds under it, in the store's key order.
    Prefix { prefix: Key },
    /// List this prefix whole: the same one listing, its answer refused when the flattener cannot
    /// read it completely, as the store verbs' key reads were.
    PrefixChecked { prefix: Key },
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
    /// The store's own search mode registry: the same `modes` call, read through the store
    /// client's resolver, its failure carried as values rather than read as an empty registry.
    StoreModes,
    /// The text of a workspace file outside the store, by its workspace-relative path, absent
    /// when the folder holds none.
    File { path: Bytes },
    /// The storage resolver's answer to whether a driver resolves at all: the configuration
    /// hook's `driver-resolver resolve <driver>`.
    Resolved { driver: Bytes },
    /// The storage resolver's move state: the hook's `driver-resolver move-state`, held while a
    /// move runs.
    MoveState,
    /// The storage core's declaration listing: the hook's `store-data --list`, one namespace a
    /// line.
    Declarations,
    /// The storage resolver's listing of one namespace through one driver: the hook's
    /// `driver-resolver --driver=<driver> store.list <namespace>`.
    DriverKeys { driver: Bytes, namespace: Bytes },
    /// Standard input's bytes.
    Stdin,
    /// A question put to an owner: whether this full address exists.
    Address { address: Ref },
    /// A question put to the owner a retired spelling names: the full address it is written as.
    RefFull { value: Bytes },
    /// A question put to an owner: the version-control state of the folder the loop works in.
    VersionControl,
    /// A question put to the rhythm's owner: the steps the named rhythm defines, in their 1 to N
    /// order, and the name its own declaration carries.
    Rhythm { name: Bytes },
    /// A question put to the rhythm's source in the record's own words: the rhythm in force for
    /// the named stamp. No name asks only whether the workspace has a rhythm source at all, which
    /// the line and the board read before any rhythm file.
    RhythmInForce { name: Option<Bytes> },
    /// A question put to the rhythm's owner: the effective copy's text for this name.
    RhythmText { name: Bytes },
    /// A question put to the rhythm's owner: every effective rhythm in list order and every file
    /// the rhythm roots hold that never lists.
    RhythmCatalog,
    /// The storage resolver's capability handshake: whether the configured driver is present and
    /// what it declares.
    Descriptor,
    /// The storage resolver's health probe of one namespace.
    Health { namespace: Bytes },
    /// The storage resolver's leftovers probe of one namespace.
    Leftovers { namespace: Bytes },
    /// The fingerprint a value already read holds: the hash of the bytes the loop's read of this
    /// key answered, so a conditional write carries exactly the value the decision saw.
    Fingerprint { key: Key },
}

impl Lacked {
    /// The lack in the loop's own words, as the repeated-lack refusal names it.
    pub fn describe(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Lacked::Data { call } => match call {
                DataCall::Get { keys } => {
                    out.extend_from_slice(b"data get ");
                    out.extend_from_slice(&joined_keys(keys));
                }
                DataCall::List { prefix } => {
                    out.extend_from_slice(b"data list ");
                    out.extend_from_slice(prefix.as_bytes());
                }
                DataCall::Scan => out.extend_from_slice(b"data scan"),
                DataCall::Search { mode, query, .. } => {
                    out.extend_from_slice(b"data search ");
                    out.extend_from_slice(mode);
                    out.push(b' ');
                    out.extend_from_slice(query);
                }
                DataCall::Place => out.extend_from_slice(b"data place"),
            },
            Lacked::Group { keys } => {
                out.extend_from_slice(b"get ");
                out.extend_from_slice(&joined_keys(keys));
            }
            Lacked::Groups { groups } => {
                out.extend_from_slice(b"get-groups ");
                for (i, keys) in groups.iter().enumerate() {
                    if i > 0 {
                        out.extend_from_slice(b"; ");
                    }
                    out.extend_from_slice(&joined_keys(keys));
                }
            }
            Lacked::Prefix { prefix } => {
                out.extend_from_slice(b"list ");
                out.extend_from_slice(prefix.as_bytes());
            }
            Lacked::PrefixChecked { prefix } => {
                out.extend_from_slice(b"list-checked ");
                out.extend_from_slice(prefix.as_bytes());
            }
            Lacked::Scan => out.extend_from_slice(b"scan"),
            Lacked::Search { mode, query, .. } => {
                out.extend_from_slice(b"search ");
                out.extend_from_slice(mode);
                out.push(b' ');
                out.extend_from_slice(query);
            }
            Lacked::Capability { name } => {
                out.extend_from_slice(b"capability ");
                out.extend_from_slice(name);
            }
            Lacked::Modes => out.extend_from_slice(b"modes"),
            Lacked::StoreModes => out.extend_from_slice(b"store-modes"),
            Lacked::File { path } => {
                out.extend_from_slice(b"file ");
                out.extend_from_slice(path);
            }
            Lacked::Resolved { driver } => {
                out.extend_from_slice(b"resolve ");
                out.extend_from_slice(driver);
            }
            Lacked::MoveState => out.extend_from_slice(b"move-state"),
            Lacked::Declarations => out.extend_from_slice(b"declarations"),
            Lacked::DriverKeys { driver, namespace } => {
                out.extend_from_slice(b"list ");
                out.extend_from_slice(namespace);
                out.extend_from_slice(b" through ");
                out.extend_from_slice(driver);
            }
            Lacked::Stdin => out.extend_from_slice(b"stdin"),
            Lacked::Address { address } => {
                out.extend_from_slice(b"address ");
                out.extend_from_slice(address.as_bytes());
            }
            Lacked::RefFull { value } => {
                out.extend_from_slice(b"ref-full ");
                out.extend_from_slice(value);
            }
            Lacked::VersionControl => out.extend_from_slice(b"version-control"),
            Lacked::Rhythm { name } => {
                out.extend_from_slice(b"rhythm ");
                out.extend_from_slice(name);
            }
            Lacked::RhythmInForce { name } => {
                out.extend_from_slice(b"rhythm-in-force ");
                match name {
                    Some(n) => out.extend_from_slice(n),
                    None => out.extend_from_slice(b"none"),
                }
            }
            Lacked::RhythmText { name } => {
                out.extend_from_slice(b"rhythm-text ");
                out.extend_from_slice(name);
            }
            Lacked::RhythmCatalog => out.extend_from_slice(b"rhythm-catalog"),
            Lacked::Descriptor => out.extend_from_slice(b"capability"),
            Lacked::Health { namespace } => {
                out.extend_from_slice(b"health ");
                out.extend_from_slice(namespace);
            }
            Lacked::Leftovers { namespace } => {
                out.extend_from_slice(b"leftovers ");
                out.extend_from_slice(namespace);
            }
            Lacked::Fingerprint { key } => {
                out.extend_from_slice(b"fingerprint ");
                out.extend_from_slice(key.as_bytes());
            }
        }
        out
    }
}

/// Keys joined by a comma in their asked order.
fn joined_keys(keys: &[Key]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(key.as_bytes());
    }
    out
}

/// A module's own data read, in the store contract's words: the whole call the doorway hands the
/// resolver, the answer the driver returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataCall {
    /// One raw get of these keys in this order: one key's bytes, or the batched items answer.
    Get { keys: Vec<Key> },
    /// One listing of this prefix.
    List { prefix: Key },
    /// One scan of the namespace.
    Scan,
    /// One exact search: the mode, the limit, and the query.
    Search {
        mode: Bytes,
        limit: Option<Bytes>,
        query: Bytes,
    },
    /// The driver's place answer for the caller's namespace: its `storage.place` bytes unread.
    Place,
}

/// A data read's answer: the driver's whole answer, or its exit code and line as values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataReadAnswer {
    Bytes(Bytes),
    Failed(ReadFailed),
}

/// A data operation's answer as data, its text and exit code the app's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataAnswer {
    /// The driver's whole answer bytes: a get, list, scan, search, or place as the driver
    /// returned it.
    Bytes(Bytes),
    /// One key's fingerprint read: every key in the asked order, its raw value or its absence.
    Fingerprints(Vec<DataEntry>),
    /// A write the plan landed: the namespace, the key a put or delete acted on, or the batch's
    /// action count.
    Written {
        namespace: Bytes,
        key: Option<Key>,
        actions: Option<u64>,
    },
    /// The declaration's field lines.
    Fields {
        namespace: Bytes,
        fields: Vec<Bytes>,
    },
    /// record-get: the stored record the read answered, its text the app's.
    RecordGot {
        namespace: Bytes,
        key: Key,
        record: Bytes,
    },
    /// record-get: the removed address's answer line from its fixed removal record.
    RecordRemoved { line: Bytes },
    /// record-write: the door's answer lines in request order.
    RecordWrote { lines: Bytes },
    /// record-put and record-set: the record the conditional write landed.
    RecordWritten {
        namespace: Bytes,
        key: Key,
        record: Bytes,
    },
    /// record-check: the record a write would store and the state it would take.
    RecordChecked {
        namespace: Bytes,
        key: Key,
        state: Bytes,
        record: Bytes,
    },
}

/// One key a fingerprint read answered: the key, and its raw value when the store holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataEntry {
    pub key: Key,
    pub value: Option<Bytes>,
}

/// One step of a rhythm as its owner reads it: the step's number, its gate, and the outcome the
/// gate names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmStep {
    pub step: u64,
    pub gate: Bytes,
    pub outcome: Bytes,
}

/// What the rhythm's owner answered: the effective rhythm's declared name and its steps, or that
/// no rhythm of that name is in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmAnswer {
    Steps {
        declared: Bytes,
        steps: Vec<RhythmStep>,
    },
    Missing,
}

/// What the workspace's rhythm source answers about the rhythm in force: whether any source is
/// there at all, and, when a name is asked, that rhythm's declared name and steps or that the
/// name is not in force. The record's own words ask for the rhythm in force, never for a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmInForce {
    /// No rhythm source in this workspace: no line, and no stamp check reads a rhythm file.
    Absent,
    /// A rhythm source is present and no name was asked.
    Present,
    /// The named rhythm: its declared name and its steps in their 1 to N order.
    Steps {
        declared: Bytes,
        steps: Vec<RhythmStep>,
    },
    /// A rhythm source is present and the named rhythm is not in force.
    Missing,
}

/// Where a listed rhythm's effective copy was found: the workspace's own root, the extension
/// root, or the binary's builtin body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhythmOrigin {
    Workspace,
    Extension,
    Builtin,
}

/// One rhythm the list shows: its name, the effective copy's origin, whether a copy of that name
/// also sits under the extension root and in the binary, and what its own lines say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmLine {
    pub name: Bytes,
    pub origin: RhythmOrigin,
    pub extension_copy: bool,
    pub builtin_copy: bool,
    pub use_when: Bytes,
    pub activation: Bytes,
    pub defects: Vec<Bytes>,
}

/// The rhythm list's answer: every effective rhythm in list order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RhythmCatalog {
    pub rhythms: Vec<RhythmLine>,
}

/// The effective copy of a rhythm as the loop read it: its text, absent when no rhythm of that
/// name is in force, or unreadable when the file was found and its read failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmText {
    Text(Bytes),
    Missing,
    Unreadable,
}

/// The line `ctx rhythm current` prints, as data: the rhythm source's presence, then what the last
/// stamped entry makes of the effective rhythm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RhythmCurrent {
    /// No rhythm source is present: no line.
    Absent,
    /// No entry carries a stamp.
    None,
    /// A stamp the rhythm's steps hold; the next gate is absent at its last step.
    At {
        name: Bytes,
        step: Bytes,
        gate: Bytes,
        entry: Bytes,
        next: Option<RhythmStep>,
    },
    /// A stamp that matches no step of the effective rhythm, or a shape the grammar refuses.
    Stale {
        stamp: Bytes,
        entry: Bytes,
        first: Bytes,
    },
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

/// The answer to a retired spelling's full-address question: the owner does not spell the value,
/// the full address it is written as, or a spelling the owner reads whose address is not an
/// address, which is the value's own malformed shape rather than another class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefAnswer {
    /// The value is no spelling of the owner's: the check reads it as another class.
    NotOurs,
    /// The full address the owner writes for the spelling.
    Full(Bytes),
    /// The value is the owner's spelling form and the address it composes is not an address.
    Rejected,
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

/// A read that failed and the call whose line carries it: the failure-carrying answers of the
/// rhythm and address owners keep both so a decision refuses with the storage's own line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFailure {
    pub call: ReadCall,
    pub failed: ReadFailed,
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

/// What a search call answered: the flattened `results.<n>.<field>` lines the driver's answer
/// holds, a well formed driver answer the flattener could not read, or the call's own failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchAnswer {
    Lines(Bytes),
    Malformed,
    Failed(ReadFailed),
}

/// A workspace file's answer: its text, its absence, or the file that is there and cannot be
/// read. The core's own checks (a NUL byte, invalid UTF-8) run on the text; the loop composes no
/// sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileAnswer {
    Text(Bytes),
    Absent,
    Unreadable,
}

/// One fetched round's answer to one ask, one variant for each lack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// A module's own data read: the whole call, and the driver's answer to it.
    Data {
        call: DataCall,
        answer: DataReadAnswer,
    },
    /// The group's keys in the asked order; absence is recorded, a failed call is the group's.
    Group { keys: Vec<Key>, answer: GroupAnswer },
    /// The prefix's keys, or its listing's failure.
    Prefix { prefix: Key, answer: ListAnswer },
    /// The prefix's whole listing: the same one call, its answer refused when incomplete.
    PrefixChecked { prefix: Key, answer: ListAnswer },
    /// The namespace's keys and values, in the store's key order.
    Scan { items: Vec<(Bytes, Bytes)> },
    /// The search's answer: the flattened lines, a malformed answer, or the call's failure.
    Search {
        mode: Bytes,
        limit: Option<Bytes>,
        query: Bytes,
        answer: SearchAnswer,
    },
    /// The capability probe's answer: declared, or not.
    Capability { name: Bytes, declared: bool },
    /// The search mode registry, one name and its description per line.
    Modes { registry: Bytes },
    /// The store's own mode registry: its answer, or the call's failure as values.
    StoreModes { answer: Result<Bytes, ReadFailed> },
    /// The workspace file's answer: its text, its absence, or the read that failed. A failed
    /// read is never read as absent.
    File { path: Bytes, answer: FileAnswer },
    /// The storage resolver's answer to whether a driver resolves: the driver and its call's
    /// answer as values.
    Resolved {
        driver: Bytes,
        answer: ResolverAnswer,
    },
    /// The storage resolver's move state, its answer as the call left it.
    MoveState { answer: ResolverAnswer },
    /// The storage core's declaration listing, its answer as the call left it.
    Declarations { answer: ResolverAnswer },
    /// The storage resolver's listing of one namespace through one driver, its answer as the
    /// call left it.
    DriverKeys {
        driver: Bytes,
        namespace: Bytes,
        answer: ResolverAnswer,
    },
    /// Standard input's bytes.
    Stdin { bytes: Bytes },
    /// One address's existence, or the probe whose read failed.
    Address {
        address: Ref,
        answer: Result<AddressOutcome, ReadFailure>,
    },
    /// A retired spelling's full address, as the owner of its first path segment spells it.
    RefFull { value: Bytes, answer: RefAnswer },
    /// The version-control state of the folder the loop works in: today's branch line, or `none`
    /// when no repository answers.
    VersionControl { branch: Bytes },
    /// The rhythm's owner's answer to the named rhythm, or the read that failed.
    Rhythm {
        name: Bytes,
        answer: Result<RhythmAnswer, ReadFailure>,
    },
    /// The rhythm in force: the source's presence, and the named rhythm's declared name and
    /// steps when a name was asked, or the read that failed.
    RhythmInForce {
        name: Option<Bytes>,
        answer: Result<RhythmInForce, ReadFailure>,
    },
    /// The effective copy's text for exactly this name, or the read that failed.
    RhythmText {
        name: Bytes,
        text: Result<RhythmText, ReadFailure>,
    },
    /// The rhythms the workspace lists and the files it passes over, or the read that failed.
    RhythmCatalog {
        catalog: Result<RhythmCatalog, ReadFailure>,
    },
    /// The storage resolver's capability handshake, its answer as the call left it.
    Descriptor { answer: ResolverAnswer },
    /// The storage resolver's health probe of one namespace.
    Health {
        namespace: Bytes,
        answer: ResolverAnswer,
    },
    /// The storage resolver's leftovers probe of one namespace.
    Leftovers {
        namespace: Bytes,
        answer: ResolverAnswer,
    },
    /// The fingerprint the loop made from the read it already answered: the asked key and the
    /// hex of its bytes.
    Fingerprint { key: Key, hex: Bytes },
}

/// One flattened line of a module's search answer: its result index, its field, and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchLine {
    pub index: usize,
    pub field: Bytes,
    pub value: Bytes,
}

/// One resolver call's answer: the exit code, its stdout, and its stderr, byte for byte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolverAnswer {
    pub code: i32,
    pub out: Bytes,
    pub err: Bytes,
}

/// Where a diagnose run's driver name came from; the app holds the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverSource {
    Environment,
    Config,
    Default,
}

/// The ACTIVE unit count diagnose reports: the listing's count, or the failed read's line as a
/// value the app turns into its own unknown message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActiveCount {
    Count(u64),
    Unread(Bytes),
}

/// The data handed to a decision: every answer the loop gave, in ask order. A key never answered
/// reads as `None`, told apart from a key answered and absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Data {
    asks: Vec<Ask>,
    /// Where each group was asked, by its keys, in ask order: the lookups' index, kept with the
    /// asks so a decision run again from the top finds an answer without reading every ask.
    groups: HashMap<Vec<Key>, Vec<usize>>,
    /// Where each prefix was listed, in ask order.
    prefixes: HashMap<Key, Vec<usize>>,
}

/// One fetched artifact's bytes, or its recorded absence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetched<'a> {
    Absent,
    Value(&'a [u8]),
}

/// One key's read state over the data's asks: unanswered, answered absent, answered with its
/// bytes, or answered by a group that failed. A failed group is never read as absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueRead<'a> {
    Unanswered,
    Absent,
    Value(&'a [u8]),
    Failed(&'a ReadFailed),
}

impl Data {
    pub fn new() -> Data {
        Data::default()
    }
    pub fn with(asks: Vec<Ask>) -> Data {
        let mut data = Data::default();
        for ask in asks {
            data.add(ask);
        }
        data
    }
    pub fn add(&mut self, ask: Ask) {
        let at = self.asks.len();
        match &ask {
            Ask::Group { keys, .. } => self.groups.entry(keys.clone()).or_default().push(at),
            Ask::Prefix { prefix, .. } => self.prefixes.entry(prefix.clone()).or_default().push(at),
            _ => {}
        }
        self.asks.push(ask);
    }
    /// The `occurrence`th group asked with exactly these keys, from the index.
    fn group_nth(&self, keys: &[Key], occurrence: usize) -> Option<&GroupAnswer> {
        let at = *self.groups.get(keys)?.get(occurrence)?;
        match self.asks.get(at) {
            Some(Ask::Group { answer, .. }) => Some(answer),
            _ => None,
        }
    }
    /// The `occurrence`th listing of exactly this prefix, from the index.
    fn prefix_nth(&self, prefix: &Key, occurrence: usize) -> Option<&ListAnswer> {
        let at = *self.prefixes.get(prefix)?.get(occurrence)?;
        match self.asks.get(at) {
            Some(Ask::Prefix { answer, .. }) => Some(answer),
            _ => None,
        }
    }
    pub fn asks(&self) -> &[Ask] {
        &self.asks
    }
    /// The latest answer to exactly this data call, when it was asked: the whole ask, its failure
    /// included, so a failed read is never read as an absent key.
    pub fn data(&self, call: &DataCall) -> Option<&DataReadAnswer> {
        let mut found = None;
        for ask in &self.asks {
            if let Ask::Data {
                call: asked,
                answer,
            } = ask
            {
                if asked == call {
                    found = Some(answer);
                }
            }
        }
        found
    }
    /// The latest answer to exactly this group, when that group was asked: the whole ask, its
    /// failure included, so a failed group is never read as an absent key. A decision that reads a
    /// group once more, as today's fallback did, reads the later answer here.
    pub fn group(&self, keys: &[Key]) -> Option<&GroupAnswer> {
        let n = self.groups.get(keys)?.len();
        self.group_nth(keys, n.checked_sub(1)?)
    }
    /// The `occurrence`th answer to exactly this group, counting from the first ask: a decision
    /// that reads a key more than once, as today's referrers do, asks for each occurrence.
    pub fn group_at(&self, keys: &[Key], occurrence: usize) -> Option<&GroupAnswer> {
        self.group_nth(keys, occurrence)
    }
    /// The answer to exactly this prefix, when it was asked.
    pub fn prefix(&self, prefix: &Key) -> Option<&ListAnswer> {
        self.prefix_nth(prefix, 0)
    }
    /// The answer to exactly this checked prefix, when it was asked.
    pub fn prefix_checked(&self, prefix: &Key) -> Option<&ListAnswer> {
        for ask in &self.asks {
            if let Ask::PrefixChecked {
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
    /// The `occurrence`th answer to exactly this prefix, counting from the first ask: a decision
    /// that lists a namespace twice, as today's sweep did, asks for each occurrence.
    pub fn prefix_at(&self, prefix: &Key, occurrence: usize) -> Option<&ListAnswer> {
        self.prefix_nth(prefix, occurrence)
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
    /// One key's read state: the first successful group holding it answers its value or
    /// absence; with no successful group, the first failed group holding it is its failure;
    /// otherwise the key was never asked.
    pub fn value_state(&self, key: &Key) -> ValueRead<'_> {
        let mut failed: Option<&ReadFailed> = None;
        for ask in &self.asks {
            if let Ask::Group { keys, answer } = ask {
                let Some(i) = keys.iter().position(|k| k == key) else {
                    continue;
                };
                match answer {
                    GroupAnswer::Keys(vals) => {
                        return vals
                            .get(i)
                            .and_then(|v| v.as_deref())
                            .map_or(ValueRead::Absent, ValueRead::Value);
                    }
                    GroupAnswer::Failed(f) => {
                        if failed.is_none() {
                            failed = Some(f);
                        }
                    }
                }
            }
        }
        match failed {
            Some(f) => ValueRead::Failed(f),
            None => ValueRead::Unanswered,
        }
    }
    /// One workspace file's answer, when it was asked.
    pub fn file(&self, path: &[u8]) -> Option<&FileAnswer> {
        for ask in &self.asks {
            if let Ask::File {
                path: asked,
                answer,
            } = ask
            {
                if asked.as_slice() == path {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The resolver's answer to whether this driver resolves, when it was asked.
    pub fn resolved(&self, driver: &[u8]) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::Resolved {
                driver: asked,
                answer,
            } = ask
            {
                if asked.as_slice() == driver {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The resolver's move state, when it was asked.
    pub fn move_state(&self) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::MoveState { answer } = ask {
                return Some(answer);
            }
        }
        None
    }
    /// The storage core's declaration listing, when it was asked.
    pub fn declarations(&self) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::Declarations { answer } = ask {
                return Some(answer);
            }
        }
        None
    }
    /// One namespace's keys through one driver, when it was asked.
    pub fn driver_keys(&self, driver: &[u8], namespace: &[u8]) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::DriverKeys {
                driver: asked_driver,
                namespace: asked_namespace,
                answer,
            } = ask
            {
                if asked_driver.as_slice() == driver && asked_namespace.as_slice() == namespace {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// One address's answer, when it was asked: the outcome, or the probe's read failure.
    pub fn address(&self, r: &Ref) -> Option<&Result<AddressOutcome, ReadFailure>> {
        for ask in &self.asks {
            if let Ask::Address { address, answer } = ask {
                if address == r {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// A retired spelling's full address, when it was asked: the owner does not spell it, the
    /// full address, or the owner's malformed spelling.
    pub fn ref_full(&self, value: &[u8]) -> Option<&RefAnswer> {
        for ask in &self.asks {
            if let Ask::RefFull {
                value: asked,
                answer,
            } = ask
            {
                if asked.as_slice() == value {
                    return Some(answer);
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
    /// The rhythm's answer for exactly this name, when it was asked: the answer, or the read
    /// that failed.
    pub fn rhythm(&self, name: &[u8]) -> Option<&Result<RhythmAnswer, ReadFailure>> {
        for ask in &self.asks {
            if let Ask::Rhythm {
                name: asked,
                answer,
            } = ask
            {
                if asked.as_slice() == name {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The rhythm in force for exactly this name, when it was asked: no name asks only whether a
    /// rhythm source is present.
    pub fn rhythm_in_force(
        &self,
        name: Option<&[u8]>,
    ) -> Option<&Result<RhythmInForce, ReadFailure>> {
        for ask in &self.asks {
            if let Ask::RhythmInForce {
                name: asked,
                answer,
            } = ask
            {
                if asked.as_deref() == name {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The effective copy's text for exactly this name, when it was asked.
    pub fn rhythm_text(&self, name: &[u8]) -> Option<&Result<RhythmText, ReadFailure>> {
        for ask in &self.asks {
            if let Ask::RhythmText { name: asked, text } = ask {
                if asked.as_slice() == name {
                    return Some(text);
                }
            }
        }
        None
    }
    /// The rhythms the workspace lists, when the catalog was asked.
    pub fn rhythm_catalog(&self) -> Option<&Result<RhythmCatalog, ReadFailure>> {
        for ask in &self.asks {
            if let Ask::RhythmCatalog { catalog } = ask {
                return Some(catalog);
            }
        }
        None
    }
    /// The driver descriptor handshake's answer, when it was asked.
    pub fn descriptor(&self) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::Descriptor { answer } = ask {
                return Some(answer);
            }
        }
        None
    }
    /// The health probe's answer for exactly this namespace, when it was asked.
    pub fn health(&self, namespace: &[u8]) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::Health {
                namespace: asked,
                answer,
            } = ask
            {
                if asked.as_slice() == namespace {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The leftovers probe's answer for exactly this namespace, when it was asked.
    pub fn leftovers(&self, namespace: &[u8]) -> Option<&ResolverAnswer> {
        for ask in &self.asks {
            if let Ask::Leftovers {
                namespace: asked,
                answer,
            } = ask
            {
                if asked.as_slice() == namespace {
                    return Some(answer);
                }
            }
        }
        None
    }
    /// The fingerprint the loop made for exactly this key, when it was asked: the hash of the
    /// bytes the read of that key answered.
    pub fn fingerprint(&self, key: &Key) -> Option<&Bytes> {
        for ask in &self.asks {
            if let Ask::Fingerprint { key: asked, hex } = ask {
                if asked == key {
                    return Some(hex);
                }
            }
        }
        None
    }
    /// The search mode registry, when it was asked.
    pub fn modes(&self) -> Option<&[u8]> {
        for ask in &self.asks {
            if let Ask::Modes { registry } = ask {
                return Some(registry);
            }
        }
        None
    }
    /// The store's own mode registry's answer, when it was asked: the later ask's answer when a
    /// decision read it again.
    pub fn store_modes(&self) -> Option<&Result<Bytes, ReadFailed>> {
        let mut found = None;
        for ask in &self.asks {
            if let Ask::StoreModes { answer } = ask {
                found = Some(answer);
            }
        }
        found
    }
    /// The search's answer, when it was asked: the later ask's answer when a decision read it
    /// again.
    pub fn search(&self) -> Option<&SearchAnswer> {
        let mut found = None;
        for ask in &self.asks {
            if let Ask::Search { answer, .. } = ask {
                found = Some(answer);
            }
        }
        found
    }
}

/// The record's functions, by the name its data protocol prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Function {
    SessionCreate,
    SessionList,
    SessionActive,
    SessionUnits,
    SessionLoad,
    SessionRefLoad,
    SessionBoard,
    SessionAudit,
    SessionStamp,
    SessionObjective,
    SessionRefs,
    SessionClose,
    SessionReopen,
    EntryRecord,
    EntryGet,
    EntryList,
    EntryClosure,
    FindingAdd,
    FindingUpdate,
    FindingSupersede,
    FindingDrop,
    FindingGet,
    FindingList,
    TaskAdd,
    TaskUpdate,
    TaskStart,
    TaskComplete,
    TaskReopen,
    TaskDrop,
    TaskGet,
    TaskList,
    LaneCreate,
    LaneRecord,
    LaneGet,
    LaneWriteReport,
    RhythmList,
    RhythmCurrent,
    RhythmShow,
    Search,
    /// The unit module's own search over one unit: `ctx unit search`'s refusals under the
    /// `search.query` label. The private record data program's `search.query` function and the
    /// `owner_query` module were removed; the shared helpers live in `search.rs`.
    SearchQuery,
    SessionRefsTo,
    Diagnose,
    Transfer,
    StoreCheck,
    StoreGet,
    StoreList,
    StoreSearch,
    StorePut,
    StoreSet,
    StoreDelete,
    StoreBatch,
    StoreScan,
    StoreCond,
    StoreOwn,
    StoreDrop,
    StoreCount,
    /// The driver's place answer for one namespace: the private doorway's `storage.place` read.
    StoragePlace,
    UnitSweep,
    RecordGet,
    RecordPut,
    RecordSet,
    RecordCheck,
    /// The shared logic's record write plan: the door's record path refusing a record write.
    RecordWrite,
    /// The migrated record landing mode: an upgrade hook's wire list landed as migrated records
    /// (unknown times omitted, version one, no trace). Its refusals keep the door's `record.write`
    /// label so every refusal of the migrated path renders under the private door's own words.
    RecordMigrate,
    ConfigLoad,
    ConfigGet,
    ConfigSchema,
    ConfigSet,
    ConfigUnset,
    /// The reference check the app asks before a write: the suggestion, the shape, and the
    /// target walk for one verb's ref values.
    RefCheck,
    /// The step-five record commands, one function each, refusals under their own act labels.
    RecordUnitBegin,
    RecordUnitClose,
    RecordUnitReopen,
    RecordUnitUpdate,
    RecordScopeBegin,
    RecordScopeTurnTo,
    RecordScopePark,
    RecordScopeConclude,
    RecordScopeDrop,
    RecordScopeReopen,
    RecordScopeUpdate,
    RecordPlanAdd,
    RecordPlanTick,
    RecordNoteAdd,
    RecordNoteLetGo,
    RecordNoteUpdate,
    RecordWaitOn,
    RecordWaitArrived,
    RecordWaitLetGo,
    RecordWaitUpdate,
    RecordFindingSettle,
    RecordFindingReplace,
    RecordFindingWithdraw,
    RecordFindingUpdate,
    RecordLaneDelegate,
    RecordLaneRecord,
    RecordLaneReport,
    RecordLoad,
    RecordHistory,
    RecordRefers,
    RecordEvents,
    RecordSearch,
    RecordRhythmWrite,
    RecordRhythmRemove,
}

impl Function {
    pub fn name(&self) -> &'static [u8] {
        match self {
            Function::SessionCreate => b"session.create",
            Function::SessionList => b"session.list",
            Function::SessionActive => b"session.active",
            Function::SessionUnits => b"session.units",
            Function::SessionLoad => b"session.load",
            Function::SessionRefLoad => b"session.refload",
            Function::SessionBoard => b"session.board",
            Function::SessionAudit => b"session.audit",
            Function::SessionStamp => b"session.stamp",
            Function::SessionObjective => b"session.objective",
            Function::SessionRefs => b"session.refs",
            Function::SessionClose => b"session.close",
            Function::SessionReopen => b"session.reopen",
            Function::EntryRecord => b"entry.record",
            Function::EntryGet => b"entry.get",
            Function::EntryList => b"entry.list",
            Function::EntryClosure => b"entry.closure",
            Function::FindingAdd => b"finding.add",
            Function::FindingUpdate => b"finding.update",
            Function::FindingSupersede => b"finding.supersede",
            Function::FindingDrop => b"finding.drop",
            Function::FindingGet => b"finding.get",
            Function::FindingList => b"finding.list",
            Function::TaskAdd => b"task.add",
            Function::TaskUpdate => b"task.update",
            Function::TaskStart => b"task.start",
            Function::TaskComplete => b"task.complete",
            Function::TaskReopen => b"task.reopen",
            Function::TaskDrop => b"task.drop",
            Function::TaskGet => b"task.get",
            Function::TaskList => b"task.list",
            Function::LaneCreate => b"lane.create",
            Function::LaneRecord => b"lane.record",
            Function::LaneGet => b"lane.get",
            Function::LaneWriteReport => b"lane.write_report",
            Function::RhythmList => b"rhythm.list",
            Function::RhythmCurrent => b"rhythm.current",
            Function::RhythmShow => b"rhythm.show",
            Function::Search => b"search",
            Function::SearchQuery => b"search.query",
            Function::SessionRefsTo => b"session.refs_to",
            Function::Diagnose => b"diagnose",
            Function::Transfer => b"unit.transfer",
            Function::StoreCheck => b"store.check",
            Function::StoreGet => b"store.get",
            Function::StoreList => b"store.list",
            Function::StoreSearch => b"store.search",
            Function::StorePut => b"store.put",
            Function::StoreSet => b"store.set",
            Function::StoreDelete => b"store.delete",
            Function::StoreBatch => b"store.batch",
            Function::StoreScan => b"store.scan",
            Function::StoreCond => b"store.cond",
            Function::StoreOwn => b"store.own",
            Function::StoreDrop => b"store.drop",
            Function::StoreCount => b"store.count",
            Function::StoragePlace => b"storage.place",
            Function::UnitSweep => b"unit.sweep",
            Function::RecordGet => b"record.get",
            Function::RecordPut => b"record.put",
            Function::RecordSet => b"record.set",
            Function::RecordCheck => b"record.check",
            Function::RecordWrite => b"record.write",
            // The migrated landing mode keeps the door's own label: a caller may discern it by
            // the Function variant, while every refusal line the door renders reads record.write.
            Function::RecordMigrate => b"record.write",
            Function::ConfigLoad => b"config.load",
            Function::ConfigGet => b"config.get",
            Function::ConfigSchema => b"config.schema",
            Function::ConfigSet => b"config.set",
            Function::ConfigUnset => b"config.unset",
            Function::RefCheck => b"ref.check",
            Function::RecordUnitBegin => b"unit.begin",
            Function::RecordUnitClose => b"unit.close",
            Function::RecordUnitReopen => b"unit.reopen",
            Function::RecordUnitUpdate => b"unit.update",
            Function::RecordScopeBegin => b"scope.begin",
            Function::RecordScopeTurnTo => b"scope.turn_to",
            Function::RecordScopePark => b"scope.park",
            Function::RecordScopeConclude => b"scope.conclude",
            Function::RecordScopeDrop => b"scope.drop",
            Function::RecordScopeReopen => b"scope.reopen",
            Function::RecordScopeUpdate => b"scope.update",
            Function::RecordPlanAdd => b"plan.add",
            Function::RecordPlanTick => b"plan.tick",
            Function::RecordNoteAdd => b"note.add",
            Function::RecordNoteLetGo => b"note.let_go",
            Function::RecordNoteUpdate => b"note.update",
            Function::RecordWaitOn => b"wait.on",
            Function::RecordWaitArrived => b"wait.arrived",
            Function::RecordWaitLetGo => b"wait.let_go",
            Function::RecordWaitUpdate => b"wait.update",
            Function::RecordFindingSettle => b"finding.settle",
            Function::RecordFindingReplace => b"finding.replace",
            Function::RecordFindingWithdraw => b"finding.withdraw",
            Function::RecordFindingUpdate => b"finding.update",
            Function::RecordLaneDelegate => b"lane.delegate",
            Function::RecordLaneRecord => b"lane.entry_record",
            Function::RecordLaneReport => b"lane.report",
            Function::RecordLoad => b"load",
            Function::RecordHistory => b"history",
            Function::RecordRefers => b"refers",
            Function::RecordEvents => b"events",
            Function::RecordSearch => b"record.search",
            Function::RecordRhythmWrite => b"rhythm.write",
            Function::RecordRhythmRemove => b"rhythm.remove",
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
pub const ERR_CONFLICT: Code = Code::new(b"ERR_CONFLICT");
pub const ERR_UNIT_CLOSED: Code = Code::new(b"ERR_UNIT_CLOSED");
pub const ERR_STORAGE_READ: Code = Code::new(b"ERR_STORAGE_READ");
pub const ERR_STORAGE_WRITE: Code = Code::new(b"ERR_STORAGE_WRITE");
pub const ERR_STORAGE_CORRUPT: Code = Code::new(b"ERR_STORAGE_CORRUPT");
pub const ERR_CAPABILITY_UNSUPPORTED: Code = Code::new(b"ERR_CAPABILITY_UNSUPPORTED");

/// Which storage call's line a storage refusal carries: a read's one group, a bootstrap's one
/// listing, a landing's one batch, or a plan's upkeep call. The renderer reads the call's own word
/// and fallback, so the kind holds no composed text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadCall {
    Get,
    List,
    Scan,
    Search,
    Batch,
    Cond,
    Health,
    Leftovers,
    Sweep,
    /// The store read verbs' own calls, framed by their first line with no family fallback:
    /// `store.get`, `store.list`, and `store.search`.
    StoreGet,
    StoreList,
    StoreSearch,
    /// The driver's place read: `storage.place`.
    Place,
}

/// The field a one-line or carriage-return check names. The renderer holds the words, so the core
/// carries the field as a value and composes no name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Objective,
    Attention,
    Evidence,
    Reason,
    Desc,
    Criteria,
    Details,
    ReposElement,
    RefsElement,
    Slug,
    What,
    Group,
    Thread,
    Rhythm,
    Summary,
    Supersedes,
    SupersedesReason,
}

/// A selector list's own word in its shape refusal; the renderer holds the bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectorWord {
    TaskSlug,
    FindingName,
    EntrySlug,
    Group,
}

/// Which user write a declaration's owner refuses: a change or the drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreOwnedWrite {
    Change,
    Delete,
}

/// One record-write wire problem the parser refuses under the `record.write` label: the empty
/// request, an unknown item kind, a missing item piece, a malformed field line, a stray or
/// duplicate header, a header outside its item kind, a malformed condition or how word, a
/// removal without its reason, or an address another item already named. The renderer makes the
/// sentence and prefixes the item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordWireProblem {
    EmptyRequest,
    UnknownItem { word: Bytes },
    RecordMissingPiece,
    RemovalMissingPiece,
    MalformedField { line: usize },
    DuplicateHeader { raw: Bytes },
    StrayHeader { raw: Bytes },
    StrayLine { raw: Bytes },
    UnexpectedHeader { raw: Bytes, removal: bool },
    UnexpectedLine { raw: Bytes, removal: bool },
    MalformedCondition { value: Bytes },
    MalformedHow { value: Bytes },
    RemovalNoReason,
    RepeatedAddress { address: Bytes, first_item: usize },
}

/// The kind of a refusal, with its named values copied from the job, from the data the core was
/// handed, or from the storage's own answer. The core composes no sentence, label, or prefix: the
/// renderer in the record crate makes today's exact words from the kind and these values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    /// `malformed unit '<unit>'`.
    MalformedUnit { unit: Bytes },
    /// `missing the unit`.
    MissingUnit,
    /// `missing the task slug`.
    MissingTaskSlug,
    /// `missing the entry slug`.
    MissingEntrySlug,
    /// `missing the repo`.
    MissingRepo,
    /// `malformed repo '<repo>'`.
    MalformedRepo { repo: Bytes },
    /// `missing the lane`.
    MissingLane,
    /// `malformed lane '<lane>'`.
    MalformedLane { lane: Bytes },
    /// `lane.get takes recipe, journal, or report: '<artifact>'`.
    LaneGetTakes { artifact: Bytes },
    /// `lane '<lane>' not found in unit '<unit>'`.
    LaneNotFound { lane: Bytes, unit: Bytes },
    /// `lane '<lane>' already exists in unit '<unit>'`.
    LaneExists { lane: Bytes, unit: Bytes },
    /// `lane '<lane>' is started; lane.create replace moves only from an unstarted lane; a started
    /// lane takes a new lane`.
    LaneStarted { lane: Bytes },
    /// `lane.create takes the mode replace: '<argument>'`.
    LaneCreateMode { argument: Bytes },
    /// `lane entry '<lane>/<slug>' already exists in unit '<unit>'`.
    LaneEntryExists {
        lane: Bytes,
        slug: Bytes,
        unit: Bytes,
    },
    /// `malformed slug '<slug>'`: a lane journal entry's own identifier rule.
    MalformedLaneSlug { slug: Bytes },
    /// The report's body is empty: zero bytes, or every byte whitespace.
    LaneReportEmpty { lane: Bytes },
    /// The report misses the sections its recipe names, or leaves them empty; both lists keep the
    /// recipe's order.
    LaneReportSections {
        lane: Bytes,
        missing: Vec<Bytes>,
        empty: Vec<Bytes>,
    },
    /// `unit '<unit>' not found`.
    UnitNotFound { unit: Bytes },
    /// `artifact 'journal' not found in unit '<unit>'`: the board and the audit read a unit's
    /// journal before they answer.
    JournalMissing { unit: Bytes },
    /// `unit '<unit>' is CLOSED; a closed unit takes no writes`.
    UnitClosed { unit: Bytes },
    /// `missing payload key <key>`.
    MissingPayloadKey { key: Bytes },
    /// `<field> takes one line`.
    TakesOneLine { field: Field },
    /// `<field> holds a carriage return`.
    HoldsCarriageReturn { field: Field },
    /// A retired short form of an address: `malformed ref '<escaped>': a reference is a full
    /// address <owner>#<path>`.
    RefShortForm { reference: Bytes },
    /// A malformed address: `malformed ref '<escaped>': a reference is <owner>#<path>, one token
    /// without blanks, control characters, or double quotes`.
    RefBrokenShape { reference: Bytes },
    /// `malformed list count <key>.count`.
    MalformedListCount { key: Bytes },
    /// `malformed closers.count`: the entry's closers count alone keeps today's shorter line.
    MalformedClosersCount,
    /// `the list <key> lacks element <element>`.
    ListLacksElement { key: Bytes, element: usize },
    /// `ref '<reference>': target not found`.
    RefTargetMissing { reference: Bytes },
    /// `ref '<reference>': owner '<owner>' is not installed`.
    RefOwnerNotInstalled { reference: Bytes, owner: Bytes },
    /// `ref '<reference>': owner '<owner>' has no get verb`.
    RefOwnerNoGetVerb { reference: Bytes, owner: Bytes },
    /// The app's reference check, a compressed view form: `malformed ref '<escaped>': a
    /// compressed view form; a reference is a full address <owner>#<path>; write
    /// unit#<unit>/<rest>`.
    RefCompressed {
        label: Bytes,
        value: Bytes,
        unit: Bytes,
        rest: Bytes,
    },
    /// The app's reference check, a retired form with its full address: `malformed ref
    /// '<escaped>': a reference is a full address <owner>#<path>; write <full>`.
    RefSuggested {
        label: Bytes,
        value: Bytes,
        full: Bytes,
    },
    /// The app's reference check, a malformed value: `malformed ref '<escaped>': a reference is
    /// <owner>#<path>, one token without blanks, control characters, or double quotes`.
    RefCheckShape { label: Bytes, value: Bytes },
    /// The app's reference check, an absent target: `ref '<reference>': target not found`.
    RefCheckMissing { label: Bytes, reference: Bytes },
    /// The app's reference check, an owner no module carries: `ref '<reference>': owner
    /// '<owner>' is not installed`.
    RefCheckOwnerNotInstalled {
        label: Bytes,
        reference: Bytes,
        owner: Bytes,
    },
    /// The app's reference check, an installed owner with no get verb: `ref '<reference>': owner
    /// '<owner>' has no get verb`.
    RefCheckOwnerNoGetVerb {
        label: Bytes,
        reference: Bytes,
        owner: Bytes,
    },
    /// `the state's current_anchor '<anchor>' is not A<N>`.
    AnchorMalformed { anchor: Bytes },
    /// `the objective is unchanged`.
    ObjectiveUnchanged,
    /// `task '<slug>' already exists in unit '<unit>'`.
    TaskExists { slug: Bytes, unit: Bytes },
    /// `task '<slug>' not found in unit '<unit>'`.
    TaskNotFound { slug: Bytes, unit: Bytes },
    /// `task '<slug>' is <status>; <verb> moves only from <allowed>`.
    Transition {
        slug: Bytes,
        status: Bytes,
        allowed: Vec<Bytes>,
        verb: Bytes,
    },
    /// `entry '<slug>' already exists in unit '<unit>'`.
    EntryExists { slug: Bytes, unit: Bytes },
    /// `entry '<slug>' not found in unit '<unit>'`: the last occurrence absent.
    EntryNotFound { slug: Bytes, unit: Bytes },
    /// `malformed finding NAME '<name>'`.
    MalformedFindingName { name: Bytes },
    /// `missing the finding NAME`.
    MissingFindingName,
    /// `finding '<name>' already exists in unit '<unit>'`.
    FindingExists { name: Bytes, unit: Bytes },
    /// `finding '<name>' not found in unit '<unit>'`.
    FindingNotFound { name: Bytes, unit: Bytes },
    /// `finding.list takes active or all: '<word>'`.
    FindingListWord { word: Bytes },
    /// `supersedes takes a finding NAME: '<name>'`.
    SupersedesName { name: Bytes },
    /// `finding.supersede takes the unit, OLD, and NEW`.
    SupersedeArgs,
    /// `knowledge takes true or false`.
    KnowledgeValue,
    /// `epoch takes digits`.
    EpochMalformed,
    /// `closers.<index>.kind takes CLOSES or SUPERSEDES`.
    CloserKind { index: usize },
    /// `closers.<index> names no target`.
    CloserNoTarget { index: usize },
    /// `closers verdict takes done, superseded, dropped, folded, harvested, or discarded`.
    CloserVerdict,
    /// `closers reason holds a parenthesis`.
    CloserReasonParenthesis,
    /// `closers.<index> carries a verdict without a reason`.
    CloserVerdictWithoutReason { index: usize },
    /// `closers.<index> target '<target>' is not a date-slug`.
    CloserTargetShape { index: usize, target: Bytes },
    /// `entry '<target>' not found in unit '<unit>'`, a closer's target.
    CloserTargetMissing { target: Bytes, unit: Bytes },
    /// `closer target <target> carries KNOWLEDGE: true; close it harvested (with a --ref to the
    /// finding it landed) or discarded, not <verdict>`.
    CloserFlagged { target: Bytes, verdict: Bytes },
    /// `a harvested closer needs a --ref naming the finding it landed,
    /// unit#<unit>/finding/<NAME>`.
    HarvestRefMissing,
    /// `RHYTHM malformed: <value> (the shape: <name> <N> <GATE>)`.
    RhythmMalformed { value: Bytes },
    /// `RHYTHM name malformed: <name>`.
    RhythmNameMalformed { name: Bytes },
    /// `RHYTHM step malformed: <step>`.
    RhythmStepMalformed { step: Bytes },
    /// `RHYTHM gate malformed: <gate>`.
    RhythmGateMalformed { gate: Bytes },
    /// `malformed rhythm name '<name>'`: the show verb's own rule, checked before any file.
    RhythmShowName { name: Bytes },
    /// `no such rhythm: <name> (ctx rhythm list names them)`.
    NoSuchRhythm { name: Bytes },
    /// `RHYTHM <name> declares @rhythm <declared>; a rhythm's file name and its @rhythm line must
    /// agree`.
    RhythmDeclares { name: Bytes, declared: Bytes },
    /// `RHYTHM step <step> not in <name>`.
    RhythmStepMissing { step: Bytes, name: Bytes },
    /// `RHYTHM step <step> of <name> reads <reads>, not <gate>`.
    RhythmStepGate {
        step: Bytes,
        name: Bytes,
        reads: Bytes,
        gate: Bytes,
    },
    /// A unit's lifecycle move: `unit '<unit>' is <status>; <verb> moves only from <allowed>`.
    UnitTransition {
        unit: Bytes,
        status: Bytes,
        allowed: Bytes,
    },
    /// `date takes YYYY-MM-DD`.
    DateMalformed,
    /// `task '<slug>' is IN_PROGRESS; task.drop moves only from TODO or DONE; reopen an
    /// IN_PROGRESS task before dropping it`.
    DropInProgress { slug: Bytes },
    /// `task.list takes TODO, IN_PROGRESS, DONE, or all: '<status>'`.
    ListStatus { status: Bytes },
    /// `malformed task slug '<slug>'`.
    MalformedSlug { slug: Bytes },
    /// `malformed slug '<slug>'`: the entry's own identifier rule.
    MalformedEntrySlug { slug: Bytes },
    /// `unit '<unit>' already exists`.
    UnitExists { unit: Bytes },
    /// `malformed list count repos.count`.
    MalformedReposCount,
    /// `the list repos lacks element <element>`.
    ReposLacksElement { element: usize },
    /// `unexpected argument '<argument>'`: a data door's own check.
    UnexpectedArgument { argument: Bytes },
    /// `unknown option '<argument>'`: an entry list filter token outside its flags, or an anchor
    /// that is not `A<N>`.
    UnknownOption { argument: Bytes },
    /// `--limit takes a number, 0 for every result: '<value>'`: the unit search's flag.
    SearchLimit { value: Bytes },
    /// `unknown entity type '<value>' (session, task, entry, finding, lane, lane_entry, all)`.
    SearchEntity { value: Bytes },
    /// `malformed mode '<value>'`: the unit search's mode name shape.
    SearchModeMalformed { value: Bytes },
    /// `mode '<mode>' is not supported; answerable modes: exact`: the unit search's own
    /// capability refusal, which kept today's exit 1.
    SearchModeUnsupported { mode: Bytes },
    /// `the search query is empty`: the unit search's query check after its reads.
    SearchQueryEmpty,
    /// `malformed group in '<argument>'`: a `--group=` value outside the token rule.
    MalformedGroup { argument: Bytes },
    /// `session.refs_to takes the target and an optional all`.
    RefsToTakesTarget,
    /// `session.refs_to takes all or nothing after the target: '<argument>'`.
    RefsToTakesAll { argument: Bytes },
    /// `malformed target '<target>'`.
    MalformedTarget { target: Bytes },
    /// A read the storage failed: the call's exit code and its line, byte for byte, as values. A
    /// failed answer is never read as absent.
    ReadFailed {
        call: ReadCall,
        code: i32,
        line: Bytes,
    },
    /// The loop stopped a job that asked again for a lack it was already answered, the lack named
    /// by its own words.
    RepeatedLack { lack: Bytes },
    /// A landing the storage refused: the storage's whole line as a value.
    LandingFailed { line: Bytes },
    /// A plan writing outside the units whose turn the job named: the key as a value.
    OutOfTurn { key: Bytes },
    /// A plan writing in a namespace outside the one whose turn the job named: the store handle's
    /// namespace, a guard that no verb's path reaches.
    OutOfNamespace { namespace: Bytes },
    /// A selector outside its shape: `malformed <what> '<value>'`.
    MalformedSelector { what: SelectorWord, value: Bytes },
    /// `unit.transfer takes at least one selector: a task, a finding, an entry, or a group`.
    TransferNoSelector,
    /// `the source and the target are the same unit '<unit>'`.
    TransferSameUnit { unit: Bytes },
    /// `task '<slug>' is DONE; unit.transfer moves only from an open status, every status but
    /// DONE`.
    TransferDoneTask { slug: Bytes },
    /// `finding '<name>' is in a supersession chain in unit '<unit>'; unit.transfer moves only a
    /// finding that neither supersedes nor is superseded`.
    TransferChain { name: Bytes, unit: Bytes },
    /// `entry '<slug>' is closed in unit '<unit>'; unit.transfer moves only open entries`.
    TransferClosedEntry { slug: Bytes, unit: Bytes },
    /// `entry '<slug>' is a legacy duplicate in unit '<unit>'; unit.transfer moves only an entry
    /// whose slug the journal holds once`.
    TransferLegacyDuplicate { slug: Bytes, unit: Bytes },
    /// `group '<group>' selects no open entry in unit '<unit>'`.
    TransferEmptyGroup { group: Bytes, unit: Bytes },
    /// `unit '<unit>': the state's current_anchor '<anchor>' is not A<N>`.
    UnitAnchorMalformed { unit: Bytes, anchor: Bytes },
    /// ctx unit migrate --sweep: the installed unit declaration does not declare the state
    /// unsearched, so the sweep would take the state for a key outside the document rules.
    SweepUndeclared,
    /// ctx unit migrate --sweep: the installed unit declaration cannot be read, so the sweep
    /// cannot rule out taking the states.
    SweepDeclarationUnreadable,
    /// A segment's keys held in both roots of the namespace: `what`, the segment, the namespace,
    /// and the number of keys the root holds too.
    SweepShadowed {
        segment: SweepSegment,
        namespace: Bytes,
        count: usize,
    },
    /// A sweep call the driver refused: the segment, the call's exit code, and its first line's
    /// message, the code the driver wrote included.
    SweepFailed {
        segment: SweepSegment,
        code: i32,
        line: Bytes,
    },
    /// `container '<container>' is not declared`.
    StoreContainerAbsent { container: Bytes },
    /// `container '<container>' is dropped`.
    StoreContainerDropped { container: Bytes },
    /// `container '<container>' is already declared (set containers/<container> changes it)`.
    StoreContainerDeclared { container: Bytes },
    /// `container '<container>' is already dropped`.
    StoreContainerAlreadyDropped { container: Bytes },
    /// `container '<container>' is owned by extension '<owner>'`, the user write's own sentence:
    /// a change says its extension declares it, a drop says its extension answers for it.
    StoreContainerOwned {
        container: Bytes,
        owner: Bytes,
        write: StoreOwnedWrite,
    },
    /// The private store reader's own: `container '<container>' is owned by extension '<owner>'
    /// (choose another name: --as=container:<container>=<alias>)`, the held owner empty for a
    /// workspace container.
    StoreReaderOwned { container: Bytes, owner: Bytes },
    /// The private store reader's drop: `container '<container>' is [owned by extension
    /// '<held>'|a workspace container] (its owning extension answers for it)`, the held owner
    /// empty for a workspace container.
    StoreReaderNotOwned { container: Bytes, held: Bytes },
    /// `field '<field>' is not declared (the store keeps it)`.
    StoreFieldKept { field: Bytes },
    /// `cannot read the declaration whole`.
    StoreDeclarationUnreadable,
    /// `record '<container>/<id>' not found`.
    StoreRecordMissing { container: Bytes, id: Bytes },
    /// `record '<container>/<id>' is retired (a deleted id is never handed out again)`.
    StoreRecordRetired { container: Bytes, id: Bytes },
    /// `container '<container>' is not declared (put containers/<container> declares it)`.
    StoreWriteContainerAbsent { container: Bytes },
    /// `container '<container>' is dropped (put containers/<container> declares it again)`.
    StoreWriteContainerDropped { container: Bytes },
    /// `container '<container>' mints its ids (generated): put <container> takes no id`.
    StoreGeneratedTakesNoId { container: Bytes },
    /// `container '<container>' takes given ids: put <container>/<id>`.
    StoreGivenTakesId { container: Bytes },
    /// `record '<container>/<id>' already exists`.
    StoreRecordExists { container: Bytes, id: Bytes },
    /// `record '<container>/<id>' already exists as '<container>/<twin>' (ids are unique
    /// whatever their case)`.
    StoreRecordExistsAs {
        container: Bytes,
        id: Bytes,
        twin: Bytes,
    },
    /// `id '<id>' is retired in container '<container>' (a deleted id is never handed out
    /// again)`.
    StoreIdRetired { container: Bytes, id: Bytes },
    /// `no free id drawn for container '<container>' in 50 draws`.
    StoreNoFreeId { container: Bytes },
    /// `field 'ref' holds no item '<escaped>'`: the ref list's removal, its item escaped.
    StoreRefLacks { item: Bytes },
    /// `malformed id '<id>' (letters, digits, underscore, and dash, starting with a letter or
    /// digit)`.
    StoreMalformedId { id: Bytes },
    /// `field '<field>': an empty filter value`.
    StoreFilterEmpty { field: Bytes },
    /// `field '<field>' is not declared in container '<container>'`.
    StoreFilterUndeclared { field: Bytes, container: Bytes },
    /// `field '<field>' is a block field: a filter takes line fields (search finds block text)`.
    StoreFilterBlock { field: Bytes },
    /// `field '<field>': '<value>' is not one of <set>`.
    StoreFilterSet {
        field: Bytes,
        value: Bytes,
        set: Bytes,
    },
    /// `mode '<mode>' cannot answer the store (it answers: <names>)`.
    StoreModeCannot { mode: Bytes, names: Vec<Bytes> },
    /// `container '<container>' is not a live container (live: <live>)`.
    StoreNoLiveContainer { container: Bytes, live: Vec<Bytes> },
    /// `type '<type>' names no live container (the store's types are its containers: <live>)`.
    StoreNoLiveType { etype: Bytes, live: Vec<Bytes> },
    /// `the storage layer answered a malformed search`.
    StoreSearchMalformed,
    /// A store grammar failure: the field declaration check, the record read, or a write form.
    /// The kind names the values, the line is the one the sentence prints when it takes one, and
    /// the renderer makes today's words.
    StoreGrammar {
        kind: crate::store_text::StoreTextKind,
        line: usize,
    },
    /// A malformed record-write wire: the item position (0 for a request with no item) and the
    /// problem the parser names, rendered under the `record.write` label.
    RecordWire {
        item: usize,
        problem: RecordWireProblem,
    },
    /// `field '<field>' is filled by the shared logic`: a record write supplied a mechanical field.
    RecordMechanicalField { field: Bytes },
    /// `malformed if-version '<value>' (name a version or absent)`.
    RecordMalformedCondition { value: Bytes },
    /// `'<record>' stands at version <found>, not <expected>`.
    RecordVersionConflict {
        record: Bytes,
        expected: u64,
        found: u64,
    },
    /// `record '<record>' not found`.
    RecordNotFound { record: Bytes },
    /// `record '<record>' already exists at version <version>`.
    RecordAlreadyExists { record: Bytes, version: u64 },
    /// `'<record>' was removed: <why>; a removed name is never reused`.
    RecordRemovedNameReused { record: Bytes, why: Bytes },
    /// `a removal carries its reason`.
    RecordRemovalNoReason,
    /// `the text to replace is not in <part>`.
    RecordStretchMissing { part: Bytes },
    /// `the text to replace stands more than once in <part>`.
    RecordStretchRepeated { part: Bytes },
    /// A step-five record command's refusal: the act label, the why sentence, and the next
    /// command hint, rendered `refused: <act>: <why>; <next>` with no code suffix.
    RecordCommand { act: Bytes, why: Bytes, next: Bytes },
    /// The configuration family's refusal: the kind with its values, the renderer's sentence.
    Config { kind: crate::config::ConfigKind },
}

/// A refusal returned instead of a plan: the function that refuses, its code, and the kind with
/// its named values. No field holds bytes the core composed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub function: Function,
    pub code: Code,
    pub kind: RefusalKind,
}

impl Refusal {
    pub fn new(function: Function, code: Code, kind: RefusalKind) -> Refusal {
        Refusal {
            function,
            code,
            kind,
        }
    }
    /// The refusal of a read the storage failed: the call's exit code and line travel as values,
    /// and no sentence is made here.
    pub fn unreadable(function: Function, call: ReadCall, failed: ReadFailed) -> Refusal {
        Refusal {
            function,
            code: ERR_STORAGE_READ,
            kind: RefusalKind::ReadFailed {
                call,
                code: failed.code,
                line: failed.line,
            },
        }
    }
    /// The record's lookup miss: `task '<slug>' not found in unit '<unit>'`.
    pub fn missing(function: Function, slug: &[u8], unit: &[u8]) -> Refusal {
        Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::TaskNotFound {
                slug: slug.to_vec(),
                unit: unit.to_vec(),
            },
        )
    }
    /// The record's status-move miss: the values of the move and the statuses it takes.
    pub fn transition(
        function: Function,
        slug: &[u8],
        status: &[u8],
        allowed: &[&[u8]],
        verb: &[u8],
    ) -> Refusal {
        Refusal::new(
            function,
            ERR_INVALID_TRANSITION,
            RefusalKind::Transition {
                slug: slug.to_vec(),
                status: status.to_vec(),
                allowed: allowed.iter().map(|&a| a.to_vec()).collect(),
                verb: verb.to_vec(),
            },
        )
    }
}

/// What a decision returned: a lack, a refusal, or the plan to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Lacked(Lacked),
    Refused(Box<Refusal>),
    Planned(Plan),
}

impl Decision {
    /// One refusal as the decision's answer: boxed so the decision stays small on the stack and a
    /// refusal a verb never builds on its normal path costs one allocation alone.
    pub fn refused(r: Refusal) -> Decision {
        Decision::Refused(Box::new(r))
    }
}

/// A conditional action's expectation: the key must stand absent, or hold the exact bytes the
/// fingerprint names. The driver reads it as `if-match=absent` or `if-match=<hex>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expect {
    Absent,
    Fingerprint(Fingerprint),
}

impl Expect {
    /// The wire's `if-match` value: `absent` or the bare fingerprint bytes.
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Expect::Absent => b"absent",
            Expect::Fingerprint(f) => f.as_bytes(),
        }
    }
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
    /// A conditional put: the key must stand absent or at these exact bytes before it lands; the
    /// shared record write plan builds every create, change, and trace put with it.
    PutIf {
        key: Key,
        value: Bytes,
        expect: Expect,
    },
    /// A conditional delete: the key must stand at these exact bytes before it lands; the shared
    /// record write plan builds a removal with it.
    DeleteIf {
        key: Key,
        expect: Expect,
    },
    Cond {
        key: Key,
        expect: Fingerprint,
        op: CondOp,
        value: Bytes,
    },
    Promote {
        prefix: Key,
    },
    /// The store contract's batch action wire as the caller handed it: the module's one batch, its
    /// actions the driver's own grammar reads, landed whole or not at all. The doorway alone
    /// carries it; the driver stays the wire's one parser.
    Batch {
        wire: Bytes,
    },
    /// One workspace file outside the store, by its workspace-relative path, with the whole text
    /// it is to hold: the loop stages it beside the file and renames it onto it under the drawer's
    /// configuration lock, the turn holding the lock from before the core's first read.
    File {
        path: Bytes,
        text: Bytes,
    },
}

/// The single conditional write's op: a put carrying the value, or a delete carrying none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CondOp {
    Put,
    Delete,
}

impl CondOp {
    pub fn as_bytes(&self) -> &'static [u8] {
        match self {
            CondOp::Put => b"put",
            CondOp::Delete => b"delete",
        }
    }
}

/// The upkeep call a verb has, none among the eight task verbs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upkeep {
    Health,
    Leftovers,
    Sweep { args: Vec<Bytes> },
}

/// ctx store check: the two forms the sweep family answers, the leftovers probe and the sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreCheckForm {
    Leftovers,
    Sweep,
}

/// One segment ctx unit migrate --sweep walks: a unit's key prefix, a first key segment outside
/// the units, or the loose keys at the top of both roots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SweepSegment {
    Unit(Bytes),
    Prefix(Bytes),
    Top,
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
    ScopeInHand,
    ScopeConcluded,
    ScopeDropped,
    ScopeReopened,
    Close,
    LoadPre,
    LoadPost,
    LoadEnd,
}

impl HookPoint {
    pub fn name(&self) -> &'static [u8] {
        match self {
            HookPoint::ScopeInHand => b"scope-in-hand",
            HookPoint::ScopeConcluded => b"scope-concluded",
            HookPoint::ScopeDropped => b"scope-dropped",
            HookPoint::ScopeReopened => b"scope-reopened",
            HookPoint::Close => b"close",
            HookPoint::LoadPre => b"load-pre",
            HookPoint::LoadPost => b"load-post",
            HookPoint::LoadEnd => b"load-end",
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
                Write::PutIf { key: k, value, .. } if k == key => return Some(value),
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

/// The upkeep call's answer, when one was asked: whether it succeeded, the call's exit code (the
/// driver's own when it failed), and its bytes (standard output when it succeeded, the one stderr
/// line when it did not). The core reads this and never composes a line of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpkeepAnswer {
    pub ok: bool,
    pub code: i32,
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

/// The next gate a stamped entry's rhythm names: the step, its gate, and the outcome it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmNext {
    pub step: u64,
    pub gate: Bytes,
    pub outcome: Bytes,
}

/// One stamped entry's gate line as data: the stamp's name, step, and gate as the entry carries
/// them, and the next gate the rhythm names, absent at the rhythm's last step. The app makes the
/// line; the core holds no protocolled sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmGate {
    pub name: Bytes,
    pub step: Bytes,
    pub gate: Bytes,
    pub next: Option<RhythmNext>,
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
}

/// One journal entry's closure fields as `entry.get` prints them: an open occurrence, or the
/// first later closer that names it.
#[derive(Clone, Debug)]
pub enum EntryClosedState {
    Open,
    Closed { by: Bytes, reason: Bytes },
}

impl EntryClosedState {
    pub fn of(a: &Art, i: usize) -> Option<EntryClosedState> {
        let it = a.items.get(i)?;
        if it.closed_by == 0 {
            return Some(EntryClosedState::Open);
        }
        let closer_entry = a.items.get(it.closed_by.checked_sub(1)?)?;
        let closer = closer_entry
            .closers
            .get(it.closed_by_closer.checked_sub(1)?)?;
        let reason = match (&closer.verdict, &closer.reason) {
            (Some(v), Some(r)) => q_join(&[v, b": ", r]),
            (None, Some(r)) => r.clone(),
            _ => Vec::new(),
        };
        Some(EntryClosedState::Closed {
            by: closer_entry.slug().to_vec(),
            reason,
        })
    }
}

/// One journal entry as `entry.list` prints it: slug, occurrence, anchor, what, group, rhythm.
#[derive(Clone, Debug)]
pub struct EntryItem {
    pub slug: Bytes,
    pub occurrence: usize,
    pub anchor: Option<Bytes>,
    pub what: Option<Bytes>,
    pub group: Option<Bytes>,
    pub rhythm: Option<Bytes>,
}

impl EntryItem {
    pub fn of(a: &Art, i: usize) -> Option<EntryItem> {
        let it = a.items.get(i)?;
        Some(EntryItem {
            slug: it.slug().to_vec(),
            occurrence: it.occurrence,
            anchor: it.anchor.clone(),
            what: it.what.clone(),
            group: it.group.clone(),
            rhythm: it.rhythm.clone(),
        })
    }
}

/// One later closer naming an entry, as `entry.closure` prints it: the closing entry, its anchor,
/// and the closer.
#[derive(Clone, Debug)]
pub struct EntryCloser {
    pub by: Bytes,
    pub by_anchor: Bytes,
    pub closer: Closer,
}

/// The predecessor a finding's SUPERSEDES line names, with the reason it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Supersedes {
    pub name: Bytes,
    pub reason: Bytes,
}

/// One finding as the record's data protocol prints it, every field the full shape holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub name: Bytes,
    pub ordinal: usize,
    pub supersedes: Option<Supersedes>,
    pub refs: Vec<Bytes>,
    pub summary: Bytes,
    pub extra_fields: Vec<(Bytes, Bytes)>,
    pub head_text: Option<Bytes>,
    pub extra_lines: Vec<Bytes>,
    pub superseded_by: Option<Bytes>,
    pub next: Option<Kind>,
}

impl Finding {
    /// The finding at one item of a parsed knowledge.
    pub fn of(a: &Art, i: usize) -> Option<Finding> {
        let it = a.items.get(i)?;
        Some(Finding {
            name: it.name().to_vec(),
            ordinal: i + 1,
            supersedes: it.sup_name.clone().map(|name| Supersedes {
                name,
                reason: it.sup_reason.clone().unwrap_or_default(),
            }),
            refs: it.refs.clone(),
            summary: it.summary.clone().unwrap_or_default(),
            extra_fields: it.extra_fields.clone(),
            head_text: it.head_text.clone(),
            extra_lines: it.extra_lines.clone(),
            superseded_by: a.successor(it.name()).map(<[u8]>::to_vec),
            next: model::next_kind(a, i),
        })
    }
}

/// One finding as the finding list prints it: the summary row's fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingItem {
    pub name: Bytes,
    pub summary: Bytes,
    pub refs: Vec<Bytes>,
    pub supersedes: Option<Bytes>,
    pub active: bool,
}

impl FindingItem {
    /// The finding item at one item of a parsed knowledge.
    pub fn of(a: &Art, i: usize) -> Option<FindingItem> {
        let it = a.items.get(i)?;
        Some(FindingItem {
            name: it.name().to_vec(),
            summary: it.summary.clone().unwrap_or_default(),
            refs: it.refs.clone(),
            supersedes: it.sup_name.clone(),
            active: a.successor(it.name()).is_none(),
        })
    }
}

/// One journal anchor as the record's data protocol prints it: the stamp's receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub seq: usize,
    pub anchor: Bytes,
    pub date: Option<Bytes>,
    pub continues: Option<Bytes>,
    pub attention: Option<Bytes>,
    pub head_text: Option<Bytes>,
    pub extra_lines: Vec<Bytes>,
    pub next: Option<Kind>,
}

impl Anchor {
    pub fn of(a: &Art, i: usize) -> Option<Anchor> {
        let it = a.items.get(i)?;
        Some(Anchor {
            seq: i + 1,
            anchor: it.anchor.clone().unwrap_or_default(),
            date: it.adate.clone(),
            continues: it.cont.clone(),
            attention: it.att.clone(),
            head_text: it.head_text.clone(),
            extra_lines: it.extra_lines.clone(),
            next: model::next_kind(a, i),
        })
    }
}

/// One row the store search answered: the container and id read from the matched key, and the
/// driver's snippet with its one leading space dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreRow {
    pub container: Bytes,
    pub id: Bytes,
    pub snippet: Bytes,
}

/// One record the container check named, its key and the violations of its declaration in the
/// declaration's order and the leftover fields' encounter order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreCheckRow {
    pub key: Bytes,
    pub violations: Vec<crate::store_text::StoreViolation>,
}

/// The answer as data. `wire` is its record data protocol form, the only bytes the core makes;
/// every human byte and every exit code is the app's.
#[derive(Clone, Debug)]
pub enum Answer {
    /// session.bootstrapped: the unit and its first state.
    Bootstrapped {
        unit: Unit,
        state: State,
    },
    /// session.list, session.active, and session.units: the listing's data protocol bytes.
    Units {
        wire: Bytes,
    },
    /// lane.get: one lane artifact's data protocol bytes.
    LaneGet {
        wire: Bytes,
    },
    /// lane.create: the unit and the lane whose recipe and empty journal the plan wrote.
    LaneCreated {
        unit: Unit,
        lane: Bytes,
    },
    /// lane.record: the unit, the lane, and the appended entry's data protocol bytes.
    LaneRecorded {
        unit: Unit,
        lane: Bytes,
        entry: Bytes,
    },
    /// lane.write_report: the unit, the lane, and the stored report's byte count as digits.
    LaneReported {
        unit: Unit,
        lane: Bytes,
        bytes: Bytes,
    },
    /// ctx rhythm list: every effective rhythm in list order and every file passed over.
    RhythmsListed {
        catalog: RhythmCatalog,
    },
    /// ctx rhythm current: the line's data, the app's words.
    RhythmCurrent {
        current: RhythmCurrent,
    },
    /// ctx rhythm show: the effective copy's text.
    RhythmShown {
        name: Bytes,
        body: Bytes,
    },
    /// ctx rhythm show: the file was found and its read failed, today's rc 2 and no message.
    RhythmUnreadable {
        name: Bytes,
    },
    /// ctx unit search: the merged rows' answer, or the first fan-out child's failure as values.
    Searched {
        wire: Option<Bytes>,
        failure: Option<ReadFailed>,
    },
    /// session.refs_to: the referrers' data protocol bytes.
    RefsTo {
        wire: Bytes,
    },
    /// ctx unit diagnose: the resolver's answers and the listing's count as data.
    Diagnosed {
        config_present: bool,
        config_driver: Option<Bytes>,
        driver_name: Bytes,
        driver_source: DriverSource,
        descriptor: ResolverAnswer,
        health: ResolverAnswer,
        active: ActiveCount,
        modes: Option<Bytes>,
        leftovers: Option<ResolverAnswer>,
    },
    /// store check: the upkeep's answer after the landing, its form telling the app which of
    /// today's lines to make.
    Checked {
        form: StoreCheckForm,
        upkeep: UpkeepAnswer,
    },
    /// store check: the upkeep the storage refused, after the landing framed and ended as today.
    UpkeepRefused {
        refusal: Refusal,
    },
    /// store check `<container>`: every record breaking the declaration, its key and the typed
    /// violations the app's renderer makes today's lines of, in the listing's order.
    StoreChecked {
        container: Bytes,
        rows: Vec<StoreCheckRow>,
    },
    /// store get: the record the one read answered, the container's own declaration when the path
    /// named `containers/<id>`.
    StoreGot {
        container: Bytes,
        id: Bytes,
        record: Bytes,
    },
    /// store put and store set: the one record the landed plan wrote, its id as today's line
    /// prints it.
    StoreWrote {
        container: Bytes,
        id: Bytes,
    },
    /// store delete: the record id or the container name the landed plan removed, today's
    /// printed line.
    StoreDeleted {
        id: Bytes,
    },
    /// The private store reader's count: how many keys the container's prefix holds.
    StoreCounted {
        count: usize,
    },
    /// store list: the container's keys and their raw values in the driver's order.
    StoreListed {
        container: Bytes,
        keys: Vec<Bytes>,
        values: Vec<Option<Bytes>>,
    },
    /// store list containers: the declaration keys and their raw values.
    StoreContainers {
        keys: Vec<Bytes>,
        values: Vec<Option<Bytes>>,
    },
    /// store search: every matching row, before the app's limit.
    StoreSearched {
        rows: Vec<StoreRow>,
    },
    /// ctx unit migrate --sweep: the segments one plan call derived, the top of the roots last
    /// when the caller asked for all.
    SweepPlanned {
        segments: Vec<SweepSegment>,
    },
    /// ctx unit migrate --sweep: one segment's sweep call answered after its landing.
    Swept {
        segment: SweepSegment,
        upkeep: UpkeepAnswer,
    },
    /// ctx unit migrate --sweep: the both-roots guard's answer, whether the deprecated root was
    /// walked and, when it was, how many keys the current root holds too.
    SweepGuarded {
        walked: bool,
    },
    /// ctx unit migrate --sweep: a segment's call or guard refused after the landing, before the
    /// app prints the lines of the segments before it and the stopped line.
    SweepRefused {
        refusal: Refusal,
    },
    /// session.load: the selection the view applies and the session.load data protocol bytes.
    Loaded {
        unit: Unit,
        wire: Bytes,
        selection: crate::load::Selection,
    },
    /// session.board: the board's data protocol bytes: the live entries, the open tasks and
    /// threads, the backlog flag, and the rhythm stamp; and the rhythm in force the board's line
    /// names, as data, the app's words.
    Boarded {
        unit: Unit,
        wire: Bytes,
        rhythm: RhythmCurrent,
    },
    /// session.audit: the audit's data protocol bytes and whether the record was clean, the
    /// app's exit code.
    Audited {
        unit: Unit,
        wire: Bytes,
        clean: bool,
    },
    /// session.refload: the reference units' selection and the session.refload data protocol
    /// bytes.
    RefLoaded {
        wire: Bytes,
        selection: crate::load::Selection,
    },
    /// session.stamp: the anchor moved from `A<n>` to `A<n+1>`, its dated anchor item the receipt.
    Stamped {
        unit: Unit,
        previous_anchor: Bytes,
        current_anchor: Bytes,
        receipt: Anchor,
    },
    /// session.objective: the old and new wording and the receipt entry that closes the old
    /// live rewording receipts beside it.
    Objective {
        unit: Unit,
        previous_objective: Bytes,
        objective: Bytes,
        receipt: Entry,
    },
    /// session.refs: the reference units the state now carries.
    Refs {
        unit: Unit,
        ref_sessions: Vec<Bytes>,
    },
    /// session.close: the unit moved to CLOSED, the open tasks the backlog held when it closed,
    /// and the audit the close view warns from, its data protocol object whole.
    Closed {
        unit: Unit,
        status: Bytes,
        open_tasks: Vec<Bytes>,
        audit: Bytes,
    },
    /// session.reopen: the unit moved back to ACTIVE.
    Reopened {
        unit: Unit,
        status: Bytes,
    },
    /// unit.transfer: the plan, its census, the pointer, and the outside referrers, as the
    /// record's data protocol prints them.
    Transferred {
        wire: Bytes,
    },
    /// entry.record: the appended entry and, for a stamped write, the gate line's data.
    Recorded {
        unit: Unit,
        entry: Entry,
        rhythm: Option<RhythmGate>,
    },
    /// entry.get: one entry and its positional closure.
    EntryShown {
        unit: Unit,
        entry: Entry,
        closed: EntryClosedState,
    },
    /// entry.list: the journal's entry items in journal order, every occurrence.
    EntryListed {
        unit: Unit,
        entries: Vec<EntryItem>,
    },
    /// entry.closure: the last occurrence and every later closer naming it.
    EntryClosed {
        unit: Unit,
        slug: Bytes,
        occurrence: usize,
        closed: bool,
        closers: Vec<EntryCloser>,
    },
    /// finding.add and finding.update: the finding as the knowledge now holds it.
    FindingAdded {
        unit: Unit,
        finding: Finding,
    },
    /// finding.update: the finding after its fields were rewritten.
    FindingUpdated {
        unit: Unit,
        finding: Finding,
    },
    /// finding.supersede: the successor and the predecessor it names.
    FindingSuperseded {
        unit: Unit,
        superseded: Bytes,
        finding: Finding,
    },
    /// finding.drop: the name the knowledge no longer holds.
    FindingDropped {
        unit: Unit,
        name: Bytes,
    },
    /// finding.get: one finding as the knowledge holds it.
    FindingShown {
        unit: Unit,
        finding: Finding,
    },
    /// finding.list: the knowledge's finding items in knowledge order.
    FindingListed {
        unit: Unit,
        findings: Vec<FindingItem>,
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
    /// ctx config load: the effective entries and the warnings in the reader's order.
    ConfigLoaded {
        entries: Vec<crate::config::ConfigEntry>,
        warnings: Vec<crate::config::ConfigWarning>,
    },
    /// ctx config get: one effective value.
    ConfigGot {
        value: Bytes,
    },
    /// ctx config schema: the declared schemas by namespace in discovery order.
    ConfigSchemas {
        groups: Vec<crate::config::ConfigSchemaGroup>,
    },
    /// The app's reference check: every value was suggested, shaped, and, where asked, walked,
    /// with nothing to answer.
    RefsChecked,
    /// A configuration set or unset: the write landed, and the driver an unset left dangling so
    /// the app can print today's notice after its answer.
    ConfigWritten {
        dangling: Option<Bytes>,
    },
    /// A module's own data operation: the doorway's whole answer as data, its text and exit code
    /// the app's.
    Data(DataAnswer),
    /// A step-five record command's answer: the command's function and the exact printed output
    /// and stderr bytes the engine writes.
    RecordVerb {
        function: Function,
        out: Bytes,
        err: Bytes,
    },
}
