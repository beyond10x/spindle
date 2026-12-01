//! Adversarial cases for `story:concurrent-reads`: what a [`Reader`] reads beside the host's
//! thread, and what reading costs the writer.
//!
//! The fixture `tests/fixtures/rows` declares one component, `desk`, owning `Loan` and `Member`.
//!
//! - The rows a reader counts (`Reader::rows`, what `GET /__spindle/metrics` reports as
//!   `spindle_entity_rows`) are read beside the host's thread too, so they must be a state after
//!   some command or reset, never part of one: not a set removal half counted, not a reset half
//!   loaded.
//! - The writer must not pay for a read: a read of one small entity, or of the events published,
//!   must not make every write copy the whole store or the whole event history.
//! - A burst of reads on a SQLite store must not leave a connection per read open for good.
//! - Many resets must not leave the files of earlier stores open.

use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(target_os = "linux")]
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Reader, Seed, World};
use spindle_kernel::{Change, Row, Write};

const LOAN: &str = "lending.loans.Loan";
const LOANS: &str = "lending.loans.LoanCard";
const MEMBERS: &str = "lending.loans.MemberCard";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rows")
}

fn environment(store: &str) -> Environment {
    Environment::parse(&format!(
        concat!(
            "format = \"spindle-environment/1\"\n",
            "name = \"reads\"\n",
            "os = \"linux\"\n",
            "arch = \"x86_64\"\n",
            "\n",
            "[provides]\n",
            "\"store.durable\" = [\"{store}\"]\n",
            "\"store.ephemeral\" = [\"{store}\"]\n",
            "\"identity.mint\" = [\"uuid-v4\"]\n",
            "clock = [\"system\"]\n",
            "channel = [\"in-process\"]\n",
            "projection = [\"in-process\"]\n",
        ),
        store = store
    ))
    .expect("the environment parses")
}

fn host(store: &str, state: &Path) -> Host {
    let ir = spindle_spec::load(&fixture())
        .expect("the rows fixture compiles")
        .ir;
    Host::new(ir, &environment(store), Arc::new(ManualClock::new()), state)
        .unwrap_or_else(|error| panic!("the {store} host opens: {error}"))
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn submit(host: &mut Host, command: &str, input: Value) {
    host.submit(command, object(input))
        .unwrap_or_else(|error| panic!("{command} runs: {error}"));
}

/// A world of `count` loans `prefix-<n>`, each out to `borrower` and due on 2026-01-01.
fn world(prefix: &str, count: usize, borrower: &str) -> World {
    World {
        rows: (0..count)
            .map(|index| Seed {
                entity: LOAN.to_owned(),
                identity: json!(format!("{prefix}-{index}")),
                row: Row {
                    state: "Out".to_owned(),
                    fields: [
                        ("borrower".to_owned(), json!(borrower)),
                        ("due".to_owned(), json!("2026-01-01T00:00:00Z")),
                    ]
                    .into(),
                },
            })
            .collect(),
        answers: None,
        mint: None,
        clock: None,
    }
}

/// The rows of [`world`] as one store's writes, each written as [`Host::reset_to`] writes a row of
/// its world: an instance created (no expected version), with no event and no scan. Written in
/// one [`spindle_kernel::Store::commit_all`], they are one append group.
pub(crate) fn world_writes(prefix: &str, count: usize, borrower: &str) -> Vec<Write> {
    world(prefix, count, borrower)
        .rows
        .into_iter()
        .map(|seed| {
            Write::Commit(Change {
                entity: seed.entity,
                identity: seed.identity,
                expected: None,
                row: seed.row,
                events: Vec::new(),
                scanned: Vec::new(),
            })
        })
        .collect()
}

/// How many loans `reader` counts now.
fn loans(reader: &Reader) -> usize {
    reader
        .rows()
        .expect("the reader counts the rows")
        .into_iter()
        .find(|(entity, _)| entity == LOAN || entity.ends_with(".Loan"))
        .map(|(_, count)| count)
        .expect("the reader counts loans")
}

const IDLE: u8 = 0;
const WATCHED: u8 = 1;

/// Counts loans through `reader` until `stop`, keeping each count read wholly while `phase` was
/// [`WATCHED`]: read after the phase was seen watched and before it was seen watched again.
fn sample(reader: &Reader, phase: &AtomicU8, stop: &AtomicBool) -> Vec<usize> {
    let mut kept = Vec::new();
    while !stop.load(Ordering::SeqCst) {
        let before = phase.load(Ordering::SeqCst);
        let count = loans(reader);
        let after = phase.load(Ordering::SeqCst);
        if before == WATCHED && after == WATCHED {
            kept.push(count);
        }
    }
    kept
}

/// A reset reaches its readers whole ([`Reader`]: "a reset hands its readers the emptied stores
/// only once every store is emptied and its world loaded"): a count of the rows read while it
/// runs is the count before it or the count of the world it loads. `GET /__spindle/metrics`
/// reports this count as `spindle_entity_rows` beside the host's thread.
#[test]
fn adversary_a_reader_counts_the_rows_before_a_reset_or_after_it_never_between() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    reset_counted_whole(host("memory", state.path()), 20, 300);
}

