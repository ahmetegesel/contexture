//! The wire: the record's data protocol bytes for the answer, the task, and the entry, the one
//! text the core makes. A document's canonical form is the model's, an entry's text the
//! entries-text module's, and the protocol's bytes this module's; every human byte and every exit
//! code is the app's.

use std::collections::HashMap;

use crate::contract::{
    Anchor, Answer, Bytes, Entry, EntryClosedState, SearchLine, Task, TaskShape,
};
use crate::job::Search;
use crate::model;
use crate::model::{jstr_list, kv_json, str_list_json, Kind};
use crate::text::{jbool, jesc_body, jstr, jstr_opt, q_join, RECORD_AWK};

/// The malformed read answer line the record door reports for a short group read.
pub const STORE_GET_MALFORMED_READ_ANSWER: &[u8] =
    b"store.get: error: malformed read answer (ERR_STORAGE_READ)\n";

/// The migrated record landing refusal texts: a migrated list carries no removals, and the
/// migrated plan a record carries always puts one record.
pub const MIGRATED_LIST_NO_REMOVALS: &[u8] = b"a migrated record list carries no removals";
pub const MIGRATED_PLAN_NO_PUT: &[u8] = b"the migrated record plan carried no put";

/// The condition-shape refusal texts, worded as the built-in driver's batch line.
pub const BATCH_LINE_OUTSIDE_ACTION: &[u8] = b"a payload line outside an action";
/// A second `if-match=` line in one batch action.
pub const BATCH_LINE_DUPLICATE_IF_MATCH: &[u8] = b"duplicate payload line 'if-match='";
/// An empty `if-match=` value in one batch action.
pub const BATCH_LINE_EMPTY_IF_MATCH: &[u8] = b"an empty if-match (name a fingerprint or absent)";

/// The display text of what arrived on a wait: the stored what when set, else, when a finding
/// rode the arrival, `the ruling, read at the finding <NAME>` as the wait arrived answer prints
/// it. Stored bytes stay untouched.
pub fn wait_arrived_display(what: &[u8], finding: &[u8]) -> Vec<u8> {
    if !what.is_empty() || finding.is_empty() {
        return what.to_vec();
    }
    let name = finding.rsplit(|&c| c == b'/').next().unwrap_or(finding);
    let mut out = b"the ruling, read at the finding ".to_vec();
    out.extend_from_slice(name);
    out
}

impl Task {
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

impl Entry {
    /// The record's data protocol bytes for this entry, without its closure fields.
    pub fn wire(&self) -> Bytes {
        self.wire_body(None)
    }

    /// The data protocol bytes `entry.get` prints: the same entry with its closure fields before
    /// `next`.
    pub fn wire_shown(&self, closed: &EntryClosedState) -> Bytes {
        self.wire_body(Some(closed))
    }

    fn wire_body(&self, closed: Option<&EntryClosedState>) -> Bytes {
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
        ]);
        match closed {
            None => {}
            Some(EntryClosedState::Open) => {
                o.extend_from_slice(b",\"closed\":false,\"closed_by\":null,\"close_reason\":null")
            }
            Some(EntryClosedState::Closed { by, reason }) => o.extend_from_slice(&q_join(&[
                b",\"closed\":true,\"closed_by\":",
                &jstr(by),
                b",\"close_reason\":",
                &jstr(reason),
            ])),
        }
        o.extend_from_slice(&q_join(&[b",\"next\":", &kind_json(self.next)]));
        o.push(b'}');
        o
    }
}

impl crate::contract::EntryItem {
    /// The record's data protocol bytes for one `entry.list` row.
    pub fn wire(&self) -> Bytes {
        q_join(&[
            b"{\"slug\":",
            &jstr(&self.slug),
            b",\"occurrence\":",
            self.occurrence.to_string().as_bytes(),
            b",\"anchor\":",
            &jstr_opt(self.anchor.as_deref()),
            b",\"what\":",
            &jstr_opt(self.what.as_deref()),
            b",\"group\":",
            &jstr_opt(self.group.as_deref()),
            b",\"rhythm\":",
            &jstr_opt(self.rhythm.as_deref()),
            b"}",
        ])
    }
}

impl crate::contract::Finding {
    /// The record's data protocol bytes for this finding, as the model's `finding_json` prints it.
    pub fn wire(&self) -> Bytes {
        let sup = match &self.supersedes {
            Some(s) => q_join(&[
                b"{\"name\":",
                &jstr(&s.name),
                b",\"reason\":",
                &jstr(&s.reason),
                b"}",
            ]),
            None => b"null".to_vec(),
        };
        q_join(&[
            b"{\"name\":",
            &jstr(&self.name),
            b",\"ordinal\":",
            self.ordinal.to_string().as_bytes(),
            b",\"supersedes\":",
            &sup,
            b",\"refs\":[",
            &jstr_list(&self.refs),
            b"]",
            b",\"summary\":",
            &jstr(&self.summary),
            b",\"extra_fields\":",
            &kv_json(&self.extra_fields),
            b",\"head_text\":",
            &jstr_opt(self.head_text.as_deref()),
            b",\"extra_lines\":",
            &str_list_json(&self.extra_lines),
            b",\"superseded_by\":",
            &jstr_opt(self.superseded_by.as_deref()),
            b",\"active\":",
            jbool(self.superseded_by.is_none()),
            b",\"next\":",
            &kind_json(self.next),
            b"}",
        ])
    }
}

impl crate::contract::FindingItem {
    /// The record's data protocol bytes for this finding item, as the model's `findingitem_json`
    /// prints it.
    pub fn wire(&self) -> Bytes {
        q_join(&[
            b"{\"name\":",
            &jstr(&self.name),
            b",\"summary\":",
            &jstr(&self.summary),
            b",\"refs\":[",
            &jstr_list(&self.refs),
            b"],\"supersedes\":",
            &jstr_opt(self.supersedes.as_deref()),
            b",\"active\":",
            jbool(self.active),
            b"}",
        ])
    }
}

impl Anchor {
    /// The record's data protocol bytes for this anchor, as the model's `anchor_json` prints it.
    pub fn wire(&self) -> Bytes {
        q_join(&[
            b"{\"kind\":\"anchor\",\"seq\":",
            self.seq.to_string().as_bytes(),
            b",\"anchor\":",
            &jstr(&self.anchor),
            b",\"date\":",
            &jstr_opt(self.date.as_deref()),
            b",\"continues\":",
            &jstr_opt(self.continues.as_deref()),
            b",\"attention\":",
            &jstr_opt(self.attention.as_deref()),
            b",\"head_text\":",
            &jstr_opt(self.head_text.as_deref()),
            b",\"extra_lines\":",
            &str_list_json(&self.extra_lines),
            b",\"next\":",
            &kind_json(self.next),
            b"}",
        ])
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
            Answer::Loaded { wire, .. }
            | Answer::RefLoaded { wire, .. }
            | Answer::Boarded { wire, .. }
            | Answer::Audited { wire, .. }
            | Answer::Units { wire }
            | Answer::RefsTo { wire }
            | Answer::Transferred { wire } => wire.clone(),
            Answer::LaneGet { wire } => wire.clone(),
            Answer::LaneCreated { unit, lane } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"lane\":",
                &jstr(lane),
                b"}",
            ]),
            Answer::LaneRecorded { unit, lane, entry } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"lane\":",
                &jstr(lane),
                b",\"entry\":",
                entry,
                b"}",
            ]),
            Answer::LaneReported { unit, lane, bytes } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"lane\":",
                &jstr(lane),
                b",\"bytes\":",
                bytes,
                b"}",
            ]),
            Answer::Searched { wire, .. } => wire.clone().unwrap_or_default(),
            Answer::Diagnosed { .. } => Vec::new(),
            Answer::Checked { .. } | Answer::UpkeepRefused { .. } => Vec::new(),
            Answer::StoreChecked { .. } => Vec::new(),
            Answer::StoreGot { .. }
            | Answer::StoreListed { .. }
            | Answer::StoreContainers { .. }
            | Answer::StoreSearched { .. }
            | Answer::StoreWrote { .. }
            | Answer::StoreDeleted { .. }
            | Answer::StoreCounted { .. } => Vec::new(),
            Answer::RhythmsListed { .. }
            | Answer::RhythmCurrent { .. }
            | Answer::RhythmShown { .. }
            | Answer::RhythmUnreadable { .. } => Vec::new(),
            Answer::SweepPlanned { .. }
            | Answer::Swept { .. }
            | Answer::SweepGuarded { .. }
            | Answer::SweepRefused { .. } => Vec::new(),
            Answer::Stamped {
                unit,
                previous_anchor,
                current_anchor,
                receipt,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"previous_anchor\":",
                &jstr(previous_anchor),
                b",\"current_anchor\":",
                &jstr(current_anchor),
                b",\"receipt\":",
                &receipt.wire(),
                b"}",
            ]),
            Answer::Objective {
                unit,
                previous_objective,
                objective,
                receipt,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"previous_objective\":",
                &jstr(previous_objective),
                b",\"objective\":",
                &jstr(objective),
                b",\"receipt\":",
                &receipt.wire(),
                b"}",
            ]),
            Answer::Refs { unit, ref_sessions } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"ref_sessions\":[",
                &jstr_list(ref_sessions),
                b"]}",
            ]),
            Answer::Closed {
                unit,
                status,
                open_tasks,
                audit,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"status\":",
                &jstr(status),
                b",\"open_tasks\":[",
                &jstr_list(open_tasks),
                b"],\"audit\":",
                audit,
                b"}",
            ]),
            Answer::Reopened { unit, status } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"status\":",
                &jstr(status),
                b"}",
            ]),
            Answer::Recorded { unit, entry, .. } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"entry\":",
                &entry.wire(),
                b"}",
            ]),
            Answer::EntryShown {
                unit,
                entry,
                closed,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"entry\":",
                &entry.wire_shown(closed),
                b"}",
            ]),
            Answer::EntryListed { unit, entries } => {
                let mut list = vec![b'['];
                for (i, e) in entries.iter().enumerate() {
                    if i > 0 {
                        list.push(b',');
                    }
                    list.extend_from_slice(&e.wire());
                }
                list.push(b']');
                q_join(&[
                    b"{\"unit\":",
                    &jstr(unit.as_bytes()),
                    b",\"entries\":",
                    &list,
                    b"}",
                ])
            }
            Answer::EntryClosed {
                unit,
                slug,
                occurrence,
                closed,
                closers,
            } => {
                let mut list = vec![b'['];
                for (i, c) in closers.iter().enumerate() {
                    if i > 0 {
                        list.push(b',');
                    }
                    list.extend_from_slice(&q_join(&[
                        b"{\"by\":",
                        &jstr(&c.by),
                        b",\"by_anchor\":",
                        &jstr(&c.by_anchor),
                        b",\"closer\":",
                        &model::closer_json(&c.closer),
                        b"}",
                    ]));
                }
                list.push(b']');
                q_join(&[
                    b"{\"unit\":",
                    &jstr(unit.as_bytes()),
                    b",\"slug\":",
                    &jstr(slug),
                    b",\"occurrence\":",
                    occurrence.to_string().as_bytes(),
                    b",\"closed\":",
                    jbool(*closed),
                    b",\"closers\":",
                    &list,
                    b"}",
                ])
            }
            Answer::FindingAdded { unit, finding } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"finding\":",
                &finding.wire(),
                b"}",
            ]),
            Answer::FindingUpdated { unit, finding } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"finding\":",
                &finding.wire(),
                b"}",
            ]),
            Answer::FindingSuperseded {
                unit,
                superseded,
                finding,
            } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"superseded\":",
                &jstr(superseded),
                b",\"finding\":",
                &finding.wire(),
                b"}",
            ]),
            Answer::FindingDropped { unit, name } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"name\":",
                &jstr(name),
                b"}",
            ]),
            Answer::FindingShown { unit, finding } => q_join(&[
                b"{\"unit\":",
                &jstr(unit.as_bytes()),
                b",\"finding\":",
                &finding.wire(),
                b"}",
            ]),
            Answer::FindingListed { unit, findings } => {
                let mut list = vec![b'['];
                for (i, f) in findings.iter().enumerate() {
                    if i > 0 {
                        list.push(b',');
                    }
                    list.extend_from_slice(&f.wire());
                }
                list.push(b']');
                q_join(&[
                    b"{\"unit\":",
                    &jstr(unit.as_bytes()),
                    b",\"findings\":",
                    &list,
                    b"}",
                ])
            }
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
            // the doorway's answers are not the record's data protocol: the app prints them
            Answer::Data(_) => Vec::new(),
            Answer::RecordVerb { out, .. } => out.clone(),
            // the configuration family's answers are not the record's data protocol
            Answer::ConfigLoaded { .. }
            | Answer::ConfigGot { .. }
            | Answer::ConfigSchemas { .. }
            | Answer::ConfigWritten { .. } => Vec::new(),
            // the reference check's answer is nothing to say
            Answer::RefsChecked => Vec::new(),
        }
    }
}

/// The search's rows as search-rows.awk built them, merged in the units' order.
pub(crate) fn search_wire(job: &Search, units: &[(Bytes, Bytes, Vec<SearchLine>)]) -> Bytes {
    let filter: &[u8] = if job.etype == b"all" { b"" } else { &job.etype };
    let limit: usize = String::from_utf8_lossy(&job.limit).parse().unwrap_or(0);
    let mut out_rows: Vec<Bytes> = Vec::new();
    for (unit, status, lines) in units {
        let mut res: HashMap<usize, HashMap<Bytes, Bytes>> = HashMap::new();
        let mut max = 0;
        for line in lines {
            if !matches!(
                line.field.as_slice(),
                b"entity_type" | b"entity_id" | b"section" | b"snippet"
            ) {
                continue;
            }
            max = max.max(line.index);
            res.entry(line.index)
                .or_default()
                .insert(line.field.clone(), pdec(&line.value));
        }
        for i in 1..=max {
            let Some(r) = res.get(&i) else { continue };
            let ty = r
                .get(b"entity_type".as_slice())
                .cloned()
                .unwrap_or_default();
            let id = r.get(b"entity_id".as_slice()).cloned().unwrap_or_default();
            let sec = r.get(b"section".as_slice()).cloned().unwrap_or_default();
            let snip = r.get(b"snippet".as_slice()).cloned().unwrap_or_default();
            if !filter.is_empty() && ty != filter {
                continue;
            }
            if ty == b"task" || ty == b"entry" || ty == b"finding" {
                let path = q_join(&[unit, b"/", &ty, b"/", &id]);
                out_rows.push(search_row(
                    &search_container(unit, &sec, b""),
                    &ty,
                    &id,
                    &q_join(&[b"unit#", &path]),
                    &snip,
                    &q_join(&[b"ctx unit get ", &path]),
                    status,
                ));
            } else if ty == b"lane" && (sec == b"lane_recipe" || sec == b"lane_report") {
                let art: &[u8] = if sec == b"lane_recipe" {
                    b"recipe"
                } else {
                    b"report"
                };
                let path = q_join(&[unit, b"/lane/", &id, b"/", art]);
                out_rows.push(search_row(
                    &search_container(unit, &sec, &id),
                    &ty,
                    &q_join(&[&id, b"/", art]),
                    &q_join(&[b"unit#", &path]),
                    &snip,
                    &q_join(&[b"ctx unit get ", &path]),
                    status,
                ));
            } else if job.fanout {
                continue;
            } else if ty == b"lane_entry" {
                let lane = id.split(|&c| c == b'/').next().unwrap_or_default().to_vec();
                let slug = if id.len() > lane.len() {
                    &id[lane.len() + 1..]
                } else {
                    b""
                };
                let path = q_join(&[unit, b"/lane/", &lane, b"/journal/", slug]);
                out_rows.push(search_row(
                    &search_container(unit, &sec, &lane),
                    &ty,
                    &q_join(&[&lane, b"/journal/", slug]),
                    &q_join(&[b"unit#", &path]),
                    &snip,
                    &q_join(&[b"ctx unit get ", &path]),
                    status,
                ));
            } else if ty == b"lane" {
                out_rows.push(search_row(
                    &search_container(unit, &sec, &id),
                    &ty,
                    &id,
                    b"",
                    &snip,
                    &q_join(&[b"ctx lane show ", unit, b" ", &id, b" journal"]),
                    status,
                ));
            } else {
                out_rows.push(search_row(
                    &search_container(unit, &sec, b""),
                    &ty,
                    unit,
                    b"",
                    &snip,
                    &q_join(&[b"ctx unit load ", unit]),
                    status,
                ));
            }
        }
    }
    let total = out_rows.len();
    let shown = if limit > 0 && total > limit {
        limit
    } else {
        total
    };
    let mut o = q_join(&[
        b"{\"query\":",
        &search_jstr(&job.query),
        b",\"mode\":",
        &search_jstr(&job.mode),
        b",\"total\":",
        total.to_string().as_bytes(),
        b",\"rows\":[",
    ]);
    for (i, r) in out_rows.iter().take(shown).enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(r);
    }
    o.extend_from_slice(b"]}");
    o
}

fn search_container(unit: &[u8], sec: &[u8], lane: &[u8]) -> Bytes {
    if !lane.is_empty() && sec.starts_with(b"lane_") {
        return q_join(&[unit, b"/lane/", lane, b"/", &sec[5..]]);
    }
    if matches!(sec, b"backlog" | b"knowledge" | b"journal") {
        return q_join(&[unit, b"/", sec]);
    }
    unit.to_vec()
}

fn search_row(
    cont: &[u8],
    ty: &[u8],
    id: &[u8],
    addr: &[u8],
    snip: &[u8],
    read: &[u8],
    status: &[u8],
) -> Bytes {
    let mut o = q_join(&[
        b"{\"module\":\"unit\",\"container\":",
        &search_jstr(cont),
        b",\"type\":",
        &search_jstr(ty),
        b",\"id\":",
        &search_jstr(id),
    ]);
    if !addr.is_empty() {
        o.extend_from_slice(&q_join(&[b",\"address\":", &search_jstr(addr)]));
    }
    o.extend_from_slice(&q_join(&[
        b",\"snippet\":",
        &search_jstr(snip),
        b",\"read\":",
        &search_jstr(read),
    ]));
    if status == b"CLOSED" {
        o.extend_from_slice(b",\"label\":\"closed\"");
    }
    o.push(b'}');
    o
}

fn search_jstr(v: &[u8]) -> Bytes {
    q_join(&[b"\"", &jesc_body(v, RECORD_AWK), b"\""])
}

/// The payload escape decoded.
fn pdec(v: &[u8]) -> Bytes {
    if !v.contains(&b'\\') {
        return v.to_vec();
    }
    let mut o = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if v[i] == b'\\' {
            match v.get(i + 1) {
                Some(b'n') => {
                    o.push(b'\n');
                    i += 2;
                }
                Some(b't') => {
                    o.push(b'\t');
                    i += 2;
                }
                Some(b'r') => {
                    o.push(b'\r');
                    i += 2;
                }
                Some(b'\\') => {
                    o.push(b'\\');
                    i += 2;
                }
                _ => {
                    o.push(v[i]);
                    i += 1;
                }
            }
            continue;
        }
        o.push(v[i]);
        i += 1;
    }
    o
}

/// The declaration records' own text and the step-five record commands' words, kept in this named
/// text home so the core composes no sentence outside it.
/// The reason a fixed removal record carries for an old store declaration's retired id.
pub const RETIRED_BEFORE_MIGRATION: &[u8] = b"retired before the migration";

pub mod unit_decl {
    /// The unit container's description.
    pub const UNIT_DESCRIPTION: &[u8] =
        b"one unit of work, its state, objective, outcome, and the rhythm stamp it carries";
    /// The scope container's description.
    pub const SCOPE_DESCRIPTION: &[u8] = b"a scope of work inside a unit";
    /// The note container's description.
    pub const NOTE_DESCRIPTION: &[u8] =
        b"a note of what was said, in front until it is put right, digested, or let go";
    /// The wait container's description.
    pub const WAIT_DESCRIPTION: &[u8] = b"a wait on what another person or a lane will bring back";
    /// The finding container's description.
    pub const FINDING_DESCRIPTION: &[u8] = b"a finding that stands, is replaced, or is withdrawn";
    /// The entry container's description.
    pub const ENTRY_DESCRIPTION: &[u8] = b"an old journal entry carried as it stood";
    /// The lane container's description.
    pub const LANE_DESCRIPTION: &[u8] =
        b"one lane sent out from a unit, its brief, its report, and the scope it was handed from";
    /// The journal container's description.
    pub const JOURNAL_DESCRIPTION: &[u8] = b"a lane's journal entry as it was written";
    /// The rhythm container's description.
    pub const RHYTHM_DESCRIPTION: &[u8] =
        b"one rhythm kept by the rhythm module, one record for each copy, the workspace's above an extension's above the builtin";

