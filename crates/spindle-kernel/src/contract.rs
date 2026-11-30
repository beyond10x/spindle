//! The store contract: what every [`Store`] answers alike, whatever holds its rows.
//!
//! Each [`Case`] takes an empty store and panics, naming itself, where the store answers other
//! than [`MemoryStore`](crate::MemoryStore) does. A store's own tests run every case in
//! [`CASES`], each on a fresh store: the memory and SQLite stores in this crate's tests, the
//! IndexedDB store in `spindle-store-browser`'s. Versions are compared, never spelled: a version
//! grows with every change, and the one a read answers is the one a later write names. How far it
//! grows is the store's own (SQLite counts the events of a change too). Every refusal a case
//! expects is a conflict naming, exactly, the version the write named and the version the store
//! held just before it, read back from the store (`None` when it held nothing), and it leaves the
//! instance as it was.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::Event;
use crate::store::{
    Change, Committed, DeadLetter, EVERY_INSTANCE, Origin, Provenance, Removal, Row, Scan, Scanned,
    Sender, Store, StoreError, Stored, Write,
};

/// The entity most cases write.
pub const TASK: &str = "contract.tasks.Task";
/// A second entity, which a scan of [`TASK`] leaves out.
pub const OTHER: &str = "contract.tasks.Other";
/// Every entity a case writes, so a caller can compare what a store holds before and after.
pub const ENTITIES: &[&str] = &[TASK, OTHER];

/// One case of the contract.
pub struct Case {
    /// The case's name, which every failure carries.
    pub name: &'static str,
    /// Runs the case on an empty store.
    pub run: fn(&mut dyn Store),
}

/// Every case, in the order a store's tests run them.
pub const CASES: &[Case] = &[
    Case {
        name: "an_empty_store_holds_nothing",
        run: an_empty_store_holds_nothing,
    },
    Case {
        name: "a_creation_is_read_back",
        run: a_creation_is_read_back,
    },
    Case {
        name: "a_second_creation_of_one_identity_is_a_conflict",
        run: a_second_creation_of_one_identity_is_a_conflict,
    },
    Case {
        name: "a_change_names_the_version_it_read",
        run: a_change_names_the_version_it_read,
    },
    Case {
        name: "a_change_to_an_absent_instance_is_a_conflict",
        run: a_change_to_an_absent_instance_is_a_conflict,
    },
    Case {
        name: "a_scan_orders_by_identity_text_and_keeps_entities_apart",
        run: a_scan_orders_by_identity_text_and_keeps_entities_apart,
    },
    Case {
        name: "a_scanned_version_is_the_one_a_change_names",
        run: a_scanned_version_is_the_one_a_change_names,
    },
    Case {
        name: "a_removed_instance_is_neither_loaded_nor_scanned",
        run: a_removed_instance_is_neither_loaded_nor_scanned,
    },
    Case {
        name: "a_removed_instance_takes_no_second_removal_and_no_change",
        run: a_removed_instance_takes_no_second_removal_and_no_change,
    },
    Case {
        name: "a_removal_names_the_version_it_read",
        run: a_removal_names_the_version_it_read,
    },
    Case {
        name: "a_removed_identity_is_created_again_past_its_removed_version",
        run: a_removed_identity_is_created_again_past_its_removed_version,
    },
    Case {
        name: "writes_committed_together_all_land",
        run: writes_committed_together_all_land,
    },
    Case {
        name: "writes_committed_together_one_refused_write_none",
        run: writes_committed_together_one_refused_write_none,
    },
    Case {
        name: "a_commit_conditioned_on_a_scanned_entity_is_refused_after_another_write",
        run: a_commit_conditioned_on_a_scanned_entity_is_refused_after_another_write,
    },
    Case {
        name: "a_removal_conditioned_on_a_scanned_entity_is_refused_after_another_write",
        run: a_removal_conditioned_on_a_scanned_entity_is_refused_after_another_write,
    },
    Case {
        name: "the_counts_are_the_rows_each_scan_answers",
        run: the_counts_are_the_rows_each_scan_answers,
    },
    Case {
        name: "a_reading_handle_reads_each_write_whole_as_it_lands",
        run: a_reading_handle_reads_each_write_whole_as_it_lands,
    },
    Case {
        name: "the_store_reads_events_after_a_position",
        run: the_store_reads_events_after_a_position,
    },
    Case {
        name: "a_limited_read_answers_whole_writes_up_to_its_limit",
        run: a_limited_read_answers_whole_writes_up_to_its_limit,
    },
    Case {
        name: "the_events_head_is_past_every_event_committed",
        run: the_events_head_is_past_every_event_committed,
    },
    Case {
        name: "events_no_write_of_a_row_carries_are_read_back",
        run: events_no_write_of_a_row_carries_are_read_back,
    },
    Case {
        name: "forgotten_events_are_not_read_back",
        run: forgotten_events_are_not_read_back,
    },
    Case {
        name: "a_position_scans_and_loads_one_state_of_the_store",
        run: a_position_scans_and_loads_one_state_of_the_store,
    },
    Case {
        name: "an_event_records_the_caller_of_its_request",
        run: an_event_records_the_caller_of_its_request,
    },
    Case {
        name: "the_store_names_the_instances_each_write_wrote",
        run: the_store_names_the_instances_each_write_wrote,
    },
];

/// The cases of a store that keeps dead letters ([`Store::keep_dead_letter`]): the memory, SQLite
/// and PostgreSQL stores (`story:dead-letters-kept-and-replayed`). A store that keeps none, the
/// IndexedDB one, runs [`CASES`] alone.
pub const DEAD_LETTER_CASES: &[Case] = &[
    Case {
        name: "a_kept_dead_letter_is_listed_with_its_input",
        run: a_kept_dead_letter_is_listed_with_its_input,
    },
    Case {
        name: "a_dead_letter_is_taken_once",
        run: a_dead_letter_is_taken_once,
    },
    Case {
        name: "a_dead_letter_is_no_event",
        run: a_dead_letter_is_no_event,
    },
    Case {
        name: "forgotten_events_forget_the_dead_letters",
        run: forgotten_events_forget_the_dead_letters,
    },
    Case {
        name: "an_empty_store_continues_the_ids_it_is_given",
        run: an_empty_store_continues_the_ids_it_is_given,
    },
    Case {
        name: "continued_ids_keep_the_ids_already_answered",
        run: continued_ids_keep_the_ids_already_answered,
    },
];

/// The cases of a store that keeps a delivery cursor ([`Store::delivery_position`]): the memory,
/// SQLite and PostgreSQL stores (`story:committed-events-survive-restart`). A store that keeps
/// none, the IndexedDB one, runs [`CASES`] alone.
pub const DELIVERY_CASES: &[Case] = &[
    Case {
        name: "a_store_holds_no_delivery_cursor_before_one_is_saved",
        run: a_store_holds_no_delivery_cursor_before_one_is_saved,
    },
    Case {
        name: "the_last_delivery_cursor_saved_is_read_back",
        run: the_last_delivery_cursor_saved_is_read_back,
    },
];

fn delivery_position(case: &str, store: &mut dyn Store) -> Option<u64> {
    store
        .delivery_position()
        .unwrap_or_else(|error| panic!("{case}: the delivery cursor reads: {error}"))
}

fn delivered(case: &str, store: &mut dyn Store, position: u64) {
    store
        .delivered(position)
        .unwrap_or_else(|error| panic!("{case}: the delivery cursor {position} is saved: {error}"));
}