/// [`adversary_a_reader_counts_the_rows_before_a_reset_or_after_it_never_between`] on `host`:
/// `rounds` resets from 5 loans to `after` loans, each counted while it runs.
pub(crate) fn reset_counted_whole(mut host: Host, rounds: usize, after: usize) {
    const BEFORE: usize = 5;
    let reader = host.reader();
    let phase = Arc::new(AtomicU8::new(IDLE));
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (phase, stop) = (Arc::clone(&phase), Arc::clone(&stop));
        std::thread::spawn(move || sample(&reader, &phase, &stop))
    };
    for _ in 0..rounds {
        host.reset_to(world("before", BEFORE, "reader-0"))
            .expect("the small world loads");
        phase.store(WATCHED, Ordering::SeqCst);
        host.reset_to(world("after", after, "reader-0"))
            .expect("the large world loads");
        phase.store(IDLE, Ordering::SeqCst);
    }
    stop.store(true, Ordering::SeqCst);
    let kept = sampler.join().expect("the sampler ends");
    assert!(
        !kept.is_empty(),
        "no count was read while a reset ran: the case observed nothing"
    );
    let between = kept
        .iter()
        .filter(|count| **count != BEFORE && **count != after)
        .collect::<Vec<_>>();
    assert!(
        between.is_empty(),
        "{} of {} counts read during a reset from {BEFORE} to {after} loans were neither: {:?}",
        between.len(),
        kept.len(),
        between.iter().take(20).collect::<Vec<_>>()
    );
}

/// A set outcome's removals are one write ([`spindle_kernel::Store::commit_all`]), so a count of
/// the rows read while it lands is the count before it or after it, never part of it.
#[test]
fn adversary_a_reader_counts_a_set_removal_whole() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    purge_counted_whole(host("memory", state.path()), 60, 100);
}

/// [`adversary_a_reader_counts_a_set_removal_whole`] on `host`, up to `rounds_at_most` purges of
/// `lent` loans each.
pub(crate) fn purge_counted_whole(mut host: Host, rounds_at_most: usize, lent: usize) {
    let reader = host.reader();
    let phase = Arc::new(AtomicU8::new(IDLE));
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (phase, stop) = (Arc::clone(&phase), Arc::clone(&stop));
        std::thread::spawn(move || sample(&reader, &phase, &stop))
    };
    let mut rounds = 0;
    let started = Instant::now();
    while rounds < rounds_at_most && started.elapsed() < Duration::from_secs(60) {
        rounds += 1;
        for index in 0..lent {
            let loan = format!("loan-{rounds}-{index}");
            submit(
                &mut host,
                "lending.loans.Lend",
                json!({"loan_id": loan, "borrower": "reader-0", "due": "2026-01-01T00:00:00Z"}),
            );
            submit(&mut host, "lending.loans.Return", json!({"loan_id": loan}));
        }
        phase.store(WATCHED, Ordering::SeqCst);
        submit(
            &mut host,
            "lending.loans.Purge",
            json!({"borrower": "reader-0"}),
        );
        phase.store(IDLE, Ordering::SeqCst);
    }
    stop.store(true, Ordering::SeqCst);
    let kept = sampler.join().expect("the sampler ends");
    assert!(
        !kept.is_empty(),
        "no count was read while a purge ran: the case observed nothing"
    );
    let between = kept
        .iter()
        .filter(|count| **count != lent && **count != 0)
        .collect::<Vec<_>>();
    assert!(
        between.is_empty(),
        "{} of {} counts read while a purge removed {lent} loans in one write were part of it: \
         {:?}",
        between.len(),
        kept.len(),
        between.iter().take(20).collect::<Vec<_>>()
    );
}

