//! Direct tests of the record load: section order and pinned lines, old-entry footer, rhythm
//! line, paging budgets and boundaries, lane load, refusals, JSON shape, and the pure arrival
//! rule.

#![cfg(test)]

use std::collections::{BTreeMap, HashMap};

use ctx_core::contract::{
    Answer, Ask, Code, Data, Decision, GroupAnswer, Lacked, Landing, ListAnswer, RefusalKind,
    RhythmInForce, RhythmStep, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use ctx_core::job::{Caller, Job, ListForm, RecordJob, Units};
use ctx_core::load::paginate;
use ctx_core::store_text::{parse as parse_record, Field, Record};
use ctx_core::unit_records::load::{arrivals, refs_tagged};
use ctx_core::unit_records::ScopeRec;

const NOW: &str = "2026-12-26T10:00:00.000001Z";
const TODAY: &str = "2026-12-26";

struct Fake {
    keys: BTreeMap<String, Vec<u8>>,
    rhythms: HashMap<String, Vec<RhythmStep>>,
}

impl Fake {
    fn new() -> Fake {
        Fake {
            keys: BTreeMap::new(),
            rhythms: HashMap::new(),
        }
    }
    fn put(&mut self, key: &str, value: String) {
        self.keys.insert(key.to_string(), value.into_bytes());
    }
    fn rhythm(&mut self, name: &str, steps: &[(&str, &str)]) -> Vec<RhythmStep> {
        let steps: Vec<RhythmStep> = steps
            .iter()
            .enumerate()
            .map(|(i, (gate, outcome))| RhythmStep {
                step: (i + 1) as u64,
                gate: gate.as_bytes().to_vec(),
                outcome: outcome.as_bytes().to_vec(),
            })
            .collect();
        self.rhythms.insert(name.to_string(), steps.clone());
        steps
    }
    fn answer(&self, lack: &Lacked) -> Ask {
        match lack {
            Lacked::Group { keys } => {
                let vals = keys
                    .iter()
                    .map(|k| {
                        self.keys
                            .get(&String::from_utf8_lossy(k.as_bytes()).into_owned())
                            .cloned()
                    })
                    .collect();
                Ask::Group {
                    keys: keys.clone(),
                    answer: GroupAnswer::Keys(vals),
                }
            }
            Lacked::Prefix { prefix } => {
                let p = prefix.as_bytes();
                let mut keys: Vec<Vec<u8>> = self
                    .keys
                    .keys()
                    .filter(|k| {
                        k.as_bytes().starts_with(p)
                            && !k.starts_with("_decl")
                            && !k.starts_with("_trace")
                    })
                    .map(|k| k.as_bytes().to_vec())
                    .collect();
                keys.sort();
                Ask::Prefix {
                    prefix: prefix.clone(),
                    answer: ListAnswer::Keys(keys),
                }
            }
            Lacked::RhythmInForce { name } => {
                let answer = match name {
                    Some(n) => match self.rhythms.get(&String::from_utf8_lossy(n).into_owned()) {
                        Some(steps) => RhythmInForce::Steps {
                            declared: n.clone(),
                            steps: steps.clone(),
                        },
                        None => RhythmInForce::Missing,
                    },
                    None => RhythmInForce::Present,
                };
                Ask::RhythmInForce {
                    name: name.clone(),
                    answer: Ok(answer),
                }
            }
            other => panic!("unsupported lack {other:?}"),
        }
    }
}

fn load_job(operands: &[&str], lane: Option<&str>, json: bool) -> Job {
    Job::RecordLoad(RecordJob {
        caller: Caller::module(b"test".to_vec()),
        operands: operands.iter().map(|s| s.as_bytes().to_vec()).collect(),
        flags: Vec::new(),
        stdin: Vec::new(),
        now: NOW.as_bytes().to_vec(),
        today: TODAY.as_bytes().to_vec(),
        lane: lane.map(|l| l.as_bytes().to_vec()),
        json,
    })
}

fn run(fake: &Fake, job: &Job) -> (Decision, Data) {
    let mut data = Data::new();
    loop {
        match job.decide(&data) {
            Decision::Lacked(lack) => data.add(fake.answer(&lack)),
            d => return (d, data),
        }
    }
}

fn refusal_line(r: &ctx_core::contract::Refusal) -> String {
    match &r.kind {
        RefusalKind::RecordCommand { act, why, next } => {
            let mut s = String::from("refused: ");
            if !act.is_empty() {
                s.push_str(&String::from_utf8_lossy(act));
                s.push_str(": ");
            }
            s.push_str(&String::from_utf8_lossy(why));
            if !next.is_empty() {
                s.push_str("; ");
                s.push_str(&String::from_utf8_lossy(next));
            }
            s
        }
        other => format!("{other:?}"),
    }
}

fn describe(d: &Decision) -> String {
    match d {
        Decision::Refused(r) => refusal_line(r),
        other => format!("{other:?}"),
    }
}

fn refused(fake: &Fake, job: Job) -> (String, Code) {
    let (d, _data) = run(fake, &job);
    match d {
        Decision::Refused(r) => (refusal_line(&r), r.code),
        other => panic!("expected refusal, got {}", describe(&other)),
    }
}

fn out_of(fake: &Fake, job: Job) -> String {
    let (d, data) = run(fake, &job);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {}", describe(&other)),
    };
    assert!(plan.writes.is_empty(), "the load is read-only");
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).expect("utf8"),
        other => panic!("expected record answer, got {other:?}"),
    }
}

fn visible_lines(out: &str) -> Vec<String> {
    paginate(out.as_bytes())
        .lines
        .into_iter()
        .map(|b| String::from_utf8(b).expect("utf8"))
        .collect()
}

fn visible_text(out: &str) -> String {
    visible_lines(out).join("\n")
}

fn page_lines(out: &[u8], page: usize) -> Vec<String> {
    let plan = paginate(out);
    let span = &plan.pages[page - 1];
    plan.lines[span.first - 1..span.last]
        .iter()
        .map(|b| String::from_utf8(b.clone()).expect("utf8"))
        .collect()
}

fn line(name: &str, values: &[&str]) -> Field {
    Field::line(
        name.as_bytes(),
        values.iter().map(|s| s.as_bytes().to_vec()).collect(),
    )
}

fn block(name: &str, body: &str) -> Field {
    Field::block(name.as_bytes(), body.as_bytes().to_vec())
}

fn rec(fields: Vec<Field>) -> String {
    let record = Record { fields };
    String::from_utf8(record.emit(&Vec::new())).expect("utf8")
}

fn unit_rec(objective: &str, status: &str, extra: Vec<Field>, changed: &str) -> String {
    let mut fields = vec![
        line("title", &["Test unit"]),
        line("objective", &[objective]),
        line("status", &[status]),
    ];
    fields.extend(extra);
    fields.push(line("_born", &["2026-12-25T09:00:00.000001Z"]));
    fields.push(line("_changed", &[changed]));
    fields.push(line("_change", &["not_said"]));
    fields.push(line("_version", &["1"]));
    rec(fields)
}

fn scope_rec_fields(
    name: &str,
    objective: &str,
    status: &str,
    part_of: &str,
    extra: Vec<Field>,
    born: &str,
    changed: &str,
) -> String {
    let mut fields = vec![line("title", &[name]), line("objective", &[objective])];
    fields.extend(extra);
    fields.push(line("status", &[status]));
    fields.push(line("part_of", &[part_of]));
    fields.push(line("_born", &[born]));
    fields.push(line("_changed", &[changed]));
    fields.push(line("_change", &["not_said"]));
    fields.push(line("_version", &["1"]));
    rec(fields)
}

