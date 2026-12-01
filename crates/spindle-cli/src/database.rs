//! `store.durable` bound to `postgres`: the settings that reach the database, the lease of each
//! component's tables a served run leads under, one store per component bound to it, and `store
//! migrate`, which creates their tables.
//!
//! Settings are read as every setting is, `SPINDLE_SETTING_<NAME>`: `database_url` (required),
//! `database_ca`, `database_schema` (`public`), `database_pool` (4), `database_connections`
//! (required with `database_ca`: the database's connection budget available to this deployment,
//! not the serving role's `CONNECTION LIMIT`), `database_lease` (not given by default: the seconds
//! a lease is held from its last renewal) and `database_transaction_timeout` (10: a store's
//! transaction bound, in whole seconds from 1 to 10, for tests that wait it out). A URL is never
//! printed: it holds a password.
//!
//! Several `run` processes of one specification given `database_lease` may share one database
//! (`story:several-writers-one-postgres`): each takes the lease of every component's tables in
//! name order ([`Leases`]), and the one that holds them all leads, the one writer of those tables;
//! the others stand by until the leader is gone. Each writes only under its lease: a store it
//! opens refuses a write once another process took the lease
//! ([`spindle_kernel::PostgresStore::open`]). Without `database_lease` a run takes no lease and
//! opens no connection for one, so two such processes on one store both write.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use spindle_capability::{Capability, Environment};
use spindle_host::Stores;
use spindle_kernel::{Database, Fit, Lease, Misfit, PostgresStore, Shapes, postgres_prefix};
use spindle_spec::EssIr;
use spindle_target::{ENV_SETTING_PREFIX, env_name};

/// The implementation of `store.durable` this module opens.
pub(crate) const POSTGRES: &str = "postgres";

/// A durable store holds rows the specification `run` serves cannot read
/// (`story:spec-change-over-stored-rows`): `run` prints it on stdout and exits 3 before
/// listening. `store` says which store, as [`spindle_host::HostError::Misfit`] does.
#[derive(Debug)]
pub(crate) struct Misfitted {
    store: String,
    misfits: Vec<Misfit>,
}