/// What the thread beside the writer does while a command is timed.
const NOTHING: u64 = 0;
const READING: u64 = 1;

/// How many commands each block times, and how many blocks each way.
const BLOCK: usize = 5;
const BLOCKS: usize = 8;

/// How a command is run on the host, answering the time it took: [`timed`], or one a test slows
/// or prices.
type Submit = fn(&mut Host, &str, Value) -> Duration;

/// [`submit`], answering the time it took.
fn timed(host: &mut Host, command: &str, input: Value) -> Duration {
    let started = Instant::now();
    submit(host, command, input);
    started.elapsed()
}

/// Times `Join` commands on `host`, each run with `submit`, in blocks that alternate between a
/// thread beside it that reads through `reader` with `read` and the same thread burning the
/// processor and reading nothing, so that the load of the machine falls on both alike.
///
/// A block starts once the thread beside has taken its switch, which it does only between two
/// of its reads: the read it was running has ended, and in a block that reads nothing no other
/// starts. The block then runs one command untimed, which pays for what the block before left,
/// as a write after a read pays for that read, and times [`BLOCK`].
///
/// The blocks stop after their count or at `deadline`, whichever comes first: a block started
/// before it runs to its end, and none starts after it, not even one whose switch the thread
/// beside took only after it. Answers the times beside no read, then those beside a read, then
/// the instant each block began, read once where it is compared with `deadline`.
fn joins(
    host: &mut Host,
    reader: &Reader,
    read: fn(&Reader),
    submit: Submit,
    deadline: Instant,
) -> (Vec<Duration>, Vec<Duration>, Vec<Instant>) {
    // The number of the switch in all but the lowest bit, what the thread beside does from it on
    // in the lowest; and the number of the switch the thread beside has taken.
    let mode = Arc::new(AtomicU64::new(NOTHING));
    let taken = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let beside = {
        let (reader, mode, taken, stop) = (
            reader.clone(),
            Arc::clone(&mode),
            Arc::clone(&taken),
            Arc::clone(&stop),
        );
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                let word = mode.load(Ordering::SeqCst);
                taken.store(word >> 1, Ordering::SeqCst);
                if word & 1 == READING {
                    read(&reader);
                } else {
                    let mut sum = 0_u64;
                    for value in 0..2_000_u64 {
                        sum = std::hint::black_box(sum.wrapping_add(value));
                    }
                }
            }
        })
    };
    let (mut idle, mut reading, mut starts) = (Vec::new(), Vec::new(), Vec::new());
    let mut member = 0;
    let mut join = |host: &mut Host| {
        member += 1;
        submit(
            host,
            "lending.loans.Join",
            json!({"member_id": format!("member-{member}"), "name": "N"}),
        )
    };
    for block in 0..BLOCKS * 2 {
        if Instant::now() >= deadline {
            break;
        }
        let now = if block % 2 == 0 { NOTHING } else { READING };
        let switch = u64::try_from(block).expect("a few blocks") + 1;
        mode.store(switch << 1 | now, Ordering::SeqCst);
        while taken.load(Ordering::SeqCst) < switch && Instant::now() < deadline {
            std::thread::sleep(Duration::from_micros(200));
        }
        let begun = Instant::now();
        if taken.load(Ordering::SeqCst) < switch || begun >= deadline {
            break;
        }
        starts.push(begun);
        join(host);
        for _ in 0..BLOCK {
            let time = join(host);
            if now == READING {
                reading.push(time);
            } else {
                idle.push(time);
            }
        }
    }
    stop.store(true, Ordering::SeqCst);
    beside.join().expect("the thread beside ends");
    (idle, reading, starts)
}

fn read_members(reader: &Reader) {
    std::hint::black_box(reader.list(MEMBERS).expect("the members list"));
}

fn read_events(reader: &Reader) {
    std::hint::black_box(reader.published().expect("the events read"));
}

/// The mean of `durations` without the slowest tenth, which a loaded machine's scheduler
/// decides rather than the code.
fn trimmed_mean(mut durations: Vec<Duration>) -> Duration {
    durations.sort();
    let kept = &durations[..durations.len() - durations.len() / 10];
    kept.iter().sum::<Duration>() / u32::try_from(kept.len()).expect("a few times")
}

/// The command times beside a read, against those beside a thread that reads nothing: the
/// trimmed mean at most [`SLOWER`] times as long, plus [`SLACK`].
const SLOWER: u32 = 4;
const SLACK: Duration = Duration::from_millis(2);