/// A store no cursor was saved in answers `None`, events committed or not: no cursor is not the
/// cursor `0`.
fn a_store_holds_no_delivery_cursor_before_one_is_saved(store: &mut dyn Store) {
    let case = "a_store_holds_no_delivery_cursor_before_one_is_saved";
    assert_eq!(
        delivery_position(case, store),
        None,
        "{case}: an empty store"
    );
    store
        .commit_events(&[named("P")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    assert_eq!(
        delivery_position(case, store),
        None,
        "{case}: a store holding an event"
    );
}

/// The cursor saved is read back, `0` included; a later save wins, whether it names a position
/// past the last one or before it.
fn the_last_delivery_cursor_saved_is_read_back(store: &mut dyn Store) {
    let case = "the_last_delivery_cursor_saved_is_read_back";
    delivered(case, store, 0);
    assert_eq!(
        delivery_position(case, store),
        Some(0),
        "{case}: 0 is a cursor"
    );
    store
        .commit_events(&[named("P")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    let head = store
        .events_head()
        .unwrap_or_else(|error| panic!("{case}: the head reads: {error}"));
    delivered(case, store, head);
    assert_eq!(
        delivery_position(case, store),
        Some(head),
        "{case}: the head"
    );
    delivered(case, store, head + 7);
    assert_eq!(
        delivery_position(case, store),
        Some(head + 7),
        "{case}: a later save"
    );
    delivered(case, store, 1);
    assert_eq!(
        delivery_position(case, store),
        Some(1),
        "{case}: a later save of an earlier position"
    );
    assert_eq!(
        names(&after(case, store, 0)),
        ["P"],
        "{case}: no save is an event"
    );
}

/// A dead letter of the command `command`, its input naming `order`.
fn letter(command: &str, order: &str) -> DeadLetter {
    DeadLetter {
        binding: "contract-binding".to_owned(),
        event: Some("contract.tasks.Opened".to_owned()),
        command: command.to_owned(),
        input: Map::from_iter([("order".to_owned(), json!(order))]),
        outcome: Some("refused".to_owned()),
        error: "contract.tasks.Refused".to_owned(),
        attempts: 5,
        unknown: false,
    }
}

fn keep(case: &str, store: &mut dyn Store, letter: &DeadLetter) -> u64 {
    store
        .keep_dead_letter(letter)
        .unwrap_or_else(|error| panic!("{case}: the dead letter is kept: {error}"))
}

fn letters(case: &str, store: &mut dyn Store) -> Vec<(u64, DeadLetter)> {
    store
        .dead_letters()
        .unwrap_or_else(|error| panic!("{case}: the dead letters read: {error}"))
}

/// Each dead letter kept is listed with all it was kept with, its input included, by id; each id
/// is greater than the one before, and none is `0`.
fn a_kept_dead_letter_is_listed_with_its_input(store: &mut dyn Store) {
    let case = "a_kept_dead_letter_is_listed_with_its_input";
    assert_eq!(
        letters(case, store),
        [],
        "{case}: an empty store keeps none"
    );
    let (first, second) = (
        letter("contract.tasks.Do", "a"),
        letter("contract.tasks.Do", "b"),
    );
    let one = keep(case, store, &first);
    let two = keep(case, store, &second);
    assert!(one > 0 && two > one, "{case}: ids {one}, {two}");
    assert_eq!(
        letters(case, store),
        [(one, first), (two, second)],
        "{case}"
    );
}

/// A dead letter is answered once by [`Store::take_dead_letter`], and then neither listed nor
/// answered again; an id no dead letter has answers `None`.
fn a_dead_letter_is_taken_once(store: &mut dyn Store) {
    let case = "a_dead_letter_is_taken_once";
    let (first, second) = (
        letter("contract.tasks.Do", "a"),
        letter("contract.tasks.Do", "b"),
    );
    let one = keep(case, store, &first);
    let two = keep(case, store, &second);
    let take = |store: &mut dyn Store, id: u64| {
        store
            .take_dead_letter(id)
            .unwrap_or_else(|error| panic!("{case}: dead letter {id} is taken: {error}"))
    };
    assert_eq!(take(store, one), Some(first), "{case}: the first take");
    assert_eq!(take(store, one), None, "{case}: the second take");
    assert_eq!(take(store, two + 100), None, "{case}: an id never kept");
    assert_eq!(
        letters(case, store),
        [(two, second)],
        "{case}: the other waits"
    );
}

/// A dead letter is no event: neither the store nor its reading handle reads it back, and a read
/// after the head taken before it answers nothing.
fn a_dead_letter_is_no_event(store: &mut dyn Store) {
    let case = "a_dead_letter_is_no_event";
    store
        .commit_events(&[named("P")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    let head = store
        .events_head()
        .unwrap_or_else(|error| panic!("{case}: the head reads: {error}"));
    let id = keep(case, store, &letter("contract.tasks.Do", "a"));
    assert_eq!(names(&after(case, store, 0)), ["P"], "{case}");
    assert_eq!(after(case, store, head), [], "{case}: after the head");
    if let Some(reading) = store.reading() {
        let read = reading
            .events_after(0, usize::MAX)
            .unwrap_or_else(|error| panic!("{case}: the handle reads the events: {error}"));
        assert_eq!(names(&read), ["P"], "{case}: the handle reads it alike");
    }
    store
        .take_dead_letter(id)
        .unwrap_or_else(|error| panic!("{case}: the dead letter is taken: {error}"));
    assert_eq!(
        names(&after(case, store, 0)),
        ["P"],
        "{case}: a take is none"
    );
}

/// Once a store forgets its events, it forgets its dead letters too; one kept after has an id
/// greater than every forgotten one's.
fn forgotten_events_forget_the_dead_letters(store: &mut dyn Store) {
    let case = "forgotten_events_forget_the_dead_letters";
    let forgotten = keep(case, store, &letter("contract.tasks.Do", "a"));
    store
        .forget_events()
        .unwrap_or_else(|error| panic!("{case}: the events are forgotten: {error}"));
    assert_eq!(letters(case, store), [], "{case}: none is kept");
    assert_eq!(
        store
            .take_dead_letter(forgotten)
            .unwrap_or_else(|error| panic!("{case}: the take is answered: {error}")),
        None,
        "{case}: a forgotten one is not taken"
    );
    let later = letter("contract.tasks.Do", "b");
    let id = keep(case, store, &later);
    assert!(id > forgotten, "{case}: {id} after {forgotten}");
    assert_eq!(letters(case, store), [(id, later)], "{case}");
    assert!(
        last_id(case, store) >= id,
        "{case}: the last id answered covers {id}"
    );
}

fn last_id(case: &str, store: &mut dyn Store) -> u64 {
    store
        .last_dead_letter_id()
        .unwrap_or_else(|error| panic!("{case}: the last id reads: {error}"))
}

fn continued(case: &str, store: &mut dyn Store, after: u64) {
    store
        .continue_dead_letter_ids(after)
        .unwrap_or_else(|error| panic!("{case}: the ids continue after {after}: {error}"));
}

/// An empty store told to continue the ids of the store it replaces answers ids past them: the
/// first dead letter it keeps has an id greater than the last one the replaced store answered,
/// so a replay naming a forgotten id finds nothing.
fn an_empty_store_continues_the_ids_it_is_given(store: &mut dyn Store) {
    let case = "an_empty_store_continues_the_ids_it_is_given";
    assert_eq!(
        last_id(case, store),
        0,
        "{case}: an empty store answered none"
    );
    continued(case, store, 41);
    assert!(last_id(case, store) >= 41, "{case}: the last id covers 41");
    assert_eq!(
        store
            .take_dead_letter(41)
            .unwrap_or_else(|error| panic!("{case}: the take is answered: {error}")),
        None,
        "{case}: no dead letter 41 waits here"
    );
    let kept = letter("contract.tasks.Do", "a");
    let id = keep(case, store, &kept);
    assert!(id > 41, "{case}: {id} after 41");
    assert_eq!(letters(case, store), [(id, kept.clone())], "{case}");
    assert_eq!(
        store
            .take_dead_letter(id)
            .unwrap_or_else(|error| panic!("{case}: the take is answered: {error}")),
        Some(kept),
        "{case}: taken by its id"
    );
}

/// Continuing the ids changes no id a dead letter already has, and never lowers the next one.
fn continued_ids_keep_the_ids_already_answered(store: &mut dyn Store) {
    let case = "continued_ids_keep_the_ids_already_answered";
    let first = letter("contract.tasks.Do", "a");
    let one = keep(case, store, &first);
    assert!(
        last_id(case, store) >= one,
        "{case}: the last id covers {one}"
    );
    continued(case, store, one + 40);
    let second = letter("contract.tasks.Do", "b");
    let two = keep(case, store, &second);
    assert!(two > one + 40, "{case}: {two} after {}", one + 40);
    continued(case, store, 1);
    let third = letter("contract.tasks.Do", "c");
    let three = keep(case, store, &third);
    assert!(three > two, "{case}: {three} after {two}");
    assert_eq!(
        letters(case, store),
        [(one, first.clone()), (two, second), (three, third)],
        "{case}"
    );
    assert_eq!(
        store
            .take_dead_letter(one)
            .unwrap_or_else(|error| panic!("{case}: the take is answered: {error}")),
        Some(first),
        "{case}: the first is taken by the id it was kept with"
    );
}

fn row(state: &str, title: &str) -> Row {
    Row {
        state: state.to_owned(),
        fields: BTreeMap::from([("title".to_owned(), json!(title))]),
    }
}

fn events(count: usize) -> Vec<Event> {
    (0..count)
        .map(|index| Event {
            name: "contract.tasks.Touched".to_owned(),
            payload: Map::from_iter([("index".to_owned(), json!(index))]),
        })
        .collect()
}

fn change(entity: &str, identity: &Value, expected: Option<u64>, row: Row) -> Change {
    Change {
        entity: entity.to_owned(),
        identity: identity.clone(),
        expected,
        row,
        events: events(2),
        scanned: Vec::new(),
    }
}

fn removal(identity: &Value, expected: u64) -> Removal {
    Removal {
        entity: TASK.to_owned(),
        identity: identity.clone(),
        expected,
        events: events(1),
        scanned: Vec::new(),
    }
}

fn commit(case: &str, store: &mut dyn Store, change: &Change) {
    store.commit(change).unwrap_or_else(|error| {
        panic!(
            "{case}: {} {} commits: {error}",
            change.entity, change.identity
        )
    });
}

fn load(case: &str, store: &mut dyn Store, entity: &str, identity: &Value) -> Option<Stored> {
    store
        .load(entity, identity)
        .unwrap_or_else(|error| panic!("{case}: {entity} {identity} loads: {error}"))
}

fn held(case: &str, store: &mut dyn Store, identity: &Value) -> Stored {
    load(case, store, TASK, identity).unwrap_or_else(|| panic!("{case}: {TASK} {identity} is held"))
}

fn scan(case: &str, store: &mut dyn Store, entity: &str) -> Vec<(Value, Stored)> {
    scanned(case, store, entity).rows
}

fn scanned(case: &str, store: &mut dyn Store, entity: &str) -> Scan {
    store
        .scan(entity)
        .unwrap_or_else(|error| panic!("{case}: {entity} scans: {error}"))
}

/// Asserts `result` is a conflict naming `named`, the version the write named (`None` for a
/// creation), and `held`, the version the store held just before it (`None` when nothing was
/// held).
fn conflict(
    case: &str,
    what: &str,
    result: Result<(), StoreError>,
    named: Option<u64>,
    held: Option<u64>,
) {
    match result {
        Err(StoreError::Conflict {
            expected, actual, ..
        }) => {
            assert_eq!(
                expected, named,
                "{case}: {what}: the conflict names the version the write named"
            );
            assert_eq!(
                actual, held,
                "{case}: {what}: the conflict names the version the store held"
            );
        }
        other => panic!("{case}: {what} is a conflict, got {other:?}"),
    }
}

/// Commits `change`, which the store must refuse as a [`conflict`] naming the version it held
/// before, read back from it, and must leave the instance as it was.
fn refused_change(case: &str, what: &str, store: &mut dyn Store, change: &Change) {
    let before = load(case, store, &change.entity, &change.identity);
    let held = before.as_ref().map(|stored| stored.version);
    conflict(case, what, store.commit(change), change.expected, held);
    assert_eq!(
        load(case, store, &change.entity, &change.identity),
        before,
        "{case}: {what} writes nothing"
    );
}

/// Removes as `removal` says, which the store must refuse as a [`conflict`] naming the version it
/// held before, read back from it, and must leave the instance as it was.
fn refused_removal(case: &str, what: &str, store: &mut dyn Store, removal: &Removal) {
    let before = load(case, store, &removal.entity, &removal.identity);
    let held = before.as_ref().map(|stored| stored.version);
    conflict(
        case,
        what,
        store.remove(removal),
        Some(removal.expected),
        held,
    );
    assert_eq!(
        load(case, store, &removal.entity, &removal.identity),
        before,
        "{case}: {what} removes nothing"
    );
}

fn an_empty_store_holds_nothing(store: &mut dyn Store) {
    let case = "an_empty_store_holds_nothing";
    for entity in ENTITIES {
        assert_eq!(load(case, store, entity, &json!("t1")), None, "{case}");
        assert_eq!(scan(case, store, entity), Vec::new(), "{case}");
    }
}

fn a_creation_is_read_back(store: &mut dyn Store) {
    let case = "a_creation_is_read_back";
    let identity = json!("t1");
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "first")),
    );
    let stored = held(case, store, &identity);
    assert_eq!(stored.row, row("Open", "first"), "{case}");
    assert!(stored.version >= 1, "{case}: a held row has a version");
    assert_eq!(scan(case, store, TASK), vec![(identity, stored)], "{case}");
    assert_eq!(scan(case, store, OTHER), Vec::new(), "{case}");
}

fn a_second_creation_of_one_identity_is_a_conflict(store: &mut dyn Store) {
    let case = "a_second_creation_of_one_identity_is_a_conflict";
    let identity = json!("t1");
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "first")),
    );
    let before = held(case, store, &identity);
    refused_change(
        case,
        "a second creation",
        store,
        &change(TASK, &identity, None, row("Open", "usurper")),
    );
    assert_eq!(
        held(case, store, &identity),
        before,
        "{case}: the first row stays"
    );
}