    /// The unit container's field lines, in stored declaration order.
    pub fn unit_fields() -> Vec<Vec<u8>> {
        [
            "title: optional line",
            "objective: required line",
            "status: required line one-of active|closed",
            "outcome: optional line",
            "part_of: optional line",
            "repos: optional line list",
            "ref_units: optional line list",
            "rhythm_stamp: optional block",
            "original: optional block never",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The unit container's move lines.
    pub fn unit_moves() -> Vec<Vec<u8>> {
        [
            "begin from none to active needs objective",
            "close from active to closed needs outcome",
            "reopen from closed to active needs how, why",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The scope container's field lines.
    pub fn scope_fields() -> Vec<Vec<u8>> {
        [
            "objective: required line",
            "criteria: optional line",
            "plan: optional block",
            "status: required line one-of waiting|in_hand|concluded|dropped",
            "part_of: required line",
            "outcome: optional line",
            "dropped_why: optional line",
            "title: optional line",
            "description: optional line",
            "details: optional line",
            "original: optional block never",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The scope container's move lines.
    pub fn scope_moves() -> Vec<Vec<u8>> {
        [
            "begin from none to in_hand|waiting needs objective",
            "turn to from waiting to in_hand",
            "park from in_hand to waiting",
            "conclude from in_hand|waiting to concluded needs outcome",
            "drop from waiting|in_hand to dropped needs why",
            "reopen from concluded|dropped to waiting needs how, why",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The note container's field lines.
    pub fn note_fields() -> Vec<Vec<u8>> {
        [
            "text: required line never",
            "said_by: optional line never",
            "about: optional line list",
            "puts_right: optional line never",
            "status: required line one-of in_front|put_right|digested|let_go",
            "left_why: optional line",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The note container's move lines.
    pub fn note_moves() -> Vec<Vec<u8>> {
        [
            "add from none to in_front needs text",
            "put right from in_front to put_right",
            "digest from in_front to digested",
            "let go from in_front to let_go needs why",
            "back from digested to in_front",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The wait container's field lines.
    pub fn wait_fields() -> Vec<Vec<u8>> {
        [
            "on: required line",
            "for: required line",
            "about: optional line list",
            "status: required line one-of open|arrived|let_go",
            "what: optional line",
            "read_at: optional line",
            "finding: optional line",
            "child: optional line never",
            "why: optional line",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The wait container's move lines.
    pub fn wait_moves() -> Vec<Vec<u8>> {
        [
            "on from none to open needs on, for",
            "arrived from open to arrived",
            "let go from open to let_go needs why",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The finding container's field lines.
    pub fn finding_fields() -> Vec<Vec<u8>> {
        [
            "statement: required line",
            "said_by: optional line never",
            "reason: optional line",
            "ruled_out: optional line",
            "settled_in: optional line",
            "digests: optional line list",
            "status: required line one-of stands|replaced|withdrawn",
            "successor: optional line never",
            "withdrawn_why: optional line",
            "details: optional block",
            "original: optional block never",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The finding container's move lines.
    pub fn finding_moves() -> Vec<Vec<u8>> {
        [
            "settle from none to stands needs statement",
            "replace from stands to replaced needs successor",
            "withdraw from stands to withdrawn needs why",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The entry container's field lines.
    pub fn entry_fields() -> Vec<Vec<u8>> {
        [
            "what: required line never",
            "date: required line never",
            "period: optional line never",
            "group: optional line never",
            "thread: optional line never",
            "knowledge: optional line one-of true|false never",
            "rhythm: optional line never",
            "closes: optional line list never",
            "supersedes: optional line list never",
            "status: required line one-of in_front|digested|left",
            "left_why: optional line",
            "original: optional block never",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The entry container's move lines.
    pub fn entry_moves() -> Vec<Vec<u8>> {
        [
            "record from none to in_front|digested|left",
            "digest from in_front to digested",
            "let go from in_front to left needs why",
            "back from digested to in_front",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The lane container's field lines.
    pub fn lane_fields() -> Vec<Vec<u8>> {
        [
            "brief: required block",
            "report: optional block",
            "handed_from: required line never",
            "original: optional block never",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The journal container's field lines.
    pub fn journal_fields() -> Vec<Vec<u8>> {
        [
            "what: required line never",
            "date: optional line never",
            "period: optional line never",
            "group: optional line never",
            "thread: optional line never",
            "original: optional block never",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The rhythm container's field lines.
    pub fn rhythm_fields() -> Vec<Vec<u8>> {
        [
            "name: required line never",
            "use_when: required line",
            "activation: required line one-of propose|auto",
            "steps: required block",
            "lines: optional block",
            "status: optional line one-of in_use|out_of_use default in_use",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The rhythm container's move lines.
    pub fn rhythm_moves() -> Vec<Vec<u8>> {
        [
            "write from none to in_use needs name, use_when, activation, steps",
            "remove from in_use to out_of_use",
            "write from out_of_use to in_use needs name, use_when, activation, steps",
        ]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect()
    }

    /// The refusal text of a step-five command whose module is not filled yet.
    pub const NOT_BUILT_WHY: &[u8] = b"this command is not built in this step yet";
    /// The next step text of a not-built step-five command.
    pub const NOT_BUILT_NEXT: &[u8] = b"build the family's module (see the lane report)";
}

/// The address shape a missing-address refusal can describe, read from the token given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AddressKind {
    Scope { unit: Vec<u8> },
    Wait { unit: Vec<u8> },
    Note { unit: Vec<u8> },
    Unit { name: Vec<u8> },
    LaneReportSection { unit: Vec<u8>, lane: Vec<u8> },
    Rhythm { name: Vec<u8> },
    Other,
}

/// Classify one address token by its meaning, for refusals that name the address form and the
/// listing command. A bare token with no slash and no hash is a bare unit name; a `rhythm#` token
/// is a rhythm name; only the observed unit record kinds are named, everything else stays other.
pub(super) fn address_kind(raw: &[u8]) -> AddressKind {
    if raw.is_empty() {
        return AddressKind::Other;
    }
    if let Some(name) = raw.strip_prefix(b"rhythm#") {
        return if name.is_empty() {
            AddressKind::Other
        } else {
            AddressKind::Rhythm {
                name: name.to_vec(),
            }
        };
    }
    let prefixed = raw.strip_prefix(b"unit#");
    if prefixed.is_none() && raw.contains(&b'#') {
        return AddressKind::Other;
    }
    let body = prefixed.unwrap_or(raw);
    if body.is_empty() {
        return AddressKind::Other;
    }
    let segs: Vec<&[u8]> = body.split(|&c| c == b'/').collect();
    if segs.len() >= 2 {
        match segs[1] {
            b"scope" | b"task" => {
                return AddressKind::Scope {
                    unit: segs[0].to_vec(),
                }
            }
            b"wait" => {
                return AddressKind::Wait {
                    unit: segs[0].to_vec(),
                }
            }
            b"note" => {
                return AddressKind::Note {
                    unit: segs[0].to_vec(),
                }
            }
            b"lane" if segs.len() >= 4 && segs[3] == b"report" => {
                return AddressKind::LaneReportSection {
                    unit: segs[0].to_vec(),
                    lane: segs[2].to_vec(),
                }
            }
            _ => {}
        }
    }
    if segs.len() == 1 && !segs[0].is_empty() {
        return AddressKind::Unit {
            name: segs[0].to_vec(),
        };
    }
    AddressKind::Other
}

/// The family-one unit and scope commands' answer and refusal text, kept in this named home so the
/// core composes no sentence outside it. Every builder returns bytes ready for the answer or the
/// refusal's refused form.
pub mod unit_text {
    /// One command refusal's act label, why sentence, and next-command hint.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RefusalText {
        pub act: Vec<u8>,
        pub why: Vec<u8>,
        pub next: Vec<u8>,
    }

    /// A stored `not_said` token as the plain words it means; every other value as itself.
    pub fn said_plain(v: &[u8]) -> &[u8] {
        if v == crate::unit_records::NOT_SAID {
            b"not said"
        } else {
            v
        }
    }

    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in parts {
            out.extend_from_slice(p);
        }
        out
    }

    fn num(n: u64) -> Vec<u8> {
        n.to_string().into_bytes()
    }

    fn join(items: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(b", ");
            }
            out.extend_from_slice(it);
        }
        out
    }

    fn rt(act: &[u8], why: Vec<u8>, next: Vec<u8>) -> RefusalText {
        RefusalText {
            act: act.to_vec(),
            why,
            next,
        }
    }

    /// The family-one act labels.
    pub const ACT_BEGIN: &[u8] = b"begin";
    pub const ACT_CLOSE: &[u8] = b"close";
    pub const ACT_REOPEN: &[u8] = b"reopen";
    pub const ACT_UPDATE: &[u8] = b"update";
    pub const ACT_SCOPE_BEGIN: &[u8] = b"scope begin";
    pub const ACT_SCOPE_TURN_TO: &[u8] = b"scope turn-to";
    pub const ACT_SCOPE_PARK: &[u8] = b"scope park";
    pub const ACT_SCOPE_CONCLUDE: &[u8] = b"scope conclude";
    pub const ACT_SCOPE_DROP: &[u8] = b"scope drop";
    pub const ACT_SCOPE_REOPEN: &[u8] = b"scope reopen";
    pub const ACT_SCOPE_UPDATE: &[u8] = b"scope update";
    pub const ACT_PLAN_ADD: &[u8] = b"plan add";
    pub const ACT_PLAN_TICK: &[u8] = b"plan tick";
    pub const ACT_RHYTHM_WRITE: &[u8] = b"rhythm write";
    pub const ACT_RHYTHM_REMOVE: &[u8] = b"rhythm remove";

    /// The family-one next hints.
    pub const NEXT_PART_OF_FLAG: &[u8] = b"check the scope or drop the flag (--part-of)";
    pub const NEXT_SET_SCOPE: &[u8] = b"check the scope or set none (--set)";
    pub const NEXT_SET_ADDRESS: &[u8] = b"check the address or drop it (--set)";
    pub const NEXT_ADD_ADDRESS: &[u8] = b"check the address or drop the flag (--add)";
    pub const NEXT_REPLACE_ADDRESS: &[u8] = b"check the old address or drop the flag (--replace)";
    pub const NEXT_WITH_ADDRESS: &[u8] = b"check the new address or drop the flag (--with)";
    pub const NEXT_SET_UNIT: &[u8] = b"check the unit or drop it (--set)";
    pub const NEXT_REF: &[u8] = b"check the address or drop the flag (--ref)";
    pub const SCOPE_PART_OF_NEXT: &[u8] = b"say what it is part of (--part-of=<scope>|none)";
    pub const FILLED_SCOPE_IN_HAND: &[u8] = b"the scope you are in";
    pub const FILLED_NO_SCOPE: &[u8] = b"no scope is in hand";
    pub const PARK_ONLY_IN_HAND: &[u8] = b"only a scope in hand parks";
    pub const REOPEN_FIRST: &[u8] = b"reopen it first (ctx unit scope reopen)";
    pub const NOTHING_TO_DROP: &[u8] = b"nothing to drop";
    pub const REOPEN_ONLY_CLOSED: &[u8] = b"only a concluded or dropped scope reopens";

    pub fn park_next_none(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"nothing to park, wake a waiting scope with ctx unit scope turn-to ",
            unit,
            b" <scope> or begin one with ctx unit scope begin ",
            unit,
            b" <name> --objective=\"...\" (ctx unit load ",
            unit,
            b" lists the scopes)",
        ])
    }
    pub fn park_next_side() -> Vec<u8> {
        b"name the scope to park".to_vec()
    }
    pub fn conclude_fill_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"name the scope (ctx unit scope conclude ",
            unit,
            b" <scope>)",
        ])
    }
    pub fn drop_fill_next(unit: &[u8]) -> Vec<u8> {
        cat(&[b"name the scope (ctx unit scope drop ", unit, b" <scope>)"])
    }
    pub fn reopen_fill_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"name the scope (ctx unit scope reopen ",
            unit,
            b" <scope>)",
        ])
    }
    pub fn update_fill_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"name the scope (ctx unit scope update ",
            unit,
            b" <scope> --part=... )",
        ])
    }
    pub fn plan_add_fill_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"name the scope (ctx unit plan add ",
            unit,
            b" <scope> --line=\"...\")",
        ])
    }
    pub fn plan_tick_fill_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"name the scope (ctx unit plan tick ",
            unit,
            b" <scope> --line=<N>)",
        ])
    }

    /// The status as the answers print it: `in_hand` reads `in hand`.
    pub fn status_word(status: &[u8]) -> Vec<u8> {
        if status == b"in_hand" {
            b"in hand".to_vec()
        } else {
            status.to_vec()
        }
    }

    /// The chain base word for a scope that descends from its own unit.
    pub fn chain_base_unit() -> Vec<u8> {
        b"the unit".to_vec()
    }

    /// The chain base word for a scope that has no parent.
    pub fn chain_base_nothing() -> Vec<u8> {
        b"nothing".to_vec()
    }

    /// The address form and the listing command a missing scope names.
    pub(super) fn scope_address_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"a scope address is unit#",
            unit,
            b"/scope/<slug>, with ctx unit load ",
            unit,
            b" listing the scopes that exist",
        ])
    }

    /// The address form and the listing command a missing wait names.
    pub(super) fn wait_address_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"a wait address is unit#",
            unit,
            b"/wait/<id>, with ctx unit load ",
            unit,
            b" listing the open waits",
        ])
    }

    /// The address form and the listing command a missing note names.
    pub(super) fn note_address_next(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"a note address is unit#",
            unit,
            b"/note/<id>, with ctx unit load ",
            unit,
            b" listing the notes in front with their ids",
        ])
    }

    /// The address form and the listing command a missing bare unit name names.
    pub(super) fn unit_address_next(name: &[u8]) -> Vec<u8> {
        cat(&[
            b"a unit address is unit#",
            name,
            b", with ctx unit list listing the units that exist (--all includes closed units)",
        ])
    }

    /// The address form, the written-report condition, and the reading command a missing lane
    /// report section names for get.
    pub(super) fn lane_report_section_get_next(unit: &[u8], lane: &[u8]) -> Vec<u8> {
        cat(&[
            b"a lane report section address is unit#",
            unit,
            b"/lane/",
            lane,
            b"/report/<SECTION>, a head the written report holds, and ctx unit get unit#",
            unit,
            b"/lane/",
            lane,
            b" shows the brief, journal, and the report's sections (ctx unit lane report ",
            unit,
            b" ",
            lane,
            b" writes the report)",
        ])
    }

    /// The address form and the writing act a missing lane report section names for a flag ref.
    pub(super) fn lane_report_section_ref_next(unit: &[u8], lane: &[u8], flag: &[u8]) -> Vec<u8> {
        cat(&[
            b"a lane report section address is unit#",
            unit,
            b"/lane/",
            lane,
            b"/report/<SECTION>, written only after ctx unit lane report ",
            unit,
            b" ",
            lane,
            b" (ctx unit get unit#",
            unit,
            b"/lane/",
            lane,
            b"/brief shows the brief, or drop the flag (",
            flag,
            b"))",
        ])
    }

    /// The address form and the reading command a missing rhythm address names.
    pub(super) fn rhythm_address_next(name: &[u8]) -> Vec<u8> {
        cat(&[
            b"a rhythm is not a record address, read it by name with ctx rhythm show ",
            name,
            b" (ctx rhythm list lists every rhythm)",
        ])
    }

    /// Keep the old next sentence's alternative clause after a kind-aware address sentence.
    fn with_or_tail(base: Vec<u8>, old_next: &[u8]) -> Vec<u8> {
        if let Some(pos) = old_next.windows(4).position(|w| w == b" or ") {
            let mut out = base;
            out.push(b',');
            out.extend_from_slice(&old_next[pos..]);
            out
        } else {
            base
        }
    }

    /// The new next sentence of a get that names nothing, by the kind of address read.
    pub(super) fn get_names_nothing_next(kind: &super::AddressKind) -> Vec<u8> {
        match kind {
            super::AddressKind::Scope { unit } => cat(&[
                &scope_address_next(unit),
                b" (in a lane, ctx unit load ",
                unit,
                b" --lane=<lane> shows its brief and handed scope)",
            ]),
            super::AddressKind::Wait { unit } => wait_address_next(unit),
            super::AddressKind::Note { unit } => note_address_next(unit),
            super::AddressKind::Unit { name } => unit_address_next(name),
            super::AddressKind::LaneReportSection { unit, lane } => {
                lane_report_section_get_next(unit, lane)
            }
            super::AddressKind::Rhythm { name } => rhythm_address_next(name),
            super::AddressKind::Other => b"check the address".to_vec(),
        }
    }

    /// A reference that names nothing, as a refusal text with the act and next hint given.
    pub fn ref_missing(act: &[u8], value: &[u8], next: &[u8], flag: &[u8]) -> RefusalText {
        let kind = super::address_kind(value);
        let our_next = match kind {
            super::AddressKind::Scope { unit } => with_or_tail(scope_address_next(&unit), next),
            super::AddressKind::Note { unit } => note_address_next(&unit),
            super::AddressKind::LaneReportSection { unit, lane } => {
                lane_report_section_ref_next(&unit, &lane, flag)
            }
            _ => next.to_vec(),
        };
        rt(act, cat(&[value, b" names nothing"]), our_next)
    }

