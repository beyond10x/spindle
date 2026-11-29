//! Adversarial cases of `story:view-filter-on-optional-field` (wave 49, unit 4).
//!
//! The refusal of a view whose filter is unknown for a row that holds no value in an `Optional`
//! field names a `defined` guard. The story's outcome is that following it answers "exactly the
//! rows that hold the value, as ESS's interpreter answers it". These cases follow the hint as a
//! model author would: they take the text the served refusal names, paste it into a copy of the
//! specification as the view's filter, compile that copy and ask ESS's interpreter for its rows
//! over the same slips. A hint that does not compile, that compiles to another filter, or that
//! leaves the read refused, fails here.
//!
//! The specification is written by the test into a directory under `CARGO_TARGET_TMPDIR`: one
//! component reached over the network, `FileSlip` filing a slip with a `String` `kind` and three
//! `Optional` fields, `note`, `label` (both `String`) and `size` (`Integer`).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use ess_conformance::interpret::Interpreted;
use ess_conformance::target::{
    ConformanceTarget, Deadline, SemanticCommandRequest, SemanticViewRequest,
};
use ess_primitives::consistency::QueryConsistency;
use ess_primitives::ids::CorrelationId;
use ess_primitives::node::Node;
use ess_primitives::time::Timestamp;
use serde_json::{Value, json};

const LAPTOP: &str = "examples/environments/laptop.toml";
const COMPONENT: &str = "slips";
const FILE_SLIP: &str = "notes.slip.FileSlip";
const PASTED: &str = "notes.slip.Pasted";

const STARTUP: Duration = Duration::from_secs(60);
const ANSWER: Duration = Duration::from_secs(10);

const SYSTEM: &str = "format: ess/34
system: notes
version: v1
summary: Slips filed over the network and read by views that compare their optional fields.
domains:
  - notes.slip
components:
  - component: slips
    summary: Files slips for callers outside the process and answers their views.
    owns:
      domains:
        - notes.slip
    accepts:
      commands:
        - notes.slip.FileSlip
    publishes:
      events:
        - notes.slip.SlipFiled
    reached_by: network
";

const DOMAIN: &str = "domain: notes.slip
summary: Slips filed with a kind and three optional fields, read by views that compare them.
types:
  - name: notes.slip.SlipId
    kind: newtype
    of: String
entities:
  - name: notes.slip.Slip
    identity:
      name: slip_id
      type: notes.slip.SlipId
    fields:
      - name: kind
        type: String
      - name: note
        type: Optional<String>
      - name: label
        type: Optional<String>
      - name: size
        type: Optional<Integer>
    lifecycle:
      initial: Filed
      states: [Filed]
      terminal: [Filed]
commands:
  - name: notes.slip.FileSlip
    input:
      - name: slip_id
        type: notes.slip.SlipId
      - name: kind
        type: String
      - name: note
        type: Optional<String>
      - name: label
        type: Optional<String>
      - name: size
        type: Optional<Integer>
    outcomes:
      - name: filed
        creates: notes.slip.Slip
        instance: slip_id
        sets:
          kind: input.kind
          note: input.note
          label: input.label
          size: input.size
        emits: [notes.slip.SlipFiled]
        payload:
          notes.slip.SlipFiled: {slip_id: input.slip_id}
        summary: The slip is filed.
events:
  - name: notes.slip.SlipFiled
    fields:
      - name: slip_id
        type: notes.slip.SlipId
views:
";

/// The fields every view answers.
const FIELDS: &str = "    fields:
      - name: slip_id
        type: notes.slip.SlipId
      - name: kind
        type: String
      - name: note
        type: Optional<String>
      - name: label
        type: Optional<String>
      - name: size
        type: Optional<Integer>
";