fn main_fake() -> Fake {
    let mut f = Fake::new();
    f.put(
        "signup-city",
        unit_rec(
            "The welcome mail greets a reader with the city typed on the signup form",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "signup-city/scope/find-the-drop",
        scope_rec_fields(
            "find-the-drop",
            "Find where the city is lost between the form and the welcome mail",
            "in_hand",
            "unit#signup-city",
            vec![block(
                "plan",
                "[ ] find where the city is dropped\n[ ] copy city into the contact\n[ ] test the welcome mail with a city and with none",
            )],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "signup-city/note/n1",
        rec(vec![
            line(
                "text",
                &["The form posts city, but the subscribe handler copies only name and email into the contact record"],
            ),
            line("about", &["unit#signup-city/scope/find-the-drop"]),
            line("status", &["in_front"]),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/scope/unsubscribe-name",
        scope_rec_fields(
            "unsubscribe-name",
            "The unsubscribe page greets the reader by name",
            "waiting",
            "none",
            Vec::new(),
            "2026-12-25T09:03:00.000000Z",
            "2026-12-25T09:03:00.000000Z",
        ),
    );
    f
}

#[test]
fn load_pins_the_main_example_section_order_and_lines() {
    let fake = main_fake();
    let out = out_of(&fake, load_job(&["signup-city"], None, false));
    let expected = "\
unit signup-city: The welcome mail greets a reader with the city typed on the signup form
  status: active; part of: nothing
next: the unit > find-the-drop
IN HAND
  find-the-drop (part of the unit): Find where the city is lost between the form and the welcome mail
    plan:
      1. [ ] find where the city is dropped
      2. [ ] copy city into the contact
      3. [ ] test the welcome mail with a city and with none
    note n1: The form posts city, but the subscribe handler copies only name and email into the contact record
WAITING (one line each)
  unsubscribe-name (part of nothing): The unsubscribe page greets the reader by name
FINDINGS
  none
rhythm: rhythm none in force in signup-city: the design loop runs until the human confirms a rhythm (ctx rhythm list)";
    assert_eq!(visible_text(&out), expected);
    assert!(!out.contains("RHYTHM"));
    assert!(!out.contains("CORRECTED SINCE"));
}

fn load_note(text: &str, about: &[&str], status: &str, born: &str) -> String {
    let mut fields = vec![line("text", &[text])];
    for a in about {
        fields.push(line("about", &[a]));
    }
    fields.push(line("status", &[status]));
    fields.push(line("_born", &[born]));
    rec(fields)
}

fn waiting_fake() -> Fake {
    let mut f = Fake::new();
    f.put(
        "u",
        unit_rec(
            "Waiting unit objective",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "u/scope/s-plan",
        scope_rec_fields(
            "s-plan",
            "Find where the city is lost",
            "waiting",
            "unit#u",
            vec![block(
                "plan",
                "[x] find where the city is dropped\n[ ] copy city into the contact\n[ ] test the welcome mail",
            )],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "u/note/n1",
        load_note(
            "first note",
            &["unit#u/scope/s-plan", "unit#u/scope/s-other"],
            "in_front",
            "2026-12-25T09:11:00.000000Z",
        ),
    );
    f.put(
        "u/note/n2",
        load_note(
            "second note",
            &["s-plan"],
            "in_front",
            "2026-12-25T09:12:00.000000Z",
        ),
    );
    f.put(
        "u/note/n3",
        load_note(
            "left note",
            &["unit#u/scope/s-plan"],
            "let_go",
            "2026-12-25T09:13:00.000000Z",
        ),
    );
    f.put(
        "u/note/n4",
        load_note(
            "put right note",
            &["unit#u/scope/s-plan"],
            "put_right",
            "2026-12-25T09:14:00.000000Z",
        ),
    );
    f.put(
        "u/note/n5",
        load_note(
            "other note",
            &["unit#u/scope/s-other"],
            "in_front",
            "2026-12-25T09:15:00.000000Z",
        ),
    );
    f.put(
        "u/note/n6",
        load_note(
            "calibrate note",
            &["unit#u/scope/s-all-ticked"],
            "in_front",
            "2026-12-25T09:16:00.000000Z",
        ),
    );
    f.put(
        "u/note/n7",
        load_note(
            "in hand note",
            &["unit#u/scope/h"],
            "in_front",
            "2026-12-25T09:17:00.000000Z",
        ),
    );
    f.put(
        "u/entry/2026-12-25-old",
        rec(vec![
            line("what", &["an old entry about the scope"]),
            line("about", &["unit#u/scope/s-plan"]),
            line("status", &["in_front"]),
            line("_born", &["2026-12-25T08:00:00.000000Z"]),
        ]),
    );
    f.put(
        "u/scope/s-all-ticked",
        scope_rec_fields(
            "s-all-ticked",
            "Calibrate both sensors against dry and soaked soil",
            "waiting",
            "unit#u",
            vec![block("plan", "[x] dry 3.1 V\n[x] soaked 1.4 V")],
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:02:00.000000Z",
        ),
    );
    f.put(
        "u/scope/s-no-plan",
        scope_rec_fields(
            "s-no-plan",
            "The unsubscribe page greets the reader by name",
            "waiting",
            "none",
            Vec::new(),
            "2026-12-25T09:03:00.000000Z",
            "2026-12-25T09:03:00.000000Z",
        ),
    );
    f.put(
        "u/scope/s-other",
        scope_rec_fields(
            "s-other",
            "Other waiting aim",
            "waiting",
            "unit#u",
            Vec::new(),
            "2026-12-25T09:04:00.000000Z",
            "2026-12-25T09:04:00.000000Z",
        ),
    );
    f.put(
        "u/scope/h",
        scope_rec_fields(
            "h",
            "In hand objective",
            "in_hand",
            "unit#u",
            vec![block("plan", "[ ] h step")],
            "2026-12-25T09:05:00.000000Z",
            "2026-12-25T09:05:00.000000Z",
        ),
    );
    f.put(
        "u/scope/c",
        scope_rec_fields(
            "c",
            "Concluded objective",
            "concluded",
            "unit#u",
            vec![line("outcome", &["Concluded outcome"])],
            "2026-12-25T09:06:00.000000Z",
            "2026-12-25T09:06:00.000000Z",
        ),
    );
    f.put(
        "u/scope/d",
        scope_rec_fields(
            "d",
            "Dropped objective",
            "dropped",
            "unit#u",
            vec![line("dropped_why", &["the human: waits for spring"])],
            "2026-12-25T09:07:00.000000Z",
            "2026-12-25T09:07:00.000000Z",
        ),
    );
    f
}

#[test]
fn waiting_scopes_show_objective_next_open_step_and_note_count() {
    let f = waiting_fake();
    let out = out_of(&f, load_job(&["u"], None, false));
    let text = visible_text(&out);
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "WAITING (one line each)")
        .expect("waiting section");
    let expected = [
        "  s-plan (part of the unit): Find where the city is lost; next: copy city into the contact; 2 notes",
        "  s-all-ticked (part of the unit): Calibrate both sensors against dry and soaked soil; 1 note",
        "  s-no-plan (part of nothing): The unsubscribe page greets the reader by name",
        "  s-other (part of the unit): Other waiting aim; 2 notes",
    ];
    assert_eq!(&lines[at + 1..at + 5], &expected);
    // a scope in hand and concluded or dropped scopes print as before
    assert!(lines.contains(&"  h (part of the unit): In hand objective"));
    assert!(!lines
        .iter()
        .any(|l| l.starts_with("  h (part of the unit): In hand objective;")));
    assert!(lines.contains(&"  [concluded] c: Concluded outcome"));
    assert!(lines.contains(&"  [dropped] d: the human: waits for spring"));
    // the old entry about s-plan is shown apart and never counted on its line
    assert!(text.contains("  note n7: in hand note"));
    assert!(text.contains("an old entry about the scope"));
}

#[test]
fn load_json_keeps_its_keys_for_a_waiting_scope_with_a_plan_and_notes() {
    let f = waiting_fake();
    let out = out_of(&f, load_job(&["u"], None, true));
    let body = out.trim_end_matches('\n');
    assert!(body.contains("\"waiting\":[{\"slug\":\"s-plan\""));
    assert!(body.contains("\"plan\":[{\"text\":\"find where the city is dropped\",\"ticked\":true},{\"text\":\"copy city into the contact\",\"ticked\":false}"));
    assert!(body.contains("\"notes\":[{\"id\":\"n1\""));
    assert!(!body.contains("note_count"));
    assert!(!body.contains("waiting_text"));
}

#[test]
fn load_pins_old_entries_footer_and_concluded_dropped_lines() {
    let mut f = Fake::new();
    f.put(
        "garden-sensors",
        unit_rec(
            "Watch the garden",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "garden-sensors/scope/wire-sensors",
        scope_rec_fields(
            "wire-sensors",
            "Wire two sensors to the ESP32",
            "concluded",
            "unit#garden-sensors",
            vec![line(
                "outcome",
                &["two capacitive sensors on the ESP32, readings every 10 minutes"],
            )],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "garden-sensors/scope/calibrate",
        scope_rec_fields(
            "calibrate",
            "Calibrate both sensors against dry and soaked soil",
            "concluded",
            "unit#garden-sensors",
            vec![line(
                "outcome",
                &["Calibrated: dry 3.1 V, soaked 1.4 V on both sensors, the box shaded against drift"],
            )],
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:02:00.000000Z",
        ),
    );
    f.put(
        "garden-sensors/scope/solar-power",
        scope_rec_fields(
            "solar-power",
            "Run the board on a small solar panel",
            "dropped",
            "unit#garden-sensors",
            vec![line("dropped_why", &["the human: waits for spring"])],
            "2026-12-25T09:03:00.000000Z",
            "2026-12-25T09:03:00.000000Z",
        ),
    );
    f.put(
        "garden-sensors/scope/winter-storage",
        scope_rec_fields(
            "winter-storage",
            "Store the box through the winter",
            "dropped",
            "unit#garden-sensors",
            vec![line("dropped_why", &["the human: waits for spring"])],
            "2026-12-25T09:04:00.000000Z",
            "2026-12-25T09:04:00.000000Z",
        ),
    );
    f.put(
        "garden-sensors/entry/2026-10-02-boot-a1",
        rec(vec![
            line("what", &["Boot at A1: unit begun, wire-sensors first"]),
            line("date", &["2026-10-02"]),
            line("group", &["boot"]),
            line("status", &["in_front"]),
        ]),
    );
    f.put(
        "garden-sensors/entry/2026-10-02-event-1796100001",
        rec(vec![
            line(
                "what",
                &["backlog/wire-sensors: DONE (two capacitive sensors on the ESP32, readings every 10 minutes)"],
            ),
            line("date", &["2026-10-02"]),
            line("group", &["receipt"]),
            line("status", &["in_front"]),
        ]),
    );
    f.put(
        "garden-sensors/entry/2026-10-05-digested",
        rec(vec![
            line("what", &["A digested old entry never shown"]),
            line("date", &["2026-10-05"]),
            line("group", &["receipt"]),
            line("status", &["digested"]),
        ]),
    );
    let out = out_of(&f, load_job(&["garden-sensors"], None, false));
    let lines = visible_lines(&out);
    let start = lines
        .iter()
        .position(|l| l == "CONCLUDED OR DROPPED (one line each)")
        .expect("concluded header");
    let tail = lines[start..lines.len() - 1].join("\n");
    let expected = "\
CONCLUDED OR DROPPED (one line each)
  [concluded] wire-sensors: two capacitive sensors on the ESP32, readings every 10 minutes
  [concluded] calibrate: Calibrated: dry 3.1 V, soaked 1.4 V on both sensors, the box shaded against drift
  [dropped] solar-power: the human: waits for spring
  [dropped] winter-storage: the human: waits for spring
FROM BEFORE THE CHANGE (old entries, shown apart; they leave when digested or let go)
  2026-10-02-boot-a1 [boot]: Boot at A1: unit begun, wire-sensors first
  2026-10-02-event-1796100001 [receipt]: backlog/wire-sensors: DONE (two capacitive sensors on the ESP32, readings every 10 minutes)
  read one of the 2 old entries whole: ctx unit get unit#garden-sensors/entry/2026-10-02-boot-a1";
    assert_eq!(tail, expected);
    assert!(!out.contains("A digested old entry never shown"));
}

#[test]
fn load_rhythm_line_reads_stamped_last_and_no_copy_forms() {
    let outcome = "the mechanical checks green before any review (ctx docs audit over the corpus, ctx docs check over the delta; the framing leak check: the loader names only the generic sections and the core restates no module's framing; the change's own checks)";
    let mut f = main_fake();
    f.rhythm(
        "work",
        &[
            ("GATHER", "gather the ground"),
            ("DISCUSS", "discuss"),
            ("DECIDE", "decide"),
            ("BACKLOG", "backlog"),
            ("EXECUTE", "execute work"),
            ("EXECUTE", "run the step"),
            ("GUARDS", outcome),
        ],
    );
    // The rhythm above has two EXECUTE gates; the stamp check only needs step 6 EXECUTE and 7 GUARDS.
    f.put(
        "signup-city",
        unit_rec(
            "The welcome mail greets a reader with the city typed on the signup form",
            "active",
            vec![block(
                "rhythm_stamp",
                "name: \"work\"\nstep: \"6\"\ngate: \"EXECUTE\"",
            )],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let expected =
        format!("rhythm: rhythm in force: work at 6 EXECUTE; next gate: 7 GUARDS: {outcome}");
    assert!(visible_lines(&out).last().expect("last") == &expected);

    // Last step: the completed line that ctx rhythm current prints.
    f.put(
        "signup-city",
        unit_rec(
            "The welcome mail greets a reader with the city typed on the signup form",
            "active",
            vec![block(
                "rhythm_stamp",
                "name: \"work\"\nstep: \"7\"\ngate: \"GUARDS\"",
            )],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    assert_eq!(
        visible_lines(&out).last().expect("last"),
        "rhythm: rhythm completed: work at its last gate 7 GUARDS"
    );

    // A stamp whose gate matches no step of the effective rhythm reads the stale line.
    f.put(
        "signup-city",
        unit_rec(
            "The welcome mail greets a reader with the city typed on the signup form",
            "active",
            vec![block(
                "rhythm_stamp",
                "name: \"work\"\nstep: \"6\"\ngate: \"SHUT\"",
            )],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    assert_eq!(
        visible_lines(&out).last().expect("last"),
        "rhythm: rhythm stale: work 6 SHUT matches no step of the effective rhythm; read it: ctx rhythm show work"
    );

    // A stamp naming no copy in effect now reads the stale line through current_line.
    f.put(
        "signup-city",
        unit_rec(
            "The welcome mail greets a reader with the city typed on the signup form",
            "active",
            vec![block(
                "rhythm_stamp",
                "name: \"gone\"\nstep: \"1\"\ngate: \"OPEN\"",
            )],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    assert_eq!(
        visible_lines(&out).last().expect("last"),
        "rhythm: rhythm stale: gone 1 OPEN matches no step of the effective rhythm; no copy of gone is in effect now: write it again (ctx rhythm write gone)"
    );
}

#[test]
fn load_pages_on_line_budget_block_boundaries_and_over_budget_blocks_whole() {
    let mut f = main_fake();
    let n: usize = 260;
    let first_plan = (1..=n)
        .map(|i| format!("[ ] first line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let second_plan = (1..=n)
        .map(|i| format!("[ ] second line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    f.put(
        "signup-city/scope/find-the-drop",
        scope_rec_fields(
            "find-the-drop",
            "First big scope",
            "in_hand",
            "unit#signup-city",
            vec![block("plan", &first_plan)],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "signup-city/scope/second-scope",
        scope_rec_fields(
            "second-scope",
            "Second big scope",
            "in_hand",
            "unit#signup-city",
            vec![block("plan", &second_plan)],
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let plan = paginate(out.as_bytes());
    assert_eq!(plan.count(), 2);
    let p1 = page_lines(out.as_bytes(), 1).join("\n");
    let p2 = page_lines(out.as_bytes(), 2).join("\n");
    assert!(p1.contains("  find-the-drop (part of the unit): First big scope"));
    assert!(p1.contains(&format!("      {n}. [ ] first line {n}")));
    assert!(!p1.contains("  second-scope (part of"), "p1:\n{p1}");
    assert!(p2.starts_with("  second-scope (part of the unit): Second big scope"));
    assert!(p2.contains(&format!("      {n}. [ ] second line {n}")));
    // A page beyond the plan refuses with the pinned page refusal.
    let (line, code) = refused(&f, load_job(&["signup-city", "3"], None, false));
    assert_eq!(
        line,
        "refused: load: page 3 is not a page of unit signup-city; read from 1 (ctx unit load signup-city 1)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    // Over byte budget: one huge block stays whole on its own page, next block on another page.
    let mut g = main_fake();
    let big_text = "x".repeat(1000);
    let huge_plan = (1..=50)
        .map(|i| format!("[ ] huge {i} {big_text}"))
        .collect::<Vec<_>>()
        .join("\n");
    g.put(
        "signup-city/scope/find-the-drop",
        scope_rec_fields(
            "find-the-drop",
            "Huge scope",
            "in_hand",
            "unit#signup-city",
            vec![block("plan", &huge_plan)],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    g.put(
        "signup-city/scope/tail-scope",
        scope_rec_fields(
            "tail-scope",
            "Tail scope",
            "in_hand",
            "unit#signup-city",
            vec![block("plan", "[ ] tail line")],
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    let out = out_of(&g, load_job(&["signup-city"], None, false));
    let plan = paginate(out.as_bytes());
    let huge_page = (1..=plan.count())
        .find(|p| {
            page_lines(out.as_bytes(), *p)
                .join("\n")
                .contains("Huge scope")
        })
        .expect("huge page");
    let tail_page = (1..=plan.count())
        .find(|p| {
            page_lines(out.as_bytes(), *p)
                .join("\n")
                .contains("Tail scope")
        })
        .expect("tail page");
    assert_ne!(huge_page, tail_page);
    let huge_text = page_lines(out.as_bytes(), huge_page).join("\n");
    assert!(huge_text.contains(&format!("      50. [ ] huge 50 {big_text}")));
    assert!(!huge_text.contains("Tail scope"));
}

#[test]
fn lane_load_pins_brief_handed_from_and_findings_without_lane_journal() {
    let mut f = Fake::new();
    f.put(
        "orders-csv",
        unit_rec(
            "A command that writes the month s orders as a CSV for the bookkeeper",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "orders-csv/scope/export-command",
        scope_rec_fields(
            "export-command",
            "A command export-orders --month=YYYY-MM writing date, number, customer, total",
            "in_hand",
            "unit#orders-csv",
            vec![line("criteria", &["make test passes with a fixture month"])],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "orders-csv/lane/write-export",
        rec(vec![
            block(
                "brief",
                "goal: Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed\nbranch: the workspace checkout on main at ea1054c2\nscope: write export-orders and its fixture test; done when make test passes\nreport: CHANGED :: cmd/export_orders.go, store/orders.go, export_orders_test.go\nreport: TESTS :: make test: 208 passed\nboundary: never use /tmp or any path outside the workspace",
            ),
            line("handed_from", &["unit#orders-csv/scope/export-command"]),
        ]),
    );
    f.put(
        "orders-csv/lane/write-export/journal/2026-12-25-event-1",
        rec(vec![
            line(
                "what",
                &["Order totals are stored in cents as integers; the CSV has to convert"],
            ),
            line("date", &["2026-12-25"]),
        ]),
    );
    let out = out_of(&f, load_job(&["orders-csv"], Some("write-export"), false));
    let expected = "\
lane write-export of unit orders-csv: Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed
  report sections: CHANGED, TESTS
HANDED FROM export-command: A command export-orders --month=YYYY-MM writing date, number, customer, total
  criteria: make test passes with a fixture month
FINDINGS
  none";
    assert_eq!(visible_text(&out), expected);
    assert!(!out.contains("Order totals are stored in cents"));
    let (line, code) = refused(&f, load_job(&["orders-csv"], Some("gone"), false));
    assert_eq!(
        line,
        "refused: load: lane gone names nothing in unit orders-csv"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
}

#[test]
fn lane_load_handed_from_waiting_scope_uses_waiting_text_without_a_waiting_section() {
    let mut f = Fake::new();
    f.put(
        "u",
        unit_rec(
            "Unit objective",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "u/scope/s",
        scope_rec_fields(
            "s",
            "Handed objective",
            "waiting",
            "unit#u",
            vec![block("plan", "[x] done\n[ ] next step")],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "u/note/n1",
        load_note(
            "one",
            &["unit#u/scope/s"],
            "in_front",
            "2026-12-25T09:11:00.000000Z",
        ),
    );
    f.put(
        "u/note/n2",
        load_note(
            "two",
            &["unit#u/scope/s"],
            "in_front",
            "2026-12-25T09:12:00.000000Z",
        ),
    );
    f.put(
        "u/note/n3",
        load_note(
            "three",
            &["unit#u/scope/s"],
            "let_go",
            "2026-12-25T09:13:00.000000Z",
        ),
    );
    f.put(
        "u/entry/2026-12-25-old",
        rec(vec![
            line("what", &["old entry"]),
            line("about", &["unit#u/scope/s"]),
            line("status", &["in_front"]),
            line("_born", &["2026-12-25T08:00:00.000000Z"]),
        ]),
    );
    f.put(
        "u/lane/l",
        rec(vec![
            block(
                "brief",
                "goal: Do the thing\nreport: CHANGED :: what changed",
            ),
            line("handed_from", &["unit#u/scope/s"]),
        ]),
    );
    let out = out_of(&f, load_job(&["u"], Some("l"), false));
    let text = visible_text(&out);
    assert_eq!(
        text,
        "lane l of unit u: Do the thing\n  report sections: CHANGED\nHANDED FROM s: Handed objective; next: next step; 2 notes\nFINDINGS\n  none"
    );
    assert!(!text.contains("WAITING"));

    // an in-hand handed-from scope stays as it was
    f.put(
        "u/scope/h",
        scope_rec_fields(
            "h",
            "In hand objective",
            "in_hand",
            "unit#u",
            vec![block("plan", "[ ] a step")],
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:02:00.000000Z",
        ),
    );
    f.put(
        "u/note/n4",
        load_note(
            "four",
            &["unit#u/scope/h"],
            "in_front",
            "2026-12-25T09:14:00.000000Z",
        ),
    );
    f.put(
        "u/lane/l2",
        rec(vec![
            block(
                "brief",
                "goal: In hand lane\nreport: CHANGED :: what changed",
            ),
            line("handed_from", &["unit#u/scope/h"]),
        ]),
    );
    let out2 = out_of(&f, load_job(&["u"], Some("l2"), false));
    assert_eq!(
        visible_text(&out2),
        "lane l2 of unit u: In hand lane\n  report sections: CHANGED\nHANDED FROM h: In hand objective\nFINDINGS\n  none"
    );
}

#[test]
fn load_refusals_are_pinned_for_missing_unit_bad_page_and_missing_lane() {
    let mut f = main_fake();
    let (msg, code) = refused(&f, load_job(&["ghost"], None, false));
    assert_eq!(
        msg,
        "refused: load: unit ghost names nothing; check the name (ctx unit list)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);

    let (msg, code) = refused(&f, load_job(&["signup-city", "two"], None, false));
    assert_eq!(
        msg,
        "refused: load: page two is not a page of unit signup-city; read from 1 (ctx unit load signup-city 1)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let (msg, code) = refused(&f, load_job(&["signup-city", "0"], None, false));
    assert_eq!(
        msg,
        "refused: load: page 0 is not a page of unit signup-city; read from 1 (ctx unit load signup-city 1)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    f.put(
        "signup-city/lane/gone-check",
        rec(vec![
            block("brief", "goal: x"),
            line("handed_from", &["unit#signup-city"]),
        ]),
    );
    let (msg, _code) = refused(&f, load_job(&["signup-city"], Some("absent"), false));
    assert_eq!(
        msg,
        "refused: load: lane absent names nothing in unit signup-city"
    );
}

#[test]
fn load_json_answers_the_sections_as_data() {
    let fake = main_fake();
    let out = out_of(&fake, load_job(&["signup-city"], None, true));
    assert!(out.ends_with('\n'));
    let body = out.trim_end_matches('\n');
    let expected = r#"{"unit":"signup-city","objective":"The welcome mail greets a reader with the city typed on the signup form","status":"active","part_of":null,"next":"the unit > find-the-drop","new_from_outside":[],"part_of_units":null,"ref_units":[],"in_hand":[{"slug":"find-the-drop","title":"find-the-drop","objective":"Find where the city is lost between the form and the welcome mail","criteria":"","description":"","details":"","status":"in_hand","part_of":"unit#signup-city","outcome":null,"dropped_why":null,"refs":[],"plan":[{"text":"find where the city is dropped","ticked":false},{"text":"copy city into the contact","ticked":false},{"text":"test the welcome mail with a city and with none","ticked":false}],"notes":[{"id":"n1","text":"The form posts city, but the subscribe handler copies only name and email into the contact record","said_by":"","about":["unit#signup-city/scope/find-the-drop"],"puts_right":null,"status":"in_front","left_why":null,"refs":[],"_born":"2026-12-25T09:02:00.000000Z","_changed":null,"_change":null,"_version":null}],"_born":"2026-12-25T09:01:00.000000Z","_changed":"2026-12-25T09:10:00.000000Z","_change":"not_said","_version":"1"}],"waiting":[{"slug":"unsubscribe-name","title":"unsubscribe-name","objective":"The unsubscribe page greets the reader by name","criteria":"","description":"","details":"","status":"waiting","part_of":"none","outcome":null,"dropped_why":null,"refs":[],"plan":[],"notes":[],"_born":"2026-12-25T09:03:00.000000Z","_changed":"2026-12-25T09:03:00.000000Z","_change":"not_said","_version":"1"}],"open_waits":[],"about_no_scope":[],"findings":[],"concluded_or_dropped":[],"old_entries":[],"rhythm":"rhythm none in force in signup-city: the design loop runs until the human confirms a rhythm (ctx rhythm list)","_born":"2026-12-25T09:00:00.000001Z","_changed":"2026-12-25T10:00:00.000000Z","_change":"not_said","_version":"1"}"#;
    assert_eq!(body, expected);

    let lane_fake = {
        let mut f = main_fake();
        f.put(
            "signup-city/lane/write-export",
            rec(vec![
                block(
                    "brief",
                    "goal: Do the thing\nreport: CHANGED :: what changed",
                ),
                line("handed_from", &["unit#signup-city/scope/find-the-drop"]),
            ]),
        );
        f
    };
    let lane_out = out_of(
        &lane_fake,
        load_job(&["signup-city"], Some("write-export"), true),
    );
    let lane_body = lane_out.trim_end_matches('\n');
    assert!(lane_body.starts_with(
        "{\"lane\":\"write-export\",\"unit\":\"signup-city\",\"goal\":\"Do the thing\""
    ));
    assert!(lane_body.contains("\"report_sections\":[\"CHANGED\"]"));
    assert!(lane_body.contains("\"handed_from\":{\"scope\":\"find-the-drop\","));
}

fn scope_row(name: &str, rec_text: String) -> ScopeRec {
    let rec = parse_record(rec_text.as_bytes()).expect("record parses");
    ScopeRec {
        name: name.as_bytes().to_vec(),
        key: format!("signup-city/scope/{name}").into_bytes(),
        bytes: rec_text.into_bytes(),
        rec,
    }
}

fn wait_row(id: &str, fields: Vec<Field>) -> (Vec<u8>, Vec<u8>, Record) {
    let text = rec(fields);
    let record = parse_record(text.as_bytes()).expect("record parses");
    (
        format!("signup-city/wait/{id}").into_bytes(),
        text.into_bytes(),
        record,
    )
}

#[test]
fn arrivals_show_until_the_owner_acts_and_name_child_and_read_at() {
    let unit_text = unit_rec(
        "A shop that takes orders from the corner",
        "active",
        Vec::new(),
        "2026-12-15T10:00:00.000000Z",
    );
    let unit_record = parse_record(unit_text.as_bytes()).expect("unit parses");
    let scope_old = scope_row(
        "orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "in_hand",
            "unit#corner-shop",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    let ready = wait_row(
        "w1",
        vec![
            line("on", &["unit"]),
            line("for", &["the export orders command"]),
            line("about", &["unit#corner-shop/scope/orders-export"]),
            line("status", &["arrived"]),
            line(
                "what",
                &["export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a"],
            ),
            line("read_at", &["unit#orders-csv"]),
            line("child", &["unit#orders-csv"]),
            line("_changed", &["2026-12-16T09:10:00.000000Z"]),
        ],
    );
    let shown = arrivals(
        b"corner-shop",
        &unit_record,
        std::slice::from_ref(&scope_old),
        std::slice::from_ref(&ready),
    );
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, b"handback".to_vec());
    assert_eq!(shown[0].on_phrase, b"on unit orders-csv".to_vec());
    assert_eq!(shown[0].about_label, b"orders-export".to_vec());
    assert_eq!(shown[0].time, b"2026-12-16 09:10 UTC".to_vec());
    assert_eq!(shown[0].read_at, b"unit#orders-csv".to_vec());

    // Pinned NEW FROM OUTSIDE lines through the load.
    let mut f = Fake::new();
    f.put(
        "corner-shop",
        unit_rec(
            "A shop that takes orders from the corner",
            "active",
            Vec::new(),
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/scope/orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "in_hand",
            "unit#corner-shop",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/wait/w1",
        rec(vec![
            line("on", &["unit"]),
            line("for", &["the export orders command"]),
            line("about", &["unit#corner-shop/scope/orders-export"]),
            line("status", &["arrived"]),
            line(
                "what",
                &["export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a"],
            ),
            line("read_at", &["unit#orders-csv"]),
            line("child", &["unit#orders-csv"]),
            line("_changed", &["2026-12-16T09:10:00.000000Z"]),
            line("_born", &["2026-12-15T11:00:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["corner-shop"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "NEW FROM OUTSIDE (shown until you act there)")
        .expect("new section");
    let expected = "\
NEW FROM OUTSIDE (shown until you act there)
  orders-export: handback on w1 (on unit orders-csv), 2026-12-16 09:10 UTC: export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a
    read at unit#orders-csv";
    assert_eq!(lines[at..at + 3].join("\n"), expected);

    // Owner acts in the scope after arrival: the wait clears.
    let scope_new = scope_row(
        "orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "in_hand",
            "unit#corner-shop",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-17T08:00:00.000000Z",
        ),
    );
    assert!(arrivals(
        b"corner-shop",
        &unit_record,
        &[scope_new],
        std::slice::from_ref(&ready)
    )
    .is_empty());
}

#[test]
fn a_finding_riding_arrival_shows_its_ruling_in_the_load() {
    let unit_record = parse_record(
        unit_rec(
            "A shop that takes orders from the corner",
            "active",
            Vec::new(),
            "2026-12-15T10:00:00.000000Z",
        )
        .as_bytes(),
    )
    .expect("unit parses");
    let ready = wait_row(
        "w2",
        vec![
            line("on", &["human"]),
            line("for", &["the ruling"]),
            line("status", &["arrived"]),
            line("finding", &["unit#corner-shop/finding/CITY"]),
            line("read_at", &["unit#corner-shop/finding/CITY"]),
            line("_changed", &["2026-12-16T09:10:00.000000Z"]),
        ],
    );
    // The owner's own wait arrived carries no child, so it never shows as new from outside.
    let shown = arrivals(
        b"corner-shop",
        &unit_record,
        &[],
        std::slice::from_ref(&ready),
    );
    assert!(shown.is_empty());

    let mut f = Fake::new();
    f.put(
        "corner-shop",
        unit_rec(
            "A shop that takes orders from the corner",
            "active",
            Vec::new(),
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/wait/w2",
        rec(vec![
            line("on", &["human"]),
            line("for", &["the ruling"]),
            line("status", &["arrived"]),
            line("finding", &["unit#corner-shop/finding/CITY"]),
            line("read_at", &["unit#corner-shop/finding/CITY"]),
            line("_changed", &["2026-12-16T09:10:00.000000Z"]),
            line("_born", &["2026-12-15T11:00:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["corner-shop"], None, false));
    assert!(!out.contains("NEW FROM OUTSIDE"));
}

#[test]
fn arrivals_show_child_arrivals_only_and_hide_the_owners_own_wait_arrived() {
    let unit_record = parse_record(
        unit_rec(
            "A shop that takes orders from the corner",
            "active",
            Vec::new(),
            "2026-12-15T10:00:00.000000Z",
        )
        .as_bytes(),
    )
    .expect("unit parses");
    let scope = scope_row(
        "orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "in_hand",
            "unit#corner-shop",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    let own = wait_row(
        "w1",
        vec![
            line("on", &["human"]),
            line("for", &["a ruling"]),
            line("about", &["unit#corner-shop/scope/orders-export"]),
            line("status", &["arrived"]),
            line("what", &["the owner's own ruling"]),
            line("_changed", &["2026-12-16T09:10:00.000000Z"]),
        ],
    );
    let lane = wait_row(
        "w2",
        vec![
            line("on", &["lane"]),
            line("for", &["the lane report"]),
            line("about", &["unit#corner-shop/scope/orders-export"]),
            line("status", &["arrived"]),
            line("what", &["the lane's answer"]),
            line("read_at", &["unit#corner-shop/lane/export-lane/report"]),
            line("child", &["unit#corner-shop/lane/export-lane"]),
            line("_changed", &["2026-12-16T09:11:00.000000Z"]),
        ],
    );
    let back = wait_row(
        "w3",
        vec![
            line("on", &["unit"]),
            line("for", &["the handback"]),
            line("about", &["unit#corner-shop/scope/orders-export"]),
            line("status", &["arrived"]),
            line("what", &["the handback came"]),
            line("read_at", &["unit#other-unit"]),
            line("child", &["unit#other-unit"]),
            line("_changed", &["2026-12-16T09:12:00.000000Z"]),
        ],
    );
    let shown = arrivals(
        b"corner-shop",
        &unit_record,
        std::slice::from_ref(&scope),
        &[own.clone(), lane.clone(), back.clone()],
    );
    assert_eq!(
        shown
            .iter()
            .map(|a| a.wait_id.clone())
            .collect::<Vec<Vec<u8>>>(),
        vec![b"w2".to_vec(), b"w3".to_vec()]
    );
    assert_eq!(shown[0].kind, b"lane return".to_vec());
    assert_eq!(shown[1].kind, b"handback".to_vec());

    let mut f = Fake::new();
    f.put(
        "corner-shop",
        unit_rec(
            "A shop that takes orders from the corner",
            "active",
            Vec::new(),
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/scope/orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "in_hand",
            "unit#corner-shop",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/wait/w1",
        rec(vec![
            line("on", &["human"]),
            line("for", &["a ruling"]),
            line("about", &["unit#corner-shop/scope/orders-export"]),
            line("status", &["arrived"]),
            line("what", &["the owner's own ruling"]),
            line("_changed", &["2026-12-16T09:10:00.000000Z"]),
            line("_born", &["2026-12-15T11:00:00.000000Z"]),
        ]),
    );
    for (id, child, on, what, changed) in [
        (
            "w2",
            "unit#corner-shop/lane/export-lane",
            "lane",
            "the lane's answer",
            "2026-12-16T09:11:00.000000Z",
        ),
        (
            "w3",
            "unit#other-unit",
            "unit",
            "the handback came",
            "2026-12-16T09:12:00.000000Z",
        ),
    ] {
        f.put(
            &format!("corner-shop/wait/{id}"),
            rec(vec![
                line("on", &[on]),
                line("for", &["what was awaited"]),
                line("about", &["unit#corner-shop/scope/orders-export"]),
                line("status", &["arrived"]),
                line("what", &[what]),
                line("child", &[child]),
                line("_changed", &[changed]),
                line("_born", &["2026-12-15T11:00:00.000000Z"]),
            ]),
        );
    }
    let out = out_of(&f, load_job(&["corner-shop"], None, false));
    assert!(out.contains("lane return on w2"));
    assert!(out.contains("handback on w3"));
    assert!(!out.contains("on w1"));
    assert!(!out.contains("the owner's own ruling"));
}

#[test]
fn arrivals_rule_covers_unit_wait_several_scopes_and_wait_does_not_turn_scope() {
    let unit_old_text = unit_rec(
        "A unit",
        "active",
        Vec::new(),
        "2026-12-15T10:00:00.000000Z",
    );
    let unit_old = parse_record(unit_old_text.as_bytes()).expect("unit");
    let unit_new_text = unit_rec(
        "A unit",
        "active",
        Vec::new(),
        "2026-12-17T10:00:00.000000Z",
    );
    let unit_new = parse_record(unit_new_text.as_bytes()).expect("unit");
    let s1_old = scope_row(
        "s1",
        scope_rec_fields(
            "s1",
            "One",
            "waiting",
            "unit#signup-city",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    let s1_new = scope_row(
        "s1",
        scope_rec_fields(
            "s1",
            "One",
            "waiting",
            "unit#signup-city",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-17T10:00:00.000000Z",
        ),
    );
    let s2_old = scope_row(
        "s2",
        scope_rec_fields(
            "s2",
            "Two",
            "waiting",
            "unit#signup-city",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    let s2_new = scope_row(
        "s2",
        scope_rec_fields(
            "s2",
            "Two",
            "waiting",
            "unit#signup-city",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-17T10:00:00.000000Z",
        ),
    );
    // Wait about no scope shows until the unit record changes after the arrival.
    let wait_none = wait_row(
        "w1",
        vec![
            line("on", &["unit"]),
            line("for", &["a ruling"]),
            line("status", &["arrived"]),
            line("what", &["the ruling"]),
            line("child", &["unit#signup-city"]),
            line("_changed", &["2026-12-16T09:00:00.000000Z"]),
        ],
    );
    assert_eq!(
        arrivals(
            b"signup-city",
            &unit_old,
            &[],
            std::slice::from_ref(&wait_none)
        )
        .len(),
        1
    );
    assert!(arrivals(b"signup-city", &unit_new, &[], &[wait_none]).is_empty());

    // Several scopes: show until every one of them has a newer _changed.
    let wait_many = wait_row(
        "w2",
        vec![
            line("on", &["unit"]),
            line("for", &["both answers"]),
            line(
                "about",
                &["unit#signup-city/scope/s1", "unit#signup-city/scope/s2"],
            ),
            line("status", &["arrived"]),
            line("what", &["both came"]),
            line("child", &["unit#other-unit"]),
            line("_changed", &["2026-12-16T09:00:00.000000Z"]),
        ],
    );
    assert_eq!(
        arrivals(
            b"signup-city",
            &unit_old,
            &[s1_new.clone(), s2_old.clone()],
            std::slice::from_ref(&wait_many)
        )
        .len(),
        1
    );
    assert_eq!(
        arrivals(
            b"signup-city",
            &unit_old,
            &[s1_old.clone(), s2_new.clone()],
            std::slice::from_ref(&wait_many)
        )
        .len(),
        1
    );
    assert!(arrivals(
        b"signup-city",
        &unit_old,
        &[s1_new.clone(), s2_new.clone()],
        &[wait_many]
    )
    .is_empty());

    // Lane return wait: child lane, on lane phrase, read at the report address.
    let lane_wait = wait_row(
        "w3",
        vec![
            line("on", &["lane"]),
            line("for", &["the lane report"]),
            line("about", &["unit#signup-city/scope/s1"]),
            line("status", &["arrived"]),
            line("what", &["done"]),
            line("read_at", &["unit#signup-city/lane/write-export/report"]),
            line("child", &["unit#signup-city/lane/write-export"]),
            line("_changed", &["2026-12-16T09:00:00.000000Z"]),
        ],
    );
    let lane_shown = arrivals(
        b"signup-city",
        &unit_old,
        std::slice::from_ref(&s1_old),
        &[lane_wait],
    );
    assert_eq!(lane_shown.len(), 1);
    assert_eq!(lane_shown[0].kind, b"lane return".to_vec());
    assert_eq!(lane_shown[0].on_phrase, b"on lane write-export".to_vec());
    assert_eq!(
        lane_shown[0].read_at,
        b"unit#signup-city/lane/write-export/report".to_vec()
    );

    // A wait about a waiting scope does not turn it in hand: the load shows it under WAITING.
    let mut f = main_fake();
    f.put(
        "signup-city",
        unit_rec(
            "The welcome mail greets a reader with the city typed on the signup form",
            "active",
            Vec::new(),
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.keys.remove("signup-city/scope/find-the-drop");
    f.put(
        "signup-city/scope/unsubscribe-name",
        scope_rec_fields(
            "unsubscribe-name",
            "The unsubscribe page greets the reader by name",
            "waiting",
            "none",
            Vec::new(),
            "2026-12-15T09:00:00.000000Z",
            "2026-12-15T10:00:00.000000Z",
        ),
    );
    f.put(
        "signup-city/wait/w1",
        rec(vec![
            line("on", &["human"]),
            line("for", &["a word"]),
            line("about", &["unit#signup-city/scope/unsubscribe-name"]),
            line("status", &["arrived"]),
            line("what", &["here it is"]),
            line("_changed", &["2026-12-16T09:00:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let lines = visible_lines(&out);
    assert!(lines.iter().any(|l| l == "WAITING (one line each)"));
    assert!(lines.iter().any(|l| l
        == "  unsubscribe-name (part of nothing): The unsubscribe page greets the reader by name"));
    assert!(!lines.iter().any(|l| l == "IN HAND"));
    assert!(lines
        .iter()
        .any(|l| l == "OPEN WAITS" || l == "WAITING (one line each)"));
}

#[test]
fn load_findings_all_whole_and_lane_load_reads_unit_findings() {
    let mut f = main_fake();
    f.put(
        "signup-city/finding/HOLIDAY_DAYS",
        rec(vec![
            line("title", &["Holiday days"]),
            line(
                "statement",
                &["Each person has 25 days of paid leave a year"],
            ),
            line("reason", &["the contract says 26 days; 25 was misread"]),
            line("ruled_out", &["Storing the raw typed string"]),
            line("settled_in", &["unit#signup-city/scope/find-the-drop"]),
            line("said_by", &["human"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:04:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/COUNTER_LOCK",
        rec(vec![
            line(
                "statement",
                &["The counter is read and raised under a row lock"],
            ),
            line("reason", &["two sends could interleave"]),
            line("status", &["withdrawn"]),
            line("withdrawn_why", &["settled too early: one connection"]),
            line("_born", &["2026-12-25T09:05:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/OLD_ONE",
        rec(vec![
            line("statement", &["A replaced finding is not loaded"]),
            line("status", &["replaced"]),
            line("successor", &["unit#signup-city/finding/HOLIDAY_DAYS"]),
            line("_born", &["2026-12-25T09:06:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "FINDINGS")
        .expect("findings");
    let expected = "\
FINDINGS
  HOLIDAY_DAYS: Each person has 25 days of paid leave a year
    status: stands
    why: the contract says 26 days; 25 was misread
    ruled out: Storing the raw typed string
    settled in: find-the-drop
    said by: human";
    assert_eq!(lines[at..at + 7].join("\n"), expected);
    assert!(!out.contains("A replaced finding is not loaded"));
    assert!(!out.contains("COUNTER_LOCK"));

    f.put(
        "signup-city/lane/write-export",
        rec(vec![
            block(
                "brief",
                "goal: Do the thing\nreport: CHANGED :: what changed",
            ),
            line("handed_from", &["unit#signup-city/scope/find-the-drop"]),
        ]),
    );
    let lane_out = out_of(&f, load_job(&["signup-city"], Some("write-export"), false));
    let lane_lines = visible_lines(&lane_out);
    let at = lane_lines
        .iter()
        .position(|l| l == "FINDINGS")
        .expect("lane findings");
    assert_eq!(lane_lines[at..at + 7].join("\n"), expected);
    assert!(!lane_out.contains("A replaced finding is not loaded"));
    assert!(!lane_out.contains("COUNTER_LOCK"));
}

#[test]
fn load_findings_print_references_after_said_by_and_never_digests() {
    let mut f = main_fake();
    f.put(
        "signup-city/finding/CITY_OPTIONAL",
        rec(vec![
            line("statement", &["The city on the welcome mail is optional"]),
            line("reason", &["the form lets a reader leave it empty"]),
            line("ruled_out", &["Requiring the city"]),
            line("settled_in", &["unit#signup-city/scope/find-the-drop"]),
            line("said_by", &["human"]),
            line("digests", &["unit#signup-city/note/n1"]),
            line("status", &["stands"]),
            line("ref", &["unit#signup-city/finding/CITY_OPTIONAL"]),
            line("ref", &["file#web/src/signup.ts"]),
            line("_born", &["2026-12-25T09:04:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/CITY_REF",
        rec(vec![
            line("statement", &["Grounded in the form"]),
            line("said_by", &["human"]),
            line("settled_in", &["unit#signup-city/scope/find-the-drop"]),
            line("status", &["stands"]),
            line("ref", &["unit#signup-city/finding/CITY_OPTIONAL"]),
            line("ref", &["file#web/src/signup.ts"]),
            line("_born", &["2026-12-25T09:05:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/NO_REFS",
        rec(vec![
            line("statement", &["No grounding lines"]),
            line("settled_in", &["unit#signup-city/scope/find-the-drop"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:06:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/REF_AFTER_SETTLED",
        rec(vec![
            line("statement", &["No said by, one ref"]),
            line("settled_in", &["unit#signup-city/scope/find-the-drop"]),
            line("status", &["stands"]),
            line("ref", &["file#web/src/signup.ts"]),
            line("_born", &["2026-12-25T09:07:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "FINDINGS")
        .expect("findings");
    let expected = "\
FINDINGS
  CITY_OPTIONAL: The city on the welcome mail is optional
    status: stands
    why: the form lets a reader leave it empty
    ruled out: Requiring the city
    settled in: find-the-drop
    said by: human
    refs: unit#signup-city/finding/CITY_OPTIONAL, file#web/src/signup.ts
  CITY_REF: Grounded in the form
    status: stands
    settled in: find-the-drop
    said by: human
    refs: unit#signup-city/finding/CITY_OPTIONAL, file#web/src/signup.ts
  NO_REFS: No grounding lines
    status: stands
    settled in: find-the-drop
  REF_AFTER_SETTLED: No said by, one ref
    status: stands
    settled in: find-the-drop
    refs: file#web/src/signup.ts";
    assert_eq!(lines[at..at + 20].join("\n"), expected);
    assert!(!out.contains("digests"), "{out}");
    assert!(!out.contains("note/n1"), "{out}");

    // The lane load prints the findings' references the same way.
    f.put(
        "signup-city/lane/write-export",
        rec(vec![
            block(
                "brief",
                "goal: Do the thing\nreport: CHANGED :: what changed",
            ),
            line("handed_from", &["unit#signup-city/scope/find-the-drop"]),
        ]),
    );
    let lane_out = out_of(&f, load_job(&["signup-city"], Some("write-export"), false));
    let lane_lines = visible_lines(&lane_out);
    let at = lane_lines
        .iter()
        .position(|l| l == "FINDINGS")
        .expect("lane findings");
    assert_eq!(lane_lines[at..at + 20].join("\n"), expected);
    assert!(!lane_out.contains("digests"), "{lane_out}");
    assert!(!lane_out.contains("note/n1"), "{lane_out}");
}

#[test]
fn load_finding_details_prints_mark_present_and_never_the_text_in_main_lane_and_ride() {
    let mut f = main_fake();
    f.put(
        "signup-city/finding/WITH_DETAILS",
        rec(vec![
            line("statement", &["The depth rule"]),
            line("reason", &["because"]),
            line("status", &["stands"]),
            block("details", "the hidden body of the finding"),
            line("_born", &["2026-12-25T09:07:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/PLAIN",
        rec(vec![
            line("statement", &["Plain finding"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:08:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/lane/write-export",
        rec(vec![
            block(
                "brief",
                "goal: Do the thing\nreport: CHANGED :: what changed",
            ),
            line("handed_from", &["unit#signup-city/scope/find-the-drop"]),
        ]),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "  WITH_DETAILS: The depth rule")
        .expect("finding with details");
    let expected = "  WITH_DETAILS: The depth rule\n    status: stands\n    why: because\n    settled in: no scope\n    details: present\n  PLAIN: Plain finding\n    status: stands\n    settled in: no scope";
    assert_eq!(lines[at..at + 8].join("\n"), expected);
    assert!(!out.contains("the hidden body of the finding"), "{out}");
    assert_eq!(out.matches("details: present").count(), 1, "{out}");

    let lane_out = out_of(&f, load_job(&["signup-city"], Some("write-export"), false));
    let lane_lines = visible_lines(&lane_out);
    let at = lane_lines
        .iter()
        .position(|l| l == "  WITH_DETAILS: The depth rule")
        .expect("lane finding with details");
    assert_eq!(lane_lines[at..at + 8].join("\n"), expected);
    assert!(
        !lane_out.contains("the hidden body of the finding"),
        "{lane_out}"
    );

    let mut ride = Fake::new();
    ride.put(
        "main-unit",
        unit_rec(
            "The unit that reads another",
            "active",
            vec![line("ref_units", &["unit#team-handbook"])],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    ride.put(
        "team-handbook",
        unit_rec(
            "The house handbook",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000000Z",
        ),
    );
    ride.put(
        "team-handbook/finding/STYLE",
        rec(vec![
            line("statement", &["The style guide is settled"]),
            line("status", &["stands"]),
            block("details", "the ride hidden body"),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    let ride_out = out_of(&ride, load_job(&["main-unit"], None, false));
    assert!(
        visible_text(&ride_out).contains(
            "REFERENCED team-handbook (read only)\n  unit#team-handbook/finding/STYLE: The style guide is settled; details: present"
        ),
        "{ride_out}"
    );
    assert!(!ride_out.contains("the ride hidden body"), "{ride_out}");
}

#[test]
fn load_json_finding_carries_has_details_and_never_the_text() {
    let mut f = Fake::new();
    f.put(
        "u",
        unit_rec(
            "The unit that reads and belongs",
            "active",
            vec![
                line("part_of", &["unit#v/scope/s"]),
                line("ref_units", &["unit#w"]),
            ],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "u/finding/WITH_DETAILS",
        rec(vec![
            line("statement", &["A fact with depth"]),
            line("status", &["stands"]),
            block("details", "local hidden body"),
            line("_born", &["2026-12-25T09:07:00.000000Z"]),
        ]),
    );
    f.put(
        "u/finding/PLAIN",
        rec(vec![
            line("statement", &["A plain fact"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:08:00.000000Z"]),
        ]),
    );
    f.put(
        "v",
        unit_rec(
            "The parent unit",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000000Z",
        ),
    );
    f.put(
        "v/scope/s",
        scope_rec_fields(
            "s",
            "Parent scope",
            "in_hand",
            "unit#v",
            Vec::new(),
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "v/finding/PARENT_FACT",
        rec(vec![
            line("statement", &["The parent fact stands"]),
            line("status", &["stands"]),
            block("details", "parent hidden body"),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    f.put(
        "w",
        unit_rec(
            "The referenced unit",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000000Z",
        ),
    );
    f.put(
        "w/finding/STYLE",
        rec(vec![
            line("statement", &["The style guide is settled"]),
            line("status", &["stands"]),
            block("details", "ride hidden body"),
            line("_born", &["2026-12-25T09:03:00.000000Z"]),
        ]),
    );
    f.put(
        "w/finding/PLAIN_RIDE",
        rec(vec![
            line("statement", &["A plain riding finding"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:04:00.000000Z"]),
        ]),
    );
    let json = out_of(&f, load_job(&["u"], None, true));
    assert!(
        json.contains("\"name\":\"WITH_DETAILS\",\"statement\":\"A fact with depth\",\"said_by\":null,\"reason\":null,\"ruled_out\":null,\"settled_in\":null,\"digests\":[],\"status\":\"stands\",\"successor\":null,\"withdrawn_why\":null,\"refs\":[],\"has_details\":true,\"_born\""),
        "{json}"
    );
    assert!(
        json.contains("\"name\":\"PLAIN\",\"statement\":\"A plain fact\",\"said_by\":null,\"reason\":null,\"ruled_out\":null,\"settled_in\":null,\"digests\":[],\"status\":\"stands\",\"successor\":null,\"withdrawn_why\":null,\"refs\":[],\"has_details\":false,\"_born\""),
        "{json}"
    );
    assert!(
        json.contains("\"name\":\"PARENT_FACT\",\"status\":\"stands\",\"statement\":\"The parent fact stands\",\"has_details\":true,\"_born\""),
        "{json}"
    );
    assert!(
        json.contains("\"name\":\"STYLE\",\"status\":\"stands\",\"statement\":\"The style guide is settled\",\"has_details\":true,\"_born\""),
        "{json}"
    );
    assert!(
        json.contains("\"name\":\"PLAIN_RIDE\",\"status\":\"stands\",\"statement\":\"A plain riding finding\",\"has_details\":false,\"_born\""),
        "{json}"
    );
    for text in [
        "local hidden body",
        "parent hidden body",
        "ride hidden body",
    ] {
        assert!(!json.contains(text), "{text} leaked into {json}");
    }
}

#[test]
fn load_in_hand_scope_prints_refs_line_after_notes_and_other_scope_lines_stay() {
    let mut f = Fake::new();
    f.put(
        "u",
        unit_rec(
            "Scope refs unit",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "u/scope/h",
        scope_rec_fields(
            "h",
            "In hand aim",
            "in_hand",
            "unit#u",
            vec![
                line("criteria", &["the criteria"]),
                block("plan", "[ ] step one"),
                line("ref", &["unit#u/entry/2026-12-20-decision"]),
                line("ref", &["file#web/src/signup.ts"]),
            ],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "u/note/n1",
        load_note(
            "a note about h",
            &["unit#u/scope/h"],
            "in_front",
            "2026-12-25T09:02:00.000000Z",
        ),
    );
    f.put(
        "u/scope/h2",
        scope_rec_fields(
            "h2",
            "In hand bare",
            "in_hand",
            "unit#u",
            vec![block("plan", "[ ] step two")],
            "2026-12-25T09:03:00.000000Z",
            "2026-12-25T09:03:00.000000Z",
        ),
    );
    f.put(
        "u/scope/w",
        scope_rec_fields(
            "w",
            "Waiting with refs",
            "waiting",
            "unit#u",
            vec![line("ref", &["file#web/src/wait.ts"])],
            "2026-12-25T09:04:00.000000Z",
            "2026-12-25T09:04:00.000000Z",
        ),
    );
    f.put(
        "u/scope/c",
        scope_rec_fields(
            "c",
            "Concluded with refs",
            "concluded",
            "unit#u",
            vec![
                line("outcome", &["done"]),
                line("ref", &["file#web/src/c.ts"]),
            ],
            "2026-12-25T09:05:00.000000Z",
            "2026-12-25T09:05:00.000000Z",
        ),
    );
    f.put(
        "u/scope/d",
        scope_rec_fields(
            "d",
            "Dropped with refs",
            "dropped",
            "unit#u",
            vec![
                line("dropped_why", &["the human: later"]),
                line("ref", &["file#web/src/d.ts"]),
            ],
            "2026-12-25T09:06:00.000000Z",
            "2026-12-25T09:06:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["u"], None, false));
    let lines = visible_lines(&out);
    let in_hand = lines.iter().position(|l| l == "IN HAND").expect("in hand");
    let expected_in_hand = "\
IN HAND
  h (part of the unit): In hand aim
    criteria: the criteria
    plan:
      1. [ ] step one
    note n1: a note about h
    refs: unit#u/entry/2026-12-20-decision, file#web/src/signup.ts
  h2 (part of the unit): In hand bare
    plan:
      1. [ ] step two";
    assert_eq!(lines[in_hand..in_hand + 10].join("\n"), expected_in_hand);
    let waiting = lines
        .iter()
        .position(|l| l == "WAITING (one line each)")
        .expect("waiting");
    assert_eq!(
        lines[waiting + 1],
        "  w (part of the unit): Waiting with refs"
    );
    let concluded = lines
        .iter()
        .position(|l| l == "CONCLUDED OR DROPPED (one line each)")
        .expect("concluded");
    assert_eq!(
        lines[concluded + 1..concluded + 3].join("\n"),
        "  [concluded] c: done\n  [dropped] d: the human: later"
    );
    // Waiting, concluded, and dropped lines print no refs line.
    assert!(!out.contains("wait.ts"), "{out}");
    assert!(!out.contains("c.ts"), "{out}");
    assert!(!out.contains("d.ts"), "{out}");
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("    refs:")).count(),
        1,
        "{out}"
    );
}

#[test]
fn referenced_unit_ride_prints_no_references_and_keeps_full_addresses() {
    let mut f = Fake::new();
    f.put(
        "main-unit",
        unit_rec(
            "The unit that reads another",
            "active",
            vec![line("ref_units", &["unit#team-handbook"])],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "team-handbook",
        unit_rec(
            "The house handbook",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/finding/STYLE",
        rec(vec![
            line("statement", &["The style guide is settled"]),
            line("status", &["stands"]),
            line("ref", &["unit#team-handbook/entry/2026-12-20-style"]),
            line("ref", &["file#docs/style.md"]),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["main-unit"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "REFERENCED team-handbook (read only)")
        .expect("ref unit section");
    assert_eq!(
        lines[at..at + 2].join("\n"),
        "REFERENCED team-handbook (read only)\n  unit#team-handbook/finding/STYLE: The style guide is settled"
    );
    assert!(!out.contains("refs:"), "{out}");
    assert!(!out.contains("style.md"), "{out}");
}

#[test]
fn load_json_keeps_full_addresses_and_ref_keys_for_findings_and_scopes() {
    let mut f = main_fake();
    f.put(
        "signup-city/finding/CITY_OPTIONAL",
        rec(vec![
            line("statement", &["The city is optional"]),
            line("status", &["stands"]),
            line("ref", &["unit#signup-city/finding/CITY_OPTIONAL"]),
            line("ref", &["file#web/src/signup.ts"]),
            line("_born", &["2026-12-25T09:04:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/scope/find-the-drop",
        scope_rec_fields(
            "find-the-drop",
            "Find where the city is lost between the form and the welcome mail",
            "in_hand",
            "unit#signup-city",
            vec![line("ref", &["unit#signup-city/entry/2026-12-20-decision"])],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    let json = out_of(&f, load_job(&["signup-city"], None, true));
    assert!(
        json.contains(
            "\"refs\":[\"unit#signup-city/finding/CITY_OPTIONAL\",\"file#web/src/signup.ts\"]"
        ),
        "{json}"
    );
    assert!(
        json.contains("\"refs\":[\"unit#signup-city/entry/2026-12-20-decision\"]"),
        "{json}"
    );
    assert!(!json.contains("~/"), "{json}");
    assert!(
        json.contains("\"refs\":[],\"plan\":"),
        "the scope's refs still sit between part_of and plan: {json}"
    );
    assert!(
        json.contains("\"refs\":[\"unit#signup-city/finding/CITY_OPTIONAL\",\"file#web/src/signup.ts\"],\"has_details\":false,\"_born\""),
        "the finding's refs and has_details still sit after withdrawn_why and before the mechanical fields: {json}"
    );
}

#[test]
fn shorten_own_addresses_shortens_only_the_viewed_units_prefix_and_keeps_literal_paths() {
    use ctx_core::wire::load_text::shorten_own_addresses;
    let line = b"    refs: unit#signup-city/finding/CITY, unit#signup-city/entry/e1, unit#other/finding/X, file#web/a.ts, store#c/d, docs#r/s/x, ~/home/me, unit#signup-city, unit#signup-city-2/scope/s";
    assert_eq!(
        String::from_utf8(shorten_own_addresses(b"signup-city", line)).expect("utf8"),
        "    refs: ~/finding/CITY, ~/entry/e1, unit#other/finding/X, file#web/a.ts, store#c/d, docs#r/s/x, ~/home/me, unit#signup-city, unit#signup-city-2/scope/s"
    );
    let prose = b"the home path ~/notes stays and unit#signup-city/note/n1 shortens";
    assert_eq!(
        String::from_utf8(shorten_own_addresses(b"signup-city", prose)).expect("utf8"),
        "the home path ~/notes stays and ~/note/n1 shortens"
    );
    assert_eq!(
        shorten_own_addresses(b"signup-city", b"plain line"),
        b"plain line"
    );
    assert_eq!(shorten_own_addresses(b"", b"unit#/x"), b"unit#/x");
}

#[test]
fn legend_line_names_the_viewed_units_prefix_and_ends_the_map_block() {
    use ctx_core::wire::load_text::legend_line;
    assert_eq!(
        String::from_utf8(legend_line(b"signup-city")).expect("utf8"),
        "legend: ~/ stands for unit#signup-city/ (ctx unit get prints the full address)\n\n"
    );
}

#[test]
fn load_findings_show_not_said_as_plain_words_and_json_maps_it() {
    let mut f = main_fake();
    f.put(
        "signup-city/finding/SILENT",
        rec(vec![
            line("statement", &["A silent finding"]),
            line("reason", &["not_said"]),
            line("settled_in", &["unit#signup-city"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:04:00.000000Z"]),
        ]),
    );
    f.put(
        "signup-city/finding/GONE",
        rec(vec![
            line("statement", &["A withdrawn one"]),
            line("reason", &["not_said"]),
            line("withdrawn_why", &["not_said"]),
            line("status", &["withdrawn"]),
            line("_born", &["2026-12-25T09:05:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    assert!(out.contains("    why: not said\n"), "{out}");
    assert!(!out.contains("not_said"), "{out}");
    assert!(!out.contains("GONE"), "{out}");
    let json = out_of(&f, load_job(&["signup-city"], None, true));
    assert!(json.contains("\"reason\":\"not said\""), "{json}");
    assert!(!json.contains("\"reason\":\"not_said\""), "{json}");
}

#[test]
fn load_ref_units_ride_in_as_scope_lines_and_finding_first_lines() {
    let mut f = Fake::new();
    f.put(
        "main-unit",
        unit_rec(
            "The unit that reads another",
            "active",
            vec![line(
                "ref_units",
                &["unit#team-handbook", "unit#main-unit", "unit#gone-unit"],
            )],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "team-handbook",
        unit_rec(
            "The house handbook",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/style-guide",
        scope_rec_fields(
            "style-guide",
            "Follow the house style",
            "waiting",
            "unit#team-handbook",
            Vec::new(),
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/finding/STYLE",
        rec(vec![
            line("statement", &["The style guide is settled"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    f.put(
        "team-handbook/finding/OLD_STYLE",
        rec(vec![
            line("statement", &["A replaced finding rides not"]),
            line("status", &["replaced"]),
            line("_born", &["2026-12-25T09:03:00.000000Z"]),
        ]),
    );
    f.put(
        "team-handbook/finding/GONE_STYLE",
        rec(vec![
            line("statement", &["A withdrawn finding rides not"]),
            line("status", &["withdrawn"]),
            line("_born", &["2026-12-25T09:04:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["main-unit"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "REFERENCED team-handbook (read only)")
        .expect("ref unit section");
    let expected = "\
REFERENCED team-handbook (read only)
  unit#team-handbook/scope/style-guide: Follow the house style
  unit#team-handbook/finding/STYLE: The style guide is settled";
    assert_eq!(lines[at..at + 3].join("\n"), expected);
    assert!(!out.contains("PART OF team-handbook"));
    assert!(!out.contains("PART OF main-unit"));
    assert!(!out.contains("gone-unit"));
    assert!(!out.contains("A replaced finding rides not"));
    assert!(!out.contains("A withdrawn finding rides not"));
}

#[test]
fn referenced_unit_ride_waiting_scope_shows_waiting_text_and_notes_count() {
    let mut f = Fake::new();
    f.put(
        "main-unit",
        unit_rec(
            "The unit that reads another",
            "active",
            vec![line("ref_units", &["unit#team-handbook"])],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "team-handbook",
        unit_rec(
            "The house handbook",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/style-guide",
        scope_rec_fields(
            "style-guide",
            "Follow the house style",
            "waiting",
            "unit#team-handbook",
            vec![block("plan", "[x] read it\n[ ] write the headings")],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/no-plan",
        scope_rec_fields(
            "no-plan",
            "No plan yet",
            "waiting",
            "unit#team-handbook",
            Vec::new(),
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:02:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/in-hand",
        scope_rec_fields(
            "in-hand",
            "In hand ride aim",
            "in_hand",
            "unit#team-handbook",
            vec![block("plan", "[ ] a ride plan line")],
            "2026-12-25T09:03:00.000000Z",
            "2026-12-25T09:03:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/done",
        scope_rec_fields(
            "done",
            "Done aim",
            "concluded",
            "unit#team-handbook",
            vec![line("outcome", &["Done"])],
            "2026-12-25T09:04:00.000000Z",
            "2026-12-25T09:04:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/dropped",
        scope_rec_fields(
            "dropped",
            "Dropped aim",
            "dropped",
            "unit#team-handbook",
            vec![line("dropped_why", &["later"])],
            "2026-12-25T09:05:00.000000Z",
            "2026-12-25T09:05:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/scope/bare",
        scope_rec_fields(
            "bare",
            "Bare aim",
            "waiting",
            "unit#team-handbook",
            Vec::new(),
            "2026-12-25T09:06:00.000000Z",
            "2026-12-25T09:06:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/note/n1",
        load_note(
            "one",
            &["unit#team-handbook/scope/style-guide"],
            "in_front",
            "2026-12-25T09:11:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/note/n2",
        load_note(
            "two",
            &[
                "unit#team-handbook/scope/style-guide",
                "unit#team-handbook/scope/no-plan",
            ],
            "in_front",
            "2026-12-25T09:12:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/note/n3",
        load_note(
            "three",
            &["unit#team-handbook/scope/style-guide"],
            "let_go",
            "2026-12-25T09:13:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/note/n4",
        load_note(
            "four",
            &["unit#team-handbook/scope/in-hand"],
            "in_front",
            "2026-12-25T09:14:00.000000Z",
        ),
    );
    f.put(
        "team-handbook/finding/STYLE",
        rec(vec![
            line("statement", &["The style guide is settled"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:16:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["main-unit"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "REFERENCED team-handbook (read only)")
        .expect("ref unit section");
    let expected = [
        "REFERENCED team-handbook (read only)",
        "  unit#team-handbook/scope/style-guide: Follow the house style; next: write the headings; 2 notes",
        "  unit#team-handbook/scope/no-plan: No plan yet; 1 note",
        "  unit#team-handbook/scope/in-hand: In hand ride aim",
        "  unit#team-handbook/scope/done: Done aim",
        "  unit#team-handbook/scope/dropped: Dropped aim",
        "  unit#team-handbook/scope/bare: Bare aim",
        "  unit#team-handbook/finding/STYLE: The style guide is settled",
    ];
    assert_eq!(&lines[at..at + expected.len()], &expected);
    assert!(!out.contains("a ride plan line"));
}

#[test]
fn load_next_line_equals_the_unit_list_derived_next() {
    fn list_next(f: &Fake, unit: &str) -> String {
        let job = Job::Units(Units {
            caller: Caller::default(),
            form: ListForm::One(unit.as_bytes().to_vec()),
            record: true,
        });
        let (d, data) = run(f, &job);
        let plan = match d {
            Decision::Planned(p) => p,
            other => panic!("expected planned, got {}", describe(&other)),
        };
        let wire = match job.answer(&data, &plan, &Landing::all()) {
            Some(Answer::Units { wire }) => String::from_utf8(wire).expect("utf8"),
            other => panic!("expected units answer, got {other:?}"),
        };
        let key = "\"next_move\":";
        let at = wire.find(key).expect("next_move") + key.len();
        let rest = &wire[at..];
        if rest.starts_with("null") {
            "no open scope".to_string()
        } else {
            let start = rest.find('"').expect("quote") + 1;
            let end = start + rest[start..].find('"').expect("quote end");
            rest[start..end].to_string()
        }
    }
    fn load_next(f: &Fake, unit: &str) -> String {
        let out = out_of(f, load_job(&[unit], None, false));
        visible_lines(&out)
            .into_iter()
            .find(|l| l.starts_with("next: "))
            .expect("next line")
            .trim_start_matches("next: ")
            .to_string()
    }
    // in hand
    let hand = main_fake();
    assert_eq!(load_next(&hand, "signup-city"), "the unit > find-the-drop");
    assert_eq!(
        list_next(&hand, "signup-city"),
        load_next(&hand, "signup-city")
    );
    // waiting
    let mut waiting = main_fake();
    waiting.keys.remove("signup-city/scope/find-the-drop");
    assert_eq!(
        load_next(&waiting, "signup-city"),
        "nothing > unsubscribe-name"
    );
    assert_eq!(
        list_next(&waiting, "signup-city"),
        load_next(&waiting, "signup-city")
    );
    // none
    let mut none = Fake::new();
    none.put(
        "solo",
        unit_rec(
            "A unit with no scope",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    assert_eq!(load_next(&none, "solo"), "no open scope");
    assert_eq!(list_next(&none, "solo"), load_next(&none, "solo"));
}

#[test]
fn load_part_of_shows_the_referenced_parent_unit_compactly() {
    let mut f = Fake::new();
    f.put(
        "corner-shop",
        unit_rec(
            "Take orders from the corner shop",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/scope/orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "in_hand",
            "unit#corner-shop",
            Vec::new(),
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/finding/PARENT_FACT",
        rec(vec![
            line("statement", &["The parent fact stands"]),
            line("status", &["stands"]),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    f.put(
        "orders-csv",
        unit_rec(
            "Write the orders CSV",
            "active",
            vec![line("part_of", &["unit#corner-shop/scope/orders-export"])],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["orders-csv"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "PART OF corner-shop orders-export")
        .expect("part of section");
    let expected = "\
PART OF corner-shop orders-export
  unit#corner-shop/scope/orders-export: Take orders out as a CSV
  unit#corner-shop/finding/PARENT_FACT: The parent fact stands";
    assert_eq!(lines[at..at + 3].join("\n"), expected);
}

#[test]
fn part_of_parent_ride_waiting_scope_shows_waiting_text_and_note_count() {
    let mut f = Fake::new();
    f.put(
        "corner-shop",
        unit_rec(
            "Take orders from the corner shop",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/scope/orders-export",
        scope_rec_fields(
            "orders-export",
            "Take orders out as a CSV",
            "waiting",
            "unit#corner-shop",
            vec![block("plan", "[x] read the orders\n[ ] write the CSV")],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:10:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/note/n1",
        load_note(
            "one note about the export",
            &["unit#corner-shop/scope/orders-export"],
            "in_front",
            "2026-12-25T09:11:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/note/n2",
        load_note(
            "a note let go",
            &["unit#corner-shop/scope/orders-export"],
            "let_go",
            "2026-12-25T09:12:00.000000Z",
        ),
    );
    f.put(
        "corner-shop/finding/PARENT_FACT",
        rec(vec![
            line("statement", &["The parent fact stands"]),
            line("status", &["stands"]),
            block("details", "the hidden parent body"),
            line("_born", &["2026-12-25T09:02:00.000000Z"]),
        ]),
    );
    f.put(
        "orders-csv",
        unit_rec(
            "Write the orders CSV",
            "active",
            vec![line("part_of", &["unit#corner-shop/scope/orders-export"])],
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["orders-csv"], None, false));
    let lines = visible_lines(&out);
    let at = lines
        .iter()
        .position(|l| l == "PART OF corner-shop orders-export")
        .expect("part of section");
    let expected = [
        "PART OF corner-shop orders-export",
        "  unit#corner-shop/scope/orders-export: Take orders out as a CSV; next: write the CSV; 1 note",
        "  unit#corner-shop/finding/PARENT_FACT: The parent fact stands; details: present",
    ];
    assert_eq!(&lines[at..at + expected.len()], &expected);
    assert!(!out.contains("the hidden parent body"), "{out}");
}

#[test]
fn open_wait_shows_once_under_open_waits_naming_the_scope_it_is_about_by_id() {
    let mut f = main_fake();
    f.put(
        "signup-city/wait/w1",
        rec(vec![
            line("on", &["human"]),
            line("for", &["the copy"]),
            line("about", &["unit#signup-city/scope/find-the-drop"]),
            line("status", &["open"]),
            line("_born", &["2026-12-25T09:05:00.000000Z"]),
        ]),
    );
    let out = out_of(&f, load_job(&["signup-city"], None, false));
    let lines = visible_lines(&out);
    let wait_lines: Vec<&String> = lines.iter().filter(|l| l.contains("w1")).collect();
    assert_eq!(wait_lines.len(), 1, "{out}");
    assert!(
        wait_lines[0].starts_with("  w1 on human, for the copy (about find-the-drop)"),
        "{:?}",
        wait_lines[0]
    );
    let open = lines
        .iter()
        .position(|l| l == "OPEN WAITS")
        .expect("open waits section");
    let in_hand = lines
        .iter()
        .position(|l| l == "IN HAND")
        .expect("in hand section");
    let wait_at = lines
        .iter()
        .position(|l| l.contains("w1"))
        .expect("wait line");
    assert!(wait_at > open && wait_at > in_hand);
    assert!(!lines.iter().any(|l| l.contains("    wait w1")));
    let json = out_of(&f, load_job(&["signup-city"], None, true));
    assert!(json.contains("\"open_waits\":[{\"id\":\"w1\""), "{json}");
    assert!(!json.contains("\"waits\":["), "{json}");
}

#[test]
fn refs_tagged_builds_the_read_only_reference_view_under_each_units_section() {
    let units = vec![
        (
            b"ref-one".to_vec(),
            b"state\tunit ref-one: One\nstate\t  status: active\n".to_vec(),
        ),
        (b"ref-two".to_vec(), b"state\tunit ref-two: Two\n".to_vec()),
    ];
    let tagged = refs_tagged(&units);
    let text = String::from_utf8(tagged).expect("utf8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "ref ref-one\t# === REF UNIT: ref-one (READ-ONLY) ==="
    );
    assert_eq!(
        lines[1],
        "ref ref-one\t# NOTICE: Read-only reference context. Do not edit, resolve, or append entries here."
    );
    assert!(lines.contains(&"ref ref-one\tunit ref-one: One"));
    assert!(lines.contains(&"ref ref-one\t  status: active"));
    assert!(lines.contains(&"ref ref-two\t# === REF UNIT: ref-two (READ-ONLY) ==="));
    assert!(lines.contains(&"ref ref-two\tunit ref-two: Two"));
    assert!(!text.contains("PART OF"));
}

#[test]
fn load_json_shows_the_four_mechanical_fields_for_every_record_null_where_unknown() {
    let mut f = Fake::new();
    f.put(
        "u",
        rec(vec![
            line("title", &["U"]),
            line("objective", &["A unit"]),
            line("status", &["active"]),
            line("_change", &["not_said"]),
            line("_version", &["1"]),
        ]),
    );
    f.put(
        "u/note/n1",
        rec(vec![
            block("text", "A note"),
            line("status", &["in_front"]),
            line("_born", &["2026-12-25T09:00:00.000001Z"]),
            line("_change", &["not_said"]),
            line("_version", &["1"]),
        ]),
    );
    let json = out_of(&f, load_job(&["u"], None, true));
    assert!(
        json.contains(
            "\"_born\":null,\"_changed\":null,\"_change\":\"not_said\",\"_version\":\"1\""
        ),
        "{json}"
    );
    assert!(json.contains("\"_born\":\"2026-12-25T09:00:00.000001Z\",\"_changed\":null,\"_change\":\"not_said\",\"_version\":\"1\""), "{json}");
    assert!(
        json.contains("\"about_no_scope\":[{\"id\":\"n1\""),
        "{json}"
    );
    let note_at = json.find("\"id\":\"n1\"").expect("note");
    let note_obj = &json[note_at..];
    let end = note_obj.find('}').expect("end");
    assert!(note_obj[..end].contains("\"_born\":\"2026-12-25T09:00:00.000001Z\""));
    assert!(note_obj[..end].contains("\"_version\":\"1\""));
}

#[test]
fn in_hand_scope_prints_description_and_details_whole_and_waiting_line_ignores_them() {
    let mut f = Fake::new();
    f.put(
        "u",
        unit_rec(
            "A unit",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "u/scope/h",
        scope_rec_fields(
            "h",
            "In hand aim",
            "in_hand",
            "unit#u",
            vec![
                line("description", &["the context and the reach of the scope"]),
                line("details", &["the specification and how it lands"]),
                block("plan", "[ ] step one"),
            ],
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "u/scope/w",
        scope_rec_fields(
            "w",
            "Waiting aim",
            "waiting",
            "unit#u",
            vec![
                line("description", &["the hidden waiting context"]),
                line("details", &["the hidden waiting specification"]),
                block("plan", "[ ] copy city into the contact"),
            ],
            "2026-12-25T09:02:00.000000Z",
            "2026-12-25T09:02:00.000000Z",
        ),
    );
    f.put(
        "u/note/n1",
        load_note(
            "a note about w",
            &["unit#u/scope/w"],
            "in_front",
            "2026-12-25T09:03:00.000000Z",
        ),
    );
    let out = out_of(&f, load_job(&["u"], None, false));
    let lines = visible_lines(&out);
    let in_hand = lines.iter().position(|l| l == "IN HAND").expect("in hand");
    assert_eq!(
        lines[in_hand..in_hand + 8].join("\n"),
        "\
IN HAND
  h (part of the unit): In hand aim
    description: the context and the reach of the scope
    details: the specification and how it lands
    plan:
      1. [ ] step one
WAITING (one line each)
  w (part of the unit): Waiting aim; next: copy city into the contact; 1 note"
    );
    assert!(!out.contains("the hidden waiting context"), "{out}");
    assert!(!out.contains("the hidden waiting specification"), "{out}");
}

#[test]
fn write_scope_record_names_the_referenced_units_or_none() {
    let none = String::from_utf8(ctx_core::wire::load_text::write_scope_record(
        b"u",
        b"repoA,repoB",
        &[],
    ))
    .expect("utf8");
    assert_eq!(
        none,
        "WRITE SCOPE: unit u + repos: [repoA,repoB]; referenced units: none\n"
    );
    let named = String::from_utf8(ctx_core::wire::load_text::write_scope_record(
        b"u",
        b"",
        &[b"alpha".to_vec(), b"beta".to_vec()],
    ))
    .expect("utf8");
    assert_eq!(
        named,
        "WRITE SCOPE: unit u + repos: []; referenced units: alpha, beta (READ-ONLY)\n"
    );
}

#[test]
fn open_wait_line_names_lane_from_child_in_unit_load_and_lane_load() {
    let mut f = Fake::new();
    f.put(
        "garden",
        unit_rec(
            "Water the garden",
            "active",
            Vec::new(),
            "2026-12-25T10:00:00.000000Z",
        ),
    );
    f.put(
        "garden/scope/wire",
        scope_rec_fields(
            "wire",
            "Wire the sensor",
            "in_hand",
            "unit#garden",
            Vec::new(),
            "2026-12-25T09:01:00.000000Z",
            "2026-12-25T09:01:00.000000Z",
        ),
    );
    f.put(
        "garden/lane/silent-lane",
        rec(vec![
            block(
                "brief",
                "goal: Wait for a word\nreport: RESULT :: what it carries",
            ),
            line("handed_from", &["unit#garden/scope/wire"]),
        ]),
    );
    f.put(
        "garden/wait/w3",
        rec(vec![
            line("on", &["lane"]),
            line("for", &["Never reports"]),
            line("about", &["unit#garden/scope/wire"]),
            line("status", &["open"]),
            line("child", &["unit#garden/lane/silent-lane"]),
            line("_born", &["2026-12-25T09:10:00.000000Z"]),
        ]),
    );
    f.put(
        "garden/wait/w4",
        rec(vec![
            line("on", &["human"]),
            line("for", &["A word"]),
            line("about", &["unit#garden/scope/wire"]),
            line("status", &["open"]),
            line("_born", &["2026-12-25T09:11:00.000000Z"]),
        ]),
    );
    f.put(
        "garden/wait/w5",
        rec(vec![
            line("on", &["lane"]),
            line("for", &["Other lane reports"]),
            line("about", &["unit#garden/scope/wire"]),
            line("status", &["open"]),
            line("child", &["unit#garden/lane/other-lane"]),
            line("_born", &["2026-12-25T09:12:00.000000Z"]),
        ]),
    );

    // The unit load names each lane an open wait carries from its child.
    let out = out_of(&f, load_job(&["garden"], None, false));
    let text = visible_text(&out);
    assert!(
        text.contains("OPEN WAITS\n  w3 on lane silent-lane, for Never reports (about wire)"),
        "unit load open wait lane line: {text}"
    );
    assert!(
        text.contains("  w4 on human, for A word (about wire)"),
        "unit load open wait without a child keeps the stored on: {text}"
    );
    assert!(
        text.contains("  w5 on lane other-lane, for Other lane reports (about wire)"),
        "unit load names the lane of every lane child: {text}"
    );

    // The lane's own load prints the open waits whose child is that lane, after HANDED FROM.
    let lane = out_of(&f, load_job(&["garden"], Some("silent-lane"), false));
    assert_eq!(
        visible_text(&lane),
        "lane silent-lane of unit garden: Wait for a word\n  report sections: RESULT\nHANDED FROM wire: Wire the sensor\nOPEN WAITS\n  w3 on lane silent-lane, for Never reports (about wire)\nFINDINGS\n  none"
    );
    assert!(
        !visible_text(&lane).contains("w5"),
        "another lane's wait is not in this lane's load"
    );
    // The lane load's JSON keys stay as they were.
    let json = out_of(&f, load_job(&["garden"], Some("silent-lane"), true));
    assert!(!json.contains("\"open_waits\""), "lane json keys: {json}");
    assert!(!json.contains("\"waits\""), "lane json keys: {json}");
}

#[test]
fn stored_ring_ends_the_load_next_line_and_names_the_break() {
    let mut f = Fake::new();
    f.put(
        "garden",
        unit_rec(
            "Water the garden",
            "active",
            Vec::new(),
            "2026-12-25T09:00:00.000001Z",
        ),
    );
    f.put(
        "garden/scope/wire",
        scope_rec_fields(
            "wire",
            "Wire the sensor",
            "in_hand",
            "unit#garden/scope/calibrate",
            Vec::new(),
            "2026-12-25T09:01:00.000001Z",
            "2026-12-25T09:01:00.000001Z",
        ),
    );
    f.put(
        "garden/scope/calibrate",
        scope_rec_fields(
            "calibrate",
            "Calibrate both sensors",
            "in_hand",
            "unit#garden/scope/wire",
            Vec::new(),
            "2026-12-25T09:03:00.000001Z",
            "2026-12-25T09:03:00.000001Z",
        ),
    );
    f.put(
        "garden/scope/winter",
        scope_rec_fields(
            "winter",
            "Winter work",
            "waiting",
            "unit#garden",
            Vec::new(),
            "2026-12-25T09:02:00.000001Z",
            "2026-12-25T09:02:00.000001Z",
        ),
    );
    let out = out_of(&f, load_job(&["garden"], None, false));
    let next = visible_lines(&out)
        .into_iter()
        .find(|l| l.starts_with("next: "))
        .expect("next line");
    assert_eq!(
        next,
        "next: ring: the unit > wire > calibrate > wire; break it with ctx unit scope update garden wire --part=part_of --set=none"
    );
}
