//! The span collector: the steps one request took on one thread, each timed on the monotonic
//! clock and hung under the step that caused it (`story:request-span-tree`).
//!
//! A collector lives on each thread and is off until [`arm`] turns it on for one request; [`take`]
//! hands over what it collected and turns it off. The host opens and closes the spans whose parent
//! it alone knows, a command ([`open_command`]) and a delivery of an event binding
//! ([`open_binding`]); [`Counters`](crate::Counters) hands over each store and view sample that
//! landed ([`stored`], [`viewed`]) and the run's decider each external answer ([`external`]), each
//! hung under the innermost span open. The ingress span, the request's root, is not collected
//! here: it is the request record's own measurement, and every span with no parent here is its
//! child.
//!
//! On a thread never armed, or armed and taken, each call reads one thread-local flag and returns:
//! it allocates nothing and takes no lock.
//!
//! # Armings
//!
//! Each arming takes the next value of one process-wide counter, its generation, never reused,
//! so two threads' armings never share one. A [`SpanHandle`] names its span by generation and
//! index, and a span opened under a handle of another generation, or under none, opens nothing:
//! the frame it would have opened is suppressed, and everything opened inside a suppressed frame
//! is suppressed too, until it closes. So a trace holds no span whose parent belongs to another
//! request: an envelope a request left in flight and a later one delivered appears in no trace.
//!
//! # The bound
//!
//! A trace holds at most [`SPANS_MOST`] spans, its root included: the first opened. Each span
//! opened past them is counted in [`Taken::dropped`], and so is each opened under one dropped; a
//! parent opens before its children, so the spans kept are closed under parenthood.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::port::{Instant, StoreOp, ViewRead};

/// The most spans one trace keeps, its root, the ingress span, included.
pub const SPANS_MOST: usize = 256;

/// The generation of the next arming, process-wide; 0 is never one.
static GENERATION: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// Whether this thread's collector is armed: the one read an unarmed call makes.
    static ARMED: Cell<bool> = const { Cell::new(false) };
    /// What this thread's collector holds while armed.
    static COLLECTOR: RefCell<Option<Collector>> = const { RefCell::new(None) };
}

/// The level a span times, as `spindle.observe.SpanLevel` names it; the ingress span is not
/// collected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    /// The host running a command, from its call of the kernel to its return.
    Command,
    /// One load, scan or write of a component's store.
    Store,
    /// One view read.
    View,
    /// An event binding delivering one envelope, from the flush that sent it to its command
    /// having run.
    Binding,
    /// One external cause answered.
    External,
}

impl Level {
    /// Its word in `spindle.observe.SpanLevel`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Store => "store",
            Self::View => "view",
            Self::Binding => "binding",
            Self::External => "external",
        }
    }
}

/// How the step a span times ended, as `spindle.observe.SpanResult` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpanResult {
    /// It did what it was asked.
    Ok,
    /// The model refused it.
    Refused,
    /// The runtime did.
    Failed,
}

impl SpanResult {
    /// Its word in `spindle.observe.SpanResult`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }
}

/// A span the host opened: its arming and where it stands. Copied freely; it names a span only
/// within the arming that opened it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanHandle {
    generation: u64,
    slot: Slot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    /// Kept, at this index of the collected spans.
    Kept(usize),
    /// Opened past [`SPANS_MOST`], or under a dropped span: counted, not kept.
    Dropped,
    /// Opened under a parent of another arming, or under a suppressed span: neither kept nor
    /// counted.
    Suppressed,
}

