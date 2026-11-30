//! Adversary, wave 50 U3 (`story:kpi-runtime-figures`), round 1.
//!
//! The runtime figures are counted on memory stores (the implementor's departure from D4/D5),
//! where a read of the store's event head costs a lock and no allocation. On the laptop
//! environment's SQLite store the same read is a galloping search of the feed, each probe one
//! blocking call of the event log (`spindle-kernel/src/sqlite.rs`, `feed_end` and `feed_last`):
//! the very cost `story:hot-paths-skip-unused-work` removed and this story's Why names ("48
//! blocking log reads for 24 loans"). `CountingStore` hands `events_head` on uncounted
//! (`spindle-telemetry/src/kernel.rs`), so no counter sees it either.
//!
//! The cases play rally exactly as `figures` does, through the same [`Counting`], on stores the
//! case supplies: one that only hands every call on to a memory store, and one that reads the
//! event head once more after each write, the regression "one more log read per command".

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Stores};
use spindle_kernel::{
    Change, Committed, DeadLetter, Event, MemoryStore, Origin, Reading, Removal, Scan, Scanned,
    Store, StoreError, Stored, Write,
};

use super::{Counting, Figures, StoreCalls, TICKS, clock, object, rally, rally_on, root};

/// A memory store that, when `reread` is set, reads its event head once more after each write
/// that lands, counting those reads in `reads`.
struct Rereading {
    inner: StoreCalls<MemoryStore>,
    reread: bool,
    reads: Arc<AtomicU64>,
}

impl Rereading {
    fn wrote(&mut self) -> Result<(), StoreError> {
        if self.reread {
            self.inner.events_head()?;
            self.reads.fetch_add(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

impl Store for Rereading {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.inner.load(entity, identity)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.inner.commit(change)?;
        self.wrote()
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.inner.remove(removal)?;
        self.wrote()
    }

    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        self.inner.commit_all(writes)?;
        self.wrote()
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        self.inner.scan(entity)
    }

    fn reading(&mut self) -> Option<Arc<dyn Reading>> {
        self.inner.reading()
    }

    fn attribute(&mut self, origin: Option<Origin>) {
        self.inner.attribute(origin);
    }

    fn outcome(&mut self, outcome: &str) {
        self.inner.outcome(outcome);
    }

    fn commit_events(&mut self, events: &[Event], scanned: &[Scanned]) -> Result<(), StoreError> {
        self.inner.commit_events(events, scanned)?;
        self.wrote()
    }

    fn forget_events(&mut self) -> Result<(), StoreError> {
        self.inner.forget_events()
    }

    fn events_after(&mut self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        self.inner.events_after(position, limit)
    }

    fn events_head(&mut self) -> Result<u64, StoreError> {
        self.inner.events_head()
    }

    fn events_id(&mut self) -> Result<u64, StoreError> {
        self.inner.events_id()
    }

    fn keep_dead_letter(&mut self, letter: &DeadLetter) -> Result<u64, StoreError> {
        self.inner.keep_dead_letter(letter)
    }

    fn dead_letters(&mut self) -> Result<Vec<(u64, DeadLetter)>, StoreError> {
        self.inner.dead_letters()
    }

    fn take_dead_letter(&mut self, id: u64) -> Result<Option<DeadLetter>, StoreError> {
        self.inner.take_dead_letter(id)
    }

    fn last_dead_letter_id(&mut self) -> Result<u64, StoreError> {
        self.inner.last_dead_letter_id()
    }

    fn continue_dead_letter_ids(&mut self, after: u64) -> Result<(), StoreError> {
        self.inner.continue_dead_letter_ids(after)
    }
}

/// `figures`' memory environment with its stores named `elsewhere`, which the host has none of
/// its own for, so each component keeps its state in the store the case supplies.
fn elsewhere() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"elsewhere\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"elsewhere\"]\n",
        "\"store.ephemeral\" = [\"elsewhere\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "clock = [\"system\"]\n",
        "timer = [\"tokio\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
        "\"ingress.command_line\" = [\"terminal\"]\n",
    ))
    .expect("the environment parses")
}

/// Rally's figures, played as `figures::rally_on` plays it, on supplied memory stores that read
/// the event head once more after each write when `reread` is set; with the count of those reads.
fn rally_supplied(reread: bool) -> (Figures, u64) {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let reads = Arc::new(AtomicU64::new(0));
    let stores: Stores = loaded
        .ir
        .components()
        .values()
        .map(|component| {
            let store = Rereading {
                inner: StoreCalls::new(MemoryStore::default()),
                reread,
                reads: Arc::clone(&reads),
            };
            (
                component.name.as_str().to_owned(),
                Box::new(store) as Box<dyn Store>,
            )
        })
        .collect();
    let clock: Arc<ManualClock> = clock();
    let mut host = Host::supplied(loaded.ir, &elsewhere(), clock.clone(), None, stores)
        .unwrap_or_else(|error| panic!("rally opens on the supplied stores: {error}"));
    let mut counting = Counting::new(&mut host, clock.clone());
    counting.call(|host| {
        host.submit(
            "rally.table.OpenMatch",
            object(json!({"match_id": "m1", "target_score": 2})),
        )
        .expect("the match opens")
    });
    counting
        .host
        .start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick binding starts");
    let mut won = false;
    for _ in 0..TICKS {
        clock.advance(Duration::from_secs(1));
        let advanced = counting.call(|host| host.advance().expect("the host advances"));
        if advanced.ran.iter().any(|ran| {
            ran.executed
                .events
                .iter()
                .any(|event| event.name == "rally.table.MatchWon")
        }) {
            won = true;
            break;
        }
    }
    assert!(won, "no winner after {TICKS} ticks");
    (counting.finish(), reads.load(Ordering::SeqCst))
}

/// The regression "one more log read per command": every write of rally is followed by one more
/// read of the store's event head, as many reads as rally's commands. On SQLite each is a
/// galloping search of the feed by blocking log calls. A runtime figure must move; none does,
/// because the figures are counted on memory stores and count no store read.
#[test]
fn adv_w50_u3_one_more_log_read_per_command_moves_a_runtime_figure() {
    let (plain, none) = rally_supplied(false);
    let (reread, reads) = rally_supplied(true);
    assert_eq!(none, 0, "the plain stores read nothing more");
    assert_eq!(
        plain.commands, reread.commands,
        "both runs play the same match"
    );
    assert!(
        i64::try_from(reads).expect("fits i64") >= plain.commands,
        "the regressing stores read the head {reads} times for {} commands",
        plain.commands
    );
    assert_ne!(
        plain, reread,
        "{reads} more reads of the event head, one per write of {} commands (on the laptop's \
         SQLite store each a galloping search of blocking log calls), moved none of rally's \
         runtime figures",
        plain.commands
    );
}

/// The implementor's departure rests on "the other rally figures do not depend on the backend":
/// rally on the laptop environment (SQLite stores) counts the same commands, host turns, store
/// rows and bytes, envelopes and envelope bytes as on memory stores. Only allocations differ.
#[test]
fn adv_w50_u3_rally_on_the_laptop_stores_counts_as_on_memory_but_allocations() {
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    let laptop = Environment::parse(&text).expect("laptop.toml is an environment");
    let on_memory = Figures {
        allocations: 0,
        ..rally()
    };
    let on_sqlite = Figures {
        allocations: 0,
        ..rally_on(&laptop)
    };
    assert_eq!(
        on_sqlite, on_memory,
        "rally on the laptop's SQLite stores counts otherwise than on memory stores"
    );
}