/// How many commands each mode must have timed for the comparison to mean anything: two blocks.
const MIN_COMMANDS: usize = BLOCK * 2;

/// The comparison of the command times `joins` took under the deadline `within`: it fails,
/// naming both counts, where either mode timed fewer than [`MIN_COMMANDS`], rather than skip.
fn assert_not_paid_for(
    what: &str,
    (idle, reading): (Vec<Duration>, Vec<Duration>),
    within: Duration,
) {
    assert!(
        idle.len() >= MIN_COMMANDS && reading.len() >= MIN_COMMANDS,
        "{what}: {} idle and {} reading commands ran within the deadline of {within:?}, fewer \
         than the {MIN_COMMANDS} each mode needs to compare them",
        idle.len(),
        reading.len()
    );
    let count = reading.len();
    let (idle, reading) = (trimmed_mean(idle), trimmed_mean(reading));
    assert!(
        reading <= idle * SLOWER + SLACK,
        "{what}: a command takes {reading:?} (trimmed mean of {count}) while a thread reads \
         beside the host, {idle:?} while the same thread reads nothing: the writer pays for the \
         read"
    );
}

/// The [`spindle_kernel::Reading`] contract: "the writer never waits for a read beyond the moment
/// it takes to hand it the store's current state". The memory store holds every entity as one
/// value, so a read of the members (none) holds every loan, and a write of a member while it
/// reads copies all of them.
#[test]
fn adversary_reading_a_small_view_does_not_make_each_write_copy_the_whole_store() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    small_view_not_paid_for(host("memory", state.path()), 20_000, IN_MEMORY);
}

/// The deadline of a memory store's case: its blocks of fast commands end long before it.
const IN_MEMORY: Duration = Duration::from_secs(30);

/// [`adversary_reading_a_small_view_does_not_make_each_write_copy_the_whole_store`] on `host`,
/// with `held` loans, the reset and the blocks of commands under one deadline `within` from the
/// start: the blocks stop at it, and the comparison uses those that ran.
pub(crate) fn small_view_not_paid_for(mut host: Host, held: usize, within: Duration) {
    let deadline = Instant::now() + within;
    host.reset_to(world("held", held, "reader-0"))
        .expect("the world loads");
    let reader = host.reader();
    let (idle, reading, _) = joins(&mut host, &reader, read_members, timed, deadline);
    assert_not_paid_for(
        &format!("joining a member beside a read of the members, with {held} loans held"),
        (idle, reading),
        within,
    );
}

/// The PostgreSQL cases' measurement on `host`, whose store already holds `held` loans, written
/// before the host opened ([`world_writes`]): the reader counts and lists them all before the
/// deadline starts, then every block of commands runs under the deadline `within`, which bounds
/// the blocks alone, whatever a round trip costs before them. Fails where a mode timed fewer
/// than every block's commands, naming both counts, then compares as [`assert_not_paid_for`],
/// and prints the loans, the counts, the trimmed means and the time the blocks took.
pub(crate) fn held_small_view_not_paid_for(mut host: Host, held: usize, within: Duration) {
    let reader = host.reader();
    let counted = loans(&reader);
    let listed = reader.list(LOANS).expect("the loans list").len();
    assert!(
        counted == held && listed == held,
        "the reader counts {counted} loans and lists {listed} before the measurement, where the \
         store holds the {held} written before the host opened"
    );
    let started = Instant::now();
    let (idle, reading, _) = joins(&mut host, &reader, read_members, timed, started + within);
    let took = started.elapsed();
    let every = BLOCK * BLOCKS;
    assert!(
        idle.len() == every && reading.len() == every,
        "{} idle and {} reading commands ran within the deadline of {within:?} with {held} loans \
         held, where every block run times {every} in each mode",
        idle.len(),
        reading.len()
    );
    let means = (trimmed_mean(idle.clone()), trimmed_mean(reading.clone()));
    assert_not_paid_for(
        &format!("joining a member beside a read of the members, with {held} loans held"),
        (idle, reading),
        within,
    );
    eprintln!(
        "small view: {held} loans held; {every} idle and {every} reading commands; trimmed mean \
         {:?} idle, {:?} reading; the blocks took {took:?} of {within:?}",
        means.0, means.1
    );
}

/// What each command of [`the_blocks_stop_at_their_deadline`] waits before it runs.
const SLOW: Duration = Duration::from_millis(200);