/// One span collected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    /// Its level.
    pub level: Level,
    /// At [`Level::Store`], what the store did: [`StoreOp::Read`], or an append.
    pub access: Option<StoreOp>,
    /// What [`Span::name`] names: `command`, `entity`, `event`, `view`, `binding` or `external`.
    pub kind: &'static str,
    /// The qualified name of the command, entity, event or view, the binding's id, or the
    /// external cause as `<command>/<outcome>`.
    pub name: Arc<str>,
    /// The component the step ran in: of a binding the receiving one; of an external cause the
    /// component of the command that asked it.
    pub component: Option<Arc<str>>,
    /// At [`Level::External`], what answered it, as `spindle.observe.AnswerSource` names it.
    pub source: Option<Arc<str>>,
    /// The index of its parent among the collected spans; `None` for a child of the root.
    pub parent: Option<usize>,
    /// When it started.
    pub start: Instant,
    /// When it ended; a span still open when the collector was taken ends then.
    pub end: Instant,
    /// How it ended.
    pub result: SpanResult,
}

/// What one arming collected ([`take`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The spans kept, in the order they were opened: a parent before its children.
    pub spans: Vec<Span>,
    /// How many spans were opened past [`SPANS_MOST`] or under a dropped one.
    pub dropped: u64,
}

#[derive(Debug)]
struct Frame {
    slot: Slot,
    level: Level,
    /// Of a binding frame, the result of the last command closed inside it.
    last: Option<SpanResult>,
}

#[derive(Debug)]
struct Collector {
    generation: u64,
    spans: Vec<Span>,
    /// Whether each kept span is still open, by index.
    open: Vec<bool>,
    dropped: u64,
    frames: Vec<Frame>,
    /// Every name and component kept, each once: spans share them.
    names: HashSet<Arc<str>>,
}

impl Collector {
    fn name(&mut self, name: &str) -> Arc<str> {
        if let Some(kept) = self.names.get(name) {
            return Arc::clone(kept);
        }
        let kept: Arc<str> = Arc::from(name);
        self.names.insert(Arc::clone(&kept));
        kept
    }

    /// Keeps the span `span` builds under `parent` (`None`: the root), open, where there is room:
    /// its slot; [`Slot::Dropped`], counted, where the trace is full. The root is the first of
    /// the spans a trace keeps.
    fn keep(&mut self, parent: Option<usize>, span: impl FnOnce(&mut Self) -> Span) -> Slot {
        if self.spans.len() + 1 >= SPANS_MOST {
            self.dropped += 1;
            return Slot::Dropped;
        }
        let mut span = span(self);
        span.parent = parent;
        self.spans.push(span);
        self.open.push(true);
        Slot::Kept(self.spans.len() - 1)
    }

    /// Where a span opened under `parent` (`None`: the root) stands, kept where there is room.
    fn under(&mut self, parent: Option<Slot>, span: impl FnOnce(&mut Self) -> Span) -> Slot {
        match parent {
            Some(Slot::Suppressed) => Slot::Suppressed,
            Some(Slot::Dropped) => {
                self.dropped += 1;
                Slot::Dropped
            }
            Some(Slot::Kept(index)) => self.keep(Some(index), span),
            None => self.keep(None, span),
        }
    }

    /// The innermost open frame, where one is open.
    fn innermost(&self) -> Option<&Frame> {
        self.frames.last()
    }

    /// Opens a frame at `level` under the slot `parent` stands for (`None`: the root).
    fn open(
        &mut self,
        level: Level,
        parent: Option<Slot>,
        span: impl FnOnce(&mut Self) -> Span,
    ) -> SpanHandle {
        let slot = self.under(parent, span);
        self.frames.push(Frame {
            slot,
            level,
            last: None,
        });
        SpanHandle {
            generation: self.generation,
            slot,
        }
    }

    /// Closes the innermost frame, which `handle` opened: its span ends at `end` with `result`.
    fn close(&mut self, handle: SpanHandle, end: Instant, result: SpanResult) {
        if handle.generation != self.generation {
            return;
        }
        let Some(frame) = self.frames.pop() else {
            return;
        };
        if let Slot::Kept(index) = frame.slot {
            self.spans[index].end = end;
            self.spans[index].result = result;
            self.open[index] = false;
        }
        if frame.level == Level::Command
            && let Some(outer) = self.frames.last_mut()
            && outer.level == Level::Binding
        {
            outer.last = Some(result);
        }
    }

