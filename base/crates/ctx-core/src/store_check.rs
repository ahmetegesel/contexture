//! ctx store check: the leftovers probe and the sweep are the plan's one upkeep call, carried
//! after the landing and read back as the answer; the container form decides every record's
//! conformance from the declaration the app read at its edge and answers the keys and typed
//! violations. A failed upkeep is answered as the storage's refusal, its call, exit code, and
//! line carried as values; the app renders today's line. Nothing here reads a file, the clock,
//! the environment, or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Code, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, StoreCheckForm, StoreCheckRow,
    Upkeep, ERR_ENTITY_NOT_FOUND,
};
use crate::job::{StoreCheck, StoreCheckContainer};
use crate::store_rule::key::reserved_area;
use crate::store_text::{self, Decl, StoreTextError};

/// The store namespace's leftovers the declared containers decide: records of no declared
/// container, and stray files under a declared container that are no record (a malformed id or
/// bytes that are not a record). The declaration container and the reserved areas are never
/// leftovers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoreLeftovers {
    pub undeclared: Vec<(Vec<u8>, usize)>,
    pub strays: Vec<(Vec<u8>, usize)>,
}

impl StoreLeftovers {
    pub fn record_count(&self) -> i64 {
        self.undeclared.len() as i64
    }

    pub fn record_bytes(&self) -> i64 {
        self.undeclared.iter().map(|(_, b)| *b as i64).sum()
    }

    pub fn stray_count(&self) -> i64 {
        self.strays.len() as i64
    }

    pub fn stray_bytes(&self) -> i64 {
        self.strays.iter().map(|(_, b)| *b as i64).sum()
    }

    /// Every leftover record key, the undeclared ones then the stray files.
    pub fn keys(&self) -> Vec<Vec<u8>> {
        self.undeclared
            .iter()
            .chain(self.strays.iter())
            .map(|(k, _)| k.clone())
            .collect()
    }
}

/// Classify one store listing against the declared container names: a key under a container no
/// declaration names is a record of no declared container, a key under a declared container
/// whose id is malformed or whose bytes are no record is a stray file under a declared
/// container.
pub fn classify_store_leftovers(
    keys: &[Vec<u8>],
    values: &[Option<Vec<u8>>],
    declared: &[Vec<u8>],
) -> StoreLeftovers {
    let mut out = StoreLeftovers::default();
    for (i, key) in keys.iter().enumerate() {
        if reserved_area(key).is_some() {
            continue;
        }
        let Some(slash) = key.iter().position(|&c| c == b'/') else {
            continue;
        };
        let container = &key[..slash];
        let id = &key[slash + 1..];
        if container == b"containers" {
            continue;
        }
        let raw = values.get(i).and_then(|v| v.as_ref());
        let bytes = raw.map_or(0, Vec::len);
        if !declared.iter().any(|d| d.as_slice() == container) {
            out.undeclared.push((key.clone(), bytes));
            continue;
        }
        let ok = ident_valid(id) && raw.is_some_and(|raw| store_text::parse(raw).is_ok());
        if !ok {
            out.strays.push((key.clone(), bytes));
        }
    }
    out
}

/// The form's upkeep call: the probe, or the sweep with the flags the app handed in today's order.
fn upkeep(form: StoreCheckForm, args: &[Vec<u8>]) -> Upkeep {
    match form {
        StoreCheckForm::Leftovers => Upkeep::Leftovers,
        StoreCheckForm::Sweep => Upkeep::Sweep {
            args: args.to_vec(),
        },
    }
}

/// The failed upkeep's call, whose word the renderer drops from the storage's line.
fn call(form: StoreCheckForm) -> ReadCall {
    match form {
        StoreCheckForm::Leftovers => ReadCall::Leftovers,
        StoreCheckForm::Sweep => ReadCall::Sweep,
    }
}

/// ctx store check's decision: no write and one upkeep call, each form at its place.
pub fn decide_store_check(job: &StoreCheck, _data: &Data) -> Decision {
    Decision::Planned(Plan {
        writes: Vec::new(),
        upkeep: Some(upkeep(job.form, &job.sweep_args)),
        hooks: Vec::new(),
    })
}

