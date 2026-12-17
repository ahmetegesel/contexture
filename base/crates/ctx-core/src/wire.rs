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
            Answer::OwnerQueried { wire } => wire.clone(),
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

/// The unit module's own search answer: `{unit, query, mode, total_matches, results}`, each
/// result `{entity_type, entity_id, section, snippet, score}`, the shape `search.query` always
/// answered.
pub(crate) fn owner_query_wire(
    unit: &[u8],
    query: &[u8],
    total: usize,
    rows: &[(Bytes, Bytes, Bytes, Bytes)],
) -> Bytes {
    let mut o = q_join(&[
        b"{\"unit\":",
        &jstr(unit),
        b",\"query\":",
        &jstr(query),
        b",\"mode\":\"exact\",\"total_matches\":",
        total.to_string().as_bytes(),
        b",\"results\":[",
    ]);
    for (i, (ty, id, sec, snip)) in rows.iter().enumerate() {
        if i > 0 {
            o.push(b',');
        }
        o.extend_from_slice(&q_join(&[
            b"{\"entity_type\":",
            &jstr(ty),
            b",\"entity_id\":",
            &jstr(id),
            b",\"section\":",
            &jstr(sec),
            b",\"snippet\":",
            &jstr(snip),
            b",\"score\":0}",
        ]));
    }
    o.extend_from_slice(b"]}");
    o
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
