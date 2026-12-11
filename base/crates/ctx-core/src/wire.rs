//! The wire: the record's data protocol bytes for the answer, the task, and the entry, the one
//! text the core makes. A document's canonical form is the model's, an entry's text the
//! entries-text module's, and the protocol's bytes this module's; every human byte and every exit
//! code is the app's.

use crate::contract::{Anchor, Answer, Bytes, Entry, EntryClosedState, Task, TaskShape};
use crate::model;
use crate::model::{jstr_list, kv_json, str_list_json, Kind};
use crate::text::{jbool, jstr, jstr_opt, q_join};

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
            | Answer::LaneGet { wire } => wire.clone(),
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
        }
    }
}