/// The answer after the landing: the upkeep's answer as the app's bytes, or the storage's refusal
/// of the upkeep as the values the one renderer makes today's line of.
pub fn answer_store_check(
    job: &StoreCheck,
    _data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let upkeep = landing.upkeep.as_ref()?;
    if upkeep.ok {
        return Some(Answer::Checked {
            form: job.form,
            upkeep: upkeep.clone(),
        });
    }
    Some(Answer::UpkeepRefused {
        refusal: Refusal::unreadable(
            Function::StoreCheck,
            call(job.form),
            ReadFailed {
                code: upkeep.code,
                line: upkeep.answer.clone(),
            },
        ),
    })
}

fn refused(code: Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(Function::StoreCheck, code, kind))
}

/// The store grammar's refusal under the check's label: the code chooses the exit class and the
/// renderer makes today's sentence from the kind.
fn grammar(e: StoreTextError) -> Decision {
    Decision::refused(Refusal::new(
        Function::StoreCheck,
        e.code,
        RefusalKind::StoreGrammar {
            kind: e.kind,
            line: e.line,
        },
    ))
}

/// A read the storage failed, its call's exit code and line carried as values.
fn unreadable(call: ReadCall, failed: ReadFailed) -> Decision {
    Decision::refused(Refusal::unreadable(Function::StoreCheck, call, failed))
}

/// The declaration the check reads the records against: the --declaration file's record when the
/// app read one, else the store's own declaration, whose absent and dropped states refuse.
fn declaration(job: &StoreCheckContainer) -> Result<Decl, Decision> {
    let (raw, from_store) = match (&job.declaration_file, &job.declaration) {
        (Some(file), _) => (file.as_slice(), false),
        (None, Some(stored)) => (stored.as_slice(), true),
        (None, None) => {
            return Err(refused(
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAbsent {
                    container: job.container.clone(),
                },
            ))
        }
    };
    let rec = store_text::parse(raw).map_err(grammar)?;
    if from_store && rec.value(b"state") == b"dropped" {
        return Err(refused(
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreContainerDropped {
                container: job.container.clone(),
            },
        ));
    }
    Decl::parse(&rec.values(b"fields")).map_err(grammar)
}

/// The check's whole walk: the declaration, the container's keys, their read, and every record's
/// conformance, reduced to the records that break the declaration in the listing's order.
fn evaluate(job: &StoreCheckContainer, data: &Data) -> Result<Vec<StoreCheckRow>, Decision> {
    let decl = declaration(job)?;
    let prefix = Key::new(crate::store::join(&[&job.container, b"/"]));
    let listed = match data.prefix_checked(&prefix) {
        None => return Err(Decision::Lacked(Lacked::PrefixChecked { prefix })),
        Some(ListAnswer::Failed(f)) => return Err(unreadable(ReadCall::StoreList, f.clone())),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let keys: Vec<Key> = listed.iter().cloned().map(Key::new).collect();
    let values = match data.group(&keys) {
        None => return Err(Decision::Lacked(Lacked::Group { keys })),
        Some(GroupAnswer::Failed(f)) => return Err(unreadable(ReadCall::StoreGet, f.clone())),
        Some(GroupAnswer::Keys(values)) => values.clone(),
    };
    let prefix = crate::store::join(&[&job.container, b"/"]);
    let mut rows = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let kb = key.as_bytes();
        let Some(id) = kb.strip_prefix(prefix.as_slice()) else {
            continue;
        };
        let raw = values.get(i).cloned().flatten().unwrap_or_default();
        // a file that is no record is named apart by the app, never refused whole here
        if !ident_valid(id) {
            continue;
        }
        let Ok(mut rec) = store_text::parse(&raw) else {
            continue;
        };
        rec.remove(b"ref");
        for name in crate::record_write::mechanical::MECHANICAL {
            rec.remove(name);
        }
        let core = rec.emit(&[]);
        let violations = store_text::conforms(&decl, &core).map_err(grammar)?;
        if !violations.is_empty() {
            rows.push(StoreCheckRow {
                key: key.as_bytes().to_vec(),
                violations,
            });
        }
    }
    Ok(rows)
}

/// ctx store check `<container>`'s decision: the declaration's state and lines, the container's
/// keys and their read, and every record's conformance; a read's plan, no write and no turn.
pub fn decide_store_check_container(job: &StoreCheckContainer, data: &Data) -> Decision {
    match evaluate(job, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// The answer after the landing: every bad record's key and typed violations; none before the
/// landing or when a read never settled.
pub fn answer_store_check_container(
    job: &StoreCheckContainer,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    Some(Answer::StoreChecked {
        container: job.container.clone(),
        rows: evaluate(job, data).ok()?,
    })
}
