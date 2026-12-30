//! The jobs the app constructs from its arguments and its payload, one per unit verb, and the
//! one dispatch the loop calls: a job knows whether it writes, decides from the data handed so
//! far, and answers after the landing.

use crate::bootstrap;
use crate::config::ConfigPlace;
use crate::contract::{
    Answer, Bytes, Data, Decision, Fingerprint, Function, Key, Landing, Plan, StoreCheckForm,
    SweepSegment, TurnSet, Unit,
};
use crate::entries;
use crate::findings;
use crate::sessions;
use crate::store;
use crate::store_check;
use crate::store_decl;
use crate::store_text::Action;
use crate::store_write;
use crate::sweep;
use crate::tasks;
use crate::transfer;

/// Whether an operation writes, so the loop knows to take the turn before round zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Read,
    Write,
}

/// Who is calling the job: a kind and an id, both bytes, and an opaque value no verb decides on,
/// and a generated id never draws from. The command line and the unit module's data program say
/// nothing (`none`); a harness hands its own kind and id in; a module's data program is the
/// `module` kind with the module's installed name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caller {
    kind: Bytes,
    id: Bytes,
}

impl Caller {
    /// The caller not said: empty kind and id.
    pub const fn none() -> Caller {
        Caller {
            kind: Vec::new(),
            id: Vec::new(),
        }
    }

    /// One caller pair, as handed in.
    pub fn new(kind: Bytes, id: Bytes) -> Caller {
        Caller { kind, id }
    }

    /// Our harness's caller: the `harness` kind with its own session or writer id.
    pub fn harness(id: impl Into<Bytes>) -> Caller {
        Caller::new(b"harness".to_vec(), id.into())
    }

    /// A module data program's caller: the `module` kind with the module's installed name.
    pub fn module(name: impl Into<Bytes>) -> Caller {
        Caller::new(b"module".to_vec(), name.into())
    }

    /// The caller's kind.
    pub fn kind(&self) -> &[u8] {
        &self.kind
    }

    /// The caller's id.
    pub fn id(&self) -> &[u8] {
        self.id.as_slice()
    }

    /// The one caller line value `kind:id`, when both kind and id are non-empty.
    pub fn line(&self) -> Option<Vec<u8>> {
        if self.kind.is_empty() || self.id.is_empty() {
            return None;
        }
        let mut line = self.kind.clone();
        line.push(b':');
        line.extend_from_slice(&self.id);
        Some(line)
    }
}

/// The references a job carries: the command line's shaped values, already walked by the app; or a
/// module's own data door's raw payload list, read where today's record read it, after the unit
/// and field checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refs {
    Handed(Vec<Bytes>),
    Listed(Listed),
}

/// A payload list as its door read it: the count line, and the elements the payload held before
/// the first it lacked (the read refuses at that gap).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub count: Bytes,
    pub items: Vec<Bytes>,
}

/// One transfer selector list: the command line's parsed values, or a module's own data door's raw
/// payload list, read where today's record read it, after the units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectorList {
    Handed(Vec<Bytes>),
    Listed(Listed),
}

/// The repositories a fresh unit names: the command line's shaped values, or a module's own data
/// door's raw payload list, read where today's record read it, after the unit, objective, and
/// attention checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Repos {
    Handed(Vec<Bytes>),
    Listed(Listed),
}

/// How the A1 attention is decided: the command line hands none and the core asks the
/// version-control branch line in its own words; a module's own data door hands today's payload
/// text, which it requires exactly as the record always did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attention {
    Derived,
    Given(Option<Bytes>),
}

/// unit bootstrap: the first state, the empty backlog and knowledge, and the journal's A1 anchor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bootstrap {
    pub caller: Caller,
    pub unit: Bytes,
    pub objective: Option<Bytes>,
    pub attention: Attention,
    pub repos: Repos,
}

/// session.stamp: the date the anchor carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub caller: Caller,
    pub unit: Bytes,
    pub date: Option<Bytes>,
}

/// session.objective: the new wording and the date its receipt carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objective {
    pub caller: Caller,
    pub unit: Bytes,
    pub objective: Option<Bytes>,
    pub date: Option<Bytes>,
}

/// session.refs: the read-only reference units, none clearing the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetRefs {
    pub caller: Caller,
    pub unit: Bytes,
    pub units: Vec<Bytes>,
}

/// session.close: the unit marked CLOSED.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close {
    pub caller: Caller,
    pub unit: Bytes,
}

/// session.reopen: a CLOSED unit marked ACTIVE again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitReopen {
    pub caller: Caller,
    pub unit: Bytes,
}

/// session.load: the unit whose parts the load reads and selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Load {
    pub caller: Caller,
    pub unit: Bytes,
}

/// session.refload: the reference units the refs form reads and selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadRefs {
    pub caller: Caller,
    pub units: Vec<Bytes>,
}

/// session.board: the unit whose live journal, open tasks, and open threads the board prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub caller: Caller,
    pub unit: Bytes,
}

/// session.audit: the unit whose record the audit checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Audit {
    pub caller: Caller,
    pub unit: Bytes,
}

/// The listing's form: session.list (the whole namespace with each journal's last event),
/// session.active (the next move, every unit or one), or session.units (the units of one repo).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListForm {
    List,
    Active,
    One(Bytes),
    Repo(Bytes),
}

/// The unit listing: the form whose read and wire the job answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Units {
    pub caller: Caller,
    pub form: ListForm,
    /// Whether the drawer is record-shaped: the listing reads the unit namespace's records and
    /// scopes instead of the old state and backlog documents.
    pub record: bool,
}

/// lane.get: one lane artifact the get verb's address names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneGet {
    pub caller: Caller,
    pub unit: Bytes,
    pub lane: Bytes,
    pub art: Bytes,
}

/// The brief the command line's lane create parsed: the recipe's fields and the header lists, in
/// the order the flags were given, when the recipe is composed rather than handed in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaneBrief {
    pub goal: Bytes,
    pub branch: Bytes,
    pub writes: Bytes,
    pub rhythm: Bytes,
    pub substrate: Bytes,
    pub scope: Vec<Bytes>,
    pub report: Vec<Bytes>,
    pub refs: Vec<Bytes>,
    pub tasks: Vec<Bytes>,
    pub decisions: Vec<Bytes>,
    pub facts: Vec<Bytes>,
}

/// Where a lane create's recipe comes from: the command line's brief, composed into stored text by
/// the core, or a module's own data door's raw document, stored byte for byte as it was handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaneSource {
    Brief(Box<LaneBrief>),
    Stored(Bytes),
}

/// lane.create: the recipe and, for a fresh lane, its empty journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneCreate {
    pub caller: Caller,
    pub unit: Bytes,
    pub lane: Bytes,
    pub source: LaneSource,
    pub replace: bool,
}

/// lane.record: one appended lane journal entry, its fields, and its refs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneRecord {
    pub caller: Caller,
    pub unit: Bytes,
    pub lane: Bytes,
    pub what: Option<Bytes>,
    pub thread: Option<Bytes>,
    pub refs: Option<Refs>,
    pub slug: Option<Bytes>,
    pub date: Option<Bytes>,
    pub epoch: Option<Bytes>,
}

/// lane.write_report: the report's body, already normalized and validated by the caller, stored
/// whole as the lane's one report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneWriteReport {
    pub caller: Caller,
    pub unit: Bytes,
    pub lane: Bytes,
    pub body: Bytes,
}

/// ctx rhythm list: no operand; the workspace's rhythms are the loop's read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RhythmList;

/// ctx rhythm current: one unit, read for its last stamped entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmCurrent {
    pub caller: Caller,
    pub unit: Bytes,
}

/// ctx rhythm show: one name whose effective copy the loop reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmShow {
    pub caller: Caller,
    pub name: Bytes,
}

/// ctx unit search: the query and the scope the app parsed, the effective mode and limit, and
/// whether the fan-out gate was set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search {
    pub caller: Caller,
    pub query: Bytes,
    pub unit: Bytes,
    pub all: bool,
    pub etype: Bytes,
    pub mode: Bytes,
    pub limit: Bytes,
    pub fanout: bool,
}

/// session.refs_to: the unit or full address, and the argument words after it as the caller
/// handed them (`all` or none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefsTo {
    pub caller: Caller,
    pub target: Bytes,
    pub args: Vec<Bytes>,
}

/// ctx config load: the module namespace or all of them, whether the owner verb calls, and the
/// place and raw folder listings the edge handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigLoad {
    pub caller: Caller,
    pub place: ConfigPlace,
    pub module: Bytes,
    pub owner: bool,
}

/// ctx config get: the full `<namespace>.<key>` the app parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigGet {
    pub caller: Caller,
    pub place: ConfigPlace,
    pub key: Bytes,
}