fn a_change_names_the_version_it_read(store: &mut dyn Store) {
    let case = "a_change_names_the_version_it_read";
    let identity = json!("t1");
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "first")),
    );
    let first = held(case, store, &identity);
    commit(
        case,
        store,
        &change(TASK, &identity, Some(first.version), row("Done", "second")),
    );
    let second = held(case, store, &identity);
    assert_eq!(second.row, row("Done", "second"), "{case}");
    assert!(
        second.version > first.version,
        "{case}: the version grows ({} after {})",
        second.version,
        first.version
    );
    refused_change(
        case,
        "a change naming the version read before the last one",
        store,
        &change(TASK, &identity, Some(first.version), row("Open", "stale")),
    );
    assert_eq!(
        held(case, store, &identity),
        second,
        "{case}: a stale change writes nothing"
    );
    commit(
        case,
        store,
        &change(TASK, &identity, Some(second.version), row("Open", "third")),
    );
    let third = held(case, store, &identity);
    assert_eq!(third.row, row("Open", "third"), "{case}");
    assert!(third.version > second.version, "{case}");
}

fn a_change_to_an_absent_instance_is_a_conflict(store: &mut dyn Store) {
    let case = "a_change_to_an_absent_instance_is_a_conflict";
    let identity = json!("t1");
    refused_change(
        case,
        "a change to an instance never created",
        store,
        &change(TASK, &identity, Some(1), row("Open", "nobody")),
    );
    assert_eq!(load(case, store, TASK, &identity), None, "{case}");
    assert_eq!(scan(case, store, TASK), Vec::new(), "{case}");
}

fn a_scan_orders_by_identity_text_and_keeps_entities_apart(store: &mut dyn Store) {
    let case = "a_scan_orders_by_identity_text_and_keeps_entities_apart";
    for (identity, title) in [
        (json!(9), "nine"),
        (json!("t3"), "third"),
        (json!(10), "ten"),
        (json!("t1"), "first"),
        (json!("t2"), "second"),
    ] {
        commit(
            case,
            store,
            &change(TASK, &identity, None, row("Open", title)),
        );
    }
    commit(
        case,
        store,
        &change(OTHER, &json!("t0"), None, row("Open", "other")),
    );
    let t2 = held(case, store, &json!("t2"));
    commit(
        case,
        store,
        &change(TASK, &json!("t2"), Some(t2.version), row("Done", "second")),
    );
    let scanned = scan(case, store, TASK);
    let identities: Vec<Value> = scanned
        .iter()
        .map(|(identity, _)| identity.clone())
        .collect();
    assert_eq!(
        identities,
        [json!("t1"), json!("t2"), json!("t3"), json!(10), json!(9)],
        "{case}: ordered by the identity's canonical JSON text"
    );
    for (identity, stored) in &scanned {
        assert_eq!(
            Some(stored),
            load(case, store, TASK, identity).as_ref(),
            "{case}: a scan answers what a load answers for {identity}"
        );
    }
    assert_eq!(
        scan(case, store, OTHER),
        vec![(
            json!("t0"),
            load(case, store, OTHER, &json!("t0")).expect("held")
        )],
        "{case}"
    );
    assert_eq!(
        scan(case, store, "contract.tasks.Missing"),
        Vec::new(),
        "{case}"
    );
}

fn a_scanned_version_is_the_one_a_change_names(store: &mut dyn Store) {
    let case = "a_scanned_version_is_the_one_a_change_names";
    for identity in ["t1", "t2"] {
        commit(
            case,
            store,
            &change(TASK, &json!(identity), None, row("Open", identity)),
        );
    }
    let scanned = scan(case, store, TASK);
    let (identity, stored) = &scanned[1];
    commit(
        case,
        store,
        &change(TASK, identity, Some(stored.version), row("Done", "moved")),
    );
    let moved = held(case, store, identity);
    assert_eq!(moved.row, row("Done", "moved"), "{case}");
    assert!(moved.version > stored.version, "{case}");
}

fn a_removed_instance_is_neither_loaded_nor_scanned(store: &mut dyn Store) {
    let case = "a_removed_instance_is_neither_loaded_nor_scanned";
    let (gone, kept) = (json!("t1"), json!("t2"));
    commit(case, store, &change(TASK, &gone, None, row("Open", "gone")));
    commit(case, store, &change(TASK, &kept, None, row("Open", "kept")));
    let version = held(case, store, &gone).version;
    store
        .remove(&removal(&gone, version))
        .unwrap_or_else(|error| panic!("{case}: the removal commits: {error}"));
    assert_eq!(load(case, store, TASK, &gone), None, "{case}");
    let kept_stored = held(case, store, &kept);
    assert_eq!(scan(case, store, TASK), vec![(kept, kept_stored)], "{case}");
}

fn a_removed_instance_takes_no_second_removal_and_no_change(store: &mut dyn Store) {
    let case = "a_removed_instance_takes_no_second_removal_and_no_change";
    let identity = json!("t1");
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "gone")),
    );
    let version = held(case, store, &identity).version;
    store
        .remove(&removal(&identity, version))
        .unwrap_or_else(|error| panic!("{case}: the first removal commits: {error}"));
    for expected in [version, version + 1, version + 2] {
        refused_removal(
            case,
            &format!("a removal at {expected} of a removed instance"),
            store,
            &removal(&identity, expected),
        );
        refused_change(
            case,
            &format!("a change at {expected} of a removed instance"),
            store,
            &change(TASK, &identity, Some(expected), row("Open", "revived")),
        );
        assert_eq!(
            load(case, store, TASK, &identity),
            None,
            "{case}: nothing brings the removed row back but a creation"
        );
    }
    refused_removal(
        case,
        "a removal of an identity never created",
        store,
        &removal(&json!("never"), 1),
    );
    assert_eq!(scan(case, store, TASK), Vec::new(), "{case}");
}