    /// Keeps a span that opens and closes at once under `parent` (`None`: the root).
    fn leaf(&mut self, parent: Option<Slot>, span: impl FnOnce(&mut Self) -> Span) {
        if let Slot::Kept(index) = self.under(parent, span) {
            self.open[index] = false;
        }
    }

    /// The slot of the innermost open frame where it is a command's; `None` where no frame is
    /// open or the innermost is a binding's.
    fn command(&self) -> Option<Slot> {
        self.innermost()
            .filter(|frame| frame.level == Level::Command)
            .map(|frame| frame.slot)
    }
}

/// Runs `with` on this thread's collector where it is armed; `None` without touching anything
/// else where it is not.
fn armed_with<T>(with: impl FnOnce(&mut Collector) -> T) -> Option<T> {
    if !ARMED.with(Cell::get) {
        return None;
    }
    COLLECTOR.with(|collector| collector.borrow_mut().as_mut().map(with))
}

/// Arms this thread's collector for one request, with the next generation; what an earlier
/// arming collected and nobody took is dropped.
pub fn arm() {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    COLLECTOR.with(|collector| {
        *collector.borrow_mut() = Some(Collector {
            generation,
            spans: Vec::new(),
            open: Vec::new(),
            dropped: 0,
            frames: Vec::new(),
            names: HashSet::new(),
        });
    });
    ARMED.with(|armed| armed.set(true));
}

/// Whether this thread's collector is armed.
pub fn armed() -> bool {
    ARMED.with(Cell::get)
}

/// Takes what this thread's collector holds and disarms it; `None` where it was not armed. A
/// span still open ends now, `failed`.
pub fn take() -> Option<Taken> {
    if !ARMED.with(Cell::get) {
        return None;
    }
    ARMED.with(|armed| armed.set(false));
    let collector = COLLECTOR.with(|collector| collector.borrow_mut().take())?;
    let now = Instant::now();
    let Collector {
        mut spans,
        open,
        dropped,
        ..
    } = collector;
    for (span, open) in spans.iter_mut().zip(open) {
        if open {
            span.end = now;
            span.result = SpanResult::Failed;
        }
    }
    Some(Taken { spans, dropped })
}

/// Opens the span of `command` run on `component`, starting at `start`, under the innermost open
/// span: a binding's, or the root where none is open. `None` on an unarmed thread; the handle
/// otherwise, which [`close`] takes once the command has run and the staging of every envelope it
/// sent keeps as the parent of its delivery's span.
pub fn open_command(command: &str, component: &str, start: Instant) -> Option<SpanHandle> {
    armed_with(|collector| {
        let parent = collector.innermost().map(|frame| frame.slot);
        collector.open(Level::Command, parent, |collector| Span {
            level: Level::Command,
            access: None,
            kind: "command",
            name: collector.name(command),
            component: Some(collector.name(component)),
            source: None,
            parent: None,
            start,
            end: start,
            result: SpanResult::Ok,
        })
    })
}

/// Opens the span of the delivery of one envelope of `binding` to `component` under `staged`: the
/// span of the command whose run staged it, and the instant the flush sent it, where the span
/// starts. A parent of another arming, or none, opens nothing: the frame is suppressed, and so is
/// everything opened inside it. `None` on an unarmed thread.
pub fn open_binding(
    binding: &str,
    component: &str,
    staged: Option<(SpanHandle, Instant)>,
) -> Option<SpanHandle> {
    armed_with(|collector| {
        let inner = collector.innermost().map(|frame| frame.slot);
        let (parent, start) = match (inner, staged) {
            (Some(Slot::Suppressed), _) | (_, None) => (Slot::Suppressed, None),
            (_, Some((parent, start))) if parent.generation == collector.generation => {
                (parent.slot, Some(start))
            }
            (_, Some(_)) => (Slot::Suppressed, None),
        };
        collector.open(Level::Binding, Some(parent), |collector| {
            // A kept span has a parent of this arming, and so the instant it was sent.
            let start = start.unwrap_or_else(Instant::now);
            Span {
                level: Level::Binding,
                access: None,
                kind: "binding",
                name: collector.name(binding),
                component: Some(collector.name(component)),
                source: None,
                parent: None,
                start,
                end: start,
                result: SpanResult::Ok,
            }
        })
    })
}