/// ctx config schema: one namespace or all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigSchema {
    pub caller: Caller,
    pub place: ConfigPlace,
    pub ns: Bytes,
}

/// A configuration set or unset: the namespace and local key the app parsed, the value a set
/// carries (none for an unset), whether the store config's hook runs, and the place and raw
/// folder listings the edge handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigWrite {
    pub caller: Caller,
    pub place: ConfigPlace,
    pub namespace: Bytes,
    pub key: Bytes,
    pub value: Option<Bytes>,
    pub hook: bool,
}

/// ctx unit diagnose: the configuration the edge read, the driver override, the leftovers flag,
/// and whether the answer is the JSON form (whose rendering asks for no mode registry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnose {
    pub caller: Caller,
    pub config_present: bool,
    pub config_driver: Option<Bytes>,
    pub env_driver: Option<Bytes>,
    pub leftovers: bool,
    pub json: bool,
    /// Whether the drawer is record-shaped: the active count reads the unit records' statuses.
    pub record: bool,
}

/// unit.transfer: the source and target, the dry run, the four selector lists, the date and second
/// the pointer carries, and the data door's positional leftovers (empty at the command line).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub caller: Caller,
    pub source: Bytes,
    pub target: Bytes,
    pub dry: bool,
    pub tasks: SelectorList,
    pub findings: SelectorList,
    pub entries: SelectorList,
    pub groups: SelectorList,
    pub date: Option<Bytes>,
    pub epoch: Option<Bytes>,
    pub extra: Vec<Bytes>,
}

/// store check's sweep forms: the leftovers probe, or the sweep with the flags the app handed in
/// today's order (--dry-run then --delete).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreCheck {
    pub caller: Caller,
    pub form: StoreCheckForm,
    pub sweep_args: Vec<Bytes>,
}

/// store check `<container>`: the stored declaration the app read at its edge (absent when the
/// container has none), and the --declaration file's canonical record when the flag named one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreCheckContainer {
    pub caller: Caller,
    pub container: Bytes,
    pub declaration: Option<Bytes>,
    pub declaration_file: Option<Bytes>,
}

/// store get: the path the app parsed and the declaration it read at the edge, absent when the
/// container has none. The job answers the container's own declaration or the one record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreGet {
    pub caller: Caller,
    pub container: Bytes,
    pub id: Bytes,
    pub declaration: Option<Bytes>,
}

/// store list: the container (or `containers`), its raw declaration, and the field filters whose
/// shape the job checks before the listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreList {
    pub caller: Caller,
    pub container: Bytes,
    pub declaration: Option<Bytes>,
    pub filters: Vec<(Bytes, Bytes)>,
}

/// store search: the query, the narrowing words, the mode the app canonicalized, and the fan-out
/// gate the app read at its edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreSearch {
    pub caller: Caller,
    pub query: Bytes,
    pub container: Bytes,
    pub etype: Bytes,
    pub mode: Bytes,
    pub fanout: bool,
    /// The live container names the app read from the store namespace's migrated declarations.
    pub migrated_live: Vec<Bytes>,
}

/// store put: the namespace the job answers for, the container (or an id under it), the write
/// forms the app read off the arguments, the block bodies it read at their flag's position, the
/// day a default fills, and the minting's three handed sources; the app's counter base is the
/// fourth. The declaration and the container's keys are the loop's answers, never the app's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorePut {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub id: Bytes,
    pub actions: Vec<Action>,
    /// The one universal clock reading the mechanical fields take.
    pub now: Bytes,
    pub date: Bytes,
    pub seed: u64,
    pub who: u32,
    pub counter: u64,
    /// The migrated `_decl/<container>` record's bytes when the declaration came from the
    /// reserved declaration area, None for an old `containers/<container>` declaration.
    pub migrated: Option<Bytes>,
}

/// store set: the namespace, the container and id, the write forms, and the day a default fills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreSet {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub id: Bytes,
    pub actions: Vec<Action>,
    /// The one universal clock reading the mechanical fields take.
    pub now: Bytes,
    pub date: Bytes,
    /// The migrated `_decl/<container>` record's bytes when the declaration came from the
    /// reserved declaration area, None for an old `containers/<container>` declaration.
    pub migrated: Option<Bytes>,
}

/// store delete: the namespace, the container path the app parsed, and the one id (or, for the
/// `containers` path, the declaration's name). The job answers both today's forms: the record's
/// deletion with its id retired, or the container's drop with every key removed and its
/// declaration kept dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreDelete {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub id: Bytes,
    /// The removal's reason, required non-empty: stored on each removal record and trace.
    pub reason: Bytes,
    /// The one universal clock reading the trace and removal record take.
    pub now: Bytes,
    /// The migrated `_decl/<container>` record's bytes when the declaration came from the
    /// reserved declaration area, None for an old `containers/<container>` declaration.
    pub migrated: Option<Bytes>,
}

/// store put `containers/<name>`: the declaration to declare, its write forms, and the day a
/// default fills. The store's kept lines are the loop's read, never the app's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreDeclare {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub actions: Vec<Action>,
    pub date: Bytes,
    /// The one universal clock reading the migrated declaration record's mechanical fields take.
    pub now: Bytes,
    /// The migrated `_decl/<container>` record's bytes when one stands, None for an old
    /// `containers/<container>` declaration or an absent container.
    pub migrated: Option<Bytes>,
}

/// store set `containers/<name>`: the declaration to change forward only, its write forms, and the
/// day a default fills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreChange {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub actions: Vec<Action>,
    pub date: Bytes,
    /// The one universal clock reading the migrated declaration record's mechanical fields and
    /// trace take.
    pub now: Bytes,
    /// The migrated `_decl/<container>` record's bytes when the declaration came from the
    /// reserved declaration area, None for an old `containers/<container>` declaration.
    pub migrated: Option<Bytes>,
}

/// The private store reader's own: the container, its owning extension, and the declaration the
/// app validated from the extension's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreOwn {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub owner: Bytes,
    pub declaration: Bytes,
}

/// The private store reader's drop: the container and the owner the uninstaller answers as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreDrop {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
    pub owner: Bytes,
    /// The removal's reason, required non-empty: the installers pass the uninstall itself.
    pub reason: Bytes,
}

/// The private store reader's count: the container whose prefix the number counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreCount {
    pub caller: Caller,
    pub namespace: Bytes,
    pub container: Bytes,
}

/// ctx unit migrate --sweep: the plan call that names every segment, over the named units or the
/// whole namespace, with the declaration guard's answer handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepPlan {
    pub caller: Caller,
    pub units: Vec<Bytes>,
    pub all: bool,
    pub declared: bool,
    /// The record-shaped namespace: units are bare record keys and a whole-namespace plan
    /// derives its segments from the record listing in one round.
    pub record: bool,
}

/// ctx unit migrate --sweep: one segment's sweep call, its flags and the stamp the backup carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepCall {
    pub caller: Caller,
    pub segment: SweepSegment,
    pub namespace: Bytes,
    pub dry: bool,
    pub del: bool,
    pub stamp: Bytes,
}

/// ctx unit migrate --sweep: one segment's both-roots guard, a dry run before its sweep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepGuard {
    pub caller: Caller,
    pub segment: SweepSegment,
    pub namespace: Bytes,
}

/// The reference check the app asks before a write: the verb's label, the writing unit, the
/// values, and the two passes it makes. A read: the check suggests, shapes, and walks, and no
/// write is ever its plan.
pub type RefCheck = crate::refs::RefCheck;

impl ListForm {
    /// The record function the form answers.
    pub fn function(&self) -> Function {
        match self {
            ListForm::List => Function::SessionList,
            ListForm::Active | ListForm::One(_) => Function::SessionActive,
            ListForm::Repo(_) => Function::SessionUnits,
        }
    }
}

/// task add.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Add {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
    pub objective: Option<Bytes>,
    pub description: Option<Bytes>,
    pub criteria: Option<Bytes>,
    pub details: Option<Bytes>,
    pub refs: Option<Refs>,
}

/// task update: every field optional, since an absent one keeps its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
    pub objective: Option<Bytes>,
    pub description: Option<Bytes>,
    pub criteria: Option<Bytes>,
    pub details: Option<Bytes>,
    pub refs: Option<Refs>,
}

/// task start and task reopen: one status move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
}

/// task complete: the evidence and the date handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Complete {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
    pub evidence: Option<Bytes>,
    pub date: Option<Bytes>,
}

/// task drop: the reason and the date handed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
    pub reason: Option<Bytes>,
    pub date: Option<Bytes>,
}

/// task list: the status filter the app canonicalized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub caller: Caller,
    pub unit: Bytes,
    pub status: Bytes,
}

/// task show: one task whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Show {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
}