/// [`submit`], [`SLOW`] later: a command on a runner so loaded that the blocks cannot all run.
fn slowly(host: &mut Host, command: &str, input: Value) -> Duration {
    let started = Instant::now();
    std::thread::sleep(SLOW);
    submit(host, command, input);
    started.elapsed()
}

/// The blocks of commands stop at their deadline: the one that starts before it ends, no other
/// starts. Without the deadline the 96 commands of 200 ms (80 timed, one untimed a block) take
/// 19 s. The case reads when each block began, not how long the blocks took: on a loaded runner
/// the [`SLOW`] waits overshoot (macOS: 3.79 s for two blocks under 2 s) while the deadline still
/// stopped the blocks.
#[test]
fn the_blocks_stop_at_their_deadline() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let mut host = host("memory", state.path());
    let reader = host.reader();
    let within = Duration::from_secs(2);
    let started = Instant::now();
    let deadline = started + within;
    let (_, _, starts) = joins(&mut host, &reader, read_members, slowly, deadline);
    let late = starts
        .iter()
        .enumerate()
        .filter(|(_, start)| **start >= deadline)
        .map(|(block, start)| format!("block {block} at {:?}", start.duration_since(started)))
        .collect::<Vec<_>>();
    assert!(
        late.is_empty(),
        "{} of {} blocks began at or after the deadline of {within:?}: {}",
        late.len(),
        starts.len(),
        late.join(", ")
    );
    assert!(
        !starts.is_empty(),
        "no block began under a deadline of {within:?}: the case observed nothing"
    );
    let blocks = starts.len();
    assert!(
        blocks < BLOCKS * 2,
        "{blocks} blocks ran under a deadline of {within:?}, every one of the {}: the deadline \
         stopped none",
        BLOCKS * 2
    );
}

/// The deadline of [`adversary_w43_u3_no_block_begins_after_a_switch_taken_past_the_deadline`],
/// which [`held_to_the_deadline`] holds the thread beside until.
static HELD_UNTIL: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// Whether a read of [`held_to_the_deadline`] began before its deadline.
static HELD: AtomicBool = AtomicBool::new(false);

/// When each command of [`noted`] began and ended, in the order they ran.
static NOTED: std::sync::Mutex<Vec<(Instant, Instant)>> = std::sync::Mutex::new(Vec::new());

/// [`submit`], noting in [`NOTED`] when it began and ended: what the test reads of a block,
/// apart from what `joins` records of it. It waits for nothing, so that the first reading block
/// begins long before the deadline on a loaded runner too (with 50 ms a command and a deadline
/// of 1 s, 277 of 640 copies pinned 128 at a time to one core began none before it).
fn noted(host: &mut Host, command: &str, input: Value) -> Duration {
    let began = Instant::now();
    submit(host, command, input);
    let ended = Instant::now();
    NOTED.lock().expect("the notes").push((began, ended));
    ended - began
}

/// [`read_members`], then spinning until [`HELD_UNTIL`]: the thread beside takes its next
/// switch within microseconds after the deadline, while the writer sleeps in its switch wait.
fn held_to_the_deadline(reader: &Reader) {
    read_members(reader);
    let until = HELD_UNTIL
        .lock()
        .expect("the deadline")
        .expect("the deadline is set");
    if Instant::now() < until {
        HELD.store(true, Ordering::SeqCst);
    }
    while Instant::now() < until {
        std::hint::spin_loop();
    }
}