fn a_removal_names_the_version_it_read(store: &mut dyn Store) {
    let case = "a_removal_names_the_version_it_read";
    let identity = json!("t1");
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "first")),
    );
    let first = held(case, store, &identity);
    commit(
        case,
        store,
        &change(TASK, &identity, Some(first.version), row("Done", "second")),
    );
    let second = held(case, store, &identity);
    refused_removal(
        case,
        "a removal naming the version read before the last change",
        store,
        &removal(&identity, first.version),
    );
    assert_eq!(
        held(case, store, &identity),
        second,
        "{case}: a stale removal removes nothing"
    );
    store
        .remove(&removal(&identity, second.version))
        .unwrap_or_else(|error| panic!("{case}: the removal at the held version commits: {error}"));
    assert_eq!(load(case, store, TASK, &identity), None, "{case}");
}

fn a_removed_identity_is_created_again_past_its_removed_version(store: &mut dyn Store) {
    let case = "a_removed_identity_is_created_again_past_its_removed_version";
    let identity = json!("t1");
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "first")),
    );
    let first = held(case, store, &identity);
    commit(
        case,
        store,
        &change(TASK, &identity, Some(first.version), row("Done", "first")),
    );
    let removed = held(case, store, &identity).version;
    store
        .remove(&removal(&identity, removed))
        .unwrap_or_else(|error| panic!("{case}: the removal commits: {error}"));
    commit(
        case,
        store,
        &change(TASK, &identity, None, row("Open", "second life")),
    );
    let again = held(case, store, &identity);
    assert_eq!(again.row, row("Open", "second life"), "{case}");
    assert!(
        again.version > removed,
        "{case}: the version goes on past the removal ({} after {removed})",
        again.version
    );
    for stale in [first.version, removed] {
        refused_change(
            case,
            &format!("a change naming {stale}, a version of the removed row"),
            store,
            &change(TASK, &identity, Some(stale), row("Open", "stale")),
        );
        refused_removal(
            case,
            &format!("a removal naming {stale}, a version of the removed row"),
            store,
            &removal(&identity, stale),
        );
    }
    assert_eq!(held(case, store, &identity), again, "{case}");
    assert_eq!(scan(case, store, TASK), vec![(identity, again)], "{case}");
}

/// What every entity of [`ENTITIES`] holds.
fn everything(case: &str, store: &mut dyn Store) -> Vec<Vec<(Value, Stored)>> {
    ENTITIES
        .iter()
        .map(|entity| scan(case, store, entity))
        .collect()
}

fn writes_committed_together_all_land(store: &mut dyn Store) {
    let case = "writes_committed_together_all_land";
    let (moved, gone, made, other) = (json!("t1"), json!("t2"), json!("t3"), json!("o1"));
    commit(
        case,
        store,
        &change(TASK, &moved, None, row("Open", "moved")),
    );
    commit(case, store, &change(TASK, &gone, None, row("Open", "gone")));
    let (before_moved, before_gone) = (held(case, store, &moved), held(case, store, &gone));
    store
        .commit_all(&[
            Write::Commit(change(
                TASK,
                &moved,
                Some(before_moved.version),
                row("Done", "moved"),
            )),
            Write::Remove(removal(&gone, before_gone.version)),
            Write::Commit(change(TASK, &made, None, row("Open", "made"))),
            Write::Commit(change(OTHER, &other, None, row("Open", "other"))),
        ])
        .unwrap_or_else(|error| panic!("{case}: the writes commit together: {error}"));
    let after = held(case, store, &moved);
    assert_eq!(after.row, row("Done", "moved"), "{case}");
    assert!(after.version > before_moved.version, "{case}");
    assert_eq!(load(case, store, TASK, &gone), None, "{case}");
    assert_eq!(held(case, store, &made).row, row("Open", "made"), "{case}");
    assert_eq!(
        load(case, store, OTHER, &other).map(|stored| stored.row),
        Some(row("Open", "other")),
        "{case}"
    );
    store
        .commit_all(&[])
        .unwrap_or_else(|error| panic!("{case}: no writes commit: {error}"));
    commit(
        case,
        store,
        &change(TASK, &moved, Some(after.version), row("Open", "again")),
    );
}

/// Writes committed together that the store refuses: what is refused, the writes, the version
/// the refused write names and the version its instance is held at.
type Refusal<'a> = (&'a str, Vec<Write>, Option<u64>, Option<u64>);

fn writes_committed_together_one_refused_write_none(store: &mut dyn Store) {
    let case = "writes_committed_together_one_refused_write_none";
    let (first, second, third) = (json!("t1"), json!("t2"), json!("t3"));
    for identity in [&first, &second, &third] {
        commit(
            case,
            store,
            &change(TASK, identity, None, row("Open", "held")),
        );
    }
    let stale = held(case, store, &second).version;
    commit(
        case,
        store,
        &change(TASK, &second, Some(stale), row("Busy", "moved on")),
    );
    let (one, two, three) = (
        held(case, store, &first),
        held(case, store, &second),
        held(case, store, &third),
    );
    let before = everything(case, store);
    let refusals: [Refusal<'_>; 3] = [
        (
            "a later change naming a stale version",
            vec![
                Write::Commit(change(TASK, &first, Some(one.version), row("Done", "1"))),
                Write::Remove(removal(&third, three.version)),
                Write::Commit(change(TASK, &second, Some(stale), row("Done", "2"))),
            ],
            Some(stale),
            Some(two.version),
        ),
        (
            "a later removal naming a stale version",
            vec![
                Write::Commit(change(TASK, &first, Some(one.version), row("Done", "1"))),
                Write::Commit(change(OTHER, &json!("o1"), None, row("Open", "o"))),
                Write::Remove(removal(&second, stale)),
            ],
            Some(stale),
            Some(two.version),
        ),
        (
            "a later creation of a held identity",
            vec![
                Write::Remove(removal(&first, one.version)),
                Write::Commit(change(TASK, &json!("t4"), None, row("Open", "4"))),
                Write::Commit(change(TASK, &third, None, row("Open", "3"))),
            ],
            None,
            Some(three.version),
        ),
    ];
    for (what, writes, named, held_version) in refusals {
        conflict(case, what, store.commit_all(&writes), named, held_version);
        assert_eq!(
            everything(case, store),
            before,
            "{case}: {what} writes none of the writes"
        );
    }
    commit(
        case,
        store,
        &change(TASK, &first, Some(one.version), row("Done", "after")),
    );
}

/// Writes `write`, conditioned on `scanned`, by itself ([`Store::commit`] or [`Store::remove`])
/// and as the one write of a group; the store must refuse both as a conflict naming the entity,
/// the version the scan answered and the one the store holds now, and must leave every instance
/// as it was.
fn refused_scanned(case: &str, store: &mut dyn Store, write: &Write, condition: &Scanned) {
    refused_group(case, store, std::slice::from_ref(write), condition);
}

/// [`refused_scanned`] for a group: each write of `writes` by itself where the group is one
/// write, then the group as one [`Store::commit_all`].
fn refused_group(case: &str, store: &mut dyn Store, writes: &[Write], condition: &Scanned) {
    let before = everything(case, store);
    let now = scanned(case, store, &condition.entity).version;
    for grouped in [false, true] {
        let (what, result) = match (grouped, writes) {
            (true, _) => ("the writes as a group", store.commit_all(writes)),
            (false, [Write::Commit(change)]) => ("the commit", store.commit(change)),
            (false, [Write::Remove(removal)]) => ("the removal", store.remove(removal)),
            (false, _) => continue,
        };
        if let Err(StoreError::Conflict {
            entity, identity, ..
        }) = &result
        {
            assert_eq!(
                (entity.as_str(), identity.as_str()),
                (condition.entity.as_str(), EVERY_INSTANCE),
                "{case}: {what}: the conflict names the scanned entity"
            );
        }
        conflict(case, what, result, Some(condition.version), Some(now));
        assert_eq!(
            everything(case, store),
            before,
            "{case}: {what} writes nothing"
        );
    }
}