/// Closes the span `handle` opened, the innermost one open, at `end` with `result`. Nothing for
/// `None`, or for a handle of another arming.
pub fn close(handle: Option<SpanHandle>, end: Instant, result: SpanResult) {
    let Some(handle) = handle else {
        return;
    };
    armed_with(|collector| collector.close(handle, end, result));
}

/// Closes the binding span `handle` opened at `end`: `failed` where its delivery failed in the
/// host, the result of the last command run inside it otherwise, `failed` where none ran.
pub fn close_binding(handle: Option<SpanHandle>, end: Instant, failed: bool) {
    let Some(handle) = handle else {
        return;
    };
    armed_with(|collector| {
        let last = collector
            .innermost()
            .and_then(|frame| frame.last)
            .filter(|_| !failed)
            .unwrap_or(SpanResult::Failed);
        collector.close(handle, end, last);
    });
}

/// Keeps one store sample of `name` by `op` on `component`'s store, which started at `start` and
/// took `elapsed`, under the innermost open command; nothing with no command open.
pub fn stored(op: StoreOp, name: &str, component: &str, start: Instant, elapsed: Duration) {
    armed_with(|collector| {
        let Some(parent) = collector.command() else {
            return;
        };
        collector.leaf(Some(parent), |collector| Span {
            level: Level::Store,
            access: Some(op),
            kind: op.kind(),
            name: collector.name(name),
            component: Some(collector.name(component)),
            source: None,
            parent: None,
            start,
            end: start.checked_add(elapsed).unwrap_or(start),
            result: SpanResult::Ok,
        });
    });
}

/// Keeps one read of `view` on `component`, which started at `start` and took `elapsed`, under the
/// root, where no span is open; `refused` where the read was.
pub fn viewed(view: &str, component: &str, read: ViewRead, start: Instant, elapsed: Duration) {
    armed_with(|collector| {
        if collector.innermost().is_some() {
            return;
        }
        collector.leaf(None, |collector| Span {
            level: Level::View,
            access: None,
            kind: "view",
            name: collector.name(view),
            component: Some(collector.name(component)),
            source: None,
            parent: None,
            start,
            end: start.checked_add(elapsed).unwrap_or(start),
            result: match read {
                ViewRead::Answered => SpanResult::Ok,
                ViewRead::Refused => SpanResult::Refused,
            },
        });
    });
}

/// Keeps one external cause `outcome` of `command`, answered by `source` (`answered`) or by
/// nothing, which started at `start` and took `elapsed`, under the innermost open command, in its
/// component; nothing with no command open.
pub fn external(
    command: &str,
    outcome: &str,
    source: &str,
    answered: bool,
    start: Instant,
    elapsed: Duration,
) {
    armed_with(|collector| {
        let Some(parent) = collector.command() else {
            return;
        };
        let component = match parent {
            Slot::Kept(index) => collector.spans[index].component.clone(),
            Slot::Dropped | Slot::Suppressed => None,
        };
        collector.leaf(Some(parent), |collector| Span {
            level: Level::External,
            access: None,
            kind: "external",
            name: collector.name(&format!("{command}/{outcome}")),
            component,
            source: Some(collector.name(source)),
            parent: None,
            start,
            end: start.checked_add(elapsed).unwrap_or(start),
            result: if answered {
                SpanResult::Ok
            } else {
                SpanResult::Failed
            },
        });
    });
}
