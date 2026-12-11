//! The wire: the record's data protocol bytes for the answer, the task, and the entry, the one
//! text the core makes. A document's canonical form is the model's, an entry's text the
//! entries-text module's, and the protocol's bytes this module's; every human byte and every exit
//! code is the app's.

use crate::contract::{Anchor, Answer, Bytes, Entry, Task, TaskShape};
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