    fn update_shape_problem(act: &[u8], why: Vec<u8>) -> RefusalText {
        rt(
            act,
            why,
            b"give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
                .to_vec(),
        )
    }
    pub fn update_no_part(act: &[u8]) -> RefusalText {
        update_shape_problem(act, b"a part is required".to_vec())
    }
    pub fn update_unknown_part(act: &[u8], part: &[u8]) -> RefusalText {
        if act == ACT_WAIT_UPDATE {
            rt(
                act,
                cat(&[b"unknown part ", part]),
                b"valid wait parts are on, for, about, what, read_at, finding, and why; every update takes --changed=\"<why>\" or --wrong=\"<why>\", with on, about, read_at, and finding taking --set alone and for, what, and why taking one form (--replace/--with, --add, or --set); ctx unit help wait update shows them".to_vec(),
            )
        } else {
            update_shape_problem(act, cat(&[b"unknown part ", part]))
        }
    }
    pub fn update_one_form(act: &[u8]) -> RefusalText {
        update_shape_problem(act, b"give one form".to_vec())
    }
    /// The refusal of a part that takes `--set` alone: `<part> takes --set alone`.
    pub fn update_set_only(act: &[u8], part: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[part, b" takes --set alone"]),
            b"give one part and one form (--set) with --changed or --wrong".to_vec(),
        )
    }
    /// The scope update refusal of a `part_of` that would close a ring.
    pub fn scope_update_part_of_ring(chain: &[u8]) -> RefusalText {
        rt(
            ACT_SCOPE_UPDATE,
            cat(&[b"part_of would form a ring: ", chain]),
            b"give another parent or none (--set=<scope>|none)".to_vec(),
        )
    }
    /// The unit update refusal of a `part_of` that would make the unit part of its own scope.
    pub fn update_part_of_ring(chain: &[u8]) -> RefusalText {
        rt(
            ACT_UPDATE,
            cat(&[b"part_of would form a ring: ", chain]),
            b"give another unit's scope or none (--set=<unit#<unit>/scope/<scope>>|none)".to_vec(),
        )
    }
    /// The unit update refusal of `ref_units` naming the unit itself.
    pub fn update_ref_units_ring(unit: &[u8]) -> RefusalText {
        rt(
            ACT_UPDATE,
            cat(&[b"ref_units would form a ring: ", unit, b" names itself"]),
            b"drop the unit from the list (--set=<units>)".to_vec(),
        )
    }
    pub fn update_replace_pair(act: &[u8]) -> RefusalText {
        update_shape_problem(
            act,
            b"a replacement needs both the stretch and what replaces it".to_vec(),
        )
    }
    pub fn update_empty_value(act: &[u8]) -> RefusalText {
        update_shape_problem(act, b"a form value is empty".to_vec())
    }
    pub fn update_reason(act: &[u8]) -> RefusalText {
        update_shape_problem(
            act,
            b"say whether it changed or was wrong, with why".to_vec(),
        )
    }

    fn gate_lines(out: &mut Vec<u8>, gate: Option<&[u8]>) {
        if let Some(g) = gate {
            out.extend_from_slice(g);
        }
    }

    /// The next-gate line of a stamp that is not at the rhythm's last step.
    pub fn gate_next_line(step: u64, gate: &[u8], outcome: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"next gate: ", &num(step), b" ", gate, b": ", outcome]);
        out.push(b'\n');
        out
    }

    /// The next-gate line of a stamp at the rhythm's last step.
    pub fn gate_last_line(step: u64, gate: &[u8], name: &[u8]) -> Vec<u8> {
        let mut out = cat(&[
            b"next gate: none; ",
            name,
            b" ends at ",
            &num(step),
            b" ",
            gate,
        ]);
        out.push(b'\n');
        out
    }

    // ---------------------------------------------------------------- refusal texts

    /// `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)`.
    pub fn closed_unit(unit: &[u8]) -> RefusalText {
        rt(
            b"",
            cat(&[b"unit ", unit, b" is closed"]),
            cat(&[b"a write needs it reopened (ctx unit reopen ", unit, b")"]),
        )
    }

    /// `refused: <act>: <n> scopes are in hand side by side (<names>); <next>`.
    pub fn side_by_side(act: &[u8], names: &[Vec<u8>], next: Vec<u8>) -> RefusalText {
        rt(
            act,
            cat(&[
                &num(names.len() as u64),
                b" scopes are in hand side by side (",
                &join(names),
                b")",
            ]),
            next,
        )
    }

    pub fn begin_no_objective() -> RefusalText {
        rt(
            b"begin",
            b"objective is required".to_vec(),
            b"say what the unit is for (--objective=\"...\")".to_vec(),
        )
    }
    pub fn begin_exists(unit: &[u8]) -> RefusalText {
        rt(
            b"begin",
            cat(&[b"unit ", unit, b" already exists"]),
            b"pick another name".to_vec(),
        )
    }
    pub fn bad_name(act: &[u8], name: &[u8], kind: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[name, b" is not a ", kind, b" name"]),
            b"a letter or digit, then letters, digits, underscore, dash".to_vec(),
        )
    }
    pub fn begin_part_of_missing(addr: &[u8]) -> RefusalText {
        rt(
            b"begin",
            cat(&[addr, b" names nothing"]),
            b"check the scope or drop the flag (--part-of)".to_vec(),
        )
    }
    pub fn begin_bad_part_of(addr: &[u8]) -> RefusalText {
        rt(
            b"begin",
            cat(&[addr, b" is not a scope address"]),
            b"give unit#<unit>/scope/<scope> (--part-of)".to_vec(),
        )
    }
    pub fn begin_empty_note() -> RefusalText {
        rt(
            b"begin",
            b"the note is empty".to_vec(),
            b"say what was said (--note=\"...\")".to_vec(),
        )
    }
    pub fn close_no_outcome(unit: &[u8]) -> RefusalText {
        rt(
            b"close",
            cat(&[b"unit ", unit, b" has no outcome"]),
            b"say what the unit ended with (--outcome=\"...\")".to_vec(),
        )
    }
    pub fn unit_missing(act: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"unit ", unit, b" names nothing"]),
            b"check the name (ctx unit list)".to_vec(),
        )
    }
    pub fn close_already(unit: &[u8]) -> RefusalText {
        rt(
            b"close",
            cat(&[b"unit ", unit, b" is already closed"]),
            cat(&[b"a later turn on it starts with ctx unit reopen ", unit]),
        )
    }
    pub fn close_open_scopes(unit: &[u8], names: &[Vec<u8>]) -> RefusalText {
        rt(
            b"",
            cat(&[b"unit ", unit, b" has open scopes ", &join(names)]),
            b"conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first".to_vec(),
        )
    }
    pub fn close_open_waits(unit: &[u8], ids: &[Vec<u8>]) -> RefusalText {
        rt(
            b"",
            cat(&[
                b"unit ",
                unit,
                b" has open waits ",
                &join(ids),
                b" about no scope",
            ]),
            b"let each arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)"
                .to_vec(),
        )
    }
    pub fn reopen_reason() -> RefusalText {
        rt(
            b"reopen",
            b"say whether it changed or was wrong, with why (--changed=\"...\" or --wrong=\"...\")"
                .to_vec(),
            Vec::new(),
        )
    }
    pub fn scope_reopen_reason() -> RefusalText {
        rt(
            b"scope reopen",
            b"say whether it changed or was wrong, with why (--changed=\"...\" or --wrong=\"...\")"
                .to_vec(),
            Vec::new(),
        )
    }
    pub fn reopen_not_closed(unit: &[u8]) -> RefusalText {
        rt(
            b"reopen",
            cat(&[b"unit ", unit, b" is not closed"]),
            b"nothing to take back".to_vec(),
        )
    }
    pub fn update_shape(act: &[u8], problem: Vec<u8>) -> RefusalText {
        rt(
            act,
            problem,
            b"give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
                .to_vec(),
        )
    }
    pub fn update_closed(act: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"unit ", unit, b" is closed"]),
            b"only it was wrong may be said (--wrong=\"...\")".to_vec(),
        )
    }
    pub fn update_stretch_missing(
        act: &[u8],
        part: &[u8],
        of: &[u8],
        address: &[u8],
    ) -> RefusalText {
        rt(
            act,
            cat(&[b"the text to replace is not in ", part, b" of ", of]),
            cat(&[b"read it whole (ctx unit get ", address, b")"]),
        )
    }
    pub fn update_stretch_repeated(
        act: &[u8],
        part: &[u8],
        of: &[u8],
        address: &[u8],
    ) -> RefusalText {
        rt(
            act,
            cat(&[
                b"the text to replace stands more than once in ",
                part,
                b" of ",
                of,
            ]),
            cat(&[b"read it whole (ctx unit get ", address, b")"]),
        )
    }
    pub fn scope_part_of_missing(act: &[u8], value: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[value, b" names nothing in unit ", unit]),
            with_or_tail(
                scope_address_next(unit),
                b"check the scope or set none (--set)",
            ),
        )
    }
    pub fn refs_missing(act: &[u8], value: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[value, b" names nothing"]),
            b"check the address or drop it (--set)".to_vec(),
        )
    }
    pub fn ref_unit_missing(act: &[u8], unit_ref: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[unit_ref, b" names nothing"]),
            b"check the unit or drop it (--set)".to_vec(),
        )
    }
    pub fn ref_bad_shape(act: &[u8], value: &[u8], flag: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[value, b" is not a full address"]),
            cat(&[b"give <owner>#<path> (", flag, b")"]),
        )
    }
    /// The refusal of `scope conclude --digests`: a value that is not an old entry address of this
    /// unit, or a well-formed entry address that names no entry.
    pub fn flag_ref_missing(
        act: &[u8],
        value: &[u8],
        unit: &[u8],
        entry_shape: bool,
    ) -> RefusalText {
        let why = if entry_shape {
            cat(&[value, b" names nothing"])
        } else {
            cat(&[value, b" is not an entry address of this unit"])
        };
        rt(
            act,
            why,
            cat(&[
                b"--digests takes an old entry address of this unit, unit#",
                unit,
                b"/entry/<slug>, and ctx unit load ",
                unit,
                b" lists the old entries (a note is not digested here; notes about the scope leave the front when it concludes, so drop --digests)",
            ]),
        )
    }
    pub fn scope_begin_no_name(unit: &[u8]) -> RefusalText {
        rt(
            b"scope begin",
            b"a scope name is required".to_vec(),
            cat(&[
                b"name it (ctx unit scope begin ",
                unit,
                b" <scope> --objective=\"...\")",
            ]),
        )
    }
    pub fn scope_begin_empty_plan() -> RefusalText {
        rt(
            b"scope begin",
            b"a plan line is empty".to_vec(),
            b"say what is left (--plan=\"...\")".to_vec(),
        )
    }
    pub fn scope_update_line_required() -> RefusalText {
        rt(
            b"scope update",
            b"a plan line is required".to_vec(),
            b"name it (--line=<N>)".to_vec(),
        )
    }
    /// The `left` value of an old entry digested by a scope's outcome.
    pub fn digested_outcome(scope: &[u8]) -> Vec<u8> {
        cat(&[b"digested by the outcome of ", scope])
    }
    /// The trace part label of a plan line edit.
    pub fn plan_line_part(numbers: &[Vec<u8>]) -> Vec<u8> {
        cat(&[b"plan line ", &join(numbers)])
    }
    /// One numbered plan line of the not-ticked answer list.
    pub fn unticked_line(n: u64, text: &[u8]) -> Vec<u8> {
        cat(&[&num(n), b". ", text])
    }
    /// One plan line as the tick answer prints it.
    pub fn plan_line_mark(ticked: bool, text: &[u8]) -> Vec<u8> {
        let mark: &[u8] = if ticked { b"[x] " } else { b"[ ] " };
        cat(&[mark, text])
    }
    pub fn scope_begin_no_objective() -> RefusalText {
        rt(
            b"scope begin",
            b"objective is required".to_vec(),
            b"say what the scope is for (--objective=\"...\")".to_vec(),
        )
    }
    pub fn scope_begin_later_part_of() -> RefusalText {
        rt(
            b"scope begin",
            b"a scope for later says what it is part of".to_vec(),
            b"name it (--part-of=this|none|<scope address>)".to_vec(),
        )
    }
    pub fn scope_exists(scope: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            b"scope begin",
            cat(&[b"scope ", scope, b" already exists in unit ", unit]),
            b"pick another name".to_vec(),
        )
    }
    pub fn scope_begin_part_of_missing(addr: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            b"scope begin",
            cat(&[addr, b" names nothing"]),
            with_or_tail(
                scope_address_next(unit),
                b"check the scope or drop the flag (--part-of)",
            ),
        )
    }
    pub fn scope_begin_this_none() -> RefusalText {
        rt(
            b"scope begin",
            b"no scope is in hand".to_vec(),
            b"name a parent or say none (--part-of=none|<scope address>)".to_vec(),
        )
    }
    pub fn no_scope_in_hand(act: &[u8], next: Vec<u8>) -> RefusalText {
        rt(act, b"no scope is in hand".to_vec(), next)
    }
    pub fn scope_missing(act: &[u8], scope: &[u8], unit: &[u8], in_unit: bool) -> RefusalText {
        let why = if in_unit {
            cat(&[scope, b" names nothing in unit ", unit])
        } else {
            cat(&[scope, b" names nothing"])
        };
        rt(act, why, scope_address_next(unit))
    }
    pub fn scope_status(act: &[u8], scope: &[u8], status: &[u8], next: Vec<u8>) -> RefusalText {
        rt(act, cat(&[scope, b" is ", status]), next)
    }
    /// The turn-to refusal of a scope that is not waiting: a scope already in hand says carry on
    /// and park first to turn another; a concluded or dropped one names reopen.
    pub fn scope_turn_not_waiting(unit: &[u8], scope: &[u8], status: &[u8]) -> RefusalText {
        let next = if status == b"in hand" {
            cat(&[
                b"it is already in hand, carry on in it (ctx unit load ",
                unit,
                b" shows it), and to turn another waiting scope park this one first with ctx unit scope park ",
                unit,
                b" ",
                scope,
            ])
        } else {
            cat(&[
                b"only a waiting scope turns to, reopen it first with ctx unit scope reopen ",
                unit,
                b" ",
                scope,
                b" --changed=\"<why>\" (or --wrong=\"<why>\")",
            ])
        };
        rt(ACT_SCOPE_TURN_TO, cat(&[scope, b" is ", status]), next)
    }
    pub fn conclude_no_outcome() -> RefusalText {
        rt(
            b"scope conclude",
            b"outcome is required".to_vec(),
            b"say what the scope ended with (--outcome=\"...\")".to_vec(),
        )
    }
    pub fn conclude_criteria() -> RefusalText {
        rt(
            b"scope conclude",
            b"the scope has criteria".to_vec(),
            b"show them met (--met=\"...\")".to_vec(),
        )
    }
    pub fn drop_open_wait(scope: &[u8], id: &[u8]) -> RefusalText {
        rt(
            b"scope drop",
            cat(&[scope, b" has an open wait ", id]),
            b"let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)"
                .to_vec(),
        )
    }
    pub fn scope_open_wait(act: &[u8], scope: &[u8], id: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"scope ", scope, b" has an open wait ", id]),
            b"let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)"
                .to_vec(),
        )
    }
    pub fn conclude_open_parts(unit: &[u8], scope: &[u8], names: &[Vec<u8>]) -> RefusalText {
        let mut drop_clauses: Vec<Vec<u8>> = Vec::new();
        let mut part_of_cmds: Vec<Vec<u8>> = Vec::new();
        for name in names {
            let addr = cat(&[b"unit#", unit, b"/scope/", name]);
            drop_clauses.push(cat(&[
                b"ctx unit scope conclude ",
                &addr,
                b" --outcome=\"...\", or ctx unit scope drop ",
                &addr,
                b" --why=\"...\"",
            ]));
            part_of_cmds.push(cat(&[
                b"ctx unit scope update ",
                &addr,
                b" --part=part_of --set=none --changed=\"<why>\"",
            ]));
        }
        let mut next = b"conclude or drop each part first (".to_vec();
        for (i, clause) in drop_clauses.iter().enumerate() {
            if i > 0 {
                next.extend_from_slice(b"; ");
            }
            next.extend_from_slice(clause);
        }
        next.extend_from_slice(b"), or change the part's own part_of with ");
        for (i, cmd) in part_of_cmds.iter().enumerate() {
            if i > 0 {
                next.extend_from_slice(b", ");
            }
            next.extend_from_slice(cmd);
        }
        rt(
            b"scope conclude",
            cat(&[b"scope ", scope, b" has open parts ", &join(names)]),
            next,
        )
    }
    pub fn drop_no_why() -> RefusalText {
        rt(
            b"scope drop",
            b"reason is required".to_vec(),
            b"say why (--why=\"...\")".to_vec(),
        )
    }
    pub fn drop_open_parts(scope: &[u8], names: &[Vec<u8>]) -> RefusalText {
        rt(
            b"scope drop",
            cat(&[scope, b" has open parts ", &join(names)]),
            b"conclude or drop each first (ctx unit scope conclude, ctx unit scope drop)".to_vec(),
        )
    }
    pub fn scope_update_line_not_in(scope: &[u8], line: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            b"scope update",
            cat(&[b"line ", line, b" is not in the plan of ", scope]),
            cat(&[b"see it in ctx unit load ", unit]),
        )
    }
    pub fn outcome_needs_concluded(unit: &[u8], scope: &[u8]) -> RefusalText {
        rt(
            b"scope update",
            b"an outcome is set only when a scope is concluded".to_vec(),
            cat(&[
                b"conclude the scope (ctx unit scope conclude ",
                unit,
                b" ",
                scope,
                b" --outcome=\"...\")",
            ]),
        )
    }
    pub fn dropped_why_needs_dropped(unit: &[u8], scope: &[u8]) -> RefusalText {
        rt(
            b"scope update",
            b"a drop reason is set only when a scope is dropped".to_vec(),
            cat(&[
                b"drop the scope (ctx unit scope drop ",
                unit,
                b" ",
                scope,
                b" --why=\"...\")",
            ]),
        )
    }
    pub fn plan_add_no_line() -> RefusalText {
        rt(
            b"plan add",
            b"a line is required".to_vec(),
            b"say what is left (--line=\"...\")".to_vec(),
        )
    }
    pub fn plan_add_empty_line() -> RefusalText {
        rt(
            b"plan add",
            b"a line is empty".to_vec(),
            b"say what is left (--line=\"...\")".to_vec(),
        )
    }
    pub fn plan_tick_no_line() -> RefusalText {
        rt(
            b"plan tick",
            b"a line number is required".to_vec(),
            b"say which line (--line=<N>)".to_vec(),
        )
    }
    pub fn plan_tick_not_in(scope: &[u8], line: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            b"plan tick",
            cat(&[b"line ", line, b" is not in the plan of ", scope]),
            cat(&[b"see it in ctx unit load ", unit]),
        )
    }
    pub fn stamp_no_rhythm(act: &[u8], name: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[name, b" names no rhythm"]),
            b"see the rhythms (ctx rhythm list)".to_vec(),
        )
    }
    pub fn stamp_no_step(act: &[u8], name: &[u8], step: &[u8], gate: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[
                b"the stamp ",
                name,
                b" ",
                step,
                b" ",
                gate,
                b" names no step of rhythm ",
                name,
            ]),
            cat(&[b"see its gates (ctx rhythm show ", name, b")"]),
        )
    }
    pub fn stamp_malformed(act: &[u8], raw: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"the stamp ", raw, b" is malformed"]),
            b"give the rhythm name, step, and gate (--rhythm=\"<name> <N> <GATE>\")".to_vec(),
        )
    }
    pub fn declaration_unreadable(act: &[u8]) -> RefusalText {
        rt(
            act,
            b"a declaration the unit needs could not be read".to_vec(),
            b"check the declarations (ctx unit diagnose)".to_vec(),
        )
    }
    pub fn record_malformed(act: &[u8]) -> RefusalText {
        rt(
            act,
            b"a record could not be read".to_vec(),
            b"check the unit's records (ctx unit diagnose)".to_vec(),
        )
    }
    pub fn rhythm_write_no_rhythm(name: &[u8], detail: &[u8]) -> RefusalText {
        let why = if detail.is_empty() {
            b"the text is no rhythm".to_vec()
        } else {
            cat(&[b"the text is no rhythm, ", detail])
        };
        rt(
            b"rhythm write",
            why,
            cat(&[
                b"write @rhythm ",
                name,
                b" at column 0 with use when, activation, and numbered steps (stdin)",
            ]),
        )
    }
    pub fn rhythm_write_header_other(other: &[u8], name: &[u8]) -> RefusalText {
        rt(
            b"rhythm write",
            cat(&[b"the header names ", other, b", not ", name]),
            b"write one rhythm under its own name (stdin)".to_vec(),
        )
    }
    pub fn rhythm_write_bad_name(name: &[u8]) -> RefusalText {
        rt(
            b"rhythm write",
            cat(&[name, b" is not a rhythm name"]),
            b"a letter or digit, then letters, digits, underscore, or dash".to_vec(),
        )
    }
    pub fn rhythm_remove_no_copy(name: &[u8]) -> RefusalText {
        rt(
            b"rhythm remove",
            cat(&[name, b" names no workspace rhythm"]),
            cat(&[
                b"only the workspace's own copy is taken out of use (ctx rhythm list shows the copies), write one with ctx rhythm write ",
                name,
                b" < rhythm.txt, and ctx rhythm show ",
                name,
                b" reads any copy",
            ]),
        )
    }
    pub fn rhythm_unreadable(act: &[u8], name: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"the workspace rhythm ", name, b" is malformed"]),
            cat(&[
                b"write the workspace copy again to repair it (ctx rhythm write ",
                name,
                b" < rhythm.txt)",
            ]),
        )
    }

    // ---------------------------------------------------------------- answers

    /// The next-gate optional line of the unit begin answer.
    pub fn unit_begin_answer(
        unit: &[u8],
        objective: &[u8],
        part_of: Option<(&[u8], &[u8], &[u8])>,
        note: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"begun unit ", unit, b": ", objective]);
        out.push(b'\n');
        if let Some((addr, master, wait)) = part_of {
            let scope = addr
                .iter()
                .rposition(|&c| c == b'/')
                .map(|p| &addr[p + 1..])
                .unwrap_or(addr);
            out.extend_from_slice(&cat(&[
                b"  part of ",
                addr,
                b"; a wait now stands in ",
                master,
                b": ",
                wait,
                b" on unit ",
                unit,
                b", about ",
                scope,
            ]));
            out.push(b'\n');
        }
        if let Some(n) = note {
            out.extend_from_slice(&cat(&[b"  noted ", n, b", about no scope"]));
            out.push(b'\n');
        }
        out.extend_from_slice(&cat(&[
            b"next: begin a scope (ctx unit scope begin ",
            unit,
            b" <name> --objective=...)",
        ]));
        out.push(b'\n');
        gate_lines(&mut out, gate);
        out
    }

    pub fn unit_close_answer(
        unit: &[u8],
        outcome: &[u8],
        findings: &[Vec<u8>],
        handback: Option<(&[u8], &[u8], &[u8])>,
        gates: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let outcome_text: &[u8] = if outcome == crate::unit_records::NOT_SAID {
            b"not said"
        } else {
            outcome
        };
        let mut out = cat(&[b"closed unit ", unit, b": ", outcome_text]);
        out.push(b'\n');
        let names = if findings.is_empty() {
            b"none".to_vec()
        } else {
            join(findings)
        };
        out.extend_from_slice(&cat(&[b"  findings that stand: ", &names]));
        out.push(b'\n');
        if let Some((wait, master, scope)) = handback {
            out.extend_from_slice(&cat(&[
                b"  handed back: the outcome arrived on ",
                wait,
                b" in unit ",
                master,
                b", about ",
                scope,
                b", and closed it",
            ]));
            out.push(b'\n');
            out.extend_from_slice(&cat(&[b"  ", master, b" shows it as new at its next load"]));
            out.push(b'\n');
        }
        let gate_names = if gates.is_empty() {
            b"none".to_vec()
        } else {
            join(gates)
        };
        out.extend_from_slice(&cat(&[b"  close gates: ", &gate_names]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[
            b"next: nothing; a later turn on this unit starts with ctx unit reopen ",
            unit,
        ]));
        out.push(b'\n');
        gate_lines(&mut out, gate);
        out
    }

    pub fn unit_reopen_answer(
        unit: &[u8],
        wrong: bool,
        why: &[u8],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let word: &[u8] = if wrong { b"it was wrong" } else { b"changed" };
        let mut out = cat(&[b"reopened unit ", unit, b", ", word, b": ", why]);
        out.push(b'\n');
        out.extend_from_slice(b"  its close stays in its history\n");
        out.extend_from_slice(b"next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of the old no-reason `ctx unit reopen` alias: changed or wrong not said.
    pub fn unit_reopen_not_said_answer(unit: &[u8], gate: Option<&[u8]>) -> Vec<u8> {
        let mut out = cat(&[b"reopened unit ", unit, b": not said"]);
        out.push(b'\n');
        out.extend_from_slice(b"  its close stays in its history\n");
        out.extend_from_slice(b"next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen\n");
        gate_lines(&mut out, gate);
        out
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn update_answer(
        address: &[u8],
        part: &[u8],
        wrong: bool,
        why: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        turned_scope: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_impl(
            address,
            part,
            wrong,
            why,
            before,
            now,
            referrers,
            turned_scope,
            false,
            gate,
            None,
        )
    }

    /// The answer of a finding update: names the stored address and, when the spelling given
    /// differs, says which spelling was given on the second line.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn finding_update_answer(
        address: &[u8],
        part: &[u8],
        wrong: bool,
        why: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        turned_scope: Option<&[u8]>,
        gate: Option<&[u8]>,
        given: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_impl(
            address,
            part,
            wrong,
            why,
            before,
            now,
            referrers,
            turned_scope,
            false,
            gate,
            given,
        )
    }

    /// The answer of a scope update: like [`update_answer`], its first line marking `(filled in:
    /// the scope in hand)` when the scope operand was omitted.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn scope_update_answer(
        address: &[u8],
        part: &[u8],
        wrong: bool,
        why: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        turned_scope: Option<&[u8]>,
        filled: bool,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_impl(
            address,
            part,
            wrong,
            why,
            before,
            now,
            referrers,
            turned_scope,
            filled,
            gate,
            None,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    fn update_answer_impl(
        address: &[u8],
        part: &[u8],
        wrong: bool,
        why: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        turned_scope: Option<&[u8]>,
        filled: bool,
        gate: Option<&[u8]>,
        given: Option<&[u8]>,
    ) -> Vec<u8> {
        let word: &[u8] = if wrong { b"it was wrong" } else { b"changed" };
        let mut out = cat(&[b"updated ", address]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b", part ", part, b": ", word, b": ", why]));
        out.push(b'\n');
        if let Some(g) = given {
            out.extend_from_slice(&cat(&[b"  given as ", g]));
            out.push(b'\n');
        }
        if let Some(scope) = turned_scope {
            out.extend_from_slice(&cat(&[
                b"  ",
                scope,
                b" is in hand now (ctx turned to it: work landed in it)",
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(&cat(&[b"  before: ", before]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  now: ", now]));
        out.push(b'\n');
        out.extend_from_slice(b"  the trace keeps the whole piece as it stood\n");
        if !referrers.is_empty() {
            out.extend_from_slice(&cat(&[b"  what refers to it: ", &join(referrers)]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of an equal update: nothing landed, no trace, and the first line says
    /// `unchanged` rather than claiming a change.
    pub fn update_answer_unchanged(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        filled: bool,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_unchanged_impl(address, part, before, now, referrers, filled, gate, None)
    }

    /// The answer of an equal finding update: like [`update_answer_unchanged`], the given
    /// spelling on the second line when it differs from the stored name.
    pub fn finding_update_answer_unchanged(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        gate: Option<&[u8]>,
        given: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_unchanged_impl(address, part, before, now, referrers, false, gate, given)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    fn update_answer_unchanged_impl(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        filled: bool,
        gate: Option<&[u8]>,
        given: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"unchanged ", address]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b", part ", part, b": nothing changes"]));
        out.push(b'\n');
        if let Some(g) = given {
            out.extend_from_slice(&cat(&[b"  given as ", g]));
            out.push(b'\n');
        }
        out.extend_from_slice(&cat(&[b"  before: ", before]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  now: ", now]));
        out.push(b'\n');
        if !referrers.is_empty() {
            out.extend_from_slice(&cat(&[b"  what refers to it: ", &join(referrers)]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn scope_begin_answer(
        unit: &[u8],
        scope: &[u8],
        objective: &[u8],
        waiting: bool,
        part_of: &[u8],
        filled: Option<&[u8]>,
        turned_parent: Option<&[u8]>,
        criteria: Option<&[u8]>,
        plan_count: usize,
        chain: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let kind: &[u8] = if waiting {
            b", waiting (for later): "
        } else {
            b", in hand: "
        };
        let mut out = cat(&[b"begun scope ", scope, kind, objective]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  part of: ", part_of]));
        if let Some(f) = filled {
            out.extend_from_slice(&cat(&[b" (filled in: ", f, b")"]));
        }
        out.push(b'\n');
        if let Some(parent) = turned_parent {
            out.extend_from_slice(&cat(&[
                b"  ",
                parent,
                b" is in hand now (ctx turned to it: work landed in it)",
            ]));
            out.push(b'\n');
        }
        if let Some(c) = criteria {
            out.extend_from_slice(&cat(&[b"  criteria: ", c]));
            out.push(b'\n');
        }
        if plan_count > 0 {
            let word: &[u8] = if plan_count == 1 { b"line" } else { b"lines" };
            out.extend_from_slice(&cat(&[b"  plan: ", &num(plan_count as u64), b" ", word]));
            out.push(b'\n');
        }
        if let Some(ch) = chain {
            out.extend_from_slice(&cat(&[b"  chain: ", ch]));
            out.push(b'\n');
        }
        if waiting {
            out.extend_from_slice(&cat(&[
                b"next: carry on where you are; it comes in hand when an act names it, or by ctx unit scope turn-to ",
                unit,
                b" ",
                scope,
            ]));
        } else {
            out.extend_from_slice(b"next: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)");
        }
        out.push(b'\n');
        gate_lines(&mut out, gate);
        out
    }

    pub fn scope_turn_answer(
        scope: &[u8],
        objective: &[u8],
        chain: &[u8],
        also: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[scope, b" is in hand: ", objective]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  chain: ", chain]));
        out.push(b'\n');
        if !also.is_empty() {
            out.extend_from_slice(&cat(&[
                b"  also in hand: ",
                &join(also),
                b"; park one when you leave it for a while (ctx unit scope park)",
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: work in it\n");
        gate_lines(&mut out, gate);
        out
    }

    pub fn scope_park_answer(scope: &[u8], line: &[u8], gate: Option<&[u8]>) -> Vec<u8> {
        let mut out = cat(&[b"parked ", scope, b": it is waiting again, not finished"]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  its line will read: ", line]));
        out.push(b'\n');
        out.extend_from_slice(b"next: carry on in what is in hand\n");
        gate_lines(&mut out, gate);
        out
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn scope_conclude_answer(
        scope: &[u8],
        filled: bool,
        outcome: &[u8],
        met: Option<&[u8]>,
        notes: &[(Vec<u8>, Vec<u8>)],
        findings: &[Vec<u8>],
        unticked: &[Vec<u8>],
        digests: &[Vec<u8>],
        parent: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"concluded ", scope]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b": ", outcome]));
        out.push(b'\n');
        if let Some(m) = met {
            let shown: &[u8] = if m == crate::unit_records::NOT_SAID {
                b"not said"
            } else {
                m
            };
            out.extend_from_slice(&cat(&[b"  criteria shown met: ", shown]));
            out.push(b'\n');
        }
        if !notes.is_empty() {
            out.extend_from_slice(b"  notes that leave the front with it, lost to later agents unless carried in the outcome or a finding:\n");
            for (id, text) in notes {
                out.extend_from_slice(&cat(&[b"    ", id, b": ", text]));
                out.push(b'\n');
            }
        }
        if !findings.is_empty() {
            out.extend_from_slice(&cat(&[b"  findings settled in it: ", &join(findings)]));
            out.push(b'\n');
        }
        if !unticked.is_empty() {
            out.extend_from_slice(&cat(&[b"  plan lines not ticked: ", &join(unticked)]));
            out.push(b'\n');
        }
        if !digests.is_empty() {
            out.extend_from_slice(&cat(&[b"  digested by the outcome: ", &join(digests)]));
            out.push(b'\n');
        }
        if let Some(p) = parent {
            out.extend_from_slice(&cat(&[b"  the work goes on in ", p]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)\n");
        gate_lines(&mut out, gate);
        out
    }

    pub fn scope_drop_answer(
        scope: &[u8],
        filled: bool,
        why: &[u8],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let why_text: &[u8] = if why == crate::unit_records::NOT_SAID {
            b"not said"
        } else {
            why
        };
        let mut out = cat(&[b"dropped scope ", scope]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b": ", why_text]));
        out.push(b'\n');
        out.extend_from_slice(b"  its address still answers, dropped and why\n");
        out.extend_from_slice(b"next: carry on in what is in hand\n");
        gate_lines(&mut out, gate);
        out
    }

    pub fn scope_reopen_answer(
        scope: &[u8],
        filled: bool,
        wrong: bool,
        why: &[u8],
        kept_outcome: bool,
        notes: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let word: &[u8] = if wrong { b"it was wrong" } else { b"changed" };
        let mut out = cat(&[b"reopened ", scope]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b", ", word, b": ", why]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[
            b"  it is waiting; its ",
            if kept_outcome { b"outcome" } else { b"drop" },
            b" stays in its history",
        ]));
        out.push(b'\n');
        if !notes.is_empty() {
            out.extend_from_slice(&cat(&[b"  notes back in front with it: ", &join(notes)]));
            out.push(b'\n');
        }
        out.extend_from_slice(
            b"next: it comes in hand when work lands in it, or by ctx unit scope turn-to\n",
        );
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of the old no-reason `ctx unit task reopen` alias on a done scope: changed or
    /// wrong not said.
    pub fn scope_reopen_not_said_answer(
        scope: &[u8],
        filled: bool,
        kept_outcome: bool,
        notes: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"reopened ", scope]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(b": not said\n");
        out.extend_from_slice(&cat(&[
            b"  it is waiting; its ",
            if kept_outcome { b"outcome" } else { b"drop" },
            b" stays in its history",
        ]));
        out.push(b'\n');
        if !notes.is_empty() {
            out.extend_from_slice(&cat(&[b"  notes back in front with it: ", &join(notes)]));
            out.push(b'\n');
        }
        out.extend_from_slice(
            b"next: it comes in hand when work lands in it, or by ctx unit scope turn-to\n",
        );
        gate_lines(&mut out, gate);
        out
    }

    fn plan_lines_out(out: &mut Vec<u8>, lines: &[(bool, Vec<u8>)]) {
        for (i, (ticked, text)) in lines.iter().enumerate() {
            let mark: &[u8] = if *ticked { b"[x]" } else { b"[ ]" };
            out.extend_from_slice(&cat(&[
                b"  ",
                &num((i + 1) as u64),
                b". ",
                mark,
                b" ",
                text,
            ]));
            out.push(b'\n');
        }
    }

    pub fn plan_add_answer(
        unit: &[u8],
        scope: &[u8],
        filled: bool,
        added: usize,
        turned: bool,
        lines: &[(bool, Vec<u8>)],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"plan of ", scope]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        let word: &[u8] = if added == 1 {
            b"line added"
        } else {
            b"lines added"
        };
        out.extend_from_slice(&cat(&[b": ", &num(added as u64), b" ", word]));
        out.push(b'\n');
        if turned {
            out.extend_from_slice(&cat(&[
                b"  ",
                scope,
                b" is in hand now (ctx turned to it: work landed in it)",
            ]));
            out.push(b'\n');
        }
        plan_lines_out(&mut out, lines);
        out.extend_from_slice(&cat(&[
            b"next: tick a line when its step is done (ctx unit plan tick ",
            unit,
            b" --line=N)",
        ]));
        out.push(b'\n');
        gate_lines(&mut out, gate);
        out
    }

    pub fn plan_tick_answer(
        scope: &[u8],
        filled: bool,
        numbers: &[Vec<u8>],
        turned: bool,
        lines: &[(bool, Vec<u8>)],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"plan of ", scope]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b": ticked ", &join(numbers)]));
        out.push(b'\n');
        if turned {
            out.extend_from_slice(&cat(&[
                b"  ",
                scope,
                b" is in hand now (ctx turned to it: work landed in it)",
            ]));
            out.push(b'\n');
        }
        plan_lines_out(&mut out, lines);
        let next_line = lines.iter().find(|(t, _)| !*t);
        match next_line {
            Some((_, text)) => {
                out.extend_from_slice(&cat(&[b"next: the next line: ", text]));
                out.push(b'\n');
            }
            None => {
                out.extend_from_slice(b"next: every line is ticked; conclude when the criteria are met (ctx unit scope conclude)\n");
            }
        }
        gate_lines(&mut out, gate);
        out
    }

    pub fn plan_tick_already(scope: &[u8], numbers: &[Vec<u8>], many: bool) -> Vec<u8> {
        let mut out = if many {
            cat(&[
                b"lines ",
                &join(numbers),
                b" of ",
                scope,
                b" are ticked already; nothing changes",
            ])
        } else {
            cat(&[
                b"line ",
                &join(numbers),
                b" of ",
                scope,
                b" is ticked already; nothing changes",
            ])
        };
        out.push(b'\n');
        out
    }

    /// The answer of `ctx rhythm write`: the written workspace copy's version and step count,
    /// the return line when an out-of-use record came back in use, then the next command.
    pub fn rhythm_write_answer(
        name: &[u8],
        version: u64,
        steps: usize,
        back_in_use: bool,
    ) -> Vec<u8> {
        let mut out = cat(&[
            b"wrote rhythm ",
            name,
            b" (workspace), version ",
            &num(version),
            b": ",
            &num(steps as u64),
            b" steps\n",
        ]);
        if back_in_use {
            out.extend_from_slice(b"it is back in use\n");
        }
        out.extend_from_slice(&cat(&[
            b"next: ctx rhythm show ",
            name,
            b" reads it; stamp it on an act that writes into the unit (--rhythm=\"",
            name,
            b" <N> <GATE>\")\n",
        ]));
        out
    }

    /// The parenthesised repair hint a stale rhythm line carries when no copy is in effect.
    pub fn rhythm_write_parens(name: &[u8]) -> Vec<u8> {
        cat(&[b" (ctx rhythm write ", name, b")"])
    }

    /// The answer of `ctx rhythm remove`: the workspace copy taken out of use.
    pub fn rhythm_remove_answer(name: &[u8]) -> Vec<u8> {
        cat(&[
            b"took rhythm ",
            name,
            b" out of use; a copy under it, if one exists, shows again\nnext: carry on; ctx rhythm write ",
            name,
            b" brings it back\n",
        ])
    }

    /// The rc 0 answer of `ctx rhythm remove` on a workspace copy already out of use.
    pub fn rhythm_remove_unchanged(name: &[u8]) -> Vec<u8> {
        cat(&[
            b"rhythm ",
            name,
            b" is out of use already; nothing changes\n",
        ])
    }

    // ---------------------------------------------------------------- family three

    /// The family-three act labels.
    pub const ACT_NOTE_ADD: &[u8] = b"note add";
    pub const ACT_NOTE_LET_GO: &[u8] = b"note let-go";
    pub const ACT_NOTE_UPDATE: &[u8] = b"note update";
    pub const ACT_WAIT_ON: &[u8] = b"wait on";
    pub const ACT_WAIT_ARRIVED: &[u8] = b"wait arrived";
    pub const ACT_WAIT_LET_GO: &[u8] = b"wait let-go";
    pub const ACT_WAIT_UPDATE: &[u8] = b"wait update";
    pub const ACT_FINDING_SETTLE: &[u8] = b"finding settle";
    pub const ACT_FINDING_REPLACE: &[u8] = b"finding replace";
    pub const ACT_FINDING_WITHDRAW: &[u8] = b"finding withdraw";
    pub const ACT_FINDING_UPDATE: &[u8] = b"finding update";

    /// `refused: note add: what was said or seen is required (--what="...")`.
    pub fn note_add_no_what() -> RefusalText {
        rt(
            ACT_NOTE_ADD,
            b"what was said or seen is required (--what=\"...\")".to_vec(),
            Vec::new(),
        )
    }
    /// `refused: <act>: <value> names nothing in unit <unit>; a scope address is unit#<unit>/scope/<slug>, or none (--about=none), with ctx unit load <unit> listing the scopes that exist`.
    pub fn about_missing(act: &[u8], value: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[value, b" names nothing in unit ", unit]),
            cat(&[
                b"a scope address is unit#",
                unit,
                b"/scope/<slug>, or none (--about=none), with ctx unit load ",
                unit,
                b" listing the scopes that exist",
            ]),
        )
    }
    pub fn note_add_puts_right_missing(value: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_NOTE_ADD,
            cat(&[value, b" names nothing"]),
            note_address_next(unit),
        )
    }
    pub fn note_let_go_reason() -> RefusalText {
        rt(
            ACT_NOTE_LET_GO,
            b"reason is required".to_vec(),
            b"say why (--why=\"...\")".to_vec(),
        )
    }
    pub fn note_let_go_missing(value: &[u8]) -> RefusalText {
        rt(
            ACT_NOTE_LET_GO,
            cat(&[value, b" names nothing"]),
            b"check the address".to_vec(),
        )
    }
    pub fn note_update_shape(problem: Vec<u8>) -> RefusalText {
        rt(
            ACT_NOTE_UPDATE,
            problem,
            b"give --part=about with --set and --changed or --wrong".to_vec(),
        )
    }
    pub fn note_update_no_part() -> RefusalText {
        note_update_shape(b"a part is required".to_vec())
    }
    pub fn note_update_unknown_part(part: &[u8]) -> RefusalText {
        note_update_shape(cat(&[b"unknown part ", part]))
    }
    pub fn note_update_one_form() -> RefusalText {
        note_update_shape(b"give one form".to_vec())
    }
    /// The note update refusal of `about` under `--add` or `--replace`: it takes `--set` alone.
    pub fn note_update_set_only() -> RefusalText {
        note_update_shape(b"about takes --set alone".to_vec())
    }
    pub fn note_update_empty_value() -> RefusalText {
        note_update_shape(b"a form value is empty".to_vec())
    }
    pub fn note_update_reason() -> RefusalText {
        note_update_shape(b"say whether it changed or was wrong, with why".to_vec())
    }
    pub fn note_update_missing(note: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_NOTE_UPDATE,
            cat(&[note, b" names nothing in unit ", unit]),
            cat(&[b"check the note (ctx unit load ", unit, b")"]),
        )
    }
    pub fn note_text_never(note: &[u8]) -> RefusalText {
        rt(
            ACT_NOTE_UPDATE,
            b"a note's text never changes".to_vec(),
            cat(&[
                b"put a new note right in its place (ctx unit note add --puts-right=",
                note,
                b")",
            ]),
        )
    }
    pub fn wait_on_no_on() -> RefusalText {
        rt(
            ACT_WAIT_ON,
            b"whom it waits on is required".to_vec(),
            b"name the person or human (--on=human|<name>)".to_vec(),
        )
    }
    pub fn wait_on_no_for() -> RefusalText {
        rt(
            ACT_WAIT_ON,
            b"what is awaited is required".to_vec(),
            b"say what for (--for=\"...\")".to_vec(),
        )
    }
    pub fn wait_on_no_about() -> RefusalText {
        rt(
            ACT_WAIT_ON,
            b"what it is about is required".to_vec(),
            b"name one scope, several, or none (--about=<scope>|none)".to_vec(),
        )
    }
    pub fn wait_on_lane_missing(lane: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_WAIT_ON,
            cat(&[b"lane ", lane, b" names nothing in unit ", unit]),
            cat(&[b"check the lane (ctx unit load ", unit, b")"]),
        )
    }
    pub fn wait_arrived_no_what() -> RefusalText {
        rt(
            ACT_WAIT_ARRIVED,
            b"say what came (--what=\"...\") or settle the finding it rules in the same command (ctx unit finding settle)"
                .to_vec(),
            Vec::new(),
        )
    }
    pub fn wait_arrived_empty_what() -> RefusalText {
        rt(
            ACT_WAIT_ARRIVED,
            b"what came is empty".to_vec(),
            b"say what came (--what=\"...\")".to_vec(),
        )
    }
    pub fn wait_missing(act: &[u8], wait: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[wait, b" names nothing in unit ", unit]),
            cat(&[b"check the wait (ctx unit load ", unit, b")"]),
        )
    }
    pub fn wait_not_open(act: &[u8], wait: &[u8], unit: &[u8]) -> RefusalText {
        let next = if act == ACT_WAIT_ARRIVED {
            cat(&[
                b"nothing to arrive on, read it at unit#",
                unit,
                b"/wait/",
                wait,
                b" (ctx unit load ",
                unit,
                b" lists the open waits), and to await something new open one with ctx unit wait on ",
                unit,
                b" --on=human|<name> --for=\"<what>\" --about=<scope>|none (a closed wait never reopens)",
            ])
        } else {
            NEXT_NOTHING_TO_LET_GO.to_vec()
        };
        rt(
            act,
            cat(&[wait, b" is not an open wait of unit ", unit]),
            next,
        )
    }
    pub fn wait_let_go_reason() -> RefusalText {
        rt(
            ACT_WAIT_LET_GO,
            b"reason is required".to_vec(),
            b"say why (--why=\"...\")".to_vec(),
        )
    }
    pub fn finding_no_statement(act: &[u8]) -> RefusalText {
        rt(
            act,
            b"statement is required".to_vec(),
            b"say what is true (--statement=\"...\")".to_vec(),
        )
    }
    pub fn finding_needs_reason(act: &[u8]) -> RefusalText {
        rt(
            act,
            b"a finding needs its reason or the notes that carry it".to_vec(),
            b"give one (--reason=\"...\" or --digests=...)".to_vec(),
        )
    }
    pub fn finding_exists(act: &[u8], name: &[u8], unit: &[u8], next: Vec<u8>) -> RefusalText {
        rt(act, cat(&[name, b" already exists in unit ", unit]), next)
    }
    pub fn finding_bad_name(act: &[u8], name: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[name, b" is not a finding name"]),
            b"give a name with at least one letter or digit".to_vec(),
        )
    }
    pub fn finding_check_name(unit: &[u8]) -> Vec<u8> {
        cat(&[b"check the name (ctx unit load ", unit, b")"])
    }
    pub fn finding_names_nothing(
        act: &[u8],
        name: &[u8],
        unit: &[u8],
        next: Vec<u8>,
    ) -> RefusalText {
        rt(act, cat(&[name, b" names nothing in unit ", unit]), next)
    }
    pub fn finding_digests_missing(act: &[u8], digest: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[digest, b" names nothing in unit ", unit]),
            b"check it or drop it (--digests)".to_vec(),
        )
    }
    pub fn finding_in_missing(act: &[u8], scope: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[scope, b" names nothing in unit ", unit]),
            cat(&[&scope_address_next(unit), b" (or drop --in)"]),
        )
    }
    pub fn finding_never_changes(part: &[u8], address: &[u8], by_act: &[u8]) -> RefusalText {
        rt(
            ACT_FINDING_UPDATE,
            cat(&[
                part,
                b" of ",
                address,
                b" changes only by its own acts (",
                by_act,
                b")",
            ]),
            b"use that act".to_vec(),
        )
    }
    pub fn finding_replace_no_replaces() -> RefusalText {
        rt(
            ACT_FINDING_REPLACE,
            b"replaces is required".to_vec(),
            b"name the finding or findings it replaces (--replaces=<NAME>[,<NAME>...])".to_vec(),
        )
    }
    pub fn finding_replace_missing_name(name: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_FINDING_REPLACE,
            cat(&[name, b" names nothing in unit ", unit]),
            b"check the name or drop it (--replaces)".to_vec(),
        )
    }
    pub fn finding_withdraw_reason() -> RefusalText {
        rt(
            ACT_FINDING_WITHDRAW,
            b"reason is required".to_vec(),
            b"say why (--why=\"...\")".to_vec(),
        )
    }
    pub fn finding_already_withdrawn(name: &[u8]) -> RefusalText {
        rt(
            ACT_FINDING_WITHDRAW,
            cat(&[name, b" is already withdrawn"]),
            b"nothing to withdraw".to_vec(),
        )
    }
    pub fn finding_not_standing(name: &[u8]) -> RefusalText {
        rt(
            ACT_FINDING_WITHDRAW,
            cat(&[name, b" is not a standing finding"]),
            b"nothing to withdraw".to_vec(),
        )
    }

    fn scope_labels(scopes: &[Vec<u8>]) -> Vec<u8> {
        if scopes.is_empty() {
            b"no scope".to_vec()
        } else {
            join(scopes)
        }
    }

    fn scope_leave_line(scopes: &[Vec<u8>]) -> Vec<u8> {
        if scopes.is_empty() {
            b"  about no scope it stays in front until a finding digests it or you let it go"
                .to_vec()
        } else if scopes.len() == 1 {
            cat(&[b"  it leaves the front when ", &scopes[0], b" concludes"])
        } else {
            cat(&[
                b"  it leaves the front when the last of ",
                &scope_labels(scopes),
                b" concludes",
            ])
        }
    }

    /// The answer of `ctx unit note add`.
    pub fn note_add_answer(
        id: &[u8],
        scopes: &[Vec<u8>],
        waiting_scopes: &[Vec<u8>],
        puts_right: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"noted ", id, b", about ", &scope_labels(scopes)]);
        out.push(b'\n');
        out.extend_from_slice(&scope_leave_line(scopes));
        out.push(b'\n');
        for scope in waiting_scopes {
            out.extend_from_slice(&cat(&[
                b"  counted on the line of ",
                scope,
                b", waiting; it shows in full once the scope is in hand",
            ]));
            out.push(b'\n');
        }
        if let Some(old) = puts_right {
            out.extend_from_slice(&cat(&[
                b"  it puts right ",
                old,
                b", which leaves the front marked put right",
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit note let-go`.
    pub fn note_let_go_answer(
        old_entry: bool,
        label: &[u8],
        why: &[u8],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = if old_entry {
            cat(&[b"let go old entry ", label, b": ", why])
        } else {
            cat(&[b"let go ", label, b": ", why])
        };
        out.push(b'\n');
        out.extend_from_slice(b"  it leaves the front; its address still answers\n");
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit note update`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn note_update_answer(
        address: &[u8],
        note_id: &[u8],
        about: &[Vec<u8>],
        wrong: bool,
        why: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let word: &[u8] = if wrong { b"it was wrong" } else { b"changed" };
        let mut out = cat(&[b"updated ", address, b", part about: ", word, b": ", why]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  before: ", before]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  now: ", now]));
        out.push(b'\n');
        out.extend_from_slice(b"  the trace keeps the whole piece as it stood\n");
        if !referrers.is_empty() {
            out.extend_from_slice(&cat(&[b"  what refers to it: ", &join(referrers)]));
            out.push(b'\n');
        }
        if about.is_empty() {
            out.extend_from_slice(&cat(&[
                b"  note ",
                note_id,
                b" is now about no scope; it stays in front until a finding digests it or you let it go",
            ]));
        } else {
            out.extend_from_slice(&cat(&[
                b"  note ",
                note_id,
                b" is now about ",
                &scope_labels(about),
                b";",
            ]));
            let tail = scope_leave_line(about);
            let tail = tail.strip_prefix(b"  ").unwrap_or(&tail);
            out.push(b' ');
            out.extend_from_slice(tail);
        }
        out.push(b'\n');
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit wait on`.
    pub fn wait_on_answer(
        unit: &[u8],
        id: &[u8],
        on: &[u8],
        for_what: &[u8],
        scopes: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"waiting ", id, b" on ", on, b", for ", for_what]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  about ", &scope_labels(scopes)]));
        out.push(b'\n');
        if scopes.is_empty() {
            out.extend_from_slice(b"  it blocks only the unit's close\n");
        } else {
            out.extend_from_slice(&cat(&[
                b"  it blocks concluding ",
                &scope_labels(scopes),
                b" until it arrives or is let go",
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(&cat(&[
            b"next: when it comes, ctx unit wait arrived ",
            unit,
            b" ",
            id,
            b" --what=... (or with the finding it rules, in the same command)\n",
        ]));
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit wait arrived`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn wait_arrived_answer(
        id: &[u8],
        on: &[u8],
        what: Option<&[u8]>,
        finding_name: Option<&[u8]>,
        finding_defaulted: bool,
        closed: &[Vec<u8>],
        read_at: &[u8],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let head: Vec<u8> = match (finding_name, what) {
            (Some(name), None) if finding_defaulted => {
                cat(&[b"the ruling, read at the finding ", name])
            }
            (_, Some(w)) => w.to_vec(),
            _ => b"the ruling".to_vec(),
        };
        let mut out = cat(&[b"arrived on ", id, b" (on ", on, b"): ", &head]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[
            b"  closed for every scope it was about: ",
            &scope_labels(closed),
        ]));
        out.push(b'\n');
        let head_carries_read_at = finding_name.is_some() && finding_defaulted && what.is_none();
        if !head_carries_read_at {
            out.extend_from_slice(&cat(&[b"  read at ", read_at]));
            out.push(b'\n');
        }
        if finding_name.is_some() {
            out.extend_from_slice(b"next: carry on\n");
        } else {
            out.extend_from_slice(b"next: if what came rules something, settle it; if it changes what is left, edit the plan\n");
        }
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit wait let-go`.
    pub fn wait_let_go_answer(
        id: &[u8],
        on: &[u8],
        why: &[u8],
        closed: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"let go ", id, b" (on ", on, b"): ", why]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[
            b"  closed for every scope it was about: ",
            &scope_labels(closed),
        ]));
        out.push(b'\n');
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    fn settled_line(scope: Option<&[u8]>, filled: bool) -> Vec<u8> {
        match scope {
            Some(s) if filled => cat(&[b"  settled in ", s, b" (filled in: the scope in hand)"]),
            Some(s) => cat(&[b"  settled in ", s]),
            None => b"  settled in no scope, at the unit".to_vec(),
        }
    }

    /// The answer of `ctx unit finding settle`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn finding_settle_answer(
        name: &[u8],
        statement: &[u8],
        given: Option<&[u8]>,
        settled_scope: Option<&[u8]>,
        filled: bool,
        turned: bool,
        reason: Option<&[u8]>,
        ruled_out: Option<&[u8]>,
        digests: Option<&[Vec<u8>]>,
        also: &[(Vec<u8>, Vec<u8>)],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"settled ", name, b": ", statement]);
        out.push(b'\n');
        if let Some(g) = given {
            out.extend_from_slice(&cat(&[b"  given as ", g]));
            out.push(b'\n');
        }
        out.extend_from_slice(&settled_line(settled_scope, filled));
        out.push(b'\n');
        if let (Some(scope), true) = (settled_scope, turned) {
            out.extend_from_slice(&cat(&[
                b"  ",
                scope,
                b" is in hand now (ctx turned to it: work landed in it)",
            ]));
            out.push(b'\n');
        }
        if let Some(r) = reason {
            out.extend_from_slice(&cat(&[b"  why: ", r]));
            out.push(b'\n');
        }
        if let Some(r) = ruled_out {
            out.extend_from_slice(&cat(&[b"  ruled out: ", r]));
            out.push(b'\n');
        }
        if let Some(items) = digests {
            out.extend_from_slice(&cat(&[b"  digests, which leave the front: ", &join(items)]));
            out.push(b'\n');
        }
        if let (Some(scope), false) = (settled_scope, also.is_empty()) {
            out.extend_from_slice(&cat(&[
                b"  there are also these, live notes about ",
                scope,
                b"; they stay unless you judge they are carried:",
            ]));
            out.push(b'\n');
            for (id, text) in also {
                out.extend_from_slice(&cat(&[b"    ", id, b": ", text]));
                out.push(b'\n');
            }
        }
        out.extend_from_slice(b"next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit finding replace`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn finding_replace_answer(
        name: &[u8],
        replaced: &[Vec<u8>],
        statement: &[u8],
        given: Option<&[u8]>,
        settled_scope: Option<&[u8]>,
        filled: bool,
        turned: bool,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[
            b"settled ",
            name,
            b", replacing ",
            &join(replaced),
            b": ",
            statement,
        ]);
        out.push(b'\n');
        if let Some(g) = given {
            out.extend_from_slice(&cat(&[b"  given as ", g]));
            out.push(b'\n');
        }
        out.extend_from_slice(&settled_line(settled_scope, filled));
        out.push(b'\n');
        if let (Some(scope), true) = (settled_scope, turned) {
            out.extend_from_slice(&cat(&[
                b"  ",
                scope,
                b" is in hand now (ctx turned to it: work landed in it)",
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(
            b"  the replaced ones are reachable at their addresses and no longer loaded\n",
        );
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of `ctx unit finding withdraw`.
    pub fn finding_withdraw_answer(
        name: &[u8],
        why: &[u8],
        come_back: &[Vec<u8>],
        given: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let why_text: &[u8] = if why == crate::unit_records::NOT_SAID {
            b"not said"
        } else {
            why
        };
        let mut out = cat(&[b"withdrew ", name, b": ", why_text]);
        out.push(b'\n');
        if let Some(g) = given {
            out.extend_from_slice(&cat(&[b"  given as ", g]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"  its address still answers, withdrawn and why\n");
        if !come_back.is_empty() {
            out.extend_from_slice(&cat(&[
                b"  what it digested comes back in front: ",
                &join(come_back),
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The answer of an old finding update alias: the reason slot reads `not said`.
    pub fn update_answer_not_said(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_not_said_impl(address, part, before, now, referrers, false, gate, None)
    }

    /// The answer of an old finding update alias in another spelling: like
    /// [`update_answer_not_said`], the given spelling on the second line when it differs.
    pub fn finding_update_answer_not_said(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        gate: Option<&[u8]>,
        given: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_not_said_impl(address, part, before, now, referrers, false, gate, given)
    }

    /// The answer of a scope update alias: filled marker for an omitted scope operand.
    pub fn scope_update_answer_not_said(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        filled: bool,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        update_answer_not_said_impl(address, part, before, now, referrers, filled, gate, None)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    fn update_answer_not_said_impl(
        address: &[u8],
        part: &[u8],
        before: &[u8],
        now: &[u8],
        referrers: &[Vec<u8>],
        filled: bool,
        gate: Option<&[u8]>,
        given: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"updated ", address]);
        if filled {
            out.extend_from_slice(b" (filled in: the scope in hand)");
        }
        out.extend_from_slice(&cat(&[b", part ", part, b": not said"]));
        out.push(b'\n');
        if let Some(g) = given {
            out.extend_from_slice(&cat(&[b"  given as ", g]));
            out.push(b'\n');
        }
        out.extend_from_slice(&cat(&[b"  before: ", before]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  now: ", now]));
        out.push(b'\n');
        out.extend_from_slice(b"  the trace keeps the whole piece as it stood\n");
        if !referrers.is_empty() {
            out.extend_from_slice(&cat(&[b"  what refers to it: ", &join(referrers)]));
            out.push(b'\n');
        }
        out.extend_from_slice(b"next: carry on\n");
        gate_lines(&mut out, gate);
        out
    }

    /// The `left` value of a note put right by another.
    pub fn put_right_left(id: &[u8]) -> Vec<u8> {
        cat(&[b"put right by ", id])
    }
    /// The `left` value of a note or old entry let go.
    pub fn let_go_left(why: &[u8]) -> Vec<u8> {
        cat(&[b"let go: ", why])
    }
    /// The `left` value of a note or old entry digested by a finding.
    pub fn digested_by_finding(name: &[u8]) -> Vec<u8> {
        cat(&[b"digested by finding ", name])
    }
    /// The already-out-of-front suffix of a digest display item.
    pub fn already_out(left: &[u8]) -> Vec<u8> {
        cat(&[b" (already out of the front: ", left, b")"])
    }
    /// The already-out-of-front suffix naming the scope a note left with.
    pub fn already_out_left_with(scope: &[u8]) -> Vec<u8> {
        cat(&[b" (already out of the front: left with ", scope, b")"])
    }
    /// The comma-space joined labels of a list.
    pub fn join_labels(items: &[Vec<u8>]) -> Vec<u8> {
        join(items)
    }
    /// The suffix of a digest display item naming its about.
    pub fn about_suffix() -> &'static [u8] {
        b", about "
    }
    /// The next command hint after side-by-side scopes.
    pub const NEXT_SAY_WHERE_SETTLED: &[u8] = b"say where it was settled (--in=<scope>)";
    /// The next hint for an existing finding on settle.
    pub const NEXT_SETTLE_EXISTS: &[u8] =
        b"replace it (ctx unit finding replace) or pick another name";
    /// The next hint for an existing finding on replace.
    pub const NEXT_PICK_ANOTHER: &[u8] = b"pick another name";
    /// The next hint for a wait already closed on let-go.
    pub const NEXT_NOTHING_TO_LET_GO: &[u8] = b"nothing to let go";
    /// The next hint for a missing --read-at.
    pub const NEXT_READ_AT: &[u8] = b"check the address or drop the flag (--read-at)";
    /// The next hint for a missing --set address.
    pub const NEXT_SET_DROP_IT: &[u8] = b"check the address or drop it (--set)";
    /// The act a finding part that changes only by its own acts names.
    pub fn finding_never_act(part: &[u8]) -> Vec<u8> {
        match part {
            b"said_by" => b"ctx unit finding settle".to_vec(),
            b"status" => b"ctx unit finding settle, replace, or withdraw".to_vec(),
            _ => b"ctx unit finding replace".to_vec(),
        }
    }
    /// The no-scope label of answers.
    pub fn no_scope_label() -> Vec<u8> {
        b"no scope".to_vec()
    }
    /// The plain left word when no reason is stored.
    pub fn left_label() -> Vec<u8> {
        b"left".to_vec()
    }

    /// The joined-command tail line of two acts that landed as one write.
    pub fn two_acts_landed() -> Vec<u8> {
        acts_landed(2)
    }

    /// The joined-command tail line of `n` acts that landed as one write.
    pub fn acts_landed(n: usize) -> Vec<u8> {
        let mut out = n.to_string().into_bytes();
        out.extend_from_slice(b" acts landed as one write\n");
        out
    }

    // ---------------------------------------------------------------- family four: the lane

    /// The family-four act labels.
    pub const ACT_LANE_DELEGATE: &[u8] = b"lane delegate";
    pub const ACT_LANE_RECORD: &[u8] = b"lane record";
    pub const ACT_LANE_REPORT: &[u8] = b"lane report";

    /// The display word for a lane handed from the unit.
    pub fn lane_unit_display() -> &'static [u8] {
        b"the unit"
    }
    /// The filled-in note when the scope in hand was taken.
    pub const LANE_FILLED_SCOPE: &[u8] = b"the scope in hand";
    /// The filled-in note when the old alias filled the unit over two side-by-side scopes.
    pub const FILLED_SIDE_BY_SIDE: &[u8] = b"the unit, since two scopes were in hand side by side";
    /// The next hint after two side-by-side scopes on delegate.
    pub const LANE_PART_OF_NEXT: &[u8] = b"name the scope it is part of (--part-of=<scope>)";
    /// The next hint for a missing --task reference.
    pub const NEXT_TASK: &[u8] = b"check the address or drop the flag (--task)";
    /// The next hint for a missing --decision reference.
    pub const NEXT_DECISION: &[u8] = b"check the address or drop the flag (--decision)";
    /// The fixed report section every new lane brief names.
    pub const LANE_FIXED_REPORT_NAME: &[u8] = b"LEFT_ON_DISK";
    /// The fixed report section line every new lane brief carries.
    pub const LANE_FIXED_REPORT_SECTION: &[u8] =
        b"LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed";
    /// The report text's fixed word for the wait arrival on a lane report landing.
    pub fn lane_report_what(lane: &[u8], sections: &[Vec<u8>]) -> Vec<u8> {
        cat(&[b"the report of lane ", lane, b" (", &join(sections), b")"])
    }
    /// The lane brief's fixed boundary line, composed for this lane.
    pub fn lane_boundary(unit: &[u8], lane: &[u8]) -> Vec<u8> {
        cat(&[
            b"never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/",
            unit,
            b"/",
            lane,
            b"/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach; every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned; the record only through ctx: your record writes are your lane journal (ctx unit lane record ",
            unit,
            b" ",
            lane,
            b") and your report (ctx unit lane report ",
            unit,
            b" ",
            lane,
            b"), plus only what the write scope adds; a decision within this brief is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it",
        ])
    }
    /// The lane brief's fixed boot block, composed for this lane.
    pub fn lane_boot(unit: &[u8], lane: &[u8]) -> Vec<u8> {
        cat(&[
            b"read only, before any work: the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); your lane's load (ctx unit load ",
            unit,
            b" --lane=",
            lane,
            b"); your brief (unit#",
            unit,
            b"/lane/",
            lane,
            b"/brief); every REF the brief names, and each scope step whole (ctx unit get <path>, the path everything after unit# in the address); your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside --what; an unresolved REF is a brief defect: stop and report it",
        ])
    }
    /// The lane brief's fixed journal block, composed for this lane.
    pub fn lane_journal(unit: &[u8], lane: &[u8]) -> Vec<u8> {
        cat(&[
            b"ctx unit lane record ",
            unit,
            b" ",
            lane,
            b" --what=\"...\" [--slug=<slug>] [--thread=\"<what it awaits>\"] [--ref=<address>]... at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each --what carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread",
        ])
    }
    /// The lane brief's fixed report block, composed for this lane.
    pub fn lane_report(unit: &[u8], lane: &[u8]) -> Vec<u8> {
        cat(&[
            b"ctx unit lane report ",
            unit,
            b" ",
            lane,
            b" on standard input, the whole report; a self-sufficient report opens each section at column 0 as <NAME> :: with its text on that line or its body indented two spaces below, and gives every section the brief names; one fixed section is ",
            LANE_FIXED_REPORT_SECTION,
            b"; a section answers at unit#",
            unit,
            b"/lane/",
            lane,
            b"/report/<NAME> (ctx unit get unit#",
            unit,
            b"/lane/",
            lane,
            b"/report/<NAME>); the report and the journal land whatever the outcome; return a short summary only",
        ])
    }
    /// The three-line dispatch prompt delegate prints after its answer.
    pub fn lane_prompt(unit: &[u8], lane: &[u8]) -> Vec<u8> {
        cat(&[
            b"You are a dispatched subagent working lane ",
            lane,
            b" of unit ",
            unit,
            b". Your full brief is the lane's brief: read it first and follow it exactly: ctx unit load ",
            unit,
            b" --lane=",
            lane,
            b" (brief: unit#",
            unit,
            b"/lane/",
            lane,
            b"/brief)\nHard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/",
            unit,
            b"/",
            lane,
            b"/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the brief's write scope adds.\nReturn a short summary only; the report carries the substance.\n",
        ])
    }

    /// The refusal of a delegate missing a required brief flag, naming its purpose.
    pub fn lane_delegate_missing(flag: &[u8], purpose: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[b"--", flag, b" is required"]),
            cat(&[b"give ", purpose]),
        )
    }
    /// The purpose today's lane create help gives each required flag.
    pub fn lane_flag_purpose(flag: &[u8]) -> &'static [u8] {
        match flag {
            b"goal" => b"the deliverable or decision the lane feeds, and where it stops",
            b"branch" => b"the checkout or worktree and its branch, at a commit",
            b"writes" => b"read only, or the roots it edits and how it commits",
            b"scope" => b"a step or question with its exit condition",
            _ => b"a section the report owes: its name and what it carries",
        }
    }
    /// `refused: lane delegate: --<flag> given twice; <next>`.
    pub fn lane_flag_twice(flag: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[b"--", flag, b" given twice"]),
            b"give each flag once".to_vec(),
        )
    }
    /// `refused: lane delegate: --<flag> holds more than one line; <next>`.
    pub fn lane_flag_one_line(flag: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[b"--", flag, b" holds more than one line"]),
            b"give one line of valid UTF-8".to_vec(),
        )
    }
    /// `refused: <act>: --<flag> holds more than one line; <next>`.
    pub fn lane_value_one_line(act: &[u8], flag: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"--", flag, b" holds more than one line"]),
            b"give one line of valid UTF-8".to_vec(),
        )
    }
    /// `refused: <act>: --<flag> is not valid UTF-8; <next>`.
    pub fn lane_value_not_utf8(act: &[u8], flag: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"--", flag, b" is not valid UTF-8"]),
            b"give one line of valid UTF-8".to_vec(),
        )
    }
    /// A delegate report section given as a name alone.
    pub fn lane_delegate_name_alone(name: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[
                b"report section '",
                name,
                b"' is a name alone: a --report value is the section's name, ' :: ', and what it carries",
            ]),
            cat(&[b"write '", name, b" :: what it carries' (--report)"]),
        )
    }
    /// A delegate report section whose name is not addressable.
    pub fn lane_delegate_bad_name(name: &[u8], fix: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[
                b"report section '",
                name,
                b"' is not an addressable name: a letter or digit, then letters, digits, underscore, dash",
            ]),
            cat(&[b"write '", fix, b" :: what it carries' (--report)"]),
        )
    }
    /// A lane that already exists without --replace.
    pub fn lane_delegate_exists(lane: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[b"lane ", lane, b" already exists in unit ", unit]),
            b"pick another name or replace an unstarted lane (--replace)".to_vec(),
        )
    }
    /// `--replace` on a started lane.
    pub fn lane_delegate_started(lane: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[b"lane ", lane, b" is started"]),
            b"--replace moves only an unstarted lane, a started lane takes a new lane".to_vec(),
        )
    }
    /// `--replace` on a lane that names nothing.
    pub fn lane_delegate_replace_missing(lane: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[b"lane ", lane, b" names nothing in unit ", unit]),
            cat(&[b"check the lane (ctx unit load ", unit, b")"]),
        )
    }
    /// A named scope the delegate's `--part-of` no longer finds.
    pub fn lane_delegate_part_of_missing(value: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            cat(&[value, b" names nothing"]),
            with_or_tail(
                scope_address_next(unit),
                b"check the scope or drop the flag (--part-of)",
            ),
        )
    }
    /// `--replace` naming a different handed-from scope than the lane's birth one.
    pub fn lane_delegate_handed_never() -> RefusalText {
        rt(
            ACT_LANE_DELEGATE,
            b"handed from never changes after birth".to_vec(),
            b"--replace rewrites the brief only".to_vec(),
        )
    }

    /// A lane that names nothing in its unit, for record or report.
    pub fn lane_missing(act: &[u8], lane: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[b"lane ", lane, b" names nothing in unit ", unit]),
            cat(&[b"check the lane (ctx unit load ", unit, b")"]),
        )
    }
    /// `refused: lane record: what was done or seen is required (--what="...")`.
    pub fn lane_record_no_what() -> RefusalText {
        rt(
            ACT_LANE_RECORD,
            b"what was done or seen is required (--what=\"...\")".to_vec(),
            Vec::new(),
        )
    }
    /// A malformed journal entry slug.
    pub fn lane_record_bad_slug(slug: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_RECORD,
            cat(&[b"malformed journal entry slug '", slug, b"'"]),
            b"a slug is a letter or digit, then letters, digits, underscore, dash".to_vec(),
        )
    }
    /// A journal entry slug already held in the lane's journal.
    pub fn lane_record_slug_exists(slug: &[u8], lane: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_RECORD,
            cat(&[b"journal entry ", slug, b" already exists in lane ", lane]),
            b"pick another slug".to_vec(),
        )
    }
    /// `refused: lane report: the report is empty; write it whole on stdin with ctx unit lane report <unit> <lane> < report.txt, one nonempty NAME :: section for each section the brief names (ctx unit get unit#<unit>/lane/<lane>/brief lists them)`.
    pub fn lane_report_empty(unit: &[u8], lane: &[u8]) -> RefusalText {
        rt(
            ACT_LANE_REPORT,
            b"the report is empty".to_vec(),
            cat(&[
                b"write it whole on stdin with ctx unit lane report ",
                unit,
                b" ",
                lane,
                b" < report.txt, one nonempty NAME :: section for each section the brief names (ctx unit get unit#",
                unit,
                b"/lane/",
                lane,
                b"/brief lists them)",
            ]),
        )
    }
    /// A report lacking brief-named sections, listing each in the brief's order.
    pub fn lane_report_lacks(
        missing: &[Vec<u8>],
        brief_sections: &[Vec<u8>],
        unit: &[u8],
        lane: &[u8],
    ) -> RefusalText {
        rt(
            ACT_LANE_REPORT,
            cat(&[b"the report lacks sections ", &join(missing)]),
            cat(&[
                b"a lane's report carries the sections its brief names (",
                &join(brief_sections),
                b"); write it (ctx unit lane report ",
                unit,
                b" ",
                lane,
                b")",
            ]),
        )
    }
    /// The answer of `ctx unit lane delegate`, followed by the dispatch prompt.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pinned answer words and options"
    )]
    pub fn lane_delegate_answer(
        unit: &[u8],
        lane: &[u8],
        handed: &[u8],
        filled: Option<&[u8]>,
        goal: &[u8],
        sections: &[Vec<u8>],
        wait: Option<&[u8]>,
        gate: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = cat(&[b"delegated lane ", lane, b", part of ", handed]);
        if let Some(f) = filled {
            out.extend_from_slice(&cat(&[b" (filled in: ", f, b")"]));
        }
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  brief: ", goal]));
        out.push(b'\n');
        out.extend_from_slice(&cat(&[b"  its report has the sections: ", &join(sections)]));
        out.push(b'\n');
        if let Some(w) = wait {
            out.extend_from_slice(&cat(&[
                b"  a wait now stands: ",
                w,
                b" on lane ",
                lane,
                b", about ",
                handed,
            ]));
            out.push(b'\n');
        }
        out.extend_from_slice(&cat(&[
            b"next: the child loads its lane (ctx unit load ",
            unit,
            b" --lane=",
            lane,
            b")",
        ]));
        out.push(b'\n');
        gate_lines(&mut out, gate);
        out.push(b'\n');
        out.extend_from_slice(&lane_prompt(unit, lane));
        out
    }

    /// The answer of `ctx unit lane record`.
    pub fn lane_record_answer(unit: &[u8], lane: &[u8], slug: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"recorded lane ", lane, b" journal entry ", slug]);
        out.push(b'\n');
        out.extend_from_slice(&cat(&[
            b"  journal address: unit#",
            unit,
            b"/lane/",
            lane,
            b"/journal/",
            slug,
        ]));
        out.push(b'\n');
        out.extend_from_slice(b"next: carry on\n");
        out
    }

    /// What a lane report answer's middle line says after a standing report was already there.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ReportAfter {
        None,
        Replaced,
        Unchanged,
    }

    /// The answer of `ctx unit lane report`.
    pub fn lane_report_answer(
        unit: &[u8],
        lane: &[u8],
        sections: &[Vec<u8>],
        bytes: usize,
        arrived: Option<&[u8]>,
        after: ReportAfter,
        about: &[u8],
    ) -> Vec<u8> {
        let mut out = cat(&[
            b"wrote the report of lane ",
            lane,
            b": ",
            &join(sections),
            b" (",
            bytes.to_string().as_bytes(),
            b" bytes)",
        ]);
        out.push(b'\n');
        if let Some(w) = arrived {
            out.extend_from_slice(&cat(&[
                b"  arrived on the parent's wait ",
                w,
                b" on lane ",
                lane,
                b": read at unit#",
                unit,
                b"/lane/",
                lane,
                b"/report",
            ]));
            out.push(b'\n');
            out.extend_from_slice(
                b"  shown as new at the parent's load until the parent acts there\n",
            );
        } else {
            match after {
                ReportAfter::Replaced => out.extend_from_slice(
                    b"  replaced the earlier report, with a trace; the wait is not reopened\n",
                ),
                ReportAfter::Unchanged => {
                    out.extend_from_slice(b"  the report is unchanged; no trace is written\n")
                }
                ReportAfter::None => {}
            }
        }
        out.extend_from_slice(&cat(&[
            b"next: the parent reads the report (ctx unit get unit#",
            unit,
            b"/lane/",
            lane,
            b"/report); to send the lane out again, open a new wait (ctx unit wait on ",
            unit,
            b" --on=lane --for=\"...\" --about=",
            about,
            b" --child=",
            lane,
            b")",
        ]));
        out.push(b'\n');
        out
    }
}