fn a_commit_conditioned_on_a_scanned_entity_is_refused_after_another_write(store: &mut dyn Store) {
    let case = "a_commit_conditioned_on_a_scanned_entity_is_refused_after_another_write";
    commit(
        case,
        store,
        &change(TASK, &json!("t1"), None, row("Open", "1")),
    );
    let tasks = scanned(case, store, TASK);
    let others = scanned(case, store, OTHER);
    assert_eq!(
        scanned(case, store, TASK).version,
        tasks.version,
        "{case}: a scan moves no version"
    );
    // A second writer creates a row of the scanned entity.
    commit(
        case,
        store,
        &change(TASK, &json!("t2"), None, row("Open", "2")),
    );
    let left = scan(case, store, TASK);
    let at_scan = Scanned {
        entity: TASK.to_owned(),
        version: tasks.version,
    };
    let created = Change {
        scanned: vec![at_scan.clone()],
        ..change(TASK, &json!("t3"), None, row("Open", "3"))
    };
    refused_scanned(case, store, &Write::Commit(created), &at_scan);
    let t1 = held(case, store, &json!("t1"));
    let moved = Change {
        scanned: vec![at_scan.clone()],
        ..change(TASK, &json!("t1"), Some(t1.version), row("Done", "1"))
    };
    refused_scanned(case, store, &Write::Commit(moved), &at_scan);
    assert_eq!(
        scan(case, store, TASK),
        left,
        "{case}: the rows are as the second writer left them"
    );
    // A removal moves the entity too.
    let fresh = scanned(case, store, TASK);
    assert!(
        fresh.version > tasks.version,
        "{case}: a write moves the version"
    );
    let t2 = held(case, store, &json!("t2"));
    let removed = Removal {
        events: Vec::new(),
        ..removal(&json!("t2"), t2.version)
    };
    commit_removal(case, store, &removed);
    let at_fresh = Scanned {
        entity: TASK.to_owned(),
        version: fresh.version,
    };
    let after_removal = Change {
        scanned: vec![at_fresh.clone()],
        ..change(TASK, &json!("t3"), None, row("Open", "3"))
    };
    refused_scanned(case, store, &Write::Commit(after_removal), &at_fresh);
    // A write of another entity does not move the scanned one, and a condition that still
    // holds lets the change land.
    let current = scanned(case, store, TASK);
    commit(
        case,
        store,
        &change(OTHER, &json!("o1"), None, row("Open", "o")),
    );
    let lands = Change {
        scanned: vec![Scanned {
            entity: TASK.to_owned(),
            version: current.version,
        }],
        ..change(TASK, &json!("t3"), None, row("Open", "3"))
    };
    commit(case, store, &lands);
    assert!(
        scanned(case, store, TASK).version > current.version,
        "{case}: a conditioned change moves the version"
    );
    let at_others = Scanned {
        entity: OTHER.to_owned(),
        version: others.version,
    };
    let stale_other = Change {
        scanned: vec![at_others.clone()],
        ..change(TASK, &json!("t4"), None, row("Open", "4"))
    };
    refused_scanned(case, store, &Write::Commit(stale_other), &at_others);
}

/// A removal conditioned on a scanned entity is refused once another write of the entity
/// landed after the scan: by itself, and in a group whose every write is a removal, which
/// carries the condition on its first. A condition that still holds lets it land.
fn a_removal_conditioned_on_a_scanned_entity_is_refused_after_another_write(store: &mut dyn Store) {
    let case = "a_removal_conditioned_on_a_scanned_entity_is_refused_after_another_write";
    for identity in ["t1", "t2"] {
        commit(
            case,
            store,
            &change(TASK, &json!(identity), None, row("Open", identity)),
        );
    }
    let tasks = scanned(case, store, TASK);
    // A second writer creates a row of the scanned entity.
    commit(
        case,
        store,
        &change(TASK, &json!("t3"), None, row("Open", "3")),
    );
    let at_scan = Scanned {
        entity: TASK.to_owned(),
        version: tasks.version,
    };
    let (t1, t2) = (
        held(case, store, &json!("t1")),
        held(case, store, &json!("t2")),
    );
    let removed = Removal {
        scanned: vec![at_scan.clone()],
        ..removal(&json!("t1"), t1.version)
    };
    refused_scanned(case, store, &Write::Remove(removed.clone()), &at_scan);
    let removals = [
        Write::Remove(removed),
        Write::Remove(removal(&json!("t2"), t2.version)),
    ];
    refused_group(case, store, &removals, &at_scan);
    // A condition on another entity that moved refuses it too.
    let others = scanned(case, store, OTHER);
    commit(
        case,
        store,
        &change(OTHER, &json!("o1"), None, row("Open", "o")),
    );
    let at_others = Scanned {
        entity: OTHER.to_owned(),
        version: others.version,
    };
    let stale_other = Removal {
        scanned: vec![at_others.clone()],
        ..removal(&json!("t1"), t1.version)
    };
    refused_scanned(case, store, &Write::Remove(stale_other), &at_others);
    // A condition that still holds lets the removal land, by itself and as a group.
    let current = Scanned {
        entity: TASK.to_owned(),
        version: scanned(case, store, TASK).version,
    };
    commit_removal(
        case,
        store,
        &Removal {
            scanned: vec![current],
            ..removal(&json!("t1"), t1.version)
        },
    );
    let current = Scanned {
        entity: TASK.to_owned(),
        version: scanned(case, store, TASK).version,
    };
    let t3 = held(case, store, &json!("t3"));
    store
        .commit_all(&[
            Write::Remove(Removal {
                scanned: vec![current],
                ..removal(&json!("t2"), t2.version)
            }),
            Write::Remove(removal(&json!("t3"), t3.version)),
        ])
        .unwrap_or_else(|error| panic!("{case}: the removals land together: {error}"));
    assert_eq!(
        scan(case, store, TASK),
        Vec::new(),
        "{case}: every row is removed"
    );
}

fn commit_removal(case: &str, store: &mut dyn Store, removal: &Removal) {
    store.remove(removal).unwrap_or_else(|error| {
        panic!(
            "{case}: {} {} is removed: {error}",
            removal.entity, removal.identity
        )
    });
}