impl std::fmt::Display for Misfitted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "refused: {} holds rows this specification cannot read",
            self.store
        )?;
        for misfit in &self.misfits {
            write!(formatter, "\n  {misfit}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Misfitted {}

/// What `run` exits with for `error`: 3 with the misfit printed on stdout where it is
/// [`Misfitted`].
///
/// # Errors
/// `error` itself where it is not [`Misfitted`].
pub(crate) fn misfit_refused(error: anyhow::Error) -> Result<ExitCode> {
    let misfitted = error.downcast::<Misfitted>()?;
    println!("{misfitted}");
    Ok(ExitCode::from(crate::REFUSED))
}

/// The line `run` logs for a store, named by `store`, that held rows and recorded no
/// specification: it now records the one served, unchecked (D2).
pub(crate) fn unrecorded(store: &str) -> String {
    format!(
        "the store of {store} recorded no specification it was written under; it now records \
         this one, its rows unchecked"
    )
}

/// What `run` does with `fit`, the check of the store `store` names against the specification it
/// serves ([`spindle_kernel::LogStore::check`]): nothing where it fits, a line where it recorded no
/// specification before, and [`Misfitted`] where the specification cannot read a row.
///
/// # Errors
/// [`Misfitted`].
pub(crate) fn fitting(fit: Fit, store: &str, named: &str) -> Result<()> {
    match fit {
        Fit::Same | Fit::Fits { unrecorded: false } => Ok(()),
        Fit::Fits { unrecorded: true } => {
            crate::log::info(unrecorded(named)).write();
            Ok(())
        }
        Fit::Misfits(misfits) => Err(Misfitted {
            store: store.to_owned(),
            misfits,
        }
        .into()),
    }
}

/// The environment variable carrying the setting `name`.
fn variable(name: &str) -> String {
    format!("{ENV_SETTING_PREFIX}{}", env_name(name))
}

/// The setting `name`, or `None` where it is unset or empty.
fn setting(name: &str) -> Result<Option<String>> {
    match std::env::var(variable(name)) {
        Ok(value) if value.is_empty() => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => bail!("{} is not UTF-8", variable(name)),
    }
}

/// The setting `name` as a whole number above 0.
fn count(name: &str) -> Result<Option<usize>> {
    setting(name)?
        .map(|text| {
            text.parse::<usize>()
                .ok()
                .filter(|count| *count > 0)
                .with_context(|| {
                    format!(
                        "{name} ({}) is {text:?}, not a whole number above 0",
                        variable(name)
                    )
                })
        })
        .transpose()
}

/// The database the settings name.
pub(crate) fn database() -> Result<Database> {
    let url = setting("database_url")?.with_context(|| {
        format!(
            "store.durable is bound to postgres, which needs the setting database_url ({}): \
             postgres://user:password@host:port/database",
            variable("database_url")
        )
    })?;
    let mut database = Database::new(url);
    database.ca = setting("database_ca")?.map(PathBuf::from);
    if let Some(schema) = setting("database_schema")? {
        database.schema = schema;
    }
    if let Some(pool) = count("database_pool")? {
        database.pool = pool;
    }
    database.connections = count("database_connections")?;
    if let Some(bound) = transaction_timeout(database.transaction_timeout)? {
        database.transaction_timeout = bound;
    }
    Ok(database)
}

/// Every component of `ir` whose `store.durable` admission binds to `postgres` on `environment`.
pub(crate) fn components(
    ir: &EssIr,
    environment: &Environment,
) -> Result<Vec<String>, spindle_host::Refusal> {
    Ok(spindle_host::admit(ir, environment)?
        .into_iter()
        .filter(|(_, bindings)| {
            bindings.iter().any(|binding| {
                binding.capability.as_str() == Capability::STORE_DURABLE
                    && binding.implementation == POSTGRES
            })
        })
        .map(|(component, _)| component)
        .collect())
}

/// One store per component of `ir` bound to `postgres` on `environment`, by component, for
/// [`spindle_host::Host::with_stores`]. The settings and the connection budget are checked before
/// anything connects: `database_connections`, the database's connection budget available to this
/// deployment, where given, must hold every component's `database_pool` and one reserved
/// connection. The serving role's `CONNECTION LIMIT` is another number, from 1 to components x
/// `database_pool`, which the database checks when a store opens.
///
/// # Errors
/// A setting missing or malformed, a budget too small, or a store the database refused, naming it;
/// [`Misfitted`] where a store holds rows the specification cannot read, every store opened
/// before it closed again.
pub(crate) fn stores(ir: &EssIr, environment: &Environment) -> Result<Stores> {
    let database = database()?;
    let components = components(ir, environment).map_err(|refusal| anyhow::anyhow!("{refusal}"))?;
    opened(ir, &database, &components)
}

/// The store of `component` alone, bound to `postgres`, for `run --component`
/// ([`spindle_host::Host::component_supplied`]), opened and checked as [`stores`] opens each, its
/// budget one component's `database_pool` and one reserved connection
/// (`story:committed-events-survive-restart`, D1). `database_lease` is refused: several writers
/// of one component's tables stay with a served run.
///
/// # Errors
/// As [`stores`], and `database_lease` given, naming it.
pub(crate) fn component_stores(ir: &EssIr, component: &str) -> Result<Stores> {
    if setting("database_lease")?.is_some() {
        bail!(
            "database_lease ({}) is given, and run --component takes no lease: one process writes \
             a component's tables; run the specification served for several writers",
            variable("database_lease")
        );
    }
    opened(ir, &database()?, &[component.to_owned()])
}

/// One store per component of `components` on `database`, checked against `ir`, as [`stores`]
/// answers them.
fn opened(ir: &EssIr, database: &Database, components: &[String]) -> Result<Stores> {
    budgeted(database, components)?;
    // Every store is checked before any records the specification, so a misfit in one leaves
    // every record as it was.
    let mut checked = Vec::new();
    for component in components {
        let mut store = PostgresStore::open(database, component, components.len())
            .with_context(|| format!("opening the PostgreSQL store of {component}"))?;
        let shapes = Shapes::owned(ir, component);
        let fit = store
            .check(&shapes)
            .with_context(|| format!("checking the PostgreSQL store of {component}"))?;
        let records = matches!(fit, Fit::Fits { .. });
        fitting(fit, &format!("the store of {component}"), component)?;
        checked.push((component, store, records.then_some(shapes)));
    }
    let mut stores = Stores::new();
    for (component, mut store, shapes) in checked {
        if let Some(shapes) = shapes {
            store
                .record(&shapes)
                .with_context(|| format!("recording the specification of {component}"))?;
        }
        stores.insert(component.clone(), Box::new(store));
    }
    Ok(stores)
}

/// The connection budget checked before anything connects: `database_connections`, where given,
/// must hold every component's `database_pool` and one reserved connection, the one each process
/// holds for its leases ([`Lease`]); with `database_ca` it is required.
///
/// # Errors
/// A budget too small or missing, naming both numbers.
fn budgeted(database: &Database, components: &[String]) -> Result<()> {
    let share = components.len().saturating_mul(database.pool);
    let needed = share.saturating_add(spindle_kernel::POSTGRES_RESERVED);
    match database.connections {
        Some(connections) if needed > connections => bail!(
            "database_connections is {connections}, below the {needed} connections run needs: {} \
             components x database_pool {} + {} reserved. database_connections is the \
             database's connection budget available to this deployment; the serving role's \
             CONNECTION LIMIT is separate, from 1 to {share}",
            components.len(),
            database.pool,
            spindle_kernel::POSTGRES_RESERVED
        ),
        None if database.ca.is_some() => bail!(
            "a hosted PostgreSQL (database_ca given) needs database_connections ({}), the \
             database's connection budget available to this deployment: at least {needed}, {} \
             components x database_pool {} + {} reserved. The serving role's CONNECTION LIMIT \
             is separate, from 1 to {share}",
            variable("database_connections"),
            components.len(),
            database.pool,
            spindle_kernel::POSTGRES_RESERVED
        ),
        _ => {}
    }
    Ok(())
}

/// `database_lease`: how long a lease is held from its last renewal, in whole seconds above 0;
/// `None` where it is not given, and the run takes no lease (D9 C).
fn lease_term() -> Result<Option<Duration>> {
    let Some(seconds) = count("database_lease")? else {
        return Ok(None);
    };
    match u64::try_from(seconds) {
        Ok(seconds) if seconds <= spindle_kernel::LEASE_MAX.as_secs() => {
            Ok(Some(Duration::from_secs(seconds)))
        }
        _ => bail!(
            "database_lease ({}) is {seconds}, above the longest lease, {} seconds (a day)",
            variable("database_lease"),
            spindle_kernel::LEASE_MAX.as_secs()
        ),
    }
}

/// `database_transaction_timeout`: a store's transaction bound, in whole seconds from 1 to
/// `longest`, the store's default ([`Database::new`]), which is also the most it may be; `None`
/// where it is not given. A test knob, not a tuning range: a lower bound only makes slow writes
/// fail sooner.
fn transaction_timeout(longest: Duration) -> Result<Option<Duration>> {
    let name = "database_transaction_timeout";
    let Some(text) = setting(name)? else {
        return Ok(None);
    };
    match text.parse::<u64>() {
        Ok(seconds) if (1..=longest.as_secs()).contains(&seconds) => {
            Ok(Some(Duration::from_secs(seconds)))
        }
        _ => bail!(
            "{name} ({}) is {text:?}, not a whole number of seconds from 1 to {}",
            variable(name),
            longest.as_secs()
        ),
    }
}

/// How soon a renewal that did not land is first tried again; each further try waits twice as
/// long, at most [`Leases::renewal`], so a database that refuses at once is not asked in a loop.
const RETRY: Duration = Duration::from_millis(50);

/// The leases of every component of a served run bound to `postgres`, taken in name order through
/// one connection of their own, which reads and takes only the lease rows and the seed's record
/// beside them, and opens no store.
pub(crate) struct Leases {
    lease: Lease,
    /// The schema the components' tables are in.
    schema: String,
    /// The components, in name order.
    components: Vec<String>,
    /// The token of each lease taken, by component.
    held: BTreeMap<String, u64>,
    /// The trouble of the lease connection last told on stderr ([`Leases::told`]).
    told: Option<String>,
    /// The components other than the first whose lease tables the seed's record was read from,
    /// which the next write removes it from as it writes the first one's ([`Leases::answer`]).
    elsewhere: Vec<String>,
    /// The lease tables of no current component the seed's record was read from, by table name,
    /// which the next write moves it out of under each one's own lease ([`Leases::moved`]).
    orphans: Vec<String>,
    /// The lease tables of no current component whose leases a reset took, and removed the
    /// records under, before emptying anything ([`Leases::claim`]), with their tokens: renewed with
    /// the run's own until the reset has answered.
    claimed: Vec<Claimed>,
    /// When the take that left every lease held began ([`Leases::take`]): each lease was taken or
    /// renewed after it, so the renewals are counted from it ([`Leases::keep`]).
    since: Option<Instant>,
}

impl Leases {
    /// Checks the settings and the connection budget, then connects for the leases of every
    /// component of `ir` bound to `postgres` on `environment`; `None`, connecting to nothing,
    /// where `database_lease` is not given.
    ///
    /// # Errors
    /// A setting missing or malformed, a budget too small, or a database that cannot be reached.
    pub(crate) fn connect(ir: &EssIr, environment: &Environment) -> Result<Option<Self>> {
        let database = database()?;
        let Some(term) = lease_term()? else {
            return Ok(None);
        };
        let mut components =
            components(ir, environment).map_err(|refusal| anyhow::anyhow!("{refusal}"))?;
        components.sort();
        budgeted(&database, &components)?;
        let lease = Lease::connect(&database, term).context("connecting for the leases")?;
        Ok(Some(Self {
            lease,
            schema: database.schema,
            components,
            held: BTreeMap::new(),
            told: None,
            elsewhere: Vec::new(),
            orphans: Vec::new(),
            claimed: Vec::new(),
            since: None,
        }))
    }

    /// How often a standby asks for the leases: a third of the lease.
    pub(crate) fn poll(&self) -> Duration {
        self.lease.term() / 3
    }

    /// How often the leader renews the leases: a fifth of the lease, so a renewal queued behind a
    /// write that holds a lease row for up to four fifths of the lease lands before it runs out.
    fn renewal(&self) -> Duration {
        self.lease.term() / 5
    }

    /// Renews each lease held and takes, in name order, each one not held yet, stopping at the
    /// first another process holds: `None` once every one is held, else the component whose
    /// lease another process holds.
    ///
    /// # Errors
    /// A lease that cannot be read or written, or one held that another process took.
    pub(crate) fn take(&mut self) -> Result<Option<String>> {
        let began = Instant::now();
        let taken = self.asked();
        if matches!(taken, Ok(None)) {
            self.since = Some(began);
        }
        self.told();
        taken
    }

    /// Prints a warning naming the leases and the connection error when the lease connection
    /// cannot be made or was closed, once per change of that error, and a line once it is made
    /// again: a process standing by reads the leases as held meanwhile, and cannot take over.
    fn told(&mut self) {
        let trouble = self.lease.trouble().map(str::to_owned);
        if trouble == self.told {
            return;
        }
        let leases = self.components.join(", ");
        match &trouble {
            Some(why) => crate::log::warn(format!(
                "the connection for the leases of {leases} cannot be made, so this run cannot \
                 take them over while it stands by; it tries again every {} ms: {why}",
                self.poll().as_millis()
            ))
            .field("error", why.as_str())
            .write(),
            None => {
                crate::log::info(format!(
                    "the connection for the leases of {leases} is made again"
                ))
                .write();
            }
        }
        self.told = trouble;
    }

    /// [`Leases::take`], without telling the connection's trouble.
    fn asked(&mut self) -> Result<Option<String>> {
        for component in &self.components {
            match self.held.get(component) {
                Some(&token) => match self.lease.renew(component, token) {
                    Ok(true) => {}
                    // Another process took it while this one stood by: this one stands by on.
                    Ok(false) => {
                        self.held.remove(component);
                        return Ok(Some(component.clone()));
                    }
                    // A renewal that did not land, as one waiting out a lock, leaves the lease
                    // held until its end: the run stands by and asks again.
                    Err(_) => return Ok(Some(component.clone())),
                },
                None => match self.lease.take(component)? {
                    Some(token) => {
                        self.held.insert(component.clone(), token);
                    }
                    None => return Ok(Some(component.clone())),
                },
            }
        }
        Ok(None)
    }

    /// The components, in name order.
    pub(crate) fn components(&self) -> &[String] {
        &self.components
    }

    /// Keeps every lease held on a thread of its own, renewing each every [`Leases::renewal`]
    /// counted from the start of the take that left them all held, so a take slower than a fifth
    /// of the lease is renewed at once, until the [`Kept`] is dropped, which releases them. The
    /// same thread reads and writes the seed's record on the lease connection when asked
    /// ([`SeedRow`]).
    ///
    /// # Errors
    /// The thread cannot start.
    pub(crate) fn keep(self) -> Result<Kept> {
        let term = self.lease.term();
        let shared = Arc::new(Mutex::new(Renewal {
            lost: None,
            renewed: self.since.unwrap_or_else(Instant::now),
        }));
        let (asks, asked) = mpsc::channel::<Ask>();
        let first = self.components.first().cloned().unwrap_or_default();
        let row = SeedRow {
            asks: asks.clone(),
            // The thread answers between two renewals: at most one statement per lease before the
            // one asked, each bounded by the connection's statement timeout, and one more to
            // connect again.
            wait: self
                .lease
                .statement_wait()
                .saturating_mul(u32::try_from(self.components.len() + 2).unwrap_or(u32::MAX)),
            statement: self.lease.statement_wait(),
            table: self.table_of(&first),
        };
        let noted = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("spindle-lease".to_owned())
            .spawn(move || self.renewing(&asked, &noted))
            .context("starting the lease thread")?;
        Ok(Kept {
            shared,
            term,
            row,
            stop: Some(asks),
            thread: Some(thread),
        })
    }

    /// Answers `ask` about the seed's record (`story:seed-under-a-lease`, D3 A, D4 A). It is kept
    /// in the lease table of the first component in name order, under the token this run took
    /// that lease at. A read looks in every component's lease table, a table not created yet
    /// holding none, so a record a run of an earlier specification kept under another first
    /// component is found. Records found alike in several tables, as a release rolled back and
    /// forward across a change of components leaves them, are one record; records that differ
    /// are refused, naming the tables. Where no current component's table holds a record, the
    /// lease tables of no current component, as those of a component a later release removed,
    /// are looked for once by their table name and read the same way
    /// (`story:seed-record-after-a-component-is-removed`, D2 A, D3 A). The next write gathers a
    /// record found elsewhere into the first component's table, in one statement under every
    /// lease involved, an old table's taken for it ([`Leases::moved`]); a removal removes it from
    /// every table, the old ones included.
    fn answer(&mut self, ask: Ask) {
        let held: Vec<(String, u64)> = self
            .components
            .iter()
            .filter_map(|component| {
                self.held
                    .get(component)
                    .map(|token| (component.clone(), *token))
            })
            .collect();
        let Some((first, token)) = held.first().cloned() else {
            let none = "this run holds no lease".to_owned();
            match ask {
                Ask::Stop => {}
                Ask::Read(reply) => drop(reply.send(Err(none))),
                Ask::Write(_, reply) | Ask::Forget(reply) => drop(reply.send(Err(none))),
                Ask::Unclaim(_, reply) => drop(reply.send(Answered::Done(Err(none)))),
                Ask::Claim(reply) => drop(reply.send(Answered::Done(Err(none)))),
            }
            return;
        };
        match ask {
            Ask::Stop => {}
            Ask::Read(reply) => {
                let _ = reply.send(self.read(&held));
            }
            Ask::Write(body, reply) => {
                let written = if !self.orphans.is_empty() {
                    self.moved(&first, token, &body)
                } else if self.elsewhere.is_empty() {
                    self.lease.record_seed(&first, token, &body)
                } else {
                    let from: Vec<(&str, u64)> = self
                        .elsewhere
                        .iter()
                        .map(|old| {
                            (
                                old.as_str(),
                                self.held.get(old).copied().unwrap_or_default(),
                            )
                        })
                        .collect();
                    let gathered = self.lease.gather_seed(&from, (&first, token), &body);
                    if gathered.is_ok() {
                        self.elsewhere.clear();
                    }
                    gathered
                };
                let _ = reply.send(written.map_err(|error| error.to_string()));
            }
            Ask::Forget(reply) => {
                let mut removed = Ok(());
                for (component, token) in &held {
                    if let Err(error) = self.lease.forget_seed(component, *token) {
                        removed = Err(format!(
                            "the row `seed` of {} was not removed: {error}",
                            self.table_of(component)
                        ));
                        break;
                    }
                }
                if removed.is_ok() {
                    self.elsewhere.clear();
                    self.orphans.clear();
                }
                let _ = reply.send(removed);
            }
            Ask::Claim(reply) => {
                let claimed = self.claim(|statements| {
                    let _ = reply.send(Answered::Statements(statements));
                });
                let _ = reply.send(Answered::Done(claimed));
            }
            Ask::Unclaim(restore, reply) => {
                // The put-back, two statements beside it to begin and commit it, and a release
                // per lease.
                let tables = self.claimed.len();
                let removed = self
                    .claimed
                    .iter()
                    .filter(|claimed| restore && claimed.removed)
                    .count();
                let count = tables + if removed > 0 { removed + 2 } else { 0 };
                let _ = reply.send(Answered::Statements(as_statements(count)));
                let _ = reply.send(Answered::Done(self.unclaim(restore)));
            }
        }
    }

    /// The seed's record, looked for in the lease table of each component of `held`, in name
    /// order; notes where it was found other than in the first component's table.
    fn read(&mut self, held: &[(String, u64)]) -> Result<Option<serde_json::Value>, String> {
        let mut found = Vec::new();
        for (component, _) in held {
            if let Some(body) = self
                .lease
                .seed_record(component)
                .map_err(|error| error.to_string())?
            {
                found.push((component.clone(), body));
            }
        }
        self.orphans.clear();
        let Some((_, body)) = found.first().cloned() else {
            return self.orphaned();
        };
        if found.iter().any(|(_, other)| *other != body) {
            let tables: Vec<String> = found
                .iter()
                .map(|(component, _)| self.table_of(component))
                .collect();
            return Err(differently(&tables));
        }
        let first = held.first().map(|(component, _)| component.as_str());
        self.elsewhere = found
            .into_iter()
            .map(|(component, _)| component)
            .filter(|component| Some(component.as_str()) != first)
            .collect();
        Ok(Some(body))
    }

    /// The seed's record looked for, where no current component's lease table holds one, in the
    /// lease tables of no current component: listed by table name with one query, and read only
    /// where a table holds a lease row (`story:seed-record-after-a-component-is-removed`, D2 A).
    /// Records alike are one; records that differ are refused naming the tables (D3 A). Notes
    /// the tables it was found in.
    fn orphaned(&mut self) -> Result<Option<serde_json::Value>, String> {
        let mut found = Vec::new();
        for table in self.orphan_tables().map_err(|error| error.to_string())? {
            if let Some(body) = self
                .lease
                .orphan_seed_record(&table)
                .map_err(|error| error.to_string())?
            {
                found.push((table, body));
            }
        }
        let Some((_, body)) = found.first().cloned() else {
            return Ok(None);
        };
        if found.iter().any(|(_, other)| *other != body) {
            let tables: Vec<String> = found.into_iter().map(|(table, _)| table).collect();
            return Err(differently(&tables));
        }
        self.orphans = found.into_iter().map(|(table, _)| table).collect();
        Ok(Some(body))
    }

    /// The lease tables of the schema of no component of this run's specification.
    fn orphan_tables(&mut self) -> Result<Vec<String>, spindle_kernel::StoreError> {
        let current: Vec<&str> = self.components.iter().map(String::as_str).collect();
        self.lease.orphan_tables(&current)
    }

    /// Writes `body` as the record in the first component's lease table, `first` held at
    /// `token`, and moves it out of the lease tables of no current component it was read from:
    /// in one statement under the first component's lease and each such table's own, which this
    /// run takes for the move and releases after (`story:seed-record-after-a-component-is-removed`,
    /// D1 A). While another process holds one of those, as one of the release that still has the
    /// component may, the record is written into the first component's table alone and the old
    /// rows are left: a start reads the current table's from then on.
    fn moved(
        &mut self,
        first: &str,
        token: u64,
        body: &serde_json::Value,
    ) -> Result<(), spindle_kernel::StoreError> {
        let mut taken = Vec::new();
        let mut kept_by = None;
        let mut failed = None;
        for table in &self.orphans {
            match self.lease.take_orphan(table) {
                Ok(Some(held)) => taken.push((table.clone(), held)),
                Ok(None) => {
                    kept_by = Some(table.clone());
                    break;
                }
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
        }
        let written = match (failed, kept_by) {
            (Some(error), _) => Err(error),
            (None, Some(table)) => {
                crate::log::warn(format!(
                    "the seed record in {table}, the lease table of a component this \
                     specification no longer has, is left there: another process holds that \
                     table's lease, as one of an earlier release still running may; the record \
                     is now kept in {}",
                    self.table_of(first)
                ))
                .write();
                self.lease.record_seed(first, token, body)
            }
            (None, None) => {
                let from: Vec<(&str, u64)> = taken
                    .iter()
                    .map(|(table, held)| (table.as_str(), *held))
                    .collect();
                self.lease.gather_orphan_seed(&from, (first, token), body)
            }
        };
        for (table, held) in &taken {
            if let Err(error) = self.lease.release_orphan(table, *held) {
                crate::log::warn(format!(
                    "the lease of {table} was not released after the seed record was moved out \
                     of it; it runs out by its time: {error}"
                ))
                .write();
            }
        }
        if written.is_ok() {
            self.orphans.clear();
        }
        written
    }

    /// Before a reset by a run without a seed empties anything, takes the lease of every lease
    /// table of no current component that holds a seed record, then removes those records under
    /// them (`story:seed-under-a-lease`, D6 A; `story:seed-record-after-a-component-is-removed`,
    /// adversary rounds 1 to 4). First every lease is taken: where another process holds one, the
    /// answer names that table, every lease taken is released again and no record is touched.
    /// Then every record is removed in one transaction, all or none: where that fails, the error
    /// names the table, nothing is removed and every lease is released. Otherwise the leases stay
    /// taken, renewed beside the run's own, until the reset has answered ([`Leases::unclaim`]),
    /// so no process of an earlier release writes a record there meanwhile. Once the tables are
    /// listed, `statements` is told how many statements the claim may run at most, so the run's
    /// thread waits for them.
    fn claim(&mut self, statements: impl FnOnce(u32)) -> Result<Claim, String> {
        self.unclaim(false)?;
        let tables = self.orphan_tables().map_err(|error| error.to_string())?;
        // A read, a take and a release per table, and the removal's transaction: a statement per
        // table and two to begin and commit it.
        statements(as_statements(
            tables.len().saturating_mul(4).saturating_add(2),
        ));
        for table in tables {
            let recorded = match self.lease.orphan_seed_record(&table) {
                Ok(Some(record)) => record,
                Ok(None) => continue,
                Err(error) => {
                    self.unclaim(false)?;
                    return Err(format!("the row `seed` of {table} was not read: {error}"));
                }
            };
            match self.lease.take_orphan(&table) {
                Ok(Some(token)) => self.claimed.push(Claimed {
                    table,
                    token,
                    record: recorded,
                    removed: false,
                }),
                Ok(None) => {
                    self.unclaim(false)?;
                    return Ok(Claim::Held(table));
                }
                Err(error) => {
                    self.unclaim(false)?;
                    return Err(format!("the lease of {table} was not taken: {error}"));
                }
            }
        }
        let held: Vec<(&str, u64)> = self
            .claimed
            .iter()
            .map(|claimed| (claimed.table.as_str(), claimed.token))
            .collect();
        match self.lease.forget_orphan_seeds(&held) {
            Ok(()) => {
                for claimed in &mut self.claimed {
                    claimed.removed = true;
                }
                Ok(Claim::Taken(self.claimed.len()))
            }
            Err(error) => {
                self.unclaim(false)?;
                Err(format!("no seed record was removed: {error}"))
            }
        }
    }

    /// Releases every lease [`Leases::claim`] took; with `restore`, as after a reset that emptied
    /// nothing, first writes back under them, in one transaction, the records the claim removed.
    /// Every lease is released either way; a failure to release one is printed, and it runs out by
    /// its time.
    ///
    /// # Errors
    /// The records that could not be put back, naming their tables: none of them was.
    fn unclaim(&mut self, restore: bool) -> Result<(), String> {
        let claimed = std::mem::take(&mut self.claimed);
        let removed: Vec<(&str, u64, &serde_json::Value)> = claimed
            .iter()
            .filter(|claimed| restore && claimed.removed)
            .map(|claimed| (claimed.table.as_str(), claimed.token, &claimed.record))
            .collect();
        let put_back = if removed.is_empty() {
            Ok(())
        } else {
            self.lease.record_orphan_seeds(&removed).map_err(|error| {
                let tables: Vec<&str> = removed.iter().map(|(table, _, _)| *table).collect();
                format!(
                    "the row `seed` of {} was not put back: {error}",
                    tables.join(" and ")
                )
            })
        };
        for Claimed { table, token, .. } in &claimed {
            if let Err(error) = self.lease.release_orphan(table, *token) {
                crate::log::warn(format!(
                    "the lease of {table} was not released; it runs out by its time: {error}"
                ))
                .write();
            }
        }
        put_back
    }

    /// The lease table of `component`, `<schema>.<prefix>_p_lease`.
    fn table_of(&self, component: &str) -> String {
        format!(
            "{}.{}_p_lease",
            self.schema,
            spindle_kernel::postgres_prefix(component)
        )
    }

    /// Renews every lease held until `asked` reads [`Ask::Stop`], then releases them; notes on
    /// `shared` when each renewal began that landed, and why a lease was lost: another process
    /// took it, or no renewal landed for a whole lease. Between two renewals it answers each ask
    /// about the seed's record.
    fn renewing(mut self, asked: &mpsc::Receiver<Ask>, shared: &Mutex<Renewal>) {
        let term = self.lease.term();
        // The take that left every lease held is the first renewal that landed: each lease is
        // known held from when it began, so the first renewal is due a fifth of the lease after
        // it, at once where the take took longer.
        let mut renewed = self.since.unwrap_or_else(Instant::now);
        let lose = |why: String| {
            shared.lock().unwrap_or_else(PoisonError::into_inner).lost = Some(why);
        };
        // Renewals start every fifth of the lease from the start of the last that landed; one that
        // did not land, as one that waited out a lock on the row, is tried again after a pause
        // from [`RETRY`] doubling up to a fifth of the lease, so a renewal queued behind a write
        // holding the row lands as the write ends.
        let mut next = renewed + self.renewal();
        let mut retry = RETRY;
        // A stop or a dropped sender stops the renewals; an ask about the seed's record is
        // answered at once.
        loop {
            match asked.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(Ask::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(ask) => {
                    self.answer(ask);
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let began = Instant::now();
            let mut failed = None;
            let mut taken = false;
            for (component, &token) in &self.held {
                match self.lease.renew(component, token) {
                    Ok(true) => {}
                    Ok(false) => {
                        lose(format!(
                            "the lease of {component} was taken by another process, or its session \
                             ended, so this one writes nothing more and exits"
                        ));
                        taken = true;
                        break;
                    }
                    Err(error) => failed = Some(format!("{component}: {error}")),
                }
            }
            if taken {
                self.closing(asked);
                return;
            }
            // The lease of each table a reset removed an old record from is held as long as the
            // reset takes, so no process of an earlier release writes one there meanwhile.
            for claimed in &self.claimed {
                let _ = self.lease.renew_orphan(&claimed.table, claimed.token);
            }
            match failed {
                None => {
                    renewed = began;
                    next = began + self.renewal();
                    retry = RETRY;
                    shared
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .renewed = began;
                }
                Some(why) if renewed.elapsed() >= term => {
                    lose(format!(
                        "no renewal of the lease of {} landed for {term:?}, so another process may \
                         hold it, and this one exits: {why}",
                        self.components.join(", ")
                    ));
                    self.closing(asked);
                    return;
                }
                Some(_) => {
                    next = Instant::now() + retry;
                    retry = retry.saturating_mul(2).min(self.renewal());
                }
            }
        }
        for (component, &token) in &self.held {
            if let Err(error) = self.lease.release(component, token) {
                crate::log::warn(format!(
                    "the lease of {component} was not released, so a process standing by takes it \
                     once it runs out: {error}"
                ))
                .write();
            }
        }
        // A release puts back no record, so it fails in no way it answers.
        let _ = self.unclaim(false);
    }

    /// Once the run's lease is lost, keeps the leases a reset's claim holds, renewed every fifth
    /// of the lease, and answers asks until the reset asks [`Ask::Unclaim`]: the records its
    /// claim removed are put back under those leases before the run exits
    /// (`story:seed-record-after-a-component-is-removed`, adversary rounds 4 and 5). The run's
    /// lease is not renewed. The reset answers within two operations of its stores from then on
    /// (the one under way, then one its fence or the store refuses), each at most
    /// [`spindle_kernel::postgres_store_wait`], and asks within the run's wait for the lease
    /// thread: at most that long. Where another process takes a claimed lease meanwhile, the
    /// put-back under it is refused and the reset's answer names the table whose record was lost;
    /// leases still held after are released with their records left removed.
    fn closing(&mut self, asked: &mpsc::Receiver<Ask>) {
        let statements = as_statements(self.components.len() + 2);
        let until = Instant::now()
            + spindle_kernel::postgres_store_wait().saturating_mul(2)
            + self.lease.statement_wait().saturating_mul(statements);
        let mut next = Instant::now();
        while !self.claimed.is_empty() {
            let now = Instant::now();
            if now >= until {
                break;
            }
            if now >= next {
                for claimed in &self.claimed {
                    let _ = self.lease.renew_orphan(&claimed.table, claimed.token);
                }
                next = Instant::now() + self.renewal();
            }
            match asked.recv_timeout(next.min(until).saturating_duration_since(Instant::now())) {
                Ok(Ask::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(ask) => self.answer(ask),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        // A release puts back no record, so it fails in no way it answers.
        let _ = self.unclaim(false);
    }
}

/// `count` statements, as the run's thread multiplies a statement's wait by them.
fn as_statements(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The refusal of records of the seed that differ, found in the lease tables `tables`.
fn differently(tables: &[String]) -> String {
    format!(
        "the seed is recorded differently in more than one lease table, {}, as a release rolled \
         back across a change of its components may leave it: keep the row `seed` of one of them \
         and remove the others, so a start knows which entries are done",
        tables.join(" and ")
    )
}

/// What the run's thread asks the lease thread ([`Leases::renewing`]).
enum Ask {
    /// Release the leases and end.
    Stop,
    /// Read the seed's record.
    Read(mpsc::Sender<Result<Option<serde_json::Value>, String>>),
    /// Write the seed's record.
    Write(serde_json::Value, mpsc::Sender<Result<(), String>>),
    /// Remove the seed's record from every current component's lease table.
    Forget(mpsc::Sender<Result<(), String>>),
    /// Take the leases of the lease tables of no current component that hold a record, then
    /// remove the records under them in one transaction, before a reset empties anything.
    Claim(mpsc::Sender<Answered<Claim>>),
    /// Release the leases a [`Ask::Claim`] took, once the reset has answered; with `true`, as
    /// after a reset that changed no store's rows, put back first, in one transaction, the
    /// records it removed: why they were not put back, if they were not.
    Unclaim(bool, mpsc::Sender<Answered<()>>),
}

/// What the lease thread sends for an [`Ask::Claim`] or an [`Ask::Unclaim`], which run a
/// statement per table they name: first how many statements it runs at most for it, so the run's
/// thread waits for them ([`SeedRow::waited`]), then the answer.
enum Answered<T> {
    /// The statements it runs at most.
    Statements(u32),
    /// The answer.
    Done(Result<T, String>),
}

/// What a reset's claim did ([`SeedRow::claim`]).
pub(crate) enum Claim {
    /// Took the leases of this many tables and removed their records.
    Taken(usize),
    /// Found the lease of the table named held by another process, and touched no record.
    Held(String),
}

/// Where a leading run records its seed (`story:seed-under-a-lease`): the row `seed` of the lease
/// table of its first component in name order, read and written by the lease thread on the lease
/// connection, each write landing only while the lease row names the token this run took (D3 A).
/// The run's thread waits for each answer, at most the statements the lease thread may run
/// before it ([`Leases::keep`]), and, for a reset's claim and its release, those they run
/// themselves; no connection is opened for it.
#[derive(Clone)]
pub(crate) struct SeedRow {
    asks: mpsc::Sender<Ask>,
    wait: Duration,
    /// How long one statement on the lease connection waits at most.
    statement: Duration,
    /// The lease table, `<schema>.<prefix>_p_lease`.
    table: String,
}

impl SeedRow {
    /// The lease table the record is a row of.
    pub(crate) fn table(&self) -> &str {
        &self.table
    }

    /// What the row holds, `None` where there is none.
    ///
    /// # Errors
    /// A row that cannot be read, or a lease thread that has ended or did not answer in time.
    pub(crate) fn read(&self) -> Result<Option<serde_json::Value>> {
        self.asked(Ask::Read)
    }

    /// Writes `body` as the row.
    ///
    /// # Errors
    /// A row that cannot be written, a lease another process took, or a lease thread that has
    /// ended or did not answer in time.
    pub(crate) fn write(&self, body: serde_json::Value) -> Result<()> {
        self.asked(|reply| Ask::Write(body, reply))
    }

    /// Removes the row.
    ///
    /// # Errors
    /// As [`SeedRow::write`].
    pub(crate) fn forget(&self) -> Result<()> {
        self.asked(Ask::Forget)
    }

    /// Before a reset by a run without a seed empties anything, takes the lease of each lease
    /// table of no current component that holds a seed record, then removes those records under
    /// them in one transaction (`story:seed-record-after-a-component-is-removed`, adversary rounds
    /// 1 to 4), keeping the leases until [`SeedRow::unclaim`]: [`Claim::Held`] with the first
    /// such table whose lease another process holds, no record touched and every lease taken
    /// released again, so the reset is refused. The wait covers the claim's own statements.
    ///
    /// # Errors
    /// The tables cannot be read, a lease taken or the records removed, naming the table, or a
    /// lease thread that has ended or did not answer in time. Every lease taken is released again
    /// and every record put back: where the lease thread did not answer, a release that puts back
    /// what its claim removed is queued behind the claim before this answers, so a claim that ends
    /// after the answer keeps neither.
    pub(crate) fn claim(&self) -> Result<Claim> {
        let claimed = self
            .waited(self.wait, Ask::Claim)
            .and_then(|claimed| claimed.map_err(|why| anyhow::anyhow!(why)));
        if claimed.is_err() {
            // Nobody waits for the answer of this release.
            let (reply, _) = mpsc::channel();
            let _ = self.asks.send(Ask::Unclaim(true, reply));
        }
        claimed
    }

    /// Releases the leases [`SeedRow::claim`] took, `tables` of them, once the reset has
    /// answered; with `restore`, where the reset changed no store's rows, puts back first, in one
    /// transaction, the records the claim removed. The wait covers the statements of the lease
    /// thread's renewals of those leases and the release's own. Answers, within, why the records
    /// were not put back, where that transaction failed.
    ///
    /// # Errors
    /// A lease thread that has ended or did not answer in time.
    pub(crate) fn unclaim(&self, restore: bool, tables: usize) -> Result<Result<(), String>> {
        let renewals = self.statement.saturating_mul(as_statements(tables));
        self.waited(self.wait.saturating_add(renewals), |reply| {
            Ask::Unclaim(restore, reply)
        })
    }

    /// Sends the ask `ask` makes of a reply channel and waits for its answer.
    fn asked<T>(&self, ask: impl FnOnce(mpsc::Sender<Result<T, String>>) -> Ask) -> Result<T> {
        let (reply, answer) = mpsc::channel();
        self.asks
            .send(ask(reply))
            .ok()
            .context("the lease thread has ended, so the seed's record is not read or written")?;
        match answer.recv_timeout(self.wait) {
            Ok(answered) => answered.map_err(|why| anyhow::anyhow!(why)),
            Err(mpsc::RecvTimeoutError::Timeout) => bail!(
                "the lease thread did not answer about the seed's record within {:?}",
                self.wait
            ),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                bail!("the lease thread has ended, so the seed's record is not read or written")
            }
        }
    }

    /// Sends the ask `ask` makes of a reply channel and waits for its answer: `wait` until the
    /// lease thread says how many statements it runs for it, then a statement's wait for each and
    /// two more.
    fn waited<T>(
        &self,
        wait: Duration,
        ask: impl FnOnce(mpsc::Sender<Answered<T>>) -> Ask,
    ) -> Result<Result<T, String>> {
        let (reply, answer) = mpsc::channel();
        self.asks
            .send(ask(reply))
            .ok()
            .context("the lease thread has ended, so the seed's record is not read or written")?;
        let mut deadline = Instant::now() + wait;
        loop {
            match answer.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Answered::Statements(statements)) => {
                    deadline = Instant::now()
                        + self.statement.saturating_mul(statements.saturating_add(2));
                }
                Ok(Answered::Done(answered)) => return Ok(answered),
                Err(mpsc::RecvTimeoutError::Timeout) => bail!(
                    "the lease thread did not answer about the seed's record in time, the \
                     statements it runs for it included"
                ),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    bail!("the lease thread has ended, so the seed's record is not read or written")
                }
            }
        }
    }
}

/// The lease of a lease table of no current component a reset took ([`Leases::claim`]).
struct Claimed {
    /// The table, `<schema>.<name>`.
    table: String,
    /// The token its lease was taken at.
    token: u64,
    /// The seed record it held.
    record: serde_json::Value,
    /// Whether the claim removed that record.
    removed: bool,
}

/// What the lease thread notes for the run's thread ([`Kept`]).
struct Renewal {
    /// Why a lease was lost, once one was.
    lost: Option<String>,
    /// When the last renewal that landed began.
    renewed: Instant,
}

/// The leases a leading run holds, renewed beside it; dropping it releases them.
pub(crate) struct Kept {
    shared: Arc<Mutex<Renewal>>,
    term: Duration,
    /// Where the run records its seed.
    row: SeedRow,
    stop: Option<mpsc::Sender<Ask>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Kept {
    /// Why a lease was lost, once one was, waiting first where the last renewal that landed
    /// began two thirds of the lease ago or longer, as after the process was paused: until the
    /// lease thread renews them all or finds one lost, at most two leases. A write is fenced by
    /// its lease's token either way; this lets the run answer a request `503` rather than with
    /// the store's refusal of the write. A write the fence refused ([`Kept::fenced`]) is a lease
    /// lost at once.
    pub(crate) fn confirmed(&self) -> Option<String> {
        let stale = self.term.saturating_mul(2) / 3;
        let deadline = Instant::now() + self.term.saturating_mul(2);
        loop {
            if let Some(fenced) = Self::fenced() {
                return Some(fenced);
            }
            {
                let renewal = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
                if renewal.lost.is_some() {
                    return renewal.lost.clone();
                }
                if renewal.renewed.elapsed() < stale || Instant::now() >= deadline {
                    return None;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Why a write of this run was refused by its lease's fence, once one was, as when the
    /// database session holding the lease ended and another process took it before the next
    /// renewal: the lease is lost, so the run writes nothing more and exits.
    pub(crate) fn fenced() -> Option<String> {
        spindle_kernel::fenced().map(|why| {
            format!("a write was refused, so this run writes nothing more and exits: {why}")
        })
    }

    /// Where the run records its seed, whatever token it took each lease at
    /// (`story:seed-under-a-lease`).
    pub(crate) fn seed_row(&self) -> SeedRow {
        self.row.clone()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(Ask::Stop);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// `store migrate`: creates the tables of every component of `spec` bound to `postgres` on
/// `environment`, or checks the ones there, printing one JSON line per component.
pub(crate) fn migrate(spec: &Path, environment: &Path) -> Result<ExitCode> {
    let loaded = spindle_spec::load(spec)?;
    let text = std::fs::read_to_string(environment)
        .with_context(|| format!("reading {}", environment.display()))?;
    let parsed =
        Environment::parse(&text).with_context(|| format!("in {}", environment.display()))?;
    let components = match components(&loaded.ir, &parsed) {
        Ok(components) => components,
        Err(refusal) => {
            println!("{refusal}");
            return Ok(ExitCode::from(crate::REFUSED));
        }
    };
    if components.is_empty() {
        bail!(
            "no component of {} has store.durable bound to postgres on {}: no table to create",
            spec.display(),
            parsed.name
        );
    }
    let database = database()?;
    for component in &components {
        PostgresStore::migrate(&database, component)
            .with_context(|| format!("creating the PostgreSQL tables of {component}"))?;
        println!(
            "{}",
            serde_json::json!({
                "migrated": component,
                "tables": format!("{}_*", postgres_prefix(component)),
                "schema": database.schema,
            })
        );
    }
    Ok(ExitCode::SUCCESS)
}