/// Adversary, wave 43 U3: [`joins`] promises that no block starts after its deadline, "not even
/// one whose switch the thread beside took only after it". The first reading block holds the
/// thread beside until the deadline, so the next block's switch is taken just past it while the
/// writer sleeps in its 200 us switch wait. The case reads when each block's first command
/// began from the commands themselves ([`noted`]), not from the starts `joins` records and
/// compares with the same deadline: [`the_blocks_stop_at_their_deadline`] asserts on those
/// alone, so it stays green where `joins` drops its check of the start after the switch wait
/// (the block runs late), records its start before that wait, or keeps running blocks it does
/// not record.
#[test]
fn adversary_w43_u3_no_block_begins_after_a_switch_taken_past_the_deadline() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let mut host = host("memory", state.path());
    let reader = host.reader();
    let within = Duration::from_secs(2);
    let started = Instant::now();
    let deadline = started + within;
    *HELD_UNTIL.lock().expect("the deadline") = Some(deadline);
    let (idle, reading, starts) = joins(&mut host, &reader, held_to_the_deadline, noted, deadline);
    let notes = NOTED.lock().expect("the notes").clone();
    let firsts = notes
        .chunks(BLOCK + 1)
        .map(|block| block[0].0)
        .collect::<Vec<_>>();
    let late = firsts
        .iter()
        .enumerate()
        .filter(|(_, first)| **first >= deadline)
        .map(|(block, first)| format!("block {block} at {:?}", first.duration_since(started)))
        .collect::<Vec<_>>();
    assert!(
        late.is_empty(),
        "{} of {} blocks ran their first command at or after the deadline of {within:?}: {}; \
         joins recorded {} starts, the last at {:?}",
        late.len(),
        firsts.len(),
        late.join(", "),
        starts.len(),
        starts.last().map(|start| start.duration_since(started))
    );
    assert!(
        HELD.load(Ordering::SeqCst),
        "no read held the thread beside before the deadline of {within:?}: the case observed \
         nothing"
    );
    assert_eq!(
        (notes.len(), idle.len() + reading.len()),
        (starts.len() * (BLOCK + 1), starts.len() * BLOCK),
        "the commands that ran, and those timed, against the {} block starts joins recorded",
        starts.len()
    );
    for (block, (start, first)) in starts.iter().zip(&firsts).enumerate() {
        let before = block
            .checked_sub(1)
            .map_or(started, |earlier| notes[earlier * (BLOCK + 1) + BLOCK].1);
        assert!(
            before <= *start && *start <= *first,
            "joins recorded block {block} as begun at {:?}, outside the wait between the block \
             before it, ended at {:?}, and its first command at {:?}",
            start.duration_since(started),
            before.duration_since(started),
            first.duration_since(started)
        );
    }
}

/// Too few commands in a mode fail the comparison, naming both counts, the minimum and the
/// deadline: a case that skipped there would pass a writer that pays for the read.
#[test]
fn too_few_commands_fail_naming_the_counts() {
    let times = |count: usize| vec![Duration::from_millis(1); count];
    let within = Duration::from_secs(8);
    let panic = std::panic::catch_unwind(|| {
        assert_not_paid_for("a few joins", (times(3), times(7)), within);
    })
    .expect_err("3 idle and 7 reading times are too few to compare, and the comparison passed");
    let message = panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .unwrap_or_default();
    for part in [
        "3 idle".to_owned(),
        "7 reading".to_owned(),
        MIN_COMMANDS.to_string(),
        "8s".to_owned(),
    ] {
        assert!(
            message.contains(&part),
            "the comparison of 3 idle and 7 reading times under {within:?} answered {message:?}, \
             which does not name {part:?}"
        );
    }
}

/// Adversary, wave 40 U6: one mode a command short of [`MIN_COMMANDS`] fails the comparison
/// however many the other mode timed, and two full blocks each are enough. The case above gives
/// both modes too few, so it stays green where the count check reads `||` for `&&` or `>` for
/// `>=`: then 9 idle times beside 40 reading ones reach the trimmed mean, which drops none of 9.
#[test]
fn adversary_w40_u6_one_mode_short_of_the_minimum_fails_whatever_the_other_timed() {
    let times = |count: usize| vec![Duration::from_millis(1); count];
    let within = Duration::from_secs(8);
    let short = MIN_COMMANDS - 1;
    for (idle, reading) in [(short, BLOCK * BLOCKS), (BLOCK * BLOCKS, short)] {
        let panic = std::panic::catch_unwind(|| {
            assert_not_paid_for("one mode short", (times(idle), times(reading)), within);
        })
        .expect_err("one mode a command short of the minimum, and the comparison passed");
        let message = panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
            .unwrap_or_default();
        assert!(
            message.contains(&format!("{idle} idle"))
                && message.contains(&format!("{reading} reading")),
            "{idle} idle and {reading} reading times failed for another reason: {message:?}"
        );
    }
    assert_not_paid_for(
        "two blocks each",
        (times(MIN_COMMANDS), times(MIN_COMMANDS)),
        within,
    );
}

/// Whether the thread beside read since [`paying`] last ran a command.
static READ_SINCE_WRITE: AtomicBool = AtomicBool::new(false);

/// [`read_members`], noting that a read ran.
fn read_noted(reader: &Reader) {
    READ_SINCE_WRITE.store(true, Ordering::SeqCst);
    read_members(reader);
}