/// The record load's words: its refusals, the section headers and lines, the lane load's lines,
/// the old-entry footer, and the rhythm line label. Every byte the load prints lives here.
pub mod load_text {
    use super::unit_text::{said_plain, RefusalText};
    use crate::text::q_join;

    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in parts {
            out.extend_from_slice(p);
        }
        out
    }

    fn num(n: u64) -> Vec<u8> {
        n.to_string().into_bytes()
    }

    fn join(items: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(b", ");
            }
            out.extend_from_slice(it);
        }
        out
    }

    fn rt(why: Vec<u8>, next: Vec<u8>) -> RefusalText {
        RefusalText {
            act: ACT_LOAD.to_vec(),
            why,
            next,
        }
    }

    /// The load's act label in its refusals.
    pub const ACT_LOAD: &[u8] = b"load";

    /// `refused: load: unit <unit> names nothing; check the name (ctx unit list)`.
    pub fn load_unit_missing(unit: &[u8]) -> RefusalText {
        rt(
            cat(&[b"unit ", unit, b" names nothing"]),
            b"check the name (ctx unit list)".to_vec(),
        )
    }

    /// `refused: load: lane <lane> names nothing in unit <unit>`.
    pub fn load_lane_missing(lane: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            cat(&[b"lane ", lane, b" names nothing in unit ", unit]),
            Vec::new(),
        )
    }

    /// `refused: load: page <N> is not a page of unit <unit>; read from 1 (ctx unit load <unit> 1)`.
    pub fn load_bad_page(page: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            cat(&[b"page ", page, b" is not a page of unit ", unit]),
            cat(&[b"read from 1 (ctx unit load ", unit, b" 1)"]),
        )
    }

    /// The unit line of the load.
    pub fn unit_head(unit: &[u8], objective: &[u8]) -> Vec<u8> {
        cat(&[b"unit ", unit, b": ", objective])
    }

    /// The status line under the unit line.
    pub fn unit_status(status: &[u8], part_of: &[u8]) -> Vec<u8> {
        cat(&[b"  status: ", status, b"; part of: ", part_of])
    }

    /// The next line naming the scope chain.
    pub fn next_line(chain: &[u8]) -> Vec<u8> {
        cat(&[b"next: ", chain])
    }

    /// The next line when the stored scopes hold a ring: it ends at the ring and names the
    /// command that breaks it.
    pub fn next_ring(unit: &[u8], scope: &[u8], chain: &[u8]) -> Vec<u8> {
        cat(&[
            b"next: ring: ",
            chain,
            b"; break it with ctx unit scope update ",
            unit,
            b" ",
            scope,
            b" --part=part_of --set=none",
        ])
    }

    /// The next line when no scope is in hand.
    pub fn next_none() -> Vec<u8> {
        b"next: no open scope".to_vec()
    }

    /// The section header of what arrived on waits.
    pub fn sec_new_from_outside() -> Vec<u8> {
        b"NEW FROM OUTSIDE (shown until you act there)".to_vec()
    }

    /// The heading of a referenced parent unit's compact part.
    pub fn sec_part_of(master: &[u8], scope: &[u8]) -> Vec<u8> {
        cat(&[b"PART OF ", master, b" ", scope])
    }

    /// The heading of one referenced unit's compact part: it is referenced and read only.
    pub fn sec_ref_unit(unit: &[u8]) -> Vec<u8> {
        cat(&[b"REFERENCED ", unit, b" (read only)"])
    }

    /// The record load's WRITE SCOPE line naming the referenced units or none.
    pub fn write_scope_record(unit: &[u8], repos: &[u8], refs: &[Vec<u8>]) -> Vec<u8> {
        let mut out = cat(&[
            b"WRITE SCOPE: unit ",
            unit,
            b" + repos: [",
            repos,
            b"]; referenced units: ",
        ]);
        if refs.is_empty() {
            out.extend_from_slice(b"none");
        } else {
            let names = join(refs);
            out.extend_from_slice(&names);
            out.extend_from_slice(b" (READ-ONLY)");
        }
        out.push(b'\n');
        out
    }

    /// The legend line that ends the record load's map block, naming the viewed unit's prefix
    /// that `~/` stands for, with the blank line after the block.
    pub fn legend_line(unit: &[u8]) -> Vec<u8> {
        cat(&[
            b"legend: ~/ stands for unit#",
            unit,
            b"/ (ctx unit get prints the full address)\n\n",
        ])
    }

    /// The compressed text view's rule: every `unit#<unit>/` of the viewed unit prints as `~/`;
    /// another unit's address and file#, store#, docs# addresses stay full, and a literal `~/`
    /// in the text prints unchanged.
    pub fn shorten_own_addresses(unit: &[u8], text: &[u8]) -> Vec<u8> {
        if unit.is_empty() {
            return text.to_vec();
        }
        let mut needle = b"unit#".to_vec();
        needle.extend_from_slice(unit);
        needle.push(b'/');
        let mut out: Vec<u8> = Vec::with_capacity(text.len());
        let mut rest = text;
        while let Some(pos) = rest
            .windows(needle.len())
            .position(|w| w == needle.as_slice())
        {
            if let Some(before) = rest.get(..pos) {
                out.extend_from_slice(before);
            }
            out.extend_from_slice(b"~/");
            rest = rest.get(pos + needle.len()..).unwrap_or_default();
        }
        out.extend_from_slice(rest);
        out
    }

    /// The load's refs line of a finding or an in-hand scope: four spaces, the references joined
    /// by comma space, as ctx unit get prints them.
    pub fn refs_line(items: &[Vec<u8>]) -> Vec<u8> {
        cat(&[b"    refs: ", &join(items)])
    }

    /// The load's one short mark of a finding that carries details: four spaces and the words;
    /// the load never prints the details text, and a get prints the details whole.
    pub fn finding_details_mark() -> Vec<u8> {
        b"    details: present".to_vec()
    }

    /// The mark a referenced unit's ride appends to a standing finding's first line when the
    /// finding carries details; the ride never prints the details text.
    pub fn finding_details_ride_mark() -> Vec<u8> {
        b"; details: present".to_vec()
    }

    /// The opening heading of one named unit in the kept refs form.
    pub fn ref_unit_head(unit: &[u8]) -> Vec<u8> {
        cat(&[b"# === REF UNIT: ", unit, b" (READ-ONLY) ==="])
    }

    /// `ERROR: no such unit: <unit>`: the kept refs form's line for an absent named unit.
    pub fn refs_no_such_unit(unit: &[u8]) -> Vec<u8> {
        cat(&[b"ERROR: no such unit: ", unit])
    }

    /// The notice lines under one named unit in the kept refs form.
    pub fn ref_unit_notice() -> Vec<Vec<u8>> {
        vec![
            b"# NOTICE: Read-only reference context. Do not edit, resolve, or append entries here."
                .to_vec(),
            b"# All new tasks, active events, and state changes belong exclusively to the active unit."
                .to_vec(),
        ]
    }

    /// The section header of the scopes in hand.
    pub fn sec_in_hand() -> Vec<u8> {
        b"IN HAND".to_vec()
    }

    /// The section header of the waiting scopes.
    pub fn sec_waiting() -> Vec<u8> {
        b"WAITING (one line each)".to_vec()
    }

    /// The section header of the open waits.
    pub fn sec_open_waits() -> Vec<u8> {
        b"OPEN WAITS".to_vec()
    }

    /// The section header of the notes about no scope.
    pub fn sec_about_no_scope() -> Vec<u8> {
        b"ABOUT NO SCOPE".to_vec()
    }

    /// The section header of the findings.
    pub fn sec_findings() -> Vec<u8> {
        b"FINDINGS".to_vec()
    }

    /// The section header of the concluded or dropped scopes.
    pub fn sec_concluded() -> Vec<u8> {
        b"CONCLUDED OR DROPPED (one line each)".to_vec()
    }

    /// The section header of the old entries.
    pub fn sec_old_entries() -> Vec<u8> {
        b"FROM BEFORE THE CHANGE (old entries, shown apart; they leave when digested or let go)"
            .to_vec()
    }

    /// The line under an empty FINDINGS section.
    pub fn none_line() -> Vec<u8> {
        b"  none".to_vec()
    }

    /// The parent label of a scope whose part_of is the unit.
    pub fn part_unit() -> Vec<u8> {
        b"the unit".to_vec()
    }

    /// The parent label of a scope whose part_of is nothing.
    pub fn part_nothing() -> Vec<u8> {
        b"nothing".to_vec()
    }

    /// The about label of a wait or note about no scope.
    pub fn about_no_scope() -> Vec<u8> {
        b"no scope".to_vec()
    }

    /// The settled-in value of a finding settled at the unit.
    pub fn settled_no_scope() -> Vec<u8> {
        b"no scope".to_vec()
    }

    /// One scope line with its name, parent label, and text.
    pub fn scope_head(name: &[u8], part_of: &[u8], text: &[u8]) -> Vec<u8> {
        cat(&[b"  ", name, b" (part of ", part_of, b"): ", text])
    }

    /// The waiting scope's text after its name and parent: its objective, then `; next: <line>`
    /// when a plan line stands unticked, then `; 1 note` or `; N notes` when notes in front are
    /// about it.
    pub fn waiting_line_text(objective: &[u8], next: Option<&[u8]>, notes: u64) -> Vec<u8> {
        let mut out = objective.to_vec();
        if let Some(n) = next {
            out.extend_from_slice(b"; next: ");
            out.extend_from_slice(n);
        }
        if notes > 0 {
            out.extend_from_slice(b"; ");
            out.extend_from_slice(&num(notes));
            out.extend_from_slice(if notes == 1 { b" note" } else { b" notes" });
        }
        out
    }

    /// The criteria line of a scope in hand.
    pub fn criteria_line(criteria: &[u8]) -> Vec<u8> {
        cat(&[b"    criteria: ", criteria])
    }

    /// The description line of a scope in hand.
    pub fn description_line(description: &[u8]) -> Vec<u8> {
        cat(&[b"    description: ", description])
    }

    /// The details line of a scope in hand.
    pub fn details_line(details: &[u8]) -> Vec<u8> {
        cat(&[b"    details: ", details])
    }

    /// The plan header of a scope in hand.
    pub fn plan_header() -> Vec<u8> {
        b"    plan:".to_vec()
    }

    /// One numbered plan line with its tick.
    pub fn plan_item(number: u64, ticked: bool, text: &[u8]) -> Vec<u8> {
        let mark: &[u8] = if ticked { b"[x] " } else { b"[ ] " };
        cat(&[b"      ", &num(number), b". ", mark, text])
    }

    /// A live note about a scope in hand.
    pub fn note_line(id: &[u8], text: &[u8]) -> Vec<u8> {
        cat(&[b"    note ", id, b": ", text])
    }

    /// A live note about no scope.
    pub fn no_scope_note_line(id: &[u8], text: &[u8]) -> Vec<u8> {
        cat(&[b"  note ", id, b": ", text])
    }

    /// An open wait about one scope listed under that scope.
    pub fn wait_about_line(id: &[u8], on: &[u8], for_what: &[u8]) -> Vec<u8> {
        cat(&[b"    wait ", id, b" on ", on, b", for ", for_what])
    }

    /// An open wait in the OPEN WAITS section, its on-phrase `on human` or `on lane <lane>`.
    pub fn open_wait_line(id: &[u8], on_phrase: &[u8], for_what: &[u8], about: &[u8]) -> Vec<u8> {
        cat(&[
            b"  ",
            id,
            b" ",
            on_phrase,
            b", for ",
            for_what,
            b" (about ",
            about,
            b")",
        ])
    }

    /// The handback kind word.
    pub fn kind_handback() -> Vec<u8> {
        b"handback".to_vec()
    }

    /// The lane return kind word.
    pub fn kind_lane_return() -> Vec<u8> {
        b"lane return".to_vec()
    }

    /// The plain arrival kind word.
    pub fn kind_arrival() -> Vec<u8> {
        b"arrival".to_vec()
    }

    /// The on phrase of a wait on a named person.
    pub fn on_named(on: &[u8]) -> Vec<u8> {
        cat(&[b"on ", on])
    }

    /// The on phrase of a wait whose child is a unit.
    pub fn on_unit(name: &[u8]) -> Vec<u8> {
        cat(&[b"on unit ", name])
    }

    /// The on phrase of a wait whose child is a lane.
    pub fn on_lane(name: &[u8]) -> Vec<u8> {
        cat(&[b"on lane ", name])
    }

    /// One arrival line under NEW FROM OUTSIDE.
    pub fn arrival_line(
        about: &[u8],
        kind: &[u8],
        wait_id: &[u8],
        on_phrase: &[u8],
        time: &[u8],
        what: &[u8],
    ) -> Vec<u8> {
        cat(&[
            b"  ", about, b": ", kind, b" on ", wait_id, b" (", on_phrase, b"), ", time, b": ",
            what,
        ])
    }

    /// The read-at line under an arrival line.
    pub fn arrival_read_at(address: &[u8]) -> Vec<u8> {
        cat(&[b"    read at ", address])
    }

    /// One scope line of a referenced parent unit.
    pub fn part_of_scope_line(address: &[u8], objective: &[u8]) -> Vec<u8> {
        cat(&[b"  ", address, b": ", objective])
    }

    /// One finding line of a referenced parent unit.
    pub fn part_of_finding_line(address: &[u8], statement: &[u8]) -> Vec<u8> {
        cat(&[b"  ", address, b": ", statement])
    }

    /// A concluded scope one line.
    pub fn concluded_line(name: &[u8], outcome: &[u8]) -> Vec<u8> {
        cat(&[b"  [concluded] ", name, b": ", outcome])
    }

    /// A dropped scope one line.
    pub fn dropped_line(name: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[b"  [dropped] ", name, b": ", said_plain(why)])
    }

    /// The first line of a finding in the FINDINGS section.
    pub fn finding_head(name: &[u8], statement: &[u8]) -> Vec<u8> {
        cat(&[b"  ", name, b": ", statement])
    }

    /// The standing finding status line.
    pub fn finding_status_stands() -> Vec<u8> {
        b"    status: stands".to_vec()
    }

    /// The withdrawn finding status line with its why.
    pub fn finding_status_withdrawn(why: &[u8]) -> Vec<u8> {
        cat(&[b"    status: withdrawn: ", said_plain(why)])
    }

    /// The replaced finding status line with its successor.
    pub fn finding_status_replaced(successor: &[u8]) -> Vec<u8> {
        cat(&[b"    status: replaced: ", successor])
    }

    /// The finding reason line.
    pub fn finding_why_line(reason: &[u8]) -> Vec<u8> {
        cat(&[b"    why: ", said_plain(reason)])
    }

    /// The finding ruled-out line.
    pub fn finding_ruled_out_line(ruled_out: &[u8]) -> Vec<u8> {
        cat(&[b"    ruled out: ", ruled_out])
    }

    /// The finding settled-in line.
    pub fn finding_settled_in_line(settled_in: &[u8]) -> Vec<u8> {
        cat(&[b"    settled in: ", settled_in])
    }

    /// The finding said-by line.
    pub fn finding_said_by_line(said_by: &[u8]) -> Vec<u8> {
        cat(&[b"    said by: ", said_by])
    }

    /// One old entry line with its group.
    pub fn old_entry_grouped(slug: &[u8], group: &[u8], what: &[u8]) -> Vec<u8> {
        cat(&[b"  ", slug, b" [", group, b"]: ", what])
    }

    /// One old entry line without a group.
    pub fn old_entry_plain(slug: &[u8], what: &[u8]) -> Vec<u8> {
        cat(&[b"  ", slug, b": ", what])
    }

    /// The old-entry footer naming the count and the first address.
    pub fn old_entry_footer(count: u64, first: &[u8]) -> Vec<u8> {
        cat(&[
            b"  read one of the ",
            &num(count),
            b" old entries whole: ctx unit get ",
            first,
        ])
    }

    /// The rhythm line of the load.
    pub fn rhythm_line(current: &[u8]) -> Vec<u8> {
        cat(&[b"rhythm: ", current])
    }

    /// The first line of a lane load.
    pub fn lane_head(lane: &[u8], unit: &[u8], goal: &[u8]) -> Vec<u8> {
        cat(&[b"lane ", lane, b" of unit ", unit, b": ", goal])
    }

    /// The report-sections line under a lane load's first line.
    pub fn lane_report_sections(sections: &[u8]) -> Vec<u8> {
        cat(&[b"  report sections: ", sections])
    }

    /// The handed-from heading of a lane load.
    pub fn lane_handed_from(scope: &[u8], objective: &[u8]) -> Vec<u8> {
        cat(&[b"HANDED FROM ", scope, b": ", objective])
    }

    /// The criteria line under a lane load's handed-from scope.
    pub fn lane_criteria(criteria: &[u8]) -> Vec<u8> {
        cat(&[b"  criteria: ", criteria])
    }

    /// The JSON string of a list of byte strings.
    pub fn json_string_list(items: &[Vec<u8>]) -> Vec<u8> {
        let quoted: Vec<Vec<u8>> = items.iter().map(|i| crate::text::jstr(i)).collect();
        q_join(&[b"[", &quoted.join(&b','), b"]"])
    }

    /// The comma-joined labels of a list.
    pub fn joined(items: &[Vec<u8>]) -> Vec<u8> {
        join(items)
    }
}

