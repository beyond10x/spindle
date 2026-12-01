//! The control process of a deployment (`docs/design/observe.md` § 5): it places and launches the
//! instances, collects what they send, and serves the read-only observe API and the UI.
//!
//! # Launch
//!
//! [`Control::start`] takes a compiled specification, the environment its targets provide and a
//! [`PlacementDocument`]. Each instance is placed on its target as `spindle.placement.PlaceInstance`
//! decides ([`spindle_target::place`]: retired target, environment mismatch, admission, ceiling)
//! and, once placed, launched through its target's [`Launcher`](spindle_target::Launcher) with
//! the placed request, its own loopback address to listen on and every other component's as its
//! peers. This build launches `Process` targets ([`spindle_target::ProcessLauncher`]); an instance
//! on another kind is not run and is named by [`Control::not_run`]. An instance of a component
//! reached over the network (one that requires `ingress.network`) is given a loopback address for
//! its ingress as the setting [`INGRESS_SETTING`], and a token for it, one per deployment, as
//! [`INGRESS_TOKEN_SETTING`]: the ingress refuses a request without it or with a foreign `Host`,
//! and the view proxy sends it. The control process binds each of these addresses itself and holds
//! the listener until the instance is launched, then hands it over
//! ([`spindle_target::ProcessLauncher::hand`]), so no other process can take the address in
//! between; an instance that is not run has its listeners closed, so a peer given the address is
//! refused at once.
//!
//! # Collect
//!
//! Every launched instance is given a Unix socket as its telemetry endpoint, and told that the
//! collector reads the frame's queue reading (`SPINDLE_TELEMETRY_READS=queues`). Each
//! `spindle-telemetry/1` frame it sends becomes one `spindle.observe.Sample`, its resources
//! replaced by what the launcher reads of the instance on the host where it reads them
//! (`docs/design/observe.md` § 4). A connection is bound to the instance id of its first frame,
//! and a frame for an instance the launcher started in a process group of its own counts only
//! from a peer process in that group. The last [`WINDOW`] of samples is kept per instance
//! ([`History`]). An instance that ends moves to `Exited`.
//!
//! What one connection can make the collector hold is bounded. A line longer than
//! [`spindle_telemetry::FRAME_LIMIT`] ends its connection, and so does a connection that sends no
//! complete frame within five send periods (at least 5 s, at most 5 minutes). At most one reader
//! per instance and eight more run at once; a connection accepted over that is closed. The queue
//! from the readers to the supervisor is bounded: a frame it has no room for is dropped and
//! counted ([`Control::dropped_frames`]).
//!
//! # Serve
//!
//! On `127.0.0.1` only, every request checked for its `Host` header and a random token:
//!
//! | path | answer |
//! |---|---|
//! | `GET /api/deployment` | `spindle.observe.Deployment`: components and bindings from the IR, the instances of the placement with their target, request and state |
//! | `GET /api/catalogue?component=<c>` | `spindle.observe.Catalogue`, derived from the IR |
//! | `GET /api/stream` | Server-Sent Events: the held samples, then one `sample` per frame, without its queue reading, and one `state` per state change |
//! | `GET /api/views/<component>/<view>` | the view's answer from the ingress of a running instance of the component, as it answers |
//! | `GET /__spindle/metrics` | the samples as Prometheus text: the families a frame feeds, each series with the placement's instance id as its last label, `placement`, every instance at the counts of its frame of the highest sequence, kept past the window, and each running instance's queue gauges from that frame's reading, a binding only where its component may report it (`spindle_ingress::deployment_exposition`, `spindle_ingress::reportable_queues`) |
//! | `GET /__spindle/metrics/families` | `spindle.observe.MetricFamilies`: those families, `placement` the last label of each (`spindle_ingress::deployment_families`) |
//! | `GET /` | the UI, embedded at compile time from `ui/dist` |

mod answer;
mod collect;
mod control;
mod history;
mod hub;
mod placement;
mod server;
mod ui;

pub use answer::{
    Binding, BindingKind, Component, DeployedInstance, Deployment, InstanceState, StateChange,
};
pub use control::{
    Artifacts, Control, ControlError, INGRESS_SETTING, INGRESS_TOKEN_SETTING, NotRun, Options,
};
pub use history::{Clock, History, SystemClock, WINDOW};
pub use placement::{FORMAT, InstanceEntry, PlacementDocument, PlacementError, TargetEntry};
pub use ui::embedded as ui_embedded;