/// What a command of [`paying`] costs, and what it costs on top where a read ran since the last.
const OWN: Duration = Duration::from_millis(10);
const PAID: Duration = Duration::from_millis(40);

/// How long a command of [`paying`] waits for a read beside it before it counts as one beside
/// no read.
const NO_READ: Duration = Duration::from_millis(50);

/// A writer that pays for the read beside it, as the reviewed mutant of the reading handle
/// does (a read makes the next write copy every entity): a command answers [`OWN`], and
/// [`OWN`] + [`PAID`] where a read ran since the last command. It answers those times rather
/// than taking them, so that what a loaded runner adds to every command (on macOS's runner a
/// command meant to take 50 ms took 142 ms) does not decide the case; it waits up to
/// [`NO_READ`] for a read, so that a thread beside that the runner held back still reads.
fn paying(host: &mut Host, command: &str, input: Value) -> Duration {
    let started = Instant::now();
    while !READ_SINCE_WRITE.load(Ordering::SeqCst) && started.elapsed() < NO_READ {
        std::thread::sleep(Duration::from_millis(1));
    }
    let paid = READ_SINCE_WRITE.swap(false, Ordering::SeqCst);
    submit(host, command, input);
    if paid { OWN + PAID } else { OWN }
}

/// Adversary, wave 40 U6: a writer whose every command beside a read takes 5 times its own
/// time (50 ms against 10 ms, over the bound of 4 times plus 2 ms, 42 ms) fails the comparison
/// over all `BLOCKS * 2` blocks. Before each block ran a command untimed after its switch, it
/// passed: the first command of each idle block paid for the read the block before it ended
/// with, so 7 of the 40 idle times were paid, the trim dropped 4 and the idle mean rose to
/// about 13.3 ms, a bound of about 55 ms. The reviewed mutant on PostgreSQL did the same: each
/// idle block's first command took 17 to 27 ms against about 2.5 ms, the idle mean rose from
/// about 2.5 to 4.0 to 4.8 ms, and 200 loans passed. With the command untimed but the switch
/// slept rather than observed, a read the thread beside had started could still land in an
/// idle block, and wall times decided the case: on macOS's runner 16 of the 40 idle commands
/// took 50 ms or more, and it passed.
#[test]
fn adversary_w40_u6_a_writer_paying_five_times_its_time_for_each_read_fails() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let mut host = host("memory", state.path());
    let reader = host.reader();
    READ_SINCE_WRITE.store(false, Ordering::SeqCst);
    let deadline = Instant::now() + IN_MEMORY;
    let (idle, reading, _) = joins(&mut host, &reader, read_noted, paying, deadline);
    assert_eq!(
        (idle.len(), reading.len()),
        (BLOCK * BLOCKS, BLOCK * BLOCKS),
        "every block ran"
    );
    let verdict = std::panic::catch_unwind(|| {
        assert_not_paid_for(
            "a writer paying 5 times its time for each read",
            (idle.clone(), reading.clone()),
            IN_MEMORY,
        );
    });
    let paid_idle = idle.iter().filter(|taken| **taken >= OWN + PAID).count();
    assert!(
        verdict.is_err(),
        "a writer whose commands beside a read take {:?} against {OWN:?} passed the comparison: \
         {paid_idle} of the {} idle commands paid for the read before their block",
        reading.iter().sum::<Duration>() / u32::try_from(reading.len()).expect("a few"),
        idle.len()
    );
}

/// The same for `GET /api/events`: every event published since the last reset is one value its
/// readers share, so a command that publishes while a read holds it copies the whole history.
#[test]
fn adversary_reading_the_events_does_not_make_each_command_copy_every_event_published() {
    let deadline = Instant::now() + IN_MEMORY;
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let mut host = host("memory", state.path());
    for index in 0..20_000 {
        submit(
            &mut host,
            "lending.loans.Lend",
            json!({"loan_id": format!("l-{index}"), "borrower": "b", "due": "2026-01-01T00:00:00Z"}),
        );
    }
    let reader = host.reader();
    assert!(
        reader.published().expect("the events read").len() >= 20_000,
        "the history is held"
    );
    let (idle, reading, _) = joins(&mut host, &reader, read_events, timed, deadline);
    assert_not_paid_for(
        "joining a member beside a read of the events, with 20000 events published",
        (idle, reading),
        IN_MEMORY,
    );
}