/// The reads family's text home: get, history, refers, events, search, and check refusals and
/// answer lines. The core composes no sentence outside this module.
pub mod reads_text {
    use super::unit_text::{said_plain, RefusalText};
    use crate::store_text::StoreViolation;
    use crate::text::{jstr, q_join};

    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in parts {
            out.extend_from_slice(p);
        }
        out
    }

    fn num(n: u64) -> Vec<u8> {
        n.to_string().into_bytes()
    }

    fn join(items: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(b", ");
            }
            out.extend_from_slice(it);
        }
        out
    }

    fn rt(act: &[u8], why: Vec<u8>, next: Vec<u8>) -> RefusalText {
        RefusalText {
            act: act.to_vec(),
            why,
            next,
        }
    }

    pub const LBL_SAID_BY: &[u8] = b"said by";
    pub const LBL_RULED_OUT: &[u8] = b"ruled out";
    pub const LBL_SETTLED_IN: &[u8] = b"settled in";
    pub const LBL_HANDED_FROM: &[u8] = b"handed from";
    pub const PLAN_LINE_PREFIX: &[u8] = b"plan line ";
    pub const LEFT_LET_GO_PREFIX: &[u8] = b"let go: ";
    pub const LEFT_UNIT: &[u8] = b"left with the unit";
    pub const LEFT_WITH_PREFIX: &[u8] = b"left with ";
    pub const REPLACED_BY_PREFIX: &[u8] = b"replaced by ";
    pub const DIGESTED_BY_FINDING_PREFIX: &[u8] = b"digested by finding ";
    pub const LET_GO: &[u8] = b"let go";

    pub const ACT_GET: &[u8] = b"get";
    pub const ACT_HISTORY: &[u8] = b"history";
    pub const ACT_REFERS: &[u8] = b"refers";
    pub const ACT_EVENTS: &[u8] = b"events";
    pub const ACT_SEARCH: &[u8] = b"search";
    pub const ACT_CHECK: &[u8] = b"check";

    /// `refused: get: <address> names nothing; <next>`, naming the address form and the
    /// listing command by the kind of address read, and `check the address` for other kinds.
    pub fn get_names_nothing(address: &[u8]) -> RefusalText {
        let kind = super::address_kind(address);
        rt(
            ACT_GET,
            cat(&[address, b" names nothing"]),
            super::unit_text::get_names_nothing_next(&kind),
        )
    }

    /// `refused: <act>: lane report <address> is not written yet; write it (ctx unit lane report <unit> <lane>)`.
    pub fn lane_report_not_written(
        act: &[u8],
        address: &[u8],
        unit: &[u8],
        lane: &[u8],
    ) -> RefusalText {
        rt(
            act,
            cat(&[b"lane report ", address, b" is not written yet"]),
            cat(&[b"write it (ctx unit lane report ", unit, b" ", lane, b")"]),
        )
    }

    /// `<address>: no journal entries yet`.
    pub fn lane_journal_empty(address: &[u8]) -> Vec<u8> {
        cat(&[address, b": no journal entries yet"])
    }

    /// `refused: <act>: an old document stands at '<key>' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)`.
    pub fn old_document_stands(act: &[u8], key: &[u8]) -> RefusalText {
        rt(
            act,
            cat(&[
                b"an old document stands at '",
                key,
                b"' beside the records; run ctx migrate to remove it",
            ]),
            b"check the unit's records (ctx unit diagnose)".to_vec(),
        )
    }

    /// `refused: history: <address> names nothing; <next>`, naming the unit address form and
    /// ctx unit list for a bare unit name, and `check the address` for other kinds.
    pub fn history_names_nothing(address: &[u8]) -> RefusalText {
        let next = match super::address_kind(address) {
            super::AddressKind::Unit { name } => super::unit_text::unit_address_next(&name),
            _ => b"check the address".to_vec(),
        };
        rt(ACT_HISTORY, cat(&[address, b" names nothing"]), next)
    }

    /// `refused: history: <address> belongs to <owner>; history reads unit records and store records only; check the address`.
    pub fn history_other_owner(address: &[u8], owner: &[u8]) -> RefusalText {
        rt(
            ACT_HISTORY,
            cat(&[
                address,
                b" belongs to ",
                owner,
                b"; history reads unit records and store records only",
            ]),
            b"check the address".to_vec(),
        )
    }

    /// `refused: refers: <address> names nothing; check the address`.
    pub fn refers_names_nothing(address: &[u8]) -> RefusalText {
        rt(
            ACT_REFERS,
            cat(&[address, b" names nothing"]),
            b"check the address".to_vec(),
        )
    }

    /// `refused: refers: nothing refers to <address>; check the address or read it whole (ctx unit get <address>)`.
    pub fn refers_nothing_refers(address: &[u8]) -> RefusalText {
        rt(
            ACT_REFERS,
            cat(&[b"nothing refers to ", address]),
            cat(&[
                b"check the address or read it whole (ctx unit get ",
                address,
                b")",
            ]),
        )
    }

    /// `refused: refers: nothing refers to <address>; closed units were left out (add --all); check the address or read it whole (ctx unit get <address>)`.
    pub fn refers_nothing_refers_closed(address: &[u8]) -> RefusalText {
        rt(
            ACT_REFERS,
            cat(&[
                b"nothing refers to ",
                address,
                b"; closed units were left out (add --all)",
            ]),
            cat(&[
                b"check the address or read it whole (ctx unit get ",
                address,
                b")",
            ]),
        )
    }

    /// `refused: events: unit <unit> names nothing; check the name (ctx unit list)`.
    pub fn events_unit_missing(unit: &[u8]) -> RefusalText {
        rt(
            ACT_EVENTS,
            cat(&[b"unit ", unit, b" names nothing"]),
            b"check the name (ctx unit list)".to_vec(),
        )
    }

    /// `refused: search: the query is empty; give a query ("<query>")`.
    pub fn search_query_empty() -> RefusalText {
        rt(
            ACT_SEARCH,
            b"the query is empty".to_vec(),
            b"give a query (\"<query>\")".to_vec(),
        )
    }

    /// `refused: search: --all and --unit name two scopes; give one`.
    pub fn search_all_and_unit() -> RefusalText {
        rt(
            ACT_SEARCH,
            b"--all and --unit name two scopes".to_vec(),
            b"give one".to_vec(),
        )
    }

    /// `refused: search: <problem>; read the shared search syntax in ctx unit help search`.
    pub fn search_problem(problem: Vec<u8>) -> RefusalText {
        rt(
            ACT_SEARCH,
            problem,
            b"read the shared search syntax in ctx unit help search".to_vec(),
        )
    }

    /// The unknown flag problem text `unknown flag --<name>`.
    pub fn search_unknown_flag(name: &[u8]) -> Vec<u8> {
        cat(&[b"unknown flag --", name])
    }

    /// The retired flag problem text `--entity is retired; use --type=<type>`.
    pub fn search_entity_retired() -> Vec<u8> {
        b"--entity is retired; use --type=<type> (ctx unit search \"<query>\" --type=<type>)"
            .to_vec()
    }

    /// The bare value form problem `--<name> takes a value`.
    pub fn search_bare_value(name: &[u8]) -> Vec<u8> {
        cat(&[b"--", name, b" takes a value"])
    }

    /// The retired positional unit problem `search takes one query; name the unit with --unit=<unit>`.
    pub fn search_retired_unit() -> Vec<u8> {
        b"search takes one query; name the unit with --unit=<unit>".to_vec()
    }

    /// The malformed limit problem `--limit takes a positive whole number: '<value>'`.
    pub fn search_bad_limit(value: &[u8]) -> Vec<u8> {
        cat(&[b"--limit takes a positive whole number: '", value, b"'"])
    }

    /// `refused: search: <mode> is not a mode; the one mode is exact`.
    pub fn search_not_a_mode(mode: &[u8]) -> RefusalText {
        rt(
            ACT_SEARCH,
            cat(&[mode, b" is not a mode; the one mode is exact"]),
            Vec::new(),
        )
    }

    /// `refused: search: unit <unit> names nothing; check the name (ctx unit list)`.
    pub fn search_unit_missing(unit: &[u8]) -> RefusalText {
        rt(
            ACT_SEARCH,
            cat(&[b"unit ", unit, b" names nothing"]),
            b"check the name (ctx unit list)".to_vec(),
        )
    }

    /// `refused: search: unknown type '<type>'; the types are task, scope, note, wait, finding, entry, lane, journal, all`.
    pub fn search_unknown_type(ty: &[u8]) -> RefusalText {
        rt(
            ACT_SEARCH,
            cat(&[b"unknown type '", ty, b"'"]),
            b"the types are task, scope, note, wait, finding, entry, lane, journal, all".to_vec(),
        )
    }

    /// `refused: check: unit <unit> names nothing; check the name (ctx unit list)`.
    pub fn check_unit_missing(unit: &[u8]) -> RefusalText {
        rt(
            ACT_CHECK,
            cat(&[b"unit ", unit, b" names nothing"]),
            b"check the name (ctx unit list)".to_vec(),
        )
    }

    /// `refused: check: <container> is not a declared container; see the declarations (ctx unit check <unit>)`.
    pub fn check_container_not_declared(container: &[u8], unit: &[u8]) -> RefusalText {
        rt(
            ACT_CHECK,
            cat(&[container, b" is not a declared container"]),
            cat(&[b"see the declarations (ctx unit check ", unit, b")"]),
        )
    }

    /// `refused: check: <address>: <rule> (see the declaration of <container>)`.
    pub fn check_break(address: &[u8], rule: &[u8], container: &[u8]) -> RefusalText {
        rt(
            ACT_CHECK,
            cat(&[
                address,
                b": ",
                rule,
                b" (see the declaration of ",
                container,
                b")",
            ]),
            Vec::new(),
        )
    }

    /// The check's rule phrase for a stored ring on a part.
    pub fn check_ring_rule(part: &[u8], chain: &[u8]) -> Vec<u8> {
        cat(&[part, b" forms a ring: ", chain])
    }

    /// The check's rule phrase for a unit's `ref_units` naming itself.
    pub fn check_ref_units_ring_rule(unit: &[u8]) -> Vec<u8> {
        cat(&[b"ref_units forms a ring: ", unit, b" names itself"])
    }

    /// One declaration conformance violation as the check's rule phrase.
    pub fn violation_phrase(v: &StoreViolation) -> Vec<u8> {
        match v {
            StoreViolation::RequiredAbsent { field } => cat(&[field, b" is required"]),
            StoreViolation::LineForBlock { field } => {
                cat(&[field, b" is a line; the declaration says a block"])
            }
            StoreViolation::BlockForLine { field } => {
                cat(&[field, b" is a block; the declaration says a line"])
            }
            StoreViolation::Count { field, count } => cat(&[
                field,
                b" holds ",
                &num(*count as u64),
                b" values; the declaration says one",
            ]),
            StoreViolation::NotInSet { field, set, .. } => cat(&[field, b" is not one of ", set]),
            StoreViolation::Leftover { field } => cat(&[field, b" is not declared"]),
        }
    }

    /// The check's clean answer line.
    pub fn check_clean(unit: &[u8], count: u64) -> Vec<u8> {
        let mut out = cat(&[
            b"checked unit ",
            unit,
            b" against the declarations: ",
            &num(count),
            b" records, every one as declared",
        ]);
        out.push(b'\n');
        out
    }

    /// The check's break count header line.
    pub fn check_breaks_head(unit: &[u8], count: u64) -> Vec<u8> {
        let mut out = cat(&[
            b"unit ",
            unit,
            b": ",
            &num(count),
            b" records break their declarations",
        ]);
        out.push(b'\n');
        out
    }

    /// One check break line in the refused form, as `check_break` renders it, its newline
    /// included.
    pub fn check_break_line(address: &[u8], rule: &[u8], container: &[u8]) -> Vec<u8> {
        let t = check_break(address, rule, container);
        let mut out = cat(&[b"refused: ", &t.act, b": ", &t.why]);
        out.push(b'\n');
        out
    }

    /// A get view header line `<address>: <summary>`.
    pub fn get_header(address: &[u8], summary: &[u8]) -> Vec<u8> {
        let mut out = cat(&[address, b": ", summary]);
        out.push(b'\n');
        out
    }

    /// A get view field line `  <label>: <value>`.
    pub fn push_field(out: &mut Vec<u8>, label: &[u8], value: &[u8]) {
        out.extend_from_slice(&cat(&[b"  ", label, b": ", value]));
        out.push(b'\n');
    }

    /// A get view block field heading `  <label>:`.
    pub fn push_block_head(out: &mut Vec<u8>, label: &[u8]) {
        out.extend_from_slice(&cat(&[b"  ", label, b":"]));
        out.push(b'\n');
    }

    /// A get view block body line `    <line>`.
    pub fn push_block_line(out: &mut Vec<u8>, line: &[u8]) {
        out.extend_from_slice(&cat(&[b"    ", line]));
        out.push(b'\n');
    }

    /// A get view nested line `  <line>`.
    pub fn push_indented(out: &mut Vec<u8>, line: &[u8]) {
        out.extend_from_slice(&cat(&[b"  ", line]));
        out.push(b'\n');
    }

    /// The display label of a stored field name.
    pub fn field_label(name: &[u8]) -> &'static [u8] {
        match name {
            b"reason" => b"why",
            b"said_by" => b"said by",
            b"ruled_out" => b"ruled out",
            b"settled_in" => b"settled in",
            b"dropped_why" => b"dropped why",
            b"withdrawn_why" => b"withdrawn why",
            b"left_why" => b"left why",
            b"part_of" => b"part of",
            b"read_at" => b"read at",
            b"puts_right" => b"puts right",
            b"handed_from" => b"handed from",
            b"ref_units" => b"ref units",
            b"rhythm_stamp" => b"rhythm stamp",
            b"ref" => b"refs",
            _ => b"field",
        }
    }

    /// The display label of a stored field name as owned bytes for the fallback.
    pub fn field_label_owned(name: &[u8]) -> Vec<u8> {
        match name {
            b"reason" => b"why".to_vec(),
            b"said_by" => b"said by".to_vec(),
            b"ruled_out" => b"ruled out".to_vec(),
            b"settled_in" => b"settled in".to_vec(),
            b"dropped_why" => b"dropped why".to_vec(),
            b"withdrawn_why" => b"withdrawn why".to_vec(),
            b"left_why" => b"left why".to_vec(),
            b"part_of" => b"part of".to_vec(),
            b"read_at" => b"read at".to_vec(),
            b"puts_right" => b"puts right".to_vec(),
            b"handed_from" => b"handed from".to_vec(),
            b"ref_units" => b"ref units".to_vec(),
            b"rhythm_stamp" => b"rhythm stamp".to_vec(),
            b"ref" => b"refs".to_vec(),
            other => other.to_vec(),
        }
    }

    /// The literal `no scope`.
    pub fn no_scope() -> &'static [u8] {
        b"no scope"
    }

    /// The literal `none`.
    pub fn none() -> &'static [u8] {
        b"none"
    }

    /// The literal `removed`.
    pub fn removed() -> &'static [u8] {
        b"removed"
    }

    /// A get removed answer: header, why, at.
    pub fn get_removed_text(address: &[u8], why: &[u8], at: &[u8]) -> Vec<u8> {
        let mut out = cat(&[address, b": ", removed()]);
        out.push(b'\n');
        push_field(&mut out, b"why", why);
        push_field(&mut out, b"at", at);
        out
    }

    /// A get removed answer as JSON: `{address, container, name, status, why, at}`.
    pub fn get_removed_json(
        address: &[u8],
        container: &[u8],
        name: &[u8],
        why: &[u8],
        at: &[u8],
    ) -> Vec<u8> {
        let address = jstr(address);
        let container = jstr(container);
        let name = jstr(name);
        let why = jstr(why);
        let at = jstr(at);
        cat(&[
            b"{\"address\":",
            &address,
            b",\"container\":",
            &container,
            b",\"name\":",
            &name,
            b",\"status\":\"removed\",\"why\":",
            &why,
            b",\"at\":",
            &at,
            b"}",
        ])
    }

    /// A get lane journal entry line `  <address>: <what>`.
    pub fn lane_journal_line(address: &[u8], what: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"  ", address, b": ", what]);
        out.push(b'\n');
        out
    }

    /// The literal `brief` heading for a lane view.
    pub fn lane_journal_head() -> &'static [u8] {
        b"journal"
    }

    /// The history header `history of <address>`.
    pub fn history_head(address: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"history of ", address]);
        out.push(b'\n');
        out
    }

    /// The history line's part/change slot.
    pub fn history_slot(part: Option<&[u8]>) -> Vec<u8> {
        match part {
            Some(p) if !p.is_empty() => cat(&[b"part ", p]),
            _ => b"change".to_vec(),
        }
    }

    /// The changed or wrong phrase with why.
    pub fn change_phrase(change: &[u8], why: &[u8]) -> Vec<u8> {
        match change {
            b"changed" => {
                if why.is_empty() {
                    b"changed".to_vec()
                } else {
                    cat(&[b"changed: ", why])
                }
            }
            b"wrong" => {
                if why.is_empty() {
                    b"it was wrong".to_vec()
                } else {
                    cat(&[b"it was wrong: ", why])
                }
            }
            _ => b"not said".to_vec(),
        }
    }

    /// One history line.
    pub fn history_line(
        time: &[u8],
        slot: &[u8],
        change: &[u8],
        why: &[u8],
        before: &[u8],
    ) -> Vec<u8> {
        history_line_with(time, slot, &change_phrase(change, why), before)
    }

    /// One history line whose change phrase is already composed, as the status moves' act and
    /// why are.
    pub fn history_line_with(time: &[u8], slot: &[u8], phrase: &[u8], before: &[u8]) -> Vec<u8> {
        let mut out = cat(&[
            b"  ",
            time,
            b" ",
            slot,
            b", ",
            phrase,
            b"; before: ",
            before,
        ]);
        out.push(b'\n');
        out
    }

    /// The history closing line of a declaration that stands with no trace.
    pub fn history_no_traces_line() -> Vec<u8> {
        b"  no traces\n".to_vec()
    }

    /// The status move act label for a dropped scope.
    pub fn status_act_dropped() -> &'static [u8] {
        b"dropped"
    }

    /// The status move act label for a note, old entry, or wait let go.
    pub fn status_act_let_go() -> &'static [u8] {
        b"let go"
    }

    /// The status move act label for a withdrawn finding.
    pub fn status_act_withdrawn() -> &'static [u8] {
        b"withdrawn"
    }

    /// The status move phrase `<act>: <why>` or `<act>` when the why is empty.
    pub fn status_move_phrase(act: &[u8], why: &[u8]) -> Vec<u8> {
        if why.is_empty() {
            act.to_vec()
        } else {
            cat(&[act, b": ", why])
        }
    }

    /// The history closing line of a removed record: when it was removed and why.
    pub fn history_removed_line(at: &[u8], why: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"  removed at ", at, b": ", said_plain(why)]);
        out.push(b'\n');
        out
    }

    /// A minute in universal time with its zone word.
    pub fn event_time_utc(minute: &[u8]) -> Vec<u8> {
        cat(&[minute, b" UTC"])
    }

    /// The refers header `what refers to <address>:`.
    pub fn refers_head(address: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"what refers to ", address, b":"]);
        out.push(b'\n');
        out
    }

    /// One refers row `  <address>`.
    pub fn refers_row(address: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"  ", address]);
        out.push(b'\n');
        out
    }

    /// One refers row: its unit, kind, id, and reference value.
    pub struct RefRow {
        pub unit: Vec<u8>,
        pub kind: &'static [u8],
        pub id: Vec<u8>,
        pub reference: Vec<u8>,
    }

    /// The refers JSON wire `{"unit":target,"referrers":[...],"rows":[...]}`.
    pub fn refers_json(target: &[u8], unit_referrers: &[Vec<u8>], rows: &[RefRow]) -> Vec<u8> {
        let refs: Vec<Vec<u8>> = unit_referrers.iter().map(|u| jstr(u)).collect();
        let mut row_json: Vec<Vec<u8>> = Vec::new();
        for row in rows {
            row_json.push(q_join(&[
                b"{\"unit\":",
                &jstr(&row.unit),
                b",\"kind\":",
                &jstr(row.kind),
                b",\"id\":",
                &jstr(&row.id),
                b",\"ref\":",
                &jstr(&row.reference),
                b"}",
            ]));
        }
        let mut out = q_join(&[
            b"{\"unit\":",
            &jstr(target),
            b",\"referrers\":[",
            &refs.join(&b','),
            b"],\"rows\":[",
            &row_json.join(&b','),
            b"]}",
        ]);
        out.push(b'\n');
        out
    }

    /// The events header `events of <unit> in order of time:`.
    pub fn events_head(unit: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"events of ", unit, b" in order of time:"]);
        out.push(b'\n');
        out
    }

    /// One events line `  <time> <body>`.
    pub fn events_line(time: &[u8], body: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"  ", time, b" ", body]);
        out.push(b'\n');
        out
    }

    pub fn ev_unit_begun(objective: &[u8]) -> Vec<u8> {
        cat(&[b"unit begun: ", objective])
    }
    pub fn ev_unit_closed(outcome: &[u8]) -> Vec<u8> {
        cat(&[b"unit closed: ", outcome])
    }
    pub fn ev_reopened(address: &[u8], change: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[b"reopened ", address, b", ", &change_phrase(change, why)])
    }
    pub fn ev_updated(address: &[u8], part: &[u8], change: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[
            b"updated ",
            address,
            b", part ",
            part,
            b", ",
            &change_phrase(change, why),
        ])
    }
    pub fn ev_scope_begun(name: &[u8], waiting: bool, objective: &[u8]) -> Vec<u8> {
        let later: &[u8] = if waiting { b" for later" } else { b"" };
        cat(&[b"scope ", name, b" begun", later, b": ", objective])
    }
    pub fn ev_scope_turned_to(name: &[u8]) -> Vec<u8> {
        cat(&[b"scope ", name, b" turned to"])
    }
    pub fn ev_scope_parked(name: &[u8]) -> Vec<u8> {
        cat(&[b"scope ", name, b" parked"])
    }
    pub fn ev_scope_concluded(name: &[u8], outcome: &[u8]) -> Vec<u8> {
        cat(&[b"scope ", name, b" concluded: ", outcome])
    }
    pub fn ev_scope_dropped(name: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[b"scope ", name, b" dropped: ", said_plain(why)])
    }
    pub fn ev_plan_added(scope: &[u8], lines: &[Vec<u8>]) -> Vec<u8> {
        cat(&[b"plan of ", scope, b": added ", &join(lines)])
    }
    pub fn ev_plan_ticked(scope: &[u8], lines: &[Vec<u8>]) -> Vec<u8> {
        cat(&[b"plan of ", scope, b": ticked ", &join(lines)])
    }
    pub fn ev_note(id: &[u8], text: &[u8]) -> Vec<u8> {
        cat(&[b"note ", id, b": ", text])
    }
    pub fn ev_note_let_go(id: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[b"note ", id, b" let go: ", said_plain(why)])
    }
    pub fn ev_wait_on(id: &[u8], on: &[u8], for_what: &[u8]) -> Vec<u8> {
        cat(&[b"wait ", id, b" on ", on, b": ", for_what])
    }
    pub fn ev_wait_arrived(id: &[u8], what: &[u8]) -> Vec<u8> {
        cat(&[b"wait ", id, b" arrived: ", what])
    }
    pub fn ev_wait_let_go(id: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[b"wait ", id, b" let go: ", said_plain(why)])
    }
    pub fn ev_finding_settled(name: &[u8], statement: &[u8]) -> Vec<u8> {
        cat(&[b"finding ", name, b" settled: ", statement])
    }
    pub fn ev_finding_replaces(name: &[u8], old: &[Vec<u8>], statement: &[u8]) -> Vec<u8> {
        cat(&[
            b"finding ",
            name,
            b" replaces ",
            &join(old),
            b": ",
            statement,
        ])
    }
    pub fn ev_finding_withdrawn(name: &[u8], why: &[u8]) -> Vec<u8> {
        cat(&[b"finding ", name, b" withdrawn: ", said_plain(why)])
    }
    pub fn ev_lane_delegated(lane: &[u8], goal: &[u8]) -> Vec<u8> {
        cat(&[b"lane ", lane, b" delegated: ", goal])
    }
    pub fn ev_lane_journal(lane: &[u8], slug: &[u8], what: &[u8]) -> Vec<u8> {
        cat(&[b"lane ", lane, b" journal entry ", slug, b": ", what])
    }
    pub fn ev_lane_report(lane: &[u8], sections: &[Vec<u8>]) -> Vec<u8> {
        cat(&[b"lane ", lane, b" report written: ", &join(sections)])
    }

    /// The search header `search <unit> for '<query>':`.
    pub fn search_head(unit: &[u8], query: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"search ", unit, b" for '", query, b"':"]);
        out.push(b'\n');
        out
    }

    /// One search text row `  <address> [<label>]: <line>`.
    pub fn search_row(address: &[u8], label: &[u8], line: &[u8]) -> Vec<u8> {
        let mut out = cat(&[b"  ", address, b" [", label, b"]: ", line]);
        out.push(b'\n');
        out
    }

    pub fn label_in_front() -> &'static [u8] {
        b"in front"
    }
    pub fn label_stands() -> &'static [u8] {
        b"stands"
    }
    pub fn label_no_longer_stands(reason: &[u8]) -> Vec<u8> {
        cat(&[b"no longer stands: ", reason])
    }
    pub fn label_old_entry_in_front() -> &'static [u8] {
        b"old entry, in front"
    }
    pub fn label_old_entry_digested(name: &[u8]) -> Vec<u8> {
        cat(&[b"old entry, digested by finding ", name])
    }
    pub fn label_old_entry_left(left: &[u8]) -> Vec<u8> {
        cat(&[b"old entry, ", left])
    }
    pub fn label_concluded() -> &'static [u8] {
        b"concluded"
    }
    pub fn label_dropped() -> &'static [u8] {
        b"dropped"
    }

    /// The read command hint `ctx unit get <path>`.
    pub fn read_command(path: &[u8]) -> Vec<u8> {
        cat(&[b"ctx unit get ", path])
    }

    /// One search JSON row.
    pub struct SearchJsonRow {
        pub unit: Vec<u8>,
        pub container: Vec<u8>,
        pub typ: Vec<u8>,
        pub id: Vec<u8>,
        pub address: Vec<u8>,
        pub snippet: Vec<u8>,
        pub read: Vec<u8>,
        pub label: Vec<u8>,
    }

    /// The search JSON wire {query, mode, total, rows}.
    pub fn search_json(query: &[u8], mode: &[u8], total: usize, rows: &[SearchJsonRow]) -> Vec<u8> {
        let mut row_json: Vec<Vec<u8>> = Vec::new();
        for row in rows {
            row_json.push(q_join(&[
                b"{\"module\":\"unit\",\"container\":",
                &jstr(&row.container),
                b",\"type\":",
                &jstr(&row.typ),
                b",\"id\":",
                &jstr(&row.id),
                b",\"address\":",
                &jstr(&row.address),
                b",\"snippet\":",
                &jstr(&row.snippet),
                b",\"read\":",
                &jstr(&row.read),
                b",\"label\":",
                &jstr(&row.label),
                b",\"unit\":",
                &jstr(&row.unit),
                b"}",
            ]));
        }
        let mut out = q_join(&[
            b"{\"query\":",
            &jstr(query),
            b",\"mode\":",
            &jstr(mode),
            b",\"total\":",
            total.to_string().as_bytes(),
            b",\"rows\":[",
            &row_json.join(&b','),
            b"]}",
        ]);
        out.push(b'\n');
        out
    }
}