/// A rhythm value a job carries: the command line's stamp, `<name> <N> <GATE>`, checked against
/// the named rhythm and answered with its next gate; or a module's own data door's raw payload
/// value, stored exactly as today's data program stored it, unchecked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rhythm {
    Stamped(Bytes),
    Stored(Bytes),
}

/// One closer as the command line parsed it: its kind, targets, verdict, and reason.
pub type CloserSpec = crate::model::Closer;

/// One closer as a data door read it: each field as the payload held it, absent or present.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RawCloser {
    pub kind: Option<Bytes>,
    pub targets: Option<Listed>,
    pub verdict: Option<Bytes>,
    pub reason: Option<Bytes>,
}

/// The closers a job carries: the command line's parsed values, or a module's own data door's
/// payload fields read by the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closers {
    Handed(Vec<CloserSpec>),
    Payload {
        count: Option<Bytes>,
        closers: Vec<RawCloser>,
    },
}

/// unit record: the journal's append, its fields, its closers, and its rhythm stamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub caller: Caller,
    pub unit: Bytes,
    pub what: Option<Bytes>,
    pub group: Option<Bytes>,
    pub thread: Option<Bytes>,
    pub rhythm: Option<Rhythm>,
    pub knowledge: Option<Bytes>,
    pub refs: Option<Refs>,
    pub closers: Closers,
    pub slug: Option<Bytes>,
    pub date: Option<Bytes>,
    pub epoch: Option<Bytes>,
}

/// entry show and entry closure: one entry by its slug, the last occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryShow {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
}

/// entry list: the filters the command line handed in, `--anchor=A<N>` and `--group=<token>`, in
/// their argument order; the core reads them at today's point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryList {
    pub caller: Caller,
    pub unit: Bytes,
    pub filters: Vec<Bytes>,
}

/// entry closure: one entry's closure by its slug, the last occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryClosure {
    pub caller: Caller,
    pub unit: Bytes,
    pub slug: Bytes,
}

/// finding add: the name, the summary, an optional predecessor, and the refs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingAdd {
    pub caller: Caller,
    pub unit: Bytes,
    pub name: Bytes,
    pub summary: Option<Bytes>,
    pub supersedes: Option<Bytes>,
    pub supersedes_reason: Option<Bytes>,
    pub refs: Option<Refs>,
}

/// finding update: the summary and refs a rewrite takes, each optional.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingUpdate {
    pub caller: Caller,
    pub unit: Bytes,
    pub name: Bytes,
    pub summary: Option<Bytes>,
    pub refs: Option<Refs>,
}

/// finding supersede: the predecessor, the successor, and the successor's fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingSupersede {
    pub caller: Caller,
    pub unit: Bytes,
    pub old: Bytes,
    pub new: Bytes,
    pub summary: Option<Bytes>,
    pub reason: Option<Bytes>,
    pub refs: Option<Refs>,
}

/// finding drop: the name the knowledge no longer holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingDrop {
    pub caller: Caller,
    pub unit: Bytes,
    pub name: Bytes,
}

/// finding show: one finding by its NAME.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingShow {
    pub caller: Caller,
    pub unit: Bytes,
    pub name: Bytes,
}

/// finding list: the `active` or `all` word the caller handed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingList {
    pub caller: Caller,
    pub unit: Bytes,
    pub which: Bytes,
}

/// A module's own data operation: the doorway's whole call, the namespace its storage answers
/// for, and the caller the doorway was told once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataJob {
    pub caller: Caller,
    pub namespace: Bytes,
    pub op: DataOp,
}

/// One data doorway operation's inputs, every argument the app already parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataOp {
    /// get: the form the flags chose and the keys in the caller's order.
    Get { form: GetForm, keys: Vec<Key> },
    /// put: the key, the condition the write carries, and the value read from stdin.
    Put {
        key: Key,
        expect: Option<Fingerprint>,
        value: Bytes,
    },
    /// list: the key prefix, empty for the whole namespace.
    List { prefix: Key },
    /// delete: the key and the condition the write carries.
    Delete {
        key: Key,
        expect: Option<Fingerprint>,
    },
    /// batch: the action wire read whole from stdin.
    Batch { wire: Bytes },
    /// scan: the namespace whole.
    Scan,
    /// search: the one text.
    Search { text: Bytes },
    /// root: the caller's place as the driver answers it through `storage.place`.
    Root,
    /// fields: the declaration's field lines.
    Fields { fields: Vec<Bytes> },
    /// record-get: one typed record of the caller's namespace.
    RecordGet { key: Key },
    /// record-put: the key, the declaration's field lines, and the write forms; create only.
    RecordPut {
        key: Key,
        fields: Vec<Bytes>,
        actions: Vec<Action>,
        now: Bytes,
        date: Bytes,
    },
    /// record-set: the write forms applied to a stored record, update only; the caller's
    /// fingerprint when it gave one, the stored value's own fingerprint when it did not.
    RecordSet {
        key: Key,
        fields: Vec<Bytes>,
        actions: Vec<Action>,
        expect: Option<Fingerprint>,
        now: Bytes,
        date: Bytes,
    },
    /// record-check: the write forms applied to a stored record with nothing written.
    RecordCheck {
        key: Key,
        fields: Vec<Bytes>,
        actions: Vec<Action>,
        now: Bytes,
        date: Bytes,
    },
    /// record-write: the whole door request on stdin and the clock reading it lands with.
    RecordWrite {
        wire: Bytes,
        now: Bytes,
        date: Bytes,
    },
    /// record-migrate: an upgrade hook's wire list landed as migrated records with unknown times
    /// omitted, version one, and no trace. No clock reading: the migrated plan invents no time.
    RecordMigrate { wire: Bytes },
}

impl DataOp {
    /// Whether the operation writes, so the loop takes the doorway's set before round zero.
    pub fn writes(&self) -> bool {
        matches!(
            self,
            DataOp::Put { .. }
                | DataOp::Delete { .. }
                | DataOp::Batch { .. }
                | DataOp::RecordPut { .. }
                | DataOp::RecordSet { .. }
                | DataOp::RecordWrite { .. }
                | DataOp::RecordMigrate { .. }
        )
    }
}

/// The form get's flags chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetForm {
    /// The raw bytes, one call for every key.
    Bytes,
    /// One key's raw bytes under the fingerprint header.
    Raw,
    /// One line per key: its fingerprint and value, or its absence.
    Fingerprints,
}

/// One labelled flag a record command was given: its name without leading dashes and its value
/// when the flag takes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordFlag {
    pub name: Bytes,
    pub value: Option<Bytes>,
}

/// The step-five record commands' shared job: the caller, the positional operands in command
/// order, the flags in the order given, the standard-input body where the command reads one, the
/// clock reading and local date of the write, and the lane and JSON switches of the load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordJob {
    pub caller: Caller,
    pub operands: Vec<Bytes>,
    pub flags: Vec<RecordFlag>,
    pub stdin: Bytes,
    pub now: Bytes,
    pub today: Bytes,
    pub lane: Option<Bytes>,
    pub json: bool,
}

impl RecordJob {
    /// The `index`th positional operand, none when the command was given fewer.
    pub fn operand(&self, index: usize) -> Option<&[u8]> {
        self.operands.get(index).map(Vec::as_slice)
    }

    /// The first operand as a valid unit turn name.
    pub fn unit(&self) -> Option<Unit> {
        Unit::new(self.operands.first()?).ok()
    }

    /// The last value of the flag `name`, when the command carried it.
    pub fn flag(&self, name: &[u8]) -> Option<&[u8]> {
        self.flags
            .iter()
            .rev()
            .find(|f| f.name.as_slice() == name)
            .and_then(|f| f.value.as_deref())
    }

    /// Every value of the repeated flag `name`, in the order given.
    pub fn flag_values(&self, name: &[u8]) -> Vec<&[u8]> {
        self.flags
            .iter()
            .filter(|f| f.name.as_slice() == name)
            .filter_map(|f| f.value.as_deref())
            .collect()
    }

    /// Whether the command carried the flag `name`.
    pub fn has_flag(&self, name: &[u8]) -> bool {
        self.flags.iter().any(|f| f.name.as_slice() == name)
    }
}

/// One act of a joined command: the core act it runs and the flags it carries. A command path
/// with `+` joins several acts into one write that lands whole or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinedKind {
    ScopeBegin,
    ScopeUpdate,
    FindingUpdate,
}

/// One act of a joined command with the flags that act carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinedAct {
    pub kind: JoinedKind,
    pub flags: Vec<RecordFlag>,
}

/// A joined command's job: the shared template record job (operands, clock, stamp flag) and the
/// acts joined into one write in command order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinedRecordJob {
    pub job: RecordJob,
    pub acts: Vec<JoinedAct>,
}