/// The file descriptors this process holds open on a path under `dir`, deleted ones included,
/// read from `/proc/self/fd`, which only Linux has.
#[cfg(target_os = "linux")]
fn open_under(dir: &Path) -> Vec<String> {
    let dir = dir
        .canonicalize()
        .unwrap_or_else(|_| dir.to_path_buf())
        .to_string_lossy()
        .into_owned();
    std::fs::read_dir("/proc/self/fd")
        .expect("the process's descriptors are listed")
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .map(|target| target.to_string_lossy().into_owned())
        .filter(|target| target.starts_with(&dir))
        .collect()
}

/// How many descriptors a SQLite host may hold on its state once reads are done: the writer's
/// file, log and index, and a few reading connections kept for the next reads.
#[cfg(target_os = "linux")]
const KEPT: usize = 48;

/// A burst of reads on a SQLite store opens a connection for each read that runs at once
/// ([`spindle_kernel::SqliteStore`]'s reading handle). Each is kept for good, three descriptors
/// apiece, so one burst of N reads holds about 3N descriptors until the store is closed; at the
/// common soft limit of 1024 descriptors a burst of some 330 slow reads leaves none for the
/// listener's next connection or the writer.
#[cfg(target_os = "linux")]
#[test]
fn adversary_a_burst_of_reads_on_sqlite_does_not_keep_a_connection_per_read() {
    const READS: usize = 96;
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let mut host = host("sqlite", state.path());
    host.reset_to(world("held", 1_000, "reader-0"))
        .expect("the world loads");
    let reader = host.reader();
    assert_eq!(reader.list(LOANS).expect("the loans list").len(), 1_000);
    let before = open_under(state.path()).len();
    let barrier = Arc::new(Barrier::new(READS));
    let readers = (0..READS)
        .map(|_| {
            let (reader, barrier) = (reader.clone(), Arc::clone(&barrier));
            std::thread::spawn(move || {
                barrier.wait();
                reader.list(LOANS).expect("the loans list").len()
            })
        })
        .collect::<Vec<_>>();
    for read in readers {
        assert_eq!(read.join().expect("a read ends"), 1_000);
    }
    let after = open_under(state.path());
    assert!(
        after.len() <= KEPT,
        "after a burst of {READS} reads the process holds {} descriptors on the SQLite state \
         ({before} before the burst), each read's connection kept open",
        after.len()
    );
    drop(host);
}

/// A reset moves a SQLite store's files aside and opens it again; the reading handle of the
/// closed store must go with it, so that many resets leave no file of an earlier store open.
#[cfg(target_os = "linux")]
#[test]
fn adversary_many_resets_leave_no_earlier_sqlite_file_open() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let mut host = host("sqlite", state.path());
    let reader = host.reader();
    for round in 0..30 {
        submit(
            &mut host,
            "lending.loans.Lend",
            json!({"loan_id": format!("l-{round}"), "borrower": "b", "due": "2026-01-01T00:00:00Z"}),
        );
        assert_eq!(reader.list(LOANS).expect("the loans list").len(), 1);
        host.reset().expect("the reset empties the store");
    }
    let open = open_under(state.path());
    let deleted = open
        .iter()
        .filter(|target| target.ends_with("(deleted)"))
        .collect::<Vec<_>>();
    assert!(
        deleted.is_empty() && open.len() <= KEPT,
        "after 30 resets the process holds {} descriptors on the state, {} of them on files a \
         reset removed: {deleted:?}",
        open.len(),
        deleted.len()
    );
}

/// Read-your-writes on SQLite: once a command returns, a reader on another thread reads it, with
/// no wait, every time.
#[test]
fn adversary_a_reader_reads_a_command_once_it_returns_on_sqlite() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    reads_each_command_once_it_returns(host("sqlite", state.path()));
}

/// [`adversary_a_reader_reads_a_command_once_it_returns_on_sqlite`] on `host`.
pub(crate) fn reads_each_command_once_it_returns(mut host: Host) {
    let reader = host.reader();
    for round in 0..40 {
        submit(
            &mut host,
            "lending.loans.Lend",
            json!({"loan_id": format!("l-{round}"), "borrower": "b", "due": "2026-01-01T00:00:00Z"}),
        );
        let read = {
            let reader = reader.clone();
            std::thread::spawn(move || reader.list(LOANS).expect("the loans list").len())
                .join()
                .expect("the read ends")
        };
        assert_eq!(read, round + 1, "round {round}: the read sees the command");
        assert_eq!(
            loans(&reader),
            round + 1,
            "round {round}: the count sees it"
        );
    }
}