/// The conversion warnings' text home: each warning kind's printed name and one warning's line.
pub mod convert_text {
    use crate::unit_records::convert::WarningKind;

    /// The printed name of one conversion warning kind.
    pub fn warning_kind_name(kind: &WarningKind) -> &'static [u8] {
        match kind {
            WarningKind::MissingReceipt => b"missing receipt",
            WarningKind::MissingRecipe => b"missing recipe",
            WarningKind::UndeclaredContainer => b"undeclared container",
            WarningKind::UndeclaredField => b"undeclared field",
            WarningKind::DuplicateRhythm => b"duplicate rhythm",
            WarningKind::UnownedRhythm => b"unowned rhythm",
            WarningKind::UnknownOldField => b"unknown old field",
            WarningKind::UnknownStatus { .. } => b"unknown status",
        }
    }

    /// One warning line's text after the indent: kind, namespace, key, and for an unknown status
    /// word the word itself after a colon. A scope warning carries its gettable address
    /// `<unit>/scope/<slug>` as its key and names that address: `missing receipt <address>`, and
    /// `unknown status <address>: <word>` for an unknown scope status.
    pub fn warning_text(kind: &WarningKind, namespace: &[u8], key: &[u8]) -> Vec<u8> {
        let mut out = warning_kind_name(kind).to_vec();
        out.push(b' ');
        let scope_address = key.windows(b"/scope/".len()).any(|w| w == b"/scope/");
        if matches!(kind, WarningKind::MissingReceipt)
            || (matches!(kind, WarningKind::UnknownStatus { .. }) && scope_address)
        {
            out.extend_from_slice(key);
        } else {
            out.extend_from_slice(namespace);
            out.push(b' ');
            out.extend_from_slice(key);
        }
        if let WarningKind::UnknownStatus { word } = kind {
            out.extend_from_slice(b": ");
            out.extend_from_slice(word);
        }
        out
    }
}