/// [`Store::counts`] for every entity of [`ENTITIES`] and one never written: as many as a scan of
/// each answers rows, through creations, a change, a removal and a creation again.
fn the_counts_are_the_rows_each_scan_answers(store: &mut dyn Store) {
    let case = "the_counts_are_the_rows_each_scan_answers";
    let never = "contract.tasks.Never".to_owned();
    let mut entities = ENTITIES
        .iter()
        .map(|entity| (*entity).to_owned())
        .collect::<Vec<_>>();
    entities.push(never.clone());
    let counted = |store: &mut dyn Store| {
        let counts = store
            .counts(&entities)
            .unwrap_or_else(|error| panic!("{case}: the store counts: {error}"));
        let scanned = entities
            .iter()
            .map(|entity| (entity.clone(), scan(case, store, entity).len()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(counts, scanned, "{case}");
        counts
    };
    assert_eq!(
        counted(store),
        BTreeMap::from([
            (TASK.to_owned(), 0),
            (OTHER.to_owned(), 0),
            (never.clone(), 0)
        ]),
        "{case}"
    );
    let (kept, gone, other) = (json!("t1"), json!("t2"), json!("o1"));
    commit(case, store, &change(TASK, &kept, None, row("Open", "kept")));
    commit(case, store, &change(TASK, &gone, None, row("Open", "gone")));
    commit(
        case,
        store,
        &change(OTHER, &other, None, row("Open", "other")),
    );
    let version = held(case, store, &kept).version;
    commit(
        case,
        store,
        &change(TASK, &kept, Some(version), row("Done", "kept")),
    );
    let version = held(case, store, &gone).version;
    commit_removal(case, store, &removal(&gone, version));
    assert_eq!(
        counted(store),
        BTreeMap::from([
            (TASK.to_owned(), 1),
            (OTHER.to_owned(), 1),
            (never.clone(), 0)
        ]),
        "{case}"
    );
    commit(
        case,
        store,
        &change(TASK, &gone, None, row("Open", "again")),
    );
    assert_eq!(counted(store)[TASK], 2, "{case}");
}

/// Where the store gives a reading handle ([`Store::reading`]), it reads what the store holds as
/// each write lands, a group of writes whole, and nothing of a group the store refused; it counts
/// as the store counts. A store that gives none passes as it is.
fn a_reading_handle_reads_each_write_whole_as_it_lands(store: &mut dyn Store) {
    let case = "a_reading_handle_reads_each_write_whole_as_it_lands";
    let Some(reading) = store.reading() else {
        return;
    };
    let entities = ENTITIES
        .iter()
        .map(|entity| (*entity).to_owned())
        .collect::<Vec<_>>();
    let same = |store: &mut dyn Store, what: &str| {
        for entity in ENTITIES {
            let read = reading
                .scan(entity)
                .unwrap_or_else(|error| panic!("{case}: {what}: the handle reads: {error}"));
            assert_eq!(
                read,
                scanned(case, store, entity),
                "{case}: {what}: the handle reads {entity} as the store holds it"
            );
        }
        let counts = reading
            .counts(&entities)
            .unwrap_or_else(|error| panic!("{case}: {what}: the handle counts: {error}"));
        let held = store
            .counts(&entities)
            .unwrap_or_else(|error| panic!("{case}: {what}: the store counts: {error}"));
        assert_eq!(
            counts, held,
            "{case}: {what}: the handle counts as the store"
        );
    };
    same(store, "empty");
    let (first, second, other) = (json!("t1"), json!("t2"), json!("o1"));
    commit(case, store, &change(TASK, &first, None, row("Open", "1")));
    same(store, "a creation");
    store
        .commit_all(&[
            Write::Commit(change(TASK, &second, None, row("Open", "2"))),
            Write::Commit(change(OTHER, &other, None, row("Open", "o"))),
        ])
        .unwrap_or_else(|error| panic!("{case}: the writes commit together: {error}"));
    same(store, "writes committed together");
    let one = held(case, store, &first);
    let refused = store.commit_all(&[
        Write::Commit(change(TASK, &first, Some(one.version), row("Done", "1"))),
        Write::Commit(change(TASK, &second, None, row("Open", "again"))),
    ]);
    assert!(refused.is_err(), "{case}: a creation of a held identity");
    same(store, "a refused group");
    commit_removal(case, store, &removal(&first, one.version));
    same(store, "a removal");
}

fn named(name: &str) -> Event {
    Event {
        name: format!("contract.tasks.{name}"),
        payload: Map::from_iter([("name".to_owned(), json!(name))]),
    }
}

fn origin(command: &str, sequence: u64) -> Option<Origin> {
    Some(Origin {
        command: format!("contract.tasks.{command}"),
        sequence,
        cause: None,
    })
}

/// [`origin`], caused by `cause`.
fn caused(command: &str, sequence: u64, cause: Provenance) -> Option<Origin> {
    origin(command, sequence).map(|origin| Origin {
        cause: Some(cause),
        ..origin
    })
}

/// A request sent as the actor `contract.tasks.Owner` with one attribute and the id `request`.
fn requested(request: &str) -> Sender {
    Sender {
        actor: Some("contract.tasks.Owner".to_owned()),
        attributes: Map::from_iter([("team".to_owned(), json!("blue"))]),
        request: Some(request.to_owned()),
    }
}

/// Each event a store commits reads back with the instances its write wrote, each once, ordered
/// by entity and identity text ([`Committed::instances`]): a change's or a removal's one
/// instance, every instance of a group of writes, none for events no row carries; attributed or
/// not. It reads back with the outcome named to the store before its write
/// ([`Store::outcome`]), until the store is attributed again. Where the store gives a reading
/// handle, it reads them alike.
fn the_store_names_the_instances_each_write_wrote(store: &mut dyn Store) {
    let case = "the_store_names_the_instances_each_write_wrote";
    let (first, second, other) = (json!("t1"), json!("t2"), json!("o1"));
    store.attribute(origin("Open", 1));
    store.outcome("opened");
    let mut opened = change(TASK, &first, None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    store.attribute(origin("Pair", 2));
    store.outcome("paired");
    let mut paired = change(TASK, &second, None, row("Open", "2"));
    paired.events = Vec::new();
    let mut beside = change(OTHER, &other, None, row("Open", "o"));
    beside.events = vec![named("B")];
    let one = held(case, store, &first);
    let mut moved = change(TASK, &first, Some(one.version), row("Done", "1"));
    moved.events = vec![named("C")];
    store
        .commit_all(&[
            Write::Commit(paired),
            Write::Commit(beside),
            Write::Commit(moved),
        ])
        .unwrap_or_else(|error| panic!("{case}: the group commits: {error}"));
    store.attribute(origin("Ping", 3));
    store
        .commit_events(&[named("D")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store.attribute(None);
    let two = held(case, store, &second);
    let mut closing = removal(&second, two.version);
    closing.events = vec![named("E")];
    commit_removal(case, store, &closing);

    let every = after(case, store, 0);
    assert_eq!(names(&every).join(""), "ABCDE", "{case}: in commit order");
    let written = |pairs: &[(&str, &Value)]| -> Vec<(String, Value)> {
        pairs
            .iter()
            .map(|(entity, identity)| ((*entity).to_owned(), (*identity).clone()))
            .collect()
    };
    let instances = every
        .iter()
        .map(|committed| committed.instances.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        instances,
        [
            written(&[(TASK, &first)]),
            written(&[(OTHER, &other), (TASK, &first), (TASK, &second)]),
            written(&[(OTHER, &other), (TASK, &first), (TASK, &second)]),
            Vec::new(),
            written(&[(TASK, &second)]),
        ],
        "{case}: each with the instances its write wrote"
    );
    let outcomes = every
        .iter()
        .map(|committed| committed.outcome.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(
        outcomes,
        [Some("opened"), Some("paired"), Some("paired"), None, None],
        "{case}: each with the outcome named before its write"
    );
    if let Some(reading) = store.reading() {
        let read = reading
            .events_after(0, usize::MAX)
            .unwrap_or_else(|error| panic!("{case}: the handle reads the events: {error}"));
        assert_eq!(read, every, "{case}: the handle reads them as the store");
    }
}

/// Each event a store commits reads back with the cause its write was attributed to
/// ([`Origin::cause`]): a request's caller (its actor, its attributes and the request's id), a
/// seed entry's, a tick's binding, and a binding with the cause of the command whose event it
/// carried or with none known, whether the write is a change, a group of writes or events no row
/// carries. Two writes attributed to one request are still two writes, each at a position of its
/// own. Where the store gives a reading handle, it reads them alike.
fn an_event_records_the_caller_of_its_request(store: &mut dyn Store) {
    let case = "an_event_records_the_caller_of_its_request";
    let request = Provenance::Request(requested("req-1"));
    let seed = Provenance::Seed {
        digest: "sha256:5eed".to_owned(),
        sender: Sender {
            actor: None,
            attributes: Map::new(),
            request: Some("seed-entry-1".to_owned()),
        },
    };
    let bound = Provenance::Binding {
        binding: "contract-follow".to_owned(),
        trigger: Some(Box::new(request.clone())),
    };
    let unknown = Provenance::Binding {
        binding: "contract-follow".to_owned(),
        trigger: None,
    };
    let tick = Provenance::Tick {
        binding: "contract-every-minute".to_owned(),
    };
    let (first, second, other) = (json!("t1"), json!("t2"), json!("o1"));
    store.attribute(caused("Open", 1, request.clone()));
    let mut opened = change(TASK, &first, None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    let mut again = change(TASK, &second, None, row("Open", "2"));
    again.events = vec![named("B")];
    commit(case, store, &again);
    store.attribute(caused("Pair", 2, seed.clone()));
    let one = held(case, store, &first);
    let mut paired = change(TASK, &first, Some(one.version), row("Open", "3"));
    paired.events = vec![named("C")];
    let mut beside = change(OTHER, &other, None, row("Open", "o"));
    beside.events = vec![named("D")];
    store
        .commit_all(&[Write::Commit(paired), Write::Commit(beside)])
        .unwrap_or_else(|error| panic!("{case}: the pair commits: {error}"));
    store.attribute(caused("Ping", 3, bound.clone()));
    store
        .commit_events(&[named("E")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store.attribute(caused("Ping", 4, unknown.clone()));
    store
        .commit_events(&[named("F")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store.attribute(caused("Ping", 5, tick.clone()));
    store
        .commit_events(&[named("G")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store.attribute(None);

    let every = after(case, store, 0);
    assert_eq!(names(&every).join(""), "ABCDEFG", "{case}: in commit order");
    let causes = every
        .iter()
        .map(|committed| {
            committed
                .origin
                .as_ref()
                .and_then(|origin| origin.cause.clone())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        causes,
        [
            Some(request.clone()),
            Some(request),
            Some(seed.clone()),
            Some(seed),
            Some(bound),
            Some(unknown),
            Some(tick),
        ],
        "{case}: each with the cause its write was attributed to"
    );
    assert!(
        every[0].position < every[1].position,
        "{case}: two writes of one request are two writes: {:?}",
        every
            .iter()
            .map(|committed| committed.position)
            .collect::<Vec<_>>()
    );
    if let Some(reading) = store.reading() {
        let read = reading
            .events_after(0, usize::MAX)
            .unwrap_or_else(|error| panic!("{case}: the handle reads the events: {error}"));
        assert_eq!(read, every, "{case}: the handle reads them as the store");
    }
}

fn after(case: &str, store: &mut dyn Store, position: u64) -> Vec<Committed> {
    store
        .events_after(position, usize::MAX)
        .unwrap_or_else(|error| panic!("{case}: the events after {position} read: {error}"))
}

/// The events a store committed, read after a position ([`Store::events_after`]): in commit order,
/// each with its position and the command its write was attributed to ([`Store::attribute`]).
/// Every event of one write shares one position, a later write's is greater, and a read after an
/// event's position answers every event the store committed after its write, and none before:
/// the writer reads back its own writes as soon as each commit returns. A refused write commits
/// no event. Where the store gives a reading handle, it reads them alike.
fn the_store_reads_events_after_a_position(store: &mut dyn Store) {
    let case = "the_store_reads_events_after_a_position";
    assert_eq!(after(case, store, 0), [], "{case}: an empty store");
    let (first, second, other) = (json!("t1"), json!("t2"), json!("o1"));
    store.attribute(origin("Open", 7));
    let mut opened = change(TASK, &first, None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    store.attribute(origin("Pair", 9));
    let mut paired = change(TASK, &second, None, row("Open", "2"));
    paired.events = vec![named("B"), named("C")];
    let mut beside = change(OTHER, &other, None, row("Open", "o"));
    beside.events = vec![named("D")];
    store
        .commit_all(&[Write::Commit(paired), Write::Commit(beside)])
        .unwrap_or_else(|error| panic!("{case}: the pair commits: {error}"));
    let mut refused = change(TASK, &first, None, row("Open", "again"));
    refused.events = vec![named("Refused")];
    assert!(
        store.commit(&refused).is_err(),
        "{case}: a creation of a held identity"
    );
    store.attribute(None);
    let one = held(case, store, &first);
    let mut closing = removal(&first, one.version);
    closing.events = vec![named("E")];
    commit_removal(case, store, &closing);

    let every = after(case, store, 0);
    let names = every
        .iter()
        .map(|committed| committed.event.name.trim_start_matches("contract.tasks."))
        .collect::<Vec<_>>();
    assert_eq!(names, ["A", "B", "C", "D", "E"], "{case}: in commit order");
    assert_eq!(every[0].event, named("A"), "{case}: the event as committed");
    let origins = every
        .iter()
        .map(|committed| committed.origin.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        origins,
        [
            origin("Open", 7),
            origin("Pair", 9),
            origin("Pair", 9),
            origin("Pair", 9),
            None
        ],
        "{case}: each with the command its write was attributed to"
    );
    let positions = every
        .iter()
        .map(|committed| committed.position)
        .collect::<Vec<_>>();
    assert!(positions[0] > 0, "{case}: a position is past 0");
    assert!(
        positions[1] == positions[2] && positions[2] == positions[3],
        "{case}: one write's events share its position: {positions:?}"
    );
    assert!(
        positions[0] < positions[1] && positions[3] < positions[4],
        "{case}: a later write's position is greater: {positions:?}"
    );
    assert_eq!(
        after(case, store, positions[0]),
        every[1..],
        "{case}: after the first write, the second's and the third's"
    );
    assert_eq!(
        after(case, store, positions[1]),
        every[4..],
        "{case}: after the second write, the third's"
    );
    assert_eq!(
        after(case, store, positions[4]),
        [],
        "{case}: after the last"
    );
    if let Some(reading) = store.reading() {
        for position in [0, positions[0], positions[4]] {
            let read = reading
                .events_after(position, usize::MAX)
                .unwrap_or_else(|error| {
                    panic!("{case}: the handle reads the events after {position}: {error}")
                });
            assert_eq!(
                read,
                after(case, store, position),
                "{case}: the handle reads the events after {position} as the store"
            );
        }
    }
}

fn limited(case: &str, store: &mut dyn Store, position: u64, limit: usize) -> Vec<Committed> {
    store.events_after(position, limit).unwrap_or_else(|error| {
        panic!("{case}: at most {limit} events after {position} read: {error}")
    })
}

/// The names of the events [`limited`] reads, joined.
fn joined(case: &str, store: &mut dyn Store, position: u64, limit: usize) -> String {
    names(&limited(case, store, position, limit)).join("")
}

/// Whether `read` is what a read of at most `limit` events answers out of `every`, the events
/// after the same position: the first of them, write by write, up to the write that brings them
/// to `limit`, which is read whole.
fn up_to(read: &[Committed], every: &[Committed], limit: usize) -> bool {
    let Some(last) = read.last() else {
        return limit == 0 || every.is_empty();
    };
    let ends_a_write = every
        .get(read.len())
        .is_none_or(|next| next.position != last.position);
    let before_last = read
        .iter()
        .take_while(|committed| committed.position != last.position)
        .count();
    every.starts_with(read)
        && ends_a_write
        && before_last < limit
        && (read.len() >= limit || read.len() == every.len())
}

/// A read of the events after a position takes a limit ([`Store::events_after`]): it answers
/// the first of them in commit order, write by write, up to the write that brings them to the
/// limit, which is read whole however many events it committed; fewer than the limit only where
/// none is left. A limit of 0 reads none. After a store forgets its events, a limited read from
/// its start answers only what was committed after, however few it asks for. Where the store
/// gives a reading handle, it reads them alike.
fn a_limited_read_answers_whole_writes_up_to_its_limit(store: &mut dyn Store) {
    let case = "a_limited_read_answers_whole_writes_up_to_its_limit";
    assert_eq!(limited(case, store, 0, 1), [], "{case}: an empty store");
    store.attribute(origin("Open", 1));
    let mut opened = change(TASK, &json!("t1"), None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    store.attribute(origin("Pair", 2));
    let mut paired = change(TASK, &json!("t2"), None, row("Open", "2"));
    paired.events = vec![named("B"), named("C")];
    let mut beside = change(OTHER, &json!("o1"), None, row("Open", "o"));
    beside.events = vec![named("D")];
    store
        .commit_all(&[Write::Commit(paired), Write::Commit(beside)])
        .unwrap_or_else(|error| panic!("{case}: the pair commits: {error}"));
    store.attribute(origin("Ping", 3));
    store
        .commit_events(&[named("P"), named("Q")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store.attribute(origin("Third", 4));
    let mut third = change(TASK, &json!("t3"), None, row("Open", "3"));
    third.events = vec![named("E")];
    commit(case, store, &third);
    store.attribute(None);

    let every = after(case, store, 0);
    assert_eq!(names(&every), ["A", "B", "C", "D", "P", "Q", "E"], "{case}");
    assert_eq!(
        joined(case, store, 0, 0),
        "",
        "{case}: a limit of 0 reads none"
    );
    assert_eq!(joined(case, store, 0, 1), "A", "{case}: the first write");
    assert_eq!(
        joined(case, store, 0, 2),
        "ABCD",
        "{case}: the write that reaches the limit is read whole"
    );
    assert_eq!(
        joined(case, store, 0, 4),
        "ABCD",
        "{case}: exactly the limit"
    );
    assert_eq!(
        joined(case, store, 0, 5),
        "ABCDPQ",
        "{case}: past the limit by one write"
    );
    assert_eq!(
        joined(case, store, 0, 100),
        "ABCDPQE",
        "{case}: fewer where none is left"
    );
    let first = every[0].position;
    assert_eq!(
        joined(case, store, first, 1),
        "BCD",
        "{case}: a write of more events than the limit is read whole"
    );
    let mut positions = every
        .iter()
        .map(|committed| committed.position)
        .collect::<Vec<_>>();
    positions.dedup();
    positions.insert(0, 0);
    let reading = store.reading();
    for position in positions {
        let from = after(case, store, position);
        for limit in 0..=8 {
            let read = limited(case, store, position, limit);
            assert!(
                up_to(&read, &from, limit),
                "{case}: at most {limit} after {position}: {:?} of {:?}",
                names(&read),
                names(&from)
            );
            if let Some(reading) = &reading {
                let beside = reading
                    .events_after(position, limit)
                    .unwrap_or_else(|error| {
                        panic!("{case}: the handle reads at most {limit} after {position}: {error}")
                    });
                assert_eq!(
                    beside, read,
                    "{case}: the handle reads at most {limit} after {position} as the store"
                );
            }
        }
    }

    store
        .forget_events()
        .unwrap_or_else(|error| panic!("{case}: the events are forgotten: {error}"));
    store.attribute(origin("Late", 5));
    let mut late = change(TASK, &json!("t4"), None, row("Open", "4"));
    late.events = vec![named("F")];
    commit(case, store, &late);
    store.attribute(None);
    assert_eq!(
        joined(case, store, 0, 1),
        "F",
        "{case}: a limited read from the start skips the forgotten events"
    );
    if let Some(reading) = store.reading() {
        let beside = reading
            .events_after(0, 1)
            .unwrap_or_else(|error| panic!("{case}: the handle reads after the reset: {error}"));
        assert_eq!(names(&beside), ["F"], "{case}: the handle skips them too");
    }
}

fn head(case: &str, store: &mut dyn Store) -> u64 {
    store
        .events_head()
        .unwrap_or_else(|error| panic!("{case}: the head reads: {error}"))
}

/// A store's head ([`Store::events_head`]) is at or past every write that committed an event so
/// far: a read after it answers none of them, and every event committed after it, in commit
/// order. A write of rows alone may move it. After the store forgets its events, a read after
/// its head answers only what was committed since. Where the store gives a reading handle, its
/// head is as good.
fn the_events_head_is_past_every_event_committed(store: &mut dyn Store) {
    let case = "the_events_head_is_past_every_event_committed";
    let empty = head(case, store);
    assert_eq!(after(case, store, empty), [], "{case}: an empty store");
    store.attribute(origin("Open", 1));
    let mut opened = change(TASK, &json!("t1"), None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    let one = head(case, store);
    assert_eq!(
        after(case, store, one),
        [],
        "{case}: no event is after the head"
    );
    assert!(
        after(case, store, 0)
            .iter()
            .all(|committed| committed.position <= one),
        "{case}: the head is at or past every write's position"
    );
    store.attribute(origin("Pair", 2));
    let mut paired = change(TASK, &json!("t2"), None, row("Open", "2"));
    paired.events = vec![named("B"), named("C")];
    let mut beside = change(OTHER, &json!("o1"), None, row("Open", "o"));
    beside.events = vec![named("D")];
    store
        .commit_all(&[Write::Commit(paired), Write::Commit(beside)])
        .unwrap_or_else(|error| panic!("{case}: the pair commits: {error}"));
    store.attribute(origin("Ping", 3));
    store
        .commit_events(&[named("P")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store.attribute(None);
    assert_eq!(
        names(&after(case, store, one)),
        ["B", "C", "D", "P"],
        "{case}: every event committed after the head"
    );
    let quiet = head(case, store);
    let stored = held(case, store, &json!("t1"));
    commit(
        case,
        store,
        &change(
            TASK,
            &json!("t1"),
            Some(stored.version),
            row("Open", "rows"),
        ),
    );
    let moved = head(case, store);
    assert!(moved >= quiet, "{case}: the head never goes back");
    assert_eq!(
        after(case, store, moved),
        [],
        "{case}: a write of rows alone is no event after the head"
    );
    if let Some(reading) = store.reading() {
        let beside = reading
            .events_head()
            .unwrap_or_else(|error| panic!("{case}: the handle reads the head: {error}"));
        assert_eq!(
            after(case, store, beside),
            [],
            "{case}: no event is after the handle's head"
        );
        assert!(
            beside >= quiet,
            "{case}: the handle's head is past every event"
        );
    }

    store
        .forget_events()
        .unwrap_or_else(|error| panic!("{case}: the events are forgotten: {error}"));
    let forgotten = head(case, store);
    assert_eq!(after(case, store, forgotten), [], "{case}: after a reset");
    store.attribute(origin("Late", 4));
    let mut late = change(TASK, &json!("t3"), None, row("Open", "3"));
    late.events = vec![named("E")];
    commit(case, store, &late);
    store.attribute(None);
    assert_eq!(
        names(&after(case, store, forgotten)),
        ["E"],
        "{case}: only what was committed after the reset"
    );
}

/// The names of `committed`, read without their domain.
fn names(committed: &[Committed]) -> Vec<&str> {
    committed
        .iter()
        .map(|committed| committed.event.name.trim_start_matches("contract.tasks."))
        .collect()
}

/// Events committed with no row ([`Store::commit_events`]) are read back with the others, in
/// commit order, at a position of their own past the last write's, attributed as the writes are,
/// and move no row. None commits nothing and is never refused. Conditioned on a scan of an entity
/// another write moved since, they are refused as a write group is ([`Write::scanned`]), and none
/// is read back; on a scan that still holds, they land.
fn events_no_write_of_a_row_carries_are_read_back(store: &mut dyn Store) {
    let case = "events_no_write_of_a_row_carries_are_read_back";
    let first = json!("t1");
    store.attribute(origin("Open", 3));
    let mut opened = change(TASK, &first, None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    let rows = everything(case, store);
    store.attribute(origin("Ping", 4));
    store
        .commit_events(&[named("P"), named("Q")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    store
        .commit_events(&[], &[])
        .unwrap_or_else(|error| panic!("{case}: no events commit: {error}"));
    assert_eq!(everything(case, store), rows, "{case}: no row moves");
    let every = after(case, store, 0);
    assert_eq!(names(&every), ["A", "P", "Q"], "{case}: in commit order");
    assert_eq!(
        every
            .iter()
            .map(|committed| committed.origin.clone())
            .collect::<Vec<_>>(),
        [origin("Open", 3), origin("Ping", 4), origin("Ping", 4)],
        "{case}: attributed as the writes are"
    );
    assert!(
        every[0].position < every[1].position && every[1].position == every[2].position,
        "{case}: a position of their own, shared: {every:?}"
    );

    let stale = Scanned {
        entity: TASK.to_owned(),
        version: scanned(case, store, TASK).version,
    };
    let one = held(case, store, &first);
    commit(
        case,
        store,
        &change(TASK, &first, Some(one.version), row("Open", "moved")),
    );
    let rows = everything(case, store);
    let read = after(case, store, 0);
    let last = read.last().map_or(0, |committed| committed.position);
    let now = scanned(case, store, TASK).version;
    let result = store.commit_events(&[named("Stale")], std::slice::from_ref(&stale));
    if let Err(StoreError::Conflict {
        entity, identity, ..
    }) = &result
    {
        assert_eq!(
            (entity.as_str(), identity.as_str()),
            (TASK, EVERY_INSTANCE),
            "{case}: the conflict names the scanned entity"
        );
    }
    conflict(
        case,
        "events conditioned on a moved scan",
        result,
        Some(stale.version),
        Some(now),
    );
    assert_eq!(
        everything(case, store),
        rows,
        "{case}: the refusal moves no row"
    );
    assert_eq!(
        after(case, store, 0),
        read,
        "{case}: refused events are not read back"
    );
    store
        .commit_events(&[], std::slice::from_ref(&stale))
        .unwrap_or_else(|error| panic!("{case}: no events on a moved scan is no write: {error}"));
    let holding = Scanned {
        entity: TASK.to_owned(),
        version: now,
    };
    store
        .commit_events(&[named("Fresh")], std::slice::from_ref(&holding))
        .unwrap_or_else(|error| panic!("{case}: events on a scan that holds commit: {error}"));
    assert_eq!(
        names(&after(case, store, last)),
        ["Fresh"],
        "{case}: events on a scan that holds are read back"
    );
    if let Some(reading) = store.reading() {
        let read = reading
            .events_after(0, usize::MAX)
            .unwrap_or_else(|error| panic!("{case}: the handle reads the events: {error}"));
        assert_eq!(
            read,
            after(case, store, 0),
            "{case}: the handle reads them alike"
        );
    }
}

/// Once a store forgets its events ([`Store::forget_events`]), they are no longer read back, by
/// the store or its reading handle, and its rows stay as they were; an event committed after is
/// read back at a position past every forgotten one.
fn forgotten_events_are_not_read_back(store: &mut dyn Store) {
    let case = "forgotten_events_are_not_read_back";
    let mut opened = change(TASK, &json!("t1"), None, row("Open", "1"));
    opened.events = vec![named("A")];
    commit(case, store, &opened);
    store
        .commit_events(&[named("P")], &[])
        .unwrap_or_else(|error| panic!("{case}: the events commit: {error}"));
    let forgotten = after(case, store, 0);
    assert_eq!(names(&forgotten), ["A", "P"], "{case}: before");
    let rows = everything(case, store);
    store
        .forget_events()
        .unwrap_or_else(|error| panic!("{case}: the events are forgotten: {error}"));
    assert_eq!(after(case, store, 0), [], "{case}: none is read back");
    assert_eq!(everything(case, store), rows, "{case}: the rows stay");
    if let Some(reading) = store.reading() {
        let read = reading
            .events_after(0, usize::MAX)
            .unwrap_or_else(|error| panic!("{case}: the handle reads the events: {error}"));
        assert_eq!(read, [], "{case}: the handle reads none either");
    }
    let mut second = change(TASK, &json!("t2"), None, row("Open", "2"));
    second.events = vec![named("B")];
    commit(case, store, &second);
    let later = after(case, store, 0);
    assert_eq!(
        names(&later),
        ["B"],
        "{case}: only what was committed after"
    );
    assert!(
        later[0].position > forgotten[1].position,
        "{case}: positions go on growing: {later:?} after {forgotten:?}"
    );
}

/// How many positions [`a_position_scans_and_loads_one_state_of_the_store`] takes at most before
/// one holds.
const POSITIONS: usize = 4;

/// Where the store gives a reading handle, a position of it ([`crate::Reading::at`]) that holds
/// answers one state of the store: a scan of one entity and a load of an instance of another
/// agree, even where a group of writes changing both landed between them, and the position then
/// answers what the store held before the group (a store that takes its entities at once) or
/// does not hold, and a position taken next answers what it held after. A load of an identity
/// that rests nowhere answers `None`, and a read of an entity the position was not taken for
/// fails.
fn a_position_scans_and_loads_one_state_of_the_store(store: &mut dyn Store) {
    let case = "a_position_scans_and_loads_one_state_of_the_store";
    let Some(reading) = store.reading() else {
        return;
    };
    let (task, other) = (json!("t1"), json!("o1"));
    commit(
        case,
        store,
        &change(TASK, &task, None, row("Open", "before")),
    );
    commit(
        case,
        store,
        &change(OTHER, &other, None, row("Open", "before")),
    );
    let entities = [TASK.to_owned(), OTHER.to_owned()];
    let title = |stored: &Stored| stored.row.fields["title"].clone();
    let mut read = None;
    for attempt in 0..POSITIONS {
        let position = reading
            .at(&entities)
            .unwrap_or_else(|error| panic!("{case}: a position is taken: {error}"));
        let scanned = position
            .scan(TASK)
            .unwrap_or_else(|error| panic!("{case}: the position scans: {error}"));
        if attempt == 0 {
            let one = held(case, store, &task);
            let two =
                load(case, store, OTHER, &other).unwrap_or_else(|| panic!("{case}: {other} rests"));
            store
                .commit_all(&[
                    Write::Commit(change(TASK, &task, Some(one.version), row("Open", "after"))),
                    Write::Commit(change(
                        OTHER,
                        &other,
                        Some(two.version),
                        row("Open", "after"),
                    )),
                ])
                .unwrap_or_else(|error| panic!("{case}: the writes commit together: {error}"));
        }
        let loaded = position
            .load(OTHER, &other)
            .unwrap_or_else(|error| panic!("{case}: the position loads: {error}"))
            .unwrap_or_else(|| panic!("{case}: {other} rests"));
        assert_eq!(
            position
                .load(OTHER, &json!("nowhere"))
                .unwrap_or_else(|error| panic!("{case}: the position loads: {error}")),
            None,
            "{case}: an identity that rests nowhere"
        );
        assert!(
            position.load("contract.tasks.Untaken", &other).is_err(),
            "{case}: a load of an entity the position was not taken for fails"
        );
        if position
            .holds()
            .unwrap_or_else(|error| panic!("{case}: the position is checked: {error}"))
        {
            let [(identity, row)] = scanned.rows.as_slice() else {
                panic!("{case}: one task is scanned: {scanned:?}");
            };
            assert_eq!(identity, &task, "{case}");
            read = Some((attempt, title(row), title(&loaded)));
            break;
        }
    }
    let Some((attempt, scanned, loaded)) = read else {
        panic!(
            "{case}: no position of {POSITIONS} held, though nothing was written after the first"
        );
    };
    assert_eq!(
        scanned, loaded,
        "{case}: the scan and the load of one position answer one state of the store"
    );
    let expected = if attempt == 0 { "before" } else { "after" };
    assert_eq!(
        scanned,
        json!(expected),
        "{case}: a position that holds at once answers the store before the group, a later one \
         after it"
    );
}