/// The unit verbs' jobs: the record's writes and the eight task verbs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Bootstrap(Bootstrap),
    Stamp(Stamp),
    Objective(Objective),
    Refs(SetRefs),
    Close(Close),
    UnitReopen(UnitReopen),
    Load(Load),
    LoadRefs(LoadRefs),
    Board(Board),
    Audit(Audit),
    Units(Units),
    Record(Record),
    EntryShow(EntryShow),
    EntryList(EntryList),
    EntryClosure(EntryClosure),
    FindingAdd(FindingAdd),
    FindingUpdate(FindingUpdate),
    FindingSupersede(FindingSupersede),
    FindingDrop(FindingDrop),
    FindingShow(FindingShow),
    FindingList(FindingList),
    Add(Add),
    Update(Update),
    Start(Move),
    Complete(Complete),
    Reopen(Move),
    Drop(Drop),
    List(List),
    Show(Show),
    LaneCreate(LaneCreate),
    LaneRecord(LaneRecord),
    LaneGet(LaneGet),
    LaneWriteReport(LaneWriteReport),
    RhythmList(RhythmList),
    RhythmCurrent(RhythmCurrent),
    RhythmShow(RhythmShow),
    Search(Search),
    RefsTo(RefsTo),
    Diagnose(Diagnose),
    ConfigLoad(ConfigLoad),
    ConfigGet(ConfigGet),
    ConfigSchema(ConfigSchema),
    ConfigWrite(ConfigWrite),
    Transfer(Transfer),
    StoreCheck(StoreCheck),
    StoreCheckContainer(StoreCheckContainer),
    StoreGet(StoreGet),
    StoreList(StoreList),
    StoreSearch(StoreSearch),
    StorePut(StorePut),
    StoreSet(StoreSet),
    StoreDelete(StoreDelete),
    StoreDeclare(StoreDeclare),
    StoreChange(StoreChange),
    StoreOwn(StoreOwn),
    StoreDrop(StoreDrop),
    StoreCount(StoreCount),
    SweepPlan(SweepPlan),
    SweepCall(SweepCall),
    SweepGuard(SweepGuard),
    RefCheck(RefCheck),
    Data(DataJob),
    /// record-write: the private door's whole record-write request through the shared loop.
    RecordWrite(DataJob),
    /// The step-five record commands, one variant per command over the shared record job.
    RecordUnitBegin(RecordJob),
    RecordUnitClose(RecordJob),
    RecordUnitReopen(RecordJob),
    RecordUnitUpdate(RecordJob),
    RecordScopeBegin(RecordJob),
    RecordScopeTurnTo(RecordJob),
    RecordScopePark(RecordJob),
    RecordScopeConclude(RecordJob),
    RecordScopeDrop(RecordJob),
    RecordScopeReopen(RecordJob),
    RecordScopeUpdate(RecordJob),
    /// A joined scope command (task add with description/details, task update with several
    /// parts) landing one record write all or nothing.
    RecordScopeJoin(JoinedRecordJob),
    RecordPlanAdd(RecordJob),
    RecordPlanTick(RecordJob),
    RecordNoteAdd(RecordJob),
    RecordNoteLetGo(RecordJob),
    RecordNoteUpdate(RecordJob),
    RecordWaitOn(RecordJob),
    RecordWaitArrived(RecordJob),
    RecordWaitLetGo(RecordJob),
    RecordWaitUpdate(RecordJob),
    RecordFindingSettle(RecordJob),
    RecordFindingReplace(RecordJob),
    RecordFindingWithdraw(RecordJob),
    RecordFindingUpdate(RecordJob),
    /// A joined finding update (old parts together, or old and new flags together) landing one
    /// record write all or nothing.
    RecordFindingUpdateJoin(JoinedRecordJob),
    RecordLaneDelegate(RecordJob),
    RecordLaneRecord(RecordJob),
    RecordLaneReport(RecordJob),
    RecordLoad(RecordJob),
    RecordGet(RecordJob),
    RecordHistory(RecordJob),
    RecordRefers(RecordJob),
    RecordEvents(RecordJob),
    RecordSearch(RecordJob),
    RecordCheck(RecordJob),
    RecordRhythmWrite(RecordJob),
    RecordRhythmRemove(RecordJob),
}

/// The unit a record job's first operand names: a bare slug, `unit#<slug>`, or a full scope
/// address `unit#<unit>/scope/<scope>`; an address with another path names no unit turn.
fn record_operand_bytes(job: &RecordJob) -> &[u8] {
    let Some(op) = job.operands.first() else {
        return &[];
    };
    let rest = op.strip_prefix(b"unit#").unwrap_or(op.as_slice());
    if let Some(at) = rest.windows(7).position(|w| w == b"/scope/") {
        return &rest[..at];
    }
    if rest.contains(&b'/') {
        return &[];
    }
    rest
}