/// The rhythm show-layout grammar's defect sentences home: what is wrong or missing at the line
/// a rhythm text breaks, kept here so the core composes no sentence outside its named homes.
/// The parser holds the line number; these return the reason bytes alone.
pub mod rhythm_text {
    fn cat(parts: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in parts {
            out.extend_from_slice(p);
        }
        out
    }

    /// The defect reasons that name no parsed value.
    pub const EMPTY: &[u8] = b"the text is empty";
    pub const NO_HEADER: &[u8] = b"the first line is not @rhythm <name>";
    pub const BAD_HEADER: &[u8] = b"the header name is not a rhythm name";
    pub const MISSING_USE_WHEN: &[u8] = b"no use when line";
    pub const DUPLICATE_USE_WHEN: &[u8] = b"two use when lines";
    pub const EMPTY_USE_WHEN: &[u8] = b"the use when line is empty";
    pub const MISSING_ACTIVATION: &[u8] = b"no activation line";
    pub const DUPLICATE_ACTIVATION: &[u8] = b"two activation lines";
    pub const NO_STEPS: &[u8] = b"no numbered steps";
    pub const BAD_STEP: &[u8] = b"a step line reads not as <N>. GATE: outcome";
    pub const EMPTY_OUTCOME: &[u8] = b"the step's outcome is empty";
    pub const BAD_STANDING: &[u8] = b"a standing line reads not as name: text";
    pub const BAD_STANDING_NAME: &[u8] = b"the standing name is not a lower case name";
    pub const STANDING_BEFORE_STEPS: &[u8] =
        b"the line before the steps is neither use when nor activation";
    pub const UNEXPECTED_LINE: &[u8] = b"the line reads not as rhythm text";

    /// The activation line names something other than propose or auto.
    pub fn bad_activation(v: &[u8]) -> Vec<u8> {
        cat(&[b"the activation reads not as propose or auto: ", v])
    }

    /// A step number is out of order after the step before it.
    pub fn step_order(step: u64) -> Vec<u8> {
        cat(&[b"step ", step.to_string().as_bytes(), b" is out of order"])
    }

    /// A gate word is not an upper case gate name.
    pub fn bad_gate(gate: &[u8]) -> Vec<u8> {
        cat(&[b"the gate ", gate, b" is not an upper case gate name"])
    }

    /// A gate word stands twice.
    pub fn duplicate_gate(gate: &[u8]) -> Vec<u8> {
        cat(&[b"the gate ", gate, b" stands twice"])
    }

    /// A stamp line is not the generated hint for the named rhythm.
    pub fn stamp_hint(name: &[u8]) -> Vec<u8> {
        cat(&[b"the stamp line reads not as the generated hint for ", name])
    }
}
