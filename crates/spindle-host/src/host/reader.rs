//! What reads a host's committed state beside the host's thread ([`Reader`]).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ess_compiler::EssIr;
use ess_compiler::ir::ResolvedView;
use serde_json::{Map, Value};
use spindle_kernel::{Committed, Reading, StoreError};
use spindle_telemetry::{Counters, Sink};
use spindle_timer::{Clock, Instant};

use super::rows::Shared;
use super::{
    Cursor, History, HistoryCursor, HostError, Listed, Page, Published, Queues, listing, owner_of,
    readable, viewed_by, within,
};
use crate::admission::Placements;

/// What reads a host's committed state from any thread while the host's own thread runs
/// commands, bindings and ticks ([`super::Host::reader`]): the views of every component whose
/// store gives a reading handle ([`spindle_kernel::Store::reading`]), the events published, read
/// from those stores alike, the rows each entity holds, the counters and the events each command
/// appended.
///
/// A view is read through its store's reading handle, so it answers the store as the last write
/// that landed left it, never part of a write; a read never waits for the host's thread, and the
/// host's thread never waits for a read. A reset hands its readers the emptied stores only once
/// every store is emptied and its world loaded: until then they read the stores as they were.
/// A store the host was given (PostgreSQL) is emptied in place, so it cannot be read as it was:
/// a reset waits for the reads of it already running, and reads of it wait for the reset.
/// Cloning it is cheap, and every clone reads the same host.
#[derive(Clone)]
pub struct Reader {
    pub(super) ir: Arc<EssIr>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) placements: Arc<Placements>,
    /// How long each component's admission took when the host opened ([`Reader::admission_durations`]).
    pub(super) durations: Arc<BTreeMap<String, Duration>>,
    pub(super) components: Arc<BTreeMap<String, Read>>,
    pub(super) emitted: Arc<Mutex<BTreeMap<(String, String), u64>>>,
    /// The host's run ([`super::Cursor`]).
    pub(super) run: u64,
    /// The sequence of the last command the host started, `0` before the first.
    pub(super) sequence: Arc<AtomicU64>,
    /// The flag that gives up its reads of the events ([`Reader::stopped_by`]).
    pub(super) stop: Option<Arc<AtomicBool>>,
    /// The queue snapshot the host last published ([`Reader::queues`]); `None` for a reader that
    /// reads none ([`Reader::without_queues`]). While a reader holds it the host publishes one.
    pub(super) queues: Option<Arc<Mutex<Arc<Queues>>>>,
}