/// The slips every case files, in this order. `s1` holds no note, `s2` no label, `s3` no size.
fn slips() -> Vec<Value> {
    vec![
        json!({"slip_id": "s1", "kind": "a", "label": "x", "size": 3}),
        json!({"slip_id": "s2", "kind": "b", "note": "keep", "size": 5}),
        json!({"slip_id": "s3", "kind": "a", "note": "keep", "label": "x"}),
        json!({"slip_id": "s4", "kind": "b", "note": "1", "label": "x", "size": 1}),
        json!({"slip_id": "s5", "kind": "a", "note": "a", "label": "y", "size": 4}),
    ]
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One view of the domain, `notes.slip.<name>`, with the `String` parameters `params` and the
/// filter written as `filter` after `filter: `.
fn view(name: &str, params: &[&str], filter: &str) -> String {
    let mut text = format!(
        "  - name: notes.slip.{name}\n    source: notes.slip.Slip\n    consistency: read_your_writes\n"
    );
    if !params.is_empty() {
        text.push_str("    params:\n");
        for param in params {
            text.push_str(&format!("      - name: {param}\n        type: String\n"));
        }
    }
    text.push_str(&format!("    filter: {filter}\n"));
    text.push_str(FIELDS);
    text
}

/// A specification with the one view `views` declares, written under `directory`.
fn write_spec(directory: &Path, views: &str) -> PathBuf {
    let spec = directory.join("spec");
    std::fs::create_dir_all(spec.join("domains")).expect("the specification's directory");
    std::fs::write(spec.join("system.yaml"), SYSTEM).expect("the system is written");
    std::fs::write(spec.join("domains/slip.yaml"), format!("{DOMAIN}{views}"))
        .expect("the domain is written");
    spec
}

/// The method and path of `id` in the `OpenAPI` document ESS projects for the component.
fn operation(ir: &ess_compiler::EssIr, id: &str) -> (String, String) {
    let component = ir
        .components()
        .values()
        .find(|component| component.name.as_str() == COMPONENT)
        .expect("the specification declares the component");
    let document: Value = serde_json::from_str(&ess_gen::openapi::json(ir, component))
        .expect("the projection is JSON");
    for (path, item) in document["paths"].as_object().expect("paths") {
        for (method, operation) in item.as_object().expect("a path item") {
            if operation["operationId"] == id {
                return (method.to_uppercase(), path.clone());
            }
        }
    }
    panic!("the contract declares no operation {id}")
}

/// A running `b10x-spindle run`; stopped when dropped.
struct Served {
    child: Child,
    address: SocketAddr,
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn serve(spec: &Path, state: &Path) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .current_dir(root())
        .env("TMPDIR", state)
        .arg("run")
        .arg(spec)
        .args(["--environment", LAPTOP, "--state"])
        .arg(state.join("state"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("b10x-spindle starts");
    let stdout = child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = match receiver.recv_timeout(STARTUP) {
        Ok(line) => line,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            panic!("run printed no line within {STARTUP:?}: {error}");
        }
    };
    let ready: Value = serde_json::from_str(&line)
        .unwrap_or_else(|error| panic!("run's first line {line:?} is not JSON: {error}"));
    let address = ready["listening"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("run's first line names no address: {ready}"));
    Served { child, address }
}

/// One HTTP/1.1 exchange on its own connection: the status and the JSON body.
fn exchange(address: SocketAddr, method: &str, target: &str, body: Option<&Value>) -> (u16, Value) {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("the answer is read");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let (head, body) = answer
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("an answer with a head: {answer:?}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    let body = serde_json::from_str(body).unwrap_or_else(|error| panic!("{error}: {body:?}"));
    (status, body)
}

/// The text `run` refuses `notes.slip.<name>` with, read with `query`, where its filter is
/// `filter`: fails unless the answer is `501` with a refusal in words.
fn refusal(name: &str, params: &[&str], filter: &str, query: &str) -> String {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temporary directory");
    let spec = write_spec(directory.path(), &view(name, params, filter));
    let ir = spindle_spec::load(&spec)
        .unwrap_or_else(|error| panic!("the specification compiles: {error:?}"))
        .ir;
    let served = serve(&spec, directory.path());
    let (method, path) = operation(&ir, FILE_SLIP);
    for input in slips() {
        let (status, answer) = exchange(served.address, &method, &path, Some(&input));
        assert_eq!(status, 202, "{FILE_SLIP} {input}: {answer}");
    }
    let (method, path) = operation(&ir, &format!("notes.slip.{name}"));
    let target = if query.is_empty() {
        path
    } else {
        format!("{path}?{query}")
    };
    let (status, answer) = exchange(served.address, &method, &target, None);
    assert_eq!(status, 501, "{name}?{query}: {answer}");
    answer["refused"]
        .as_str()
        .unwrap_or_else(|| panic!("a refusal in words: {answer}"))
        .to_owned()
}

/// The whole filter a refusal names as the guarded form, `{all: [defined(…), …]}`.
fn guarded_form(text: &str) -> String {
    let (_, form) = text
        .split_once("is left out where the filter guards it: ")
        .unwrap_or_else(|| {
            panic!("the refusal names the guarded form of the whole filter: {text}")
        });
    form.to_owned()
}

/// The `defined(…)` terms a refusal names to add to a filter's top-level `all:`.
fn extra_terms(text: &str) -> Vec<String> {
    let (_, hint) = text
        .split_once("; a row that holds no ")
        .unwrap_or_else(|| {
            panic!("the refusal names the terms to add to the filter's all: {text}")
        });
    assert!(
        hint.contains("of the filter's all:"),
        "the hint is the top-level all: form: {text}"
    );
    hint.split("defined(")
        .skip(1)
        .map(|rest| {
            let (field, _) = rest.split_once(')').expect("a closed defined(…)");
            format!("defined({field})")
        })
        .collect()
}

/// The slip ids ESS's interpreter answers for `notes.slip.Pasted`, a view with the parameters
/// `params` whose filter is `filter` as a model author pastes it, read with `values`: fails where
/// the pasted filter does not compile or where the interpreter refuses the read.
fn pasted(params: &[&str], filter: &str, values: &str) -> Vec<String> {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("temporary directory");
    let spec = write_spec(directory.path(), &view("Pasted", params, filter));
    let ir = spindle_spec::load(&spec)
        .unwrap_or_else(|error| {
            panic!("the filter the refusal names, `{filter}`, compiles when pasted: {error:?}")
        })
        .ir;
    let interpreter = Interpreted::for_model(ir);
    let correlation = CorrelationId::new("adversary-w49-u4").expect("a correlation");
    for input in slips() {
        let input: BTreeMap<String, Node> =
            serde_json::from_value(input).expect("the input as ESS values");
        interpreter
            .execute_command(SemanticCommandRequest {
                command: FILE_SLIP.parse().expect("a command name"),
                actor: None,
                caller: None,
                input,
                correlation: correlation.clone(),
            })
            .unwrap_or_else(|error| panic!("{FILE_SLIP} runs on the interpreter: {error:?}"));
    }
    let params: BTreeMap<String, Node> =
        serde_json::from_str(values).expect("the parameters as ESS values");
    let answer = interpreter
        .query_view(SemanticViewRequest {
            view: PASTED.parse().expect("a view name"),
            params,
            consistency: QueryConsistency::Current,
            correlation,
            deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
        })
        .unwrap_or_else(|error| {
            panic!(
                "ESS's interpreter answers the filter the refusal names, `{filter}`; it refuses \
                 the read: {error:?}"
            )
        });
    let rows = serde_json::to_value(answer.rows).expect("rows as JSON");
    rows.as_array()
        .expect("rows")
        .iter()
        .map(|row| row["slip_id"].as_str().expect("a slip id").to_owned())
        .collect()
}

/// `{all: [note == "keep", label == "x"]}`: `s1` holds no note and `s2` no label, so the filter
/// is unknown for each through a different `Optional` field. The refusal names the guard of the
/// first such row only. Following it leaves the read refused for the second: the hint does not
/// answer the rows that hold both values (`s3`), as the story's outcome says the guarded form
/// does.
#[test]
fn following_the_conjunct_hint_answers_the_rows_holding_every_value() {
    let conjuncts = ["note == \"keep\"", "label == \"x\""];
    let text = refusal(
        "KeepAndX",
        &[],
        &format!("{{all: [{}]}}", conjuncts.join(", ")),
        "",
    );
    let mut terms = extra_terms(&text);
    terms.extend(conjuncts.iter().map(ToString::to_string));
    let followed = format!("{{all: [{}]}}", terms.join(", "));
    assert_eq!(
        pasted(&[], &followed, "{}"),
        ["s3"],
        "the filter the refusal leads to, `{followed}` (refusal: {text})"
    );
}

/// `note == "1"`: the refusal prints the literal unquoted, so the guarded form it names reads
/// `note == 1`, a comparison with the number 1, not the text the author wrote.
#[test]
fn the_guarded_form_of_a_numeric_text_literal_keeps_the_text() {
    let text = refusal("NoteOne", &[], "note == \"1\"", "");
    let form = guarded_form(&text);
    assert_eq!(
        pasted(&[], &form, "{}"),
        ["s4"],
        "the guarded form the refusal names, `{form}`, answers the slips whose note is the text 1"
    );
}

/// `note == "a, b"`: the guarded form is a YAML flow sequence, and the literal is printed
/// unquoted, so its comma splits the sequence when the form is pasted.
#[test]
fn the_guarded_form_of_a_literal_with_a_comma_reads_back() {
    let text = refusal("NoteComma", &[], "note == \"a, b\"", "");
    let form = guarded_form(&text);
    assert_eq!(
        pasted(&[], &form, "{}"),
        Vec::<String>::new(),
        "the guarded form the refusal names, `{form}`, answers no slip: none's note is `a, b`"
    );
}

/// `note == kind`, a field compared with another field of the row (a bare word names a field
/// from `ess/22`): the guarded form prints the right side as `{fact: kind}` inside a YAML flow
/// sequence.
#[test]
fn the_guarded_form_of_a_field_to_field_comparison_reads_back() {
    let text = refusal("NoteIsKind", &[], "note == kind", "");
    let form = guarded_form(&text);
    assert_eq!(
        pasted(&[], &form, "{}"),
        ["s5"],
        "the guarded form the refusal names, `{form}`, answers the slips whose note is their kind"
    );
}

/// `size >= 3` on an `Optional<Integer>`: the guarded form answers the slips whose size is at
/// least 3 (`s3` holds no size).
#[test]
fn the_guarded_form_of_an_ordering_on_an_optional_number_answers_its_rows() {
    let text = refusal("SizeAtLeast", &[], "size >= 3", "");
    let form = guarded_form(&text);
    assert!(form.contains("defined(size)"), "{text}");
    assert_eq!(pasted(&[], &form, "{}"), ["s1", "s2", "s5"], "`{form}`");
}

/// `note != param.wanted`: absent never matches, so the guarded form answers the slips that hold
/// a note other than the parameter.
#[test]
fn the_guarded_form_of_an_inequality_with_a_parameter_answers_its_rows() {
    let text = refusal(
        "NoteIsNot",
        &["wanted"],
        "note != param.wanted",
        "wanted=keep",
    );
    let form = guarded_form(&text);
    assert!(form.contains("defined(note)"), "{text}");
    assert_eq!(
        pasted(&["wanted"], &form, r#"{"wanted": "keep"}"#),
        ["s4", "s5"],
        "`{form}`"
    );
}