impl Job {
    pub fn mode(&self) -> Mode {
        match self {
            Job::EntryShow(_) | Job::EntryList(_) | Job::EntryClosure(_) => Mode::Read,
            Job::FindingShow(_) | Job::FindingList(_) => Mode::Read,
            Job::List(_) | Job::Show(_) | Job::LaneGet(_) => Mode::Read,
            Job::RhythmList(_) | Job::RhythmCurrent(_) | Job::RhythmShow(_) => Mode::Read,
            Job::Load(_) | Job::LoadRefs(_) => Mode::Read,
            Job::Board(_) | Job::Audit(_) | Job::Units(_) => Mode::Read,
            Job::Search(_) | Job::RefsTo(_) | Job::Diagnose(_) => Mode::Read,
            Job::ConfigLoad(_) | Job::ConfigGet(_) | Job::ConfigSchema(_) => Mode::Read,
            Job::RefCheck(_) => Mode::Read,
            Job::RecordLoad(_)
            | Job::RecordGet(_)
            | Job::RecordHistory(_)
            | Job::RecordRefers(_)
            | Job::RecordEvents(_)
            | Job::RecordSearch(_)
            | Job::RecordCheck(_) => Mode::Read,
            Job::ConfigWrite(_) => Mode::Write,
            Job::StoreCheck(j) => match j.form {
                StoreCheckForm::Leftovers => Mode::Read,
                StoreCheckForm::Sweep => Mode::Write,
            },
            Job::StoreCheckContainer(_) => Mode::Read,
            Job::StoreGet(_) | Job::StoreList(_) | Job::StoreSearch(_) => Mode::Read,
            Job::StoreCount(_) => Mode::Read,
            Job::Data(j) if !j.op.writes() => Mode::Read,
            Job::SweepPlan(_) => Mode::Read,
            Job::Bootstrap(_)
            | Job::Stamp(_)
            | Job::Objective(_)
            | Job::Refs(_)
            | Job::Close(_)
            | Job::UnitReopen(_)
            | Job::Record(_)
            | Job::FindingAdd(_)
            | Job::FindingUpdate(_)
            | Job::FindingSupersede(_)
            | Job::FindingDrop(_)
            | Job::Add(_)
            | Job::Update(_)
            | Job::Start(_)
            | Job::Complete(_)
            | Job::Reopen(_)
            | Job::Drop(_)
            | Job::LaneCreate(_)
            | Job::LaneRecord(_)
            | Job::LaneWriteReport(_)
            | Job::Transfer(_)
            | Job::StorePut(_)
            | Job::StoreSet(_)
            | Job::StoreDelete(_)
            | Job::StoreDeclare(_)
            | Job::StoreChange(_)
            | Job::StoreOwn(_)
            | Job::StoreDrop(_)
            | Job::SweepCall(_)
            | Job::SweepGuard(_)
            | Job::RecordWrite(_)
            | Job::RecordUnitBegin(_)
            | Job::RecordUnitClose(_)
            | Job::RecordUnitReopen(_)
            | Job::RecordUnitUpdate(_)
            | Job::RecordScopeBegin(_)
            | Job::RecordScopeTurnTo(_)
            | Job::RecordScopePark(_)
            | Job::RecordScopeConclude(_)
            | Job::RecordScopeDrop(_)
            | Job::RecordScopeReopen(_)
            | Job::RecordScopeUpdate(_)
            | Job::RecordScopeJoin(_)
            | Job::RecordPlanAdd(_)
            | Job::RecordPlanTick(_)
            | Job::RecordNoteAdd(_)
            | Job::RecordNoteLetGo(_)
            | Job::RecordNoteUpdate(_)
            | Job::RecordWaitOn(_)
            | Job::RecordWaitArrived(_)
            | Job::RecordWaitLetGo(_)
            | Job::RecordWaitUpdate(_)
            | Job::RecordFindingSettle(_)
            | Job::RecordFindingReplace(_)
            | Job::RecordFindingWithdraw(_)
            | Job::RecordFindingUpdate(_)
            | Job::RecordFindingUpdateJoin(_)
            | Job::RecordLaneDelegate(_)
            | Job::RecordLaneRecord(_)
            | Job::RecordLaneReport(_)
            | Job::RecordRhythmWrite(_)
            | Job::RecordRhythmRemove(_) => Mode::Write,
            Job::Data(j) if j.op.writes() => Mode::Write,
            Job::Data(_) => Mode::Read,
        }
    }
    /// The record's function this job answers: the label a landing refusal carries. The loop
    /// asks this function and never reads a case of the job.
    pub fn function(&self) -> Function {
        match self {
            Job::Bootstrap(_) => Function::SessionCreate,
            Job::Stamp(_) => Function::SessionStamp,
            Job::Objective(_) => Function::SessionObjective,
            Job::Refs(_) => Function::SessionRefs,
            Job::Close(_) => Function::SessionClose,
            Job::UnitReopen(_) => Function::SessionReopen,
            Job::Load(_) => Function::SessionLoad,
            Job::LoadRefs(_) => Function::SessionRefLoad,
            Job::Board(_) => Function::SessionBoard,
            Job::Audit(_) => Function::SessionAudit,
            Job::Units(j) => j.form.function(),
            Job::Record(_) => Function::EntryRecord,
            Job::EntryShow(_) => Function::EntryGet,
            Job::EntryList(_) => Function::EntryList,
            Job::EntryClosure(_) => Function::EntryClosure,
            Job::FindingAdd(_) => Function::FindingAdd,
            Job::FindingUpdate(_) => Function::FindingUpdate,
            Job::FindingSupersede(_) => Function::FindingSupersede,
            Job::FindingDrop(_) => Function::FindingDrop,
            Job::FindingShow(_) => Function::FindingGet,
            Job::FindingList(_) => Function::FindingList,
            Job::Add(_) => Function::TaskAdd,
            Job::Update(_) => Function::TaskUpdate,
            Job::Start(_) => Function::TaskStart,
            Job::Complete(_) => Function::TaskComplete,
            Job::Reopen(_) => Function::TaskReopen,
            Job::Drop(_) => Function::TaskDrop,
            Job::List(_) => Function::TaskList,
            Job::Show(_) => Function::TaskGet,
            Job::LaneCreate(_) => Function::LaneCreate,
            Job::LaneRecord(_) => Function::LaneRecord,
            Job::LaneGet(_) => Function::LaneGet,
            Job::LaneWriteReport(_) => Function::LaneWriteReport,
            Job::RhythmList(_) => Function::RhythmList,
            // today's current read the entry listing first and passed its refusal through, so the
            // one line it can print for a missing unit is still that listing's own
            Job::RhythmCurrent(_) => Function::EntryList,
            Job::RhythmShow(_) => Function::RhythmShow,
            Job::Search(_) => Function::Search,
            Job::RefsTo(_) => Function::SessionRefsTo,
            Job::Diagnose(_) => Function::Diagnose,
            Job::ConfigLoad(_) => Function::ConfigLoad,
            Job::ConfigGet(_) => Function::ConfigGet,
            Job::ConfigSchema(_) => Function::ConfigSchema,
            Job::ConfigWrite(j) => crate::config::write_function(j),
            Job::Transfer(_) => Function::Transfer,
            Job::StoreCheck(_) => Function::StoreCheck,
            Job::StoreCheckContainer(_) => Function::StoreCheck,
            Job::StoreGet(_) => Function::StoreGet,
            Job::StoreList(_) => Function::StoreList,
            Job::StoreSearch(_) => Function::StoreSearch,
            Job::StorePut(_) => Function::StorePut,
            Job::StoreSet(_) => Function::StoreSet,
            Job::StoreDelete(_) => Function::StoreDelete,
            Job::StoreDeclare(_) => Function::StorePut,
            Job::StoreChange(_) => Function::StoreSet,
            Job::StoreOwn(_) => Function::StoreOwn,
            Job::StoreDrop(_) => Function::StoreDrop,
            Job::StoreCount(_) => Function::StoreCount,
            Job::SweepPlan(_) | Job::SweepCall(_) | Job::SweepGuard(_) => Function::UnitSweep,
            Job::RefCheck(_) => Function::RefCheck,
            Job::RecordWrite(_) => Function::RecordWrite,
            Job::RecordUnitBegin(_) => Function::RecordUnitBegin,
            Job::RecordUnitClose(_) => Function::RecordUnitClose,
            Job::RecordUnitReopen(_) => Function::RecordUnitReopen,
            Job::RecordUnitUpdate(_) => Function::RecordUnitUpdate,
            Job::RecordScopeBegin(_) => Function::RecordScopeBegin,
            Job::RecordScopeTurnTo(_) => Function::RecordScopeTurnTo,
            Job::RecordScopePark(_) => Function::RecordScopePark,
            Job::RecordScopeConclude(_) => Function::RecordScopeConclude,
            Job::RecordScopeDrop(_) => Function::RecordScopeDrop,
            Job::RecordScopeReopen(_) => Function::RecordScopeReopen,
            Job::RecordScopeUpdate(_) | Job::RecordScopeJoin(_) => Function::RecordScopeUpdate,
            Job::RecordPlanAdd(_) => Function::RecordPlanAdd,
            Job::RecordPlanTick(_) => Function::RecordPlanTick,
            Job::RecordNoteAdd(_) => Function::RecordNoteAdd,
            Job::RecordNoteLetGo(_) => Function::RecordNoteLetGo,
            Job::RecordNoteUpdate(_) => Function::RecordNoteUpdate,
            Job::RecordWaitOn(_) => Function::RecordWaitOn,
            Job::RecordWaitArrived(_) => Function::RecordWaitArrived,
            Job::RecordWaitLetGo(_) => Function::RecordWaitLetGo,
            Job::RecordWaitUpdate(_) => Function::RecordWaitUpdate,
            Job::RecordFindingSettle(_) => Function::RecordFindingSettle,
            Job::RecordFindingReplace(_) => Function::RecordFindingReplace,
            Job::RecordFindingWithdraw(_) => Function::RecordFindingWithdraw,
            Job::RecordFindingUpdate(_) | Job::RecordFindingUpdateJoin(_) => {
                Function::RecordFindingUpdate
            }
            Job::RecordLaneDelegate(_) => Function::RecordLaneDelegate,
            Job::RecordLaneRecord(_) => Function::RecordLaneRecord,
            Job::RecordLaneReport(_) => Function::RecordLaneReport,
            Job::RecordLoad(_) => Function::RecordLoad,
            Job::RecordGet(_) => Function::RecordGet,
            Job::RecordHistory(_) => Function::RecordHistory,
            Job::RecordRefers(_) => Function::RecordRefers,
            Job::RecordEvents(_) => Function::RecordEvents,
            Job::RecordSearch(_) => Function::RecordSearch,
            Job::RecordCheck(_) => Function::RecordCheck,
            Job::RecordRhythmWrite(_) => Function::RecordRhythmWrite,
            Job::RecordRhythmRemove(_) => Function::RecordRhythmRemove,
            Job::Data(j) => match &j.op {
                DataOp::Get { .. } => Function::StoreGet,
                DataOp::List { .. } => Function::StoreList,
                DataOp::Scan => Function::StoreScan,
                DataOp::Search { .. } => Function::StoreSearch,
                DataOp::Put {
                    expect: Some(_), ..
                }
                | DataOp::Delete {
                    expect: Some(_), ..
                } => Function::StoreCond,
                DataOp::Put { .. } | DataOp::Delete { .. } | DataOp::Batch { .. } => {
                    Function::StoreBatch
                }
                DataOp::Root => Function::StoragePlace,
                DataOp::Fields { .. } => Function::StoreGet,
                DataOp::RecordGet { .. } => Function::RecordGet,
                DataOp::RecordPut { .. } => Function::RecordPut,
                DataOp::RecordSet { .. } => Function::RecordSet,
                DataOp::RecordCheck { .. } => Function::RecordCheck,
                DataOp::RecordWrite { .. } => Function::RecordWrite,
                DataOp::RecordMigrate { .. } => Function::RecordMigrate,
            },
        }
    }
    /// The set whose turn the job needs, computed from what it was called with: the units in name
    /// order, or the one store namespace whose library lock the write holds. The loop takes the
    /// set before the first read. A unit that breaks the identifier rule is the core's refusal to
    /// make, so it names no turn; a read names the empty set and takes nothing.
    pub fn turn_set(&self) -> TurnSet {
        if let Job::StorePut(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::StoreSet(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::StoreDelete(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::StoreDeclare(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::StoreChange(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::StoreOwn(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::StoreDrop(j) = self {
            return TurnSet::Namespace(j.namespace.clone());
        }
        if let Job::RecordWrite(j) = self {
            return TurnSet::Door(j.namespace.clone());
        }
        if let Job::Data(j) = self {
            return if j.op.writes() {
                TurnSet::Door(j.namespace.clone())
            } else {
                TurnSet::none()
            };
        }
        if let Job::ConfigWrite(j) = self {
            let mut path = j.place.drawer.clone();
            path.extend_from_slice(b"/config");
            return TurnSet::File(path);
        }
        if let Job::RecordUnitClose(_) = self {
            // Provisional: the close locks the whole unit namespace until the master unit a
            // handback wait lands in can be resolved before the lock; extend to the unit and
            // master pair then.
            return TurnSet::Namespace(b"unit".to_vec());
        }
        if matches!(self, Job::RecordRhythmWrite(_) | Job::RecordRhythmRemove(_)) {
            return TurnSet::Namespace(b"rhythm".to_vec());
        }
        if let Job::RecordUnitBegin(j) = self {
            let mut names: Vec<Vec<u8>> = Vec::new();
            if let Some(u) = j.unit() {
                names.push(u.as_bytes().to_vec());
            }
            if let Some(v) = j.flag(b"part-of") {
                if let Some(rest) = v.strip_prefix(b"unit#") {
                    if let Some(at) = rest.windows(7).position(|w| w == b"/scope/") {
                        names.push(rest[..at].to_vec());
                    }
                }
            }
            let units: Vec<Unit> = names
                .into_iter()
                .filter_map(|n| Unit::new(&n).ok())
                .collect();
            return TurnSet::Units(units);
        }
        let mut set: Vec<Unit> = match self {
            Job::Transfer(j) => {
                if j.dry {
                    Vec::new()
                } else {
                    [&j.source, &j.target]
                        .into_iter()
                        .filter_map(|u| Unit::new(u).ok())
                        .collect()
                }
            }
            Job::SweepCall(j) => {
                if j.dry {
                    Vec::new()
                } else {
                    segment_unit(&j.segment).into_iter().collect()
                }
            }
            Job::SweepGuard(j) => segment_unit(&j.segment).into_iter().collect(),
            _ => match self.unit() {
                Some(unit) => vec![unit],
                None => Vec::new(),
            },
        };
        set.sort();
        set.dedup();
        TurnSet::Units(set)
    }
    /// The unit the job names, whichever operation it is: the core's own accessor, never the
    /// loop's.
    fn unit(&self) -> Option<Unit> {
        let bytes = match self {
            Job::RecordUnitBegin(j)
            | Job::RecordUnitClose(j)
            | Job::RecordUnitReopen(j)
            | Job::RecordUnitUpdate(j)
            | Job::RecordScopeBegin(j)
            | Job::RecordScopeTurnTo(j)
            | Job::RecordScopePark(j)
            | Job::RecordScopeConclude(j)
            | Job::RecordScopeDrop(j)
            | Job::RecordScopeReopen(j)
            | Job::RecordScopeUpdate(j)
            | Job::RecordPlanAdd(j)
            | Job::RecordPlanTick(j)
            | Job::RecordNoteAdd(j)
            | Job::RecordNoteLetGo(j)
            | Job::RecordNoteUpdate(j)
            | Job::RecordWaitOn(j)
            | Job::RecordWaitArrived(j)
            | Job::RecordWaitLetGo(j)
            | Job::RecordWaitUpdate(j)
            | Job::RecordFindingSettle(j)
            | Job::RecordFindingReplace(j)
            | Job::RecordFindingWithdraw(j)
            | Job::RecordFindingUpdate(j)
            | Job::RecordLaneDelegate(j)
            | Job::RecordLaneRecord(j)
            | Job::RecordLaneReport(j)
            | Job::RecordLoad(j)
            | Job::RecordGet(j)
            | Job::RecordHistory(j)
            | Job::RecordRefers(j)
            | Job::RecordEvents(j)
            | Job::RecordSearch(j)
            | Job::RecordCheck(j)
            | Job::RecordRhythmWrite(j)
            | Job::RecordRhythmRemove(j) => record_operand_bytes(j),
            Job::RecordScopeJoin(j) | Job::RecordFindingUpdateJoin(j) => {
                record_operand_bytes(&j.job)
            }
            Job::Bootstrap(j) => &j.unit,
            Job::Stamp(j) => &j.unit,
            Job::Objective(j) => &j.unit,
            Job::Refs(j) => &j.unit,
            Job::Close(j) => &j.unit,
            Job::UnitReopen(j) => &j.unit,
            Job::Load(j) => &j.unit,
            Job::LoadRefs(j) => j.units.first().map(Vec::as_slice).unwrap_or_default(),
            Job::Board(j) => &j.unit,
            Job::Audit(j) => &j.unit,
            Job::Units(j) => match &j.form {
                ListForm::One(u) => u.as_slice(),
                ListForm::List | ListForm::Active | ListForm::Repo(_) => &[],
            },
            Job::Record(j) => &j.unit,
            Job::EntryShow(j) => &j.unit,
            Job::EntryClosure(j) => &j.unit,
            Job::EntryList(j) => &j.unit,
            Job::FindingAdd(j) => &j.unit,
            Job::FindingUpdate(j) => &j.unit,
            Job::FindingSupersede(j) => &j.unit,
            Job::FindingDrop(j) => &j.unit,
            Job::FindingShow(j) => &j.unit,
            Job::FindingList(j) => &j.unit,
            Job::Add(j) => &j.unit,
            Job::Update(j) => &j.unit,
            Job::Start(j) | Job::Reopen(j) => &j.unit,
            Job::Complete(j) => &j.unit,
            Job::Drop(j) => &j.unit,
            Job::List(j) => &j.unit,
            Job::Show(j) => &j.unit,
            Job::LaneCreate(j) => &j.unit,
            Job::LaneRecord(j) => &j.unit,
            Job::LaneGet(j) => &j.unit,
            Job::LaneWriteReport(j) => &j.unit,
            Job::RhythmCurrent(j) => &j.unit,
            Job::RhythmList(_) | Job::RhythmShow(_) => &[],
            Job::Search(_) | Job::RefsTo(_) | Job::Diagnose(_) | Job::StoreCheck(_) => &[],
            Job::ConfigLoad(_) | Job::ConfigGet(_) | Job::ConfigSchema(_) => &[],
            Job::ConfigWrite(_) => &[],
            Job::StoreCheckContainer(_) => &[],
            Job::StoreGet(_) | Job::StoreList(_) | Job::StoreSearch(_) => &[],
            Job::StorePut(_) | Job::StoreSet(_) => &[],
            Job::StoreDelete(_)
            | Job::StoreDeclare(_)
            | Job::StoreChange(_)
            | Job::StoreOwn(_)
            | Job::StoreDrop(_)
            | Job::StoreCount(_) => &[],
            Job::SweepPlan(_) | Job::SweepCall(_) | Job::SweepGuard(_) => &[],
            Job::RefCheck(_) => &[],
            Job::Data(_) | Job::RecordWrite(_) => &[],
            Job::Transfer(j) => &j.source,
        };
        Unit::new(bytes).ok()
    }
    /// One decision round: called from the top after each lack is answered.
    pub fn decide(&self, data: &Data) -> Decision {
        match self {
            Job::Bootstrap(j) => bootstrap::decide_bootstrap(j, data),
            Job::Stamp(j) => sessions::decide_stamp(j, data),
            Job::Objective(j) => sessions::decide_objective(j, data),
            Job::Refs(j) => sessions::decide_refs(j, data),
            Job::Close(j) => sessions::decide_close(j, data),
            Job::UnitReopen(j) => sessions::decide_reopen(j, data),
            Job::Load(j) => crate::load::decide_load(j, data),
            Job::LoadRefs(j) => crate::load::decide_load_refs(j, data),
            Job::Board(j) => crate::board::decide_board(j, data),
            Job::Audit(j) => crate::board::decide_audit(j, data),
            Job::Units(j) => crate::units::decide_units(j, data),
            Job::Record(j) => entries::decide_record(j, data),
            Job::EntryShow(j) => entries::decide_entry_show(j, data),
            Job::EntryList(j) => entries::decide_entry_list(j, data),
            Job::EntryClosure(j) => entries::decide_entry_closure(j, data),
            Job::FindingAdd(j) => findings::decide_finding_add(j, data),
            Job::FindingUpdate(j) => findings::decide_finding_update(j, data),
            Job::FindingSupersede(j) => findings::decide_finding_supersede(j, data),
            Job::FindingDrop(j) => findings::decide_finding_drop(j, data),
            Job::FindingShow(j) => findings::decide_finding_show(j, data),
            Job::FindingList(j) => findings::decide_finding_list(j, data),
            Job::Add(j) => tasks::decide_add(j, data),
            Job::Update(j) => tasks::decide_update(j, data),
            Job::Start(j) => tasks::decide_start(j, data),
            Job::Complete(j) => tasks::decide_complete(j, data),
            Job::Reopen(j) => tasks::decide_reopen(j, data),
            Job::Drop(j) => tasks::decide_drop(j, data),
            Job::List(j) => tasks::decide_list(j, data),
            Job::Show(j) => tasks::decide_show(j, data),
            Job::LaneCreate(j) => crate::lanes::decide_lane_create(j, data),
            Job::LaneRecord(j) => crate::lanes::decide_lane_record(j, data),
            Job::LaneGet(j) => crate::lanes::decide_lane_get(j, data),
            Job::LaneWriteReport(j) => crate::lanes::decide_lane_write_report(j, data),
            Job::RhythmList(j) => crate::rhythm::decide_rhythm_list(j, data),
            Job::RhythmCurrent(j) => crate::rhythm::decide_rhythm_current(j, data),
            Job::RhythmShow(j) => crate::rhythm::decide_rhythm_show(j, data),
            Job::Search(j) => crate::search::decide_search(j, data),
            Job::RefsTo(j) => crate::refs_to::decide_refs_to(j, data),
            Job::Diagnose(j) => crate::diagnose::decide_diagnose(j, data),
            Job::ConfigLoad(j) => crate::config::decide_load(j, data),
            Job::ConfigGet(j) => crate::config::decide_get(j, data),
            Job::ConfigSchema(j) => crate::config::decide_schema(j, data),
            Job::ConfigWrite(j) => crate::config::decide_write(j, data),
            Job::Transfer(j) => transfer::decide_transfer(j, data),
            Job::StoreCheck(j) => store_check::decide_store_check(j, data),
            Job::StoreCheckContainer(j) => store_check::decide_store_check_container(j, data),
            Job::StoreGet(j) => store::decide_store_get(j, data),
            Job::StoreList(j) => store::decide_store_list(j, data),
            Job::StoreSearch(j) => store::decide_store_search(j, data),
            Job::StorePut(j) => store_write::decide_store_put(j, data),
            Job::StoreSet(j) => store_write::decide_store_set(j, data),
            Job::StoreDelete(j) => store_decl::decide_store_delete(j, data),
            Job::StoreDeclare(j) => store_decl::decide_store_declare(j, data),
            Job::StoreChange(j) => store_decl::decide_store_change(j, data),
            Job::StoreOwn(j) => store_decl::decide_store_own(j, data),
            Job::StoreDrop(j) => store_decl::decide_store_drop(j, data),
            Job::StoreCount(j) => store_decl::decide_store_count(j, data),
            Job::SweepPlan(j) => sweep::decide_sweep_plan(j, data),
            Job::SweepCall(j) => sweep::decide_sweep_call(j),
            Job::SweepGuard(j) => sweep::decide_sweep_guard(j),
            Job::RefCheck(j) => crate::refs::decide_ref_check(j, data),
            Job::Data(j) | Job::RecordWrite(j) => crate::data::decide_data(j, data),
            Job::RecordUnitBegin(j) => crate::unit_records::unit::decide_unit_begin(j, data),
            Job::RecordUnitClose(j) => crate::unit_records::unit::decide_unit_close(j, data),
            Job::RecordUnitReopen(j) => crate::unit_records::unit::decide_unit_reopen(j, data),
            Job::RecordUnitUpdate(j) => crate::unit_records::unit::decide_unit_update(j, data),
            Job::RecordScopeBegin(j) => crate::unit_records::scope::decide_scope_begin(j, data),
            Job::RecordScopeTurnTo(j) => crate::unit_records::scope::decide_scope_turn_to(j, data),
            Job::RecordScopePark(j) => crate::unit_records::scope::decide_scope_park(j, data),
            Job::RecordScopeConclude(j) => {
                crate::unit_records::scope::decide_scope_conclude(j, data)
            }
            Job::RecordScopeDrop(j) => crate::unit_records::scope::decide_scope_drop(j, data),
            Job::RecordScopeReopen(j) => crate::unit_records::scope::decide_scope_reopen(j, data),
            Job::RecordScopeUpdate(j) => crate::unit_records::scope::decide_scope_update(j, data),
            Job::RecordScopeJoin(j) => crate::unit_records::scope::decide_scope_join(j, data),
            Job::RecordPlanAdd(j) => crate::unit_records::plan::decide_plan_add(j, data),
            Job::RecordPlanTick(j) => crate::unit_records::plan::decide_plan_tick(j, data),
            Job::RecordNoteAdd(j) => crate::unit_records::note::decide_note_add(j, data),
            Job::RecordNoteLetGo(j) => crate::unit_records::note::decide_note_let_go(j, data),
            Job::RecordNoteUpdate(j) => crate::unit_records::note::decide_note_update(j, data),
            Job::RecordWaitOn(j) => crate::unit_records::wait::decide_wait_on(j, data),
            Job::RecordWaitArrived(j) => crate::unit_records::wait::decide_wait_arrived(j, data),
            Job::RecordWaitLetGo(j) => crate::unit_records::wait::decide_wait_let_go(j, data),
            Job::RecordWaitUpdate(j) => crate::unit_records::wait::decide_wait_update(j, data),
            Job::RecordFindingSettle(j) => {
                crate::unit_records::finding::decide_finding_settle(j, data)
            }
            Job::RecordFindingReplace(j) => {
                crate::unit_records::finding::decide_finding_replace(j, data)
            }
            Job::RecordFindingWithdraw(j) => {
                crate::unit_records::finding::decide_finding_withdraw(j, data)
            }
            Job::RecordFindingUpdate(j) => {
                crate::unit_records::finding::decide_finding_update(j, data)
            }
            Job::RecordFindingUpdateJoin(j) => {
                crate::unit_records::finding::decide_finding_update_join(j, data)
            }
            Job::RecordLaneDelegate(j) => crate::unit_records::lane::decide_lane_delegate(j, data),
            Job::RecordLaneRecord(j) => crate::unit_records::lane::decide_lane_record(j, data),
            Job::RecordLaneReport(j) => crate::unit_records::lane::decide_lane_report(j, data),
            Job::RecordLoad(j) => crate::unit_records::load::decide_load(j, data),
            Job::RecordGet(j) => crate::unit_records::reads::decide_get(j, data),
            Job::RecordHistory(j) => crate::unit_records::reads::decide_history(j, data),
            Job::RecordRefers(j) => crate::unit_records::reads::decide_refers(j, data),
            Job::RecordEvents(j) => crate::unit_records::reads::decide_events(j, data),
            Job::RecordSearch(j) => crate::unit_records::reads::decide_search(j, data),
            Job::RecordCheck(j) => crate::unit_records::reads::decide_check(j, data),
            Job::RecordRhythmWrite(j) => crate::unit_records::rhythm::decide_rhythm_write(j, data),
            Job::RecordRhythmRemove(j) => {
                crate::unit_records::rhythm::decide_rhythm_remove(j, data)
            }
        }
    }
    /// The answer after the landing: `None` when the batch did not land whole, or the plan is
    /// not the one this job decided (a breach of the loop's pairing, never a user's refusal).
    pub fn answer(&self, data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
        match self {
            Job::Bootstrap(j) => bootstrap::answer_bootstrap(j, data, plan, landing),
            Job::Stamp(j) => sessions::answer_stamp(j, data, plan, landing),
            Job::Objective(j) => sessions::answer_objective(j, data, plan, landing),
            Job::Refs(j) => sessions::answer_refs(j, data, plan, landing),
            Job::Close(j) => sessions::answer_close(j, data, plan, landing),
            Job::UnitReopen(j) => sessions::answer_reopen(j, data, plan, landing),
            Job::Load(j) => crate::load::answer_load(j, data, plan, landing),
            Job::LoadRefs(j) => crate::load::answer_load_refs(j, data, plan, landing),
            Job::Board(j) => crate::board::answer_board(j, data, plan, landing),
            Job::Audit(j) => crate::board::answer_audit(j, data, plan, landing),
            Job::Units(j) => crate::units::answer_units(j, data, plan, landing),
            Job::Record(j) => entries::answer_record(j, data, plan, landing),
            Job::EntryShow(j) => entries::answer_entry_show(j, data, plan, landing),
            Job::EntryList(j) => entries::answer_entry_list(j, data, plan, landing),
            Job::EntryClosure(j) => entries::answer_entry_closure(j, data, plan, landing),
            Job::FindingAdd(j) => findings::answer_finding_add(j, data, plan, landing),
            Job::FindingUpdate(j) => findings::answer_finding_update(j, data, plan, landing),
            Job::FindingSupersede(j) => findings::answer_finding_supersede(j, data, plan, landing),
            Job::FindingDrop(j) => findings::answer_finding_drop(j, data, plan, landing),
            Job::FindingShow(j) => findings::answer_finding_show(j, data, plan, landing),
            Job::FindingList(j) => findings::answer_finding_list(j, data, plan, landing),
            Job::Add(j) => tasks::answer_add(j, data, plan, landing),
            Job::Update(j) => tasks::answer_update(j, data, plan, landing),
            Job::Start(j) => tasks::answer_start(j, data, plan, landing),
            Job::Complete(j) => tasks::answer_complete(j, data, plan, landing),
            Job::Reopen(j) => tasks::answer_reopen(j, data, plan, landing),
            Job::Drop(j) => tasks::answer_drop(j, data, plan, landing),
            Job::List(j) => tasks::answer_list(j, data, plan, landing),
            Job::Show(j) => tasks::answer_show(j, data, plan, landing),
            Job::LaneCreate(j) => crate::lanes::answer_lane_create(j, plan, landing),
            Job::LaneRecord(j) => crate::lanes::answer_lane_record(j, data, plan, landing),
            Job::LaneGet(j) => crate::lanes::answer_lane_get(j, data, plan, landing),
            Job::LaneWriteReport(j) => crate::lanes::answer_lane_write_report(j, plan, landing),
            Job::RhythmList(j) => crate::rhythm::answer_rhythm_list(j, data),
            Job::RhythmCurrent(j) => crate::rhythm::answer_rhythm_current(j, data),
            Job::RhythmShow(j) => crate::rhythm::answer_rhythm_show(j, data),
            Job::Search(j) => crate::search::answer_search(j, data, plan, landing),
            Job::RefsTo(j) => crate::refs_to::answer_refs_to(j, data, plan, landing),
            Job::Diagnose(j) => crate::diagnose::answer_diagnose(j, data, plan, landing),
            Job::ConfigLoad(j) => crate::config::answer_load(j, data),
            Job::ConfigGet(j) => crate::config::answer_get(j, data),
            Job::ConfigSchema(j) => crate::config::answer_schema(j, data),
            Job::ConfigWrite(j) => crate::config::answer_write(j, data),
            Job::Transfer(j) => transfer::answer_transfer(j, data, plan, landing),
            Job::StoreCheck(j) => store_check::answer_store_check(j, data, plan, landing),
            Job::StoreCheckContainer(j) => {
                store_check::answer_store_check_container(j, data, plan, landing)
            }
            Job::StoreGet(j) => store::answer_store_get(j, data, plan, landing),
            Job::StoreList(j) => store::answer_store_list(j, data, plan, landing),
            Job::StoreSearch(j) => store::answer_store_search(j, data, plan, landing),
            Job::StorePut(j) => store_write::answer_store_put(j, plan, landing),
            Job::StoreSet(j) => store_write::answer_store_set(j, plan, landing),
            Job::StoreDelete(j) => store_decl::answer_store_delete(j, plan, landing),
            Job::StoreDeclare(j) => store_decl::answer_store_declare(j, plan, landing),
            Job::StoreChange(j) => store_decl::answer_store_change(j, plan, landing),
            Job::StoreOwn(j) => store_decl::answer_store_own(j, plan, landing),
            Job::StoreDrop(j) => store_decl::answer_store_drop(j, plan, landing),
            Job::StoreCount(j) => store_decl::answer_store_count(j, data, plan, landing),
            Job::SweepPlan(j) => sweep::answer_sweep_plan(j, data, plan, landing),
            Job::SweepCall(j) => sweep::answer_sweep_call(j, plan, landing),
            Job::SweepGuard(j) => sweep::answer_sweep_guard(j, plan, landing),
            Job::RefCheck(j) => crate::refs::answer_ref_check(j, data),
            Job::Data(j) | Job::RecordWrite(j) => crate::data::answer_data(j, data, plan, landing),
            Job::RecordUnitBegin(j) => {
                crate::unit_records::unit::answer_unit_begin(j, data, plan, landing)
            }
            Job::RecordUnitClose(j) => {
                crate::unit_records::unit::answer_unit_close(j, data, plan, landing)
            }
            Job::RecordUnitReopen(j) => {
                crate::unit_records::unit::answer_unit_reopen(j, data, plan, landing)
            }
            Job::RecordUnitUpdate(j) => {
                crate::unit_records::unit::answer_unit_update(j, data, plan, landing)
            }
            Job::RecordScopeBegin(j) => {
                crate::unit_records::scope::answer_scope_begin(j, data, plan, landing)
            }
            Job::RecordScopeTurnTo(j) => {
                crate::unit_records::scope::answer_scope_turn_to(j, data, plan, landing)
            }
            Job::RecordScopePark(j) => {
                crate::unit_records::scope::answer_scope_park(j, data, plan, landing)
            }
            Job::RecordScopeConclude(j) => {
                crate::unit_records::scope::answer_scope_conclude(j, data, plan, landing)
            }
            Job::RecordScopeDrop(j) => {
                crate::unit_records::scope::answer_scope_drop(j, data, plan, landing)
            }
            Job::RecordScopeReopen(j) => {
                crate::unit_records::scope::answer_scope_reopen(j, data, plan, landing)
            }
            Job::RecordScopeUpdate(j) => {
                crate::unit_records::scope::answer_scope_update(j, data, plan, landing)
            }
            Job::RecordScopeJoin(j) => {
                crate::unit_records::scope::answer_scope_join(j, data, plan, landing)
            }
            Job::RecordPlanAdd(j) => {
                crate::unit_records::plan::answer_plan_add(j, data, plan, landing)
            }
            Job::RecordPlanTick(j) => {
                crate::unit_records::plan::answer_plan_tick(j, data, plan, landing)
            }
            Job::RecordNoteAdd(j) => {
                crate::unit_records::note::answer_note_add(j, data, plan, landing)
            }
            Job::RecordNoteLetGo(j) => {
                crate::unit_records::note::answer_note_let_go(j, data, plan, landing)
            }
            Job::RecordNoteUpdate(j) => {
                crate::unit_records::note::answer_note_update(j, data, plan, landing)
            }
            Job::RecordWaitOn(j) => {
                crate::unit_records::wait::answer_wait_on(j, data, plan, landing)
            }
            Job::RecordWaitArrived(j) => {
                crate::unit_records::wait::answer_wait_arrived(j, data, plan, landing)
            }
            Job::RecordWaitLetGo(j) => {
                crate::unit_records::wait::answer_wait_let_go(j, data, plan, landing)
            }
            Job::RecordWaitUpdate(j) => {
                crate::unit_records::wait::answer_wait_update(j, data, plan, landing)
            }
            Job::RecordFindingSettle(j) => {
                crate::unit_records::finding::answer_finding_settle(j, data, plan, landing)
            }
            Job::RecordFindingReplace(j) => {
                crate::unit_records::finding::answer_finding_replace(j, data, plan, landing)
            }
            Job::RecordFindingWithdraw(j) => {
                crate::unit_records::finding::answer_finding_withdraw(j, data, plan, landing)
            }
            Job::RecordFindingUpdate(j) => {
                crate::unit_records::finding::answer_finding_update(j, data, plan, landing)
            }
            Job::RecordFindingUpdateJoin(j) => {
                crate::unit_records::finding::answer_finding_update_join(j, data, plan, landing)
            }
            Job::RecordLaneDelegate(j) => {
                crate::unit_records::lane::answer_lane_delegate(j, data, plan, landing)
            }
            Job::RecordLaneRecord(j) => {
                crate::unit_records::lane::answer_lane_record(j, data, plan, landing)
            }
            Job::RecordLaneReport(j) => {
                crate::unit_records::lane::answer_lane_report(j, data, plan, landing)
            }
            Job::RecordLoad(j) => crate::unit_records::load::answer_load(j, data, plan, landing),
            Job::RecordGet(j) => crate::unit_records::reads::answer_get(j, data, plan, landing),
            Job::RecordHistory(j) => {
                crate::unit_records::reads::answer_history(j, data, plan, landing)
            }
            Job::RecordRefers(j) => {
                crate::unit_records::reads::answer_refers(j, data, plan, landing)
            }
            Job::RecordEvents(j) => {
                crate::unit_records::reads::answer_events(j, data, plan, landing)
            }
            Job::RecordSearch(j) => {
                crate::unit_records::reads::answer_search(j, data, plan, landing)
            }
            Job::RecordCheck(j) => crate::unit_records::reads::answer_check(j, data, plan, landing),
            Job::RecordRhythmWrite(j) => {
                crate::unit_records::rhythm::answer_rhythm_write(j, data, plan, landing)
            }
            Job::RecordRhythmRemove(j) => {
                crate::unit_records::rhythm::answer_rhythm_remove(j, data, plan, landing)
            }
        }
    }
}

/// The unit one sweep segment names, when its name follows the unit rule: today's lock took a
/// segment's name even outside the units, and the turn keeps it where the rule allows.
fn segment_unit(segment: &SweepSegment) -> Option<Unit> {
    match segment {
        SweepSegment::Unit(u) | SweepSegment::Prefix(u) => Unit::new(u).ok(),
        SweepSegment::Top => None,
    }
}