/// What a [`Reader`] reads of one component.
pub(super) struct Read {
    pub(super) counters: Arc<Counters>,
    /// What records into [`Read::counters`]: the component's view reads ([`Sink::viewed`]).
    pub(super) sink: Sink,
    pub(super) shared: Arc<Shared>,
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Reader")
            .field("components", &self.components.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Reader {
    /// This reader, its reads of the events given up once `stop` is set
    /// (`story:leader-exits-promptly-on-sigterm`): [`Reader::published`],
    /// [`Reader::published_after`], [`Reader::published_head`] and [`Reader::history`] then stop
    /// waiting for a store's feed, which PostgreSQL's withholds a write from while an older
    /// transaction is open anywhere on the server, or for their turn. A read cut off while it
    /// waits answers [`HostError::ReadStopped`]; a read that completes answers as it would
    /// without the flag, set by then or not. A listener stops its reader with the flag a signal
    /// sets, so a read under way does not hold the run's exit.
    #[must_use]
    pub fn stopped_by(mut self, stop: Arc<AtomicBool>) -> Self {
        self.stop = Some(stop);
        self
    }

    /// The events of `reading` after `position`, at most `wanted`; [`HostError::ReadStopped`]
    /// where the stop flag cut the read off while it waited.
    fn events_after(
        &self,
        reading: &dyn Reading,
        position: u64,
        wanted: usize,
    ) -> Result<Vec<Committed>, HostError> {
        match &self.stop {
            None => Ok(reading.events_after(position, wanted)?),
            Some(stop) => reading
                .events_after_unless_stopped(position, wanted, stop)?
                .ok_or(HostError::ReadStopped),
        }
    }

    /// The head of `reading`'s feed; [`HostError::ReadStopped`] where the stop flag cut the read
    /// off while it waited.
    fn events_head(&self, reading: &dyn Reading) -> Result<u64, HostError> {
        match &self.stop {
            None => Ok(reading.events_head()?),
            Some(stop) => reading
                .events_head_unless_stopped(stop)?
                .ok_or(HostError::ReadStopped),
        }
    }

    /// The compiled specification the host runs.
    pub fn ir(&self) -> &EssIr {
        &self.ir
    }

    /// The clock this reader reads: the host's when the reader was taken.
    pub fn clock(&self) -> &dyn Clock {
        self.clock.as_ref()
    }

    /// What waited in the host when it last published its queue snapshot ([`Queues`]): after
    /// its last publish and flush, settle, advance, start or stop, or when it handed out this
    /// reader ([`super::Host::reader`]). The lock is held only to clone the `Arc`; the snapshot is
    /// read after it is released, and never changes. An empty snapshot from a reader made
    /// [`Reader::without_queues`].
    pub fn queues(&self) -> Arc<Queues> {
        self.queues.as_ref().map_or_else(Arc::default, |queues| {
            Arc::clone(&queues.lock().unwrap_or_else(PoisonError::into_inner))
        })
    }

    /// This reader, without the host's queue snapshot: [`Reader::queues`] answers an empty one,
    /// and while every reader of a host is made so, or none is handed out, the host builds no
    /// snapshot after its calls. A run that writes no metrics hands its listener such a reader.
    #[must_use]
    pub fn without_queues(mut self) -> Self {
        self.queues = None;
        self
    }

    /// What admission bound for each component.
    pub fn placements(&self) -> &Placements {
        &self.placements
    }

    /// How long each component's admission took when the host opened, by component name: one
    /// duration per placed component of a host opened through [`super::Host::with_stores`], the
    /// path of `run`, and one, its own component's, of a component host
    /// ([`super::Host::component`], the path of `run --component`); none for a host opened any
    /// other way. They do not change after the host opened.
    pub fn admission_durations(&self) -> &BTreeMap<String, Duration> {
        &self.durations
    }

    /// The counters of `component`, as [`super::Host::counters`] reads them.
    pub fn counters(&self, component: &str) -> Option<&Counters> {
        self.components
            .get(component)
            .map(|read| read.counters.as_ref())
    }

    /// The rows each entity holds now, as [`super::Host::rows`] answers them: kept as each write
    /// lands, and counted through the store's reading handle only where that count failed.
    ///
    /// # Errors
    /// [`HostError::Store`] when the rows had to be counted and the store could not be read, or
    /// gives no reading handle.
    pub fn rows(&self) -> Result<Vec<(String, usize)>, HostError> {
        let mut counted = BTreeMap::new();
        let mut rows = Vec::new();
        for entity in self.ir.entities().values() {
            let Some((owner, read)) = self
                .ir
                .components()
                .values()
                .find(|component| component.owns.contains(&entity.domain))
                .and_then(|owner| {
                    let name = owner.name.as_str();
                    self.components.get(name).map(|read| (name, read))
                })
            else {
                continue;
            };
            if !counted.contains_key(owner) {
                let held = match read.shared.kept() {
                    Some(held) => held,
                    None => read
                        .shared
                        .reading()
                        .ok_or_else(|| {
                            StoreError::Backend(format!(
                                "the rows of {owner} could not be counted, and its store is read \
                                 on the host's thread only"
                            ))
                        })?
                        .counts(&read.shared.entities)?,
                };
                counted.insert(owner, held);
            }
            let name = entity.name.to_string();
            let held = counted
                .get(owner)
                .and_then(|held| held.get(&name))
                .copied()
                .unwrap_or_default();
            rows.push((name, held));
        }
        Ok(rows)
    }

    /// How many events each command appended, as [`super::Host::emitted`] answers them.
    pub fn emitted(&self) -> BTreeMap<(String, String), u64> {
        self.emitted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Every event published, as [`super::Host::published`] answers them: read from each
    /// component's store through its reading handle, beside the host's thread.
    ///
    /// # Errors
    /// [`HostError::Unsupported`] where a component's store gives no reading handle
    /// ([`Reader::reads_events`]), and [`HostError::Store`] where a store cannot be read.
    pub fn published(&self) -> Result<Vec<Published>, HostError> {
        let mut committed = Vec::with_capacity(self.components.len());
        for (name, read) in self.components.iter() {
            let reading = read.shared.reading().ok_or_else(|| {
                HostError::Unsupported(format!("{name} is read on the host's thread only"))
            })?;
            committed.push((
                name.clone(),
                self.events_after(reading.as_ref(), 0, usize::MAX)?,
            ));
        }
        Ok(super::merged(committed))
    }

    /// The events published after `after`, at most `limit`, as
    /// [`super::Host::published_after`] answers them: read from each component's store through
    /// its reading handle, beside the host's thread, only after the position the cursor marks.
    ///
    /// # Errors
    /// [`HostError::Unsupported`] where a component's store gives no reading handle
    /// ([`Reader::reads_events`]), [`HostError::Cursor`] where `after` names a component the host
    /// does not run, and [`HostError::Store`] where a store cannot be read.
    pub fn published_after(&self, after: &Cursor, limit: usize) -> Result<Page, HostError> {
        let mut stores = Vec::with_capacity(self.components.len());
        let mut handles = BTreeMap::new();
        for (name, read) in self.components.iter() {
            // The generation and the handle are taken together: a reset hands its readers both
            // at once.
            let (generation, reading) = read.shared.handed();
            let reading = reading.ok_or_else(|| {
                HostError::Unsupported(format!("{name} is read on the host's thread only"))
            })?;
            stores.push((name.clone(), generation));
            handles.insert(name.as_str(), reading);
        }
        let handle = |name: &str| {
            handles
                .get(name)
                .ok_or_else(|| HostError::Unsupported(format!("{name} is not running")))
        };
        // The id of each store's log is read after its events (`range`), so a mark past a
        // store's start never names log 0, whatever the host's thread commits meanwhile.
        super::range::range(
            self.run,
            &stores,
            after,
            limit,
            |name, position, wanted| self.events_after(handle(name)?.as_ref(), position, wanted),
            |name| Ok(handle(name)?.events_id()?),
        )
    }

    /// The cursor after the last event published, as [`super::Host::published_head`] answers
    /// it: read through each component's reading handle, beside the host's thread, reading no
    /// event. The sequence of the last command started is taken before any store's head, so a
    /// command running meanwhile is answered after the cursor where it commits after its store's
    /// head was read, and is before the cursor otherwise.
    ///
    /// # Errors
    /// [`HostError::Unsupported`] where a component's store gives no reading handle
    /// ([`Reader::reads_events`]), and [`HostError::Store`] where a store cannot be read.
    pub fn published_head(&self) -> Result<Cursor, HostError> {
        let sequence =
            super::head_sequence(self.sequence.load(Ordering::SeqCst), self.clock.wall());
        let mut stores = Vec::with_capacity(self.components.len());
        for (name, read) in self.components.iter() {
            let (generation, reading) = read.shared.handed();
            let reading = reading.ok_or_else(|| {
                HostError::Unsupported(format!("{name} is read on the host's thread only"))
            })?;
            // The head before the log's id: a head past the start never comes with log 0.
            let head = self.events_head(reading.as_ref())?;
            stores.push((name.clone(), generation, reading.events_id()?, head));
        }
        Ok(super::range::head(self.run, &stores, sequence))
    }

    /// The history of the instance of `entity` with `identity` after `after`, at most `limit`,
    /// as [`super::Host::history`] answers it: read through the reading handle of the store of
    /// the component that owns the entity, beside the host's thread.
    ///
    /// # Errors
    /// [`HostError::NoEntity`] where the model declares no `entity`, [`HostError::Unsupported`]
    /// where that store gives no reading handle ([`Reader::reads_events`]), and
    /// [`HostError::Store`] where it cannot be read.
    pub fn history(
        &self,
        entity: &str,
        identity: &Value,
        after: &HistoryCursor,
        limit: usize,
    ) -> Result<History, HostError> {
        let owner = super::holding(&self.ir, entity)?;
        let read = self
            .components
            .get(&owner)
            .ok_or_else(|| HostError::Unsupported(format!("{owner} is not running")))?;
        // The generation and the handle are taken together: a reset hands its readers both at
        // once.
        let (generation, reading) = read.shared.handed();
        let reading = reading.ok_or_else(|| {
            HostError::Unsupported(format!("{owner} is read on the host's thread only"))
        })?;
        super::range::history(
            (self.run, generation),
            after,
            (entity, identity),
            limit,
            super::civil,
            |position, wanted| self.events_after(reading.as_ref(), position, wanted),
        )
    }

    /// Whether this reader answers the events published ([`Reader::published`]): whether every
    /// component's store gives a reading handle now. Where one does not, they are read on the
    /// host's thread.
    pub fn reads_events(&self) -> bool {
        self.components
            .values()
            .all(|read| read.shared.reading().is_some())
    }

    /// Whether this reader answers `view`: one the host reads ([`crate::reads`]) whose owning
    /// component's store gives a reading handle now, and, where the view reads through a
    /// reference, so does the store of each component owning an entity a reference
    /// names. A view it does not answer is read on the host's thread.
    pub fn reads(&self, view: &str) -> bool {
        readable(&self.ir, view).is_ok_and(|(declared, owner)| {
            read_from(&self.ir, declared, owner).is_ok_and(|read| {
                read.keys().all(|component| {
                    self.components
                        .get(component)
                        .is_some_and(|read| read.shared.reading().is_some())
                })
            })
        })
    }

    /// Every row `view` holds: [`Reader::list_with`] with no parameter values.
    ///
    /// # Errors
    /// As [`Reader::list_with`].
    pub fn list(&self, view: &str) -> Result<Vec<Map<String, Value>>, HostError> {
        self.list_with(view, &Map::new())
    }

    /// Every row `view` holds for `parameters`, as [`super::Host::list_with`] answers them, read
    /// through the reading handle of the store of the component that owns the view's source.
    ///
    /// A view that reads through a reference (a field, or its filter) reads one position of each
    /// store it reads ([`spindle_kernel::Reading::at`]): the source's instances are scanned, and
    /// each row a reference names loaded by its identity, from the same position of its store, so
    /// a read sees each write group whole or not at all. Each component's writes land in its own
    /// store, so the rows of two components are each as some write left them. Where a store cannot
    /// take its entities at once (PostgreSQL) and one of them moved while it was read, the view is
    /// read again from a new position, up to [`POSITIONS`] times.
    ///
    /// # Errors
    /// As [`super::Host::list_with`]; [`HostError::Unsupported`] where a store it reads gives no
    /// reading handle ([`Reader::reads`]), before anything is read; [`HostError::Store`] where a
    /// store moved under each of [`POSITIONS`] reads.
    pub fn list_with(
        &self,
        view: &str,
        parameters: &Map<String, Value>,
    ) -> Result<Vec<Map<String, Value>>, HostError> {
        self.listed_with(view, parameters).map(|listed| listed.rows)
    }

    /// The rows [`Reader::list_with`] answers, and the total a view declaring
    /// `paging: {total: true}` answers beside them, as [`super::Host::listed_with`] answers both.
    ///
    /// Each read, [`Reader::list`]'s and [`Reader::list_with`]'s among them, is counted once on
    /// the counters of the component that owns the view's source, as
    /// [`super::Host::listed_with`] counts it, however many positions it reads from.
    ///
    /// # Errors
    /// As [`Reader::list_with`].
    pub fn listed_with(
        &self,
        view: &str,
        parameters: &Map<String, Value>,
    ) -> Result<Listed, HostError> {
        let started = Instant::now();
        let answer = self.list_of(view, parameters);
        if let Some(read) = viewed_by(&self.ir, view, answer.as_ref().err())
            .and_then(|owner| self.components.get(&owner))
        {
            let rows = answer.as_ref().ok().map(Listed::returned);
            read.sink.viewed(view, rows, started);
        }
        answer
    }

    /// The rows [`Reader::listed_with`] answers, read without counting the read.
    fn list_of(&self, view: &str, parameters: &Map<String, Value>) -> Result<Listed, HostError> {
        let listing = listing(&self.ir, self.clock.as_ref(), view, parameters)?;
        within(&self.ir, view, listing.declared, |component| {
            self.components.contains_key(component)
        })?;
        let read = read_from(&self.ir, listing.declared, listing.owner.clone())?;
        let readings = read
            .into_iter()
            .map(|(component, entities)| {
                let reading = self
                    .components
                    .get(&component)
                    .and_then(|read| read.shared.reading())
                    .ok_or_else(|| {
                        HostError::Unsupported(format!(
                            "{component} is read on the host's thread only"
                        ))
                    })?;
                Ok((component, (reading, entities)))
            })
            .collect::<Result<BTreeMap<_, _>, HostError>>()?;
        if !listing.declared.reads_through() {
            let (reading, _) = &readings[&listing.owner];
            let scan = reading.scan(&listing.entity)?;
            return listing.rows(&self.ir, view, scan, &mut |_, entity, _| {
                Err(HostError::Unsupported(format!(
                    "view {view} reads through no reference, yet {entity} was loaded"
                )))
            });
        }
        for _ in 0..POSITIONS {
            // Taken in the order of the components' names, the order a reset closes the gates of
            // stores it empties in place: a read holding one position never waits at a gate a
            // reset closed while that reset waits for the read.
            let positions = readings
                .iter()
                .map(|(component, (reading, entities))| {
                    Ok((component.as_str(), reading.at(entities)?))
                })
                .collect::<Result<BTreeMap<_, _>, StoreError>>()?;
            let scan = positions[listing.owner.as_str()].scan(&listing.entity)?;
            let rows = listing.rows(&self.ir, view, scan, &mut |component, entity, identity| {
                let position = positions.get(component).ok_or_else(|| {
                    HostError::Unsupported(format!("{component} is not read for view {view}"))
                })?;
                Ok(position.load(entity, identity)?)
            })?;
            let mut held = true;
            for position in positions.values() {
                held = held && position.holds()?;
            }
            if held {
                return Ok(rows);
            }
        }
        Err(StoreError::Backend(format!(
            "view {view}: a store it reads moved while each of {POSITIONS} reads of it ran"
        ))
        .into())
    }
}

/// How many positions [`Reader::list_with`] reads a view with related fields from at most, where
/// a store moved while a read of it ran.
const POSITIONS: usize = 8;

/// The entities a read of `declared`, whose source `owner` owns, reads, by the component that
/// owns each: the source, and every entity a reference it reads through names (a field reads
/// through it, or its filter navigates it).
///
/// # Errors
/// [`HostError::Unsupported`] where no component owns a referenced entity.
fn read_from(
    ir: &EssIr,
    declared: &ResolvedView,
    owner: String,
) -> Result<BTreeMap<String, Vec<String>>, HostError> {
    let mut read = BTreeMap::from([(owner, vec![ir.entity(&declared.source).name.to_string()])]);
    for reference in declared.references.iter() {
        let entity = ir.entity(&reference.entity);
        let entities = read.entry(owner_of(ir, entity)?).or_default();
        let name = entity.name.to_string();
        if !entities.contains(&name) {
            entities.push(name);
        }
    }
    Ok(read)
}
