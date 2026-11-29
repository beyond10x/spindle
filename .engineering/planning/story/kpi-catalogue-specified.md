---
format: aep.planning-md/3
id: story:kpi-catalogue-specified
kind: story
status: implemented
title: The key figures are specified in spindle.kpi and their baseline validates against it
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
scope:
- confidence: cited
  path: AGENTS.md
- confidence: cited
  path: Cargo.toml
- confidence: cited
  path: Taskfile.yml
- confidence: inferred
  path: crates/spindle-kpi-api
- confidence: inferred
  path: crates/spindle-observe-api
- confidence: cited
  path: crates/spindle-spec/tests/spindle-spec/load.rs
- confidence: cited
  path: docs/design/spindle.md
- confidence: cited
  path: ess/domains/kpi-artefact.yaml
- confidence: cited
  path: ess/domains/kpi-build.yaml
- confidence: cited
  path: ess/domains/kpi-ci.yaml
- confidence: cited
  path: ess/domains/kpi-docs.yaml
- confidence: cited
  path: ess/domains/kpi-runtime.yaml
- confidence: cited
  path: ess/domains/kpi-test.yaml
- confidence: cited
  path: ess/domains/kpi.yaml
- confidence: cited
  path: ess/ess-inputs.yaml
- confidence: cited
  path: ess/fixtures/kpi
- confidence: inferred
  path: ess/generated/jsonschema
- confidence: cited
  path: ess/kpi
- confidence: cited
  path: ess/system.yaml
- confidence: cited
  path: scripts/kpi-catalogue.adversary-test.sh
- confidence: inferred
  path: ui/src/api/generated
revision: 12
transitions:
- {from: "draft", to: "proposed", at: "2026-11-29T18:23:06Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "proposed", to: "active", at: "2026-11-29T18:23:06Z", actor: "human:operator", revision: 9, decided_on: {"recorded":{"review_outcome":8}}}
- {from: "active", to: "implemented", at: "2026-11-29T19:41:34Z", actor: "human:operator", revision: 12, decided_on: {"recorded":{"test_result":2,"review_outcome":9}}}
---
# The key figures are specified in spindle.kpi and their baseline validates against it

## Outcome

Guardrail 7: no ESS document of this repository has a type for a figure, a target, a direction, a
tolerance or a baseline (inventory § 1.4: `grep -niE 'slo|budget|threshold|baseline|tolerance|kpi'
ess/domains/*.yaml` hits only prose). The specification declares every key figure of
`epic:kpi-ratchet`, and this story declares them all, before any check or measurement is built
around them (D2):

- `ess/domains/kpi.yaml`, domain `spindle.kpi`, owned by no component, as `spindle.environment` and
  `spindle.console` are (`ess/components.yaml` owns deployment, placement and observe only). It
  declares the shared types: `Lane` (`runtime`, `test`, `build`, `ci`, `artefact`, `docs`), `Job`
  (D3), `Direction`, `MeasurementKind`, `Unit`, `KpiId`, `Tolerance`, `Spread`, a catalogue entry
  `Kpi` and its document `KpiCatalogue`, a baseline entry and its document `KpiBaseline`, and one
  `Measurement`.
- Six lane domains, `ess/domains/kpi-<lane>.yaml`, each declaring the enum
  `spindle.kpi_<lane>.Figure` whose variants are the dotted ids of the table under Figures, the ids
  the lane stories name today.
- All seven domain files listed in `ess/system.yaml` `domains:` and `ess/ess-inputs.yaml`
  `specification:`, and every generated projection regenerated once.
- Six catalogue documents, `ess/kpi/<lane>.json`, one entry per variant of the lane's enum with
  every field: lane, job, unit, `better`, kind, `measured_by` and tolerance; each validates as
  `spindle.kpi.KpiCatalogue`.
- No baseline file: each lane story records its figures and adds `kpi/baseline/<lane>.json`, which
  validates as `spindle.kpi.KpiBaseline`. A lane without that file is not held yet
  (`story:kpi-ratchet-check`).
- `task check:every_fixture_answer_validates_against_its_schema` validates every
  `ess/kpi/*.json` and every `kpi/baseline/*.json` that exists, and the fixtures of this story.
- Generated Rust types of the shared documents for the check, held by the drift check.

Lines are read at fca2e6444 (`wave/47`); outside the planning store the tree equals 0ee48e922.

## Why

The owner, 2026-11-29: "make sure we have kpis on our spec where it makes sense". Epic D1: the
declaration is spindle's own domain `spindle.kpi`, generated and drift-checked like the observe
domain; its names follow `ratchet/1` where they overlap, so a later move is a rename. Plan critics
round 1 (scope, blocker): with each figure only in a baseline file, the specification declared none
of them, against the epic's first outcome.

## Figures

Every figure below is declared here: a variant of its lane's enum and an entry of its lane's
catalogue. `measured_by` names the producer and its story. A sampled band is the inventory spread
(D5) where the inventory has one, and empty where it has none; every sampled band is set again by
the lane story's `task kpi:seed`, which writes only that lane's catalogue.

| lane | ids | job | unit | better | kind | tolerance here |
|---|---|---|---|---|---|---|
| runtime | `runtime.rally.{commands,store_rows,store_bytes,host_turns,envelopes,envelope_bytes,allocations}` | gate | count, bytes for `*_bytes` | lower | exact | 0 |
| runtime | `runtime.notes.{commands,store_rows,store_bytes,host_turns,allocations}` | gate | count, bytes for `store_bytes` | lower | exact | 0 |
| runtime | `runtime.bulk_write.log_calls` | gate | count | lower | exact | 0 |
| test | `test.workspace.tests` | gate | count | higher | exact | 0 |
| test | `test.workspace.skipped` | gate | count | lower | exact | 0 |
| test | `test.workspace.step_ms` | gate | ms | lower | sampled | 25 % |
| test | `test.workspace.slowest_ms` | gate | ms | lower | sampled | empty |
| test | `test.postgres.run_ms` | postgres | ms | lower | sampled | 25 % |
| build | `build.gate.test_build_ms` | gate | ms | lower | sampled | 45 % |
| build | `build.lock.packages`, `build.lock.duplicates` | gate | count | lower | exact | 0 |
| ci | `ci.gate.wall_ms` | gate | ms | lower | sampled | 20 % |
| ci | `ci.macos.wall_ms` | macos | ms | lower | sampled | empty |
| ci | `ci.docs.wall_ms` | docs | ms | lower | sampled | 37 % |
| artefact | `artefact.release.<target>.published_binary_bytes`, five targets of the release build matrix (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-apple-darwin`, `x86_64-apple-darwin`) | release | bytes | lower | exact | `percent: 1` |
| artefact | `artefact.release.ui.dist_bytes`, `artefact.release.ui.panel_bytes` | release | bytes | lower | exact | `percent: 1` |
| artefact | `artefact.release.image.linux-amd64.bytes`, `artefact.release.image.linux-arm64.bytes` | release-image | bytes | lower | exact | `percent: 1` |
| docs | `docs.page_check_ms`, `docs.build_ms` | docs | ms | lower | sampled | empty |

35 figures (runtime 13, test 5, build 3, ci 3, artefact 9, docs 2). The runtime `commands` count is `lower` so that any change of a fixed workload fails one
way or the other. The artefact band is `story:kpi-release-artefact-figures` D1, option A.

## Domain relations

The epic introduces no entity: `spindle.kpi` and the lane domains are types-only, so no ESS
`relations:` entry is declared. The links between the value types, each read from the one ratchet
in the tree:

- lane enum variant → catalogue entry, one-to-one by id: every variant has exactly one entry in
  `ess/kpi/<lane>.json` and every entry names a variant — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`, one `Entry` per key; no ess/1 document declares it)
- `KpiBaseline` → baseline entry, one-to-many (zero allowed), the baseline owns its entries, at most
  one entry per figure id — inferable (inferred from `website/ux/core/ratchet.ts:13-15`,
  `Baseline.scenarios`; no ess/1 document declares it)
- baseline entry → decision, many-to-zero-or-one, the entry names the decision by id
  (`authorized_by`) and owns nothing; the decision outlives the entry — inferable (inferred from
  `website/ux/core/ratchet.ts:7-11,63-66`, `Entry.decision`; no ess/1 document declares it)
- measurement → figure, many-to-one by id, a measurement owns no figure and a figure exists before
  any measurement of it — inferable (inferred from `website/ux/core/ratchet.ts:19,42-57`, `Measured`
  keyed by the baseline's keys; no ess/1 document declares it)
- figure → job, many-to-one, each figure is held by the check step of exactly one job — inferable
  (inferred from `Taskfile.yml:91-96`, the conformance counts held by one task the Gate runs; no
  ess/1 document declares it)

## Decisions

- D1, names from `ratchet/1` (read in the `beyond10x/ratchet` repository at b66f577,
  `spec/domains/specification.yaml`, `reference.yaml`): the epic's "direction" is the field
  `better` of the enum `spindle.kpi.Direction` (`lower`, `higher`; `ratchet.specification.Direction`
  `:158-160`, `Measurement.better` `:214`); the kind is `spindle.kpi.MeasurementKind` (`exact`,
  `sampled`; `:107-110`); `unit` is a newtype of `String` (`ratchet.specification.Unit` `:94-104`);
  `tolerance` is `spindle.kpi.Tolerance` with `percent` and `absolute`, both optional, the wider
  band applies (`:562-576`); the epic's "decision id" is `authorized_by`
  (`ratchet.reference.LastChange.authorized_by`, `reference.yaml:99`).
- D2 (default B, the coordinator's decision after plan critics round 1): B, this story declares all
  six lane enums, their domain files and list entries, and every catalogue entry, from the figure
  ids the lane stories name today (table under Figures). The lane stories touch no ESS source and no
  generated output: each records its figures and adds `kpi/baseline/<lane>.json`, and a lane with
  sampled figures sets their bands in its own `ess/kpi/<lane>.json` with `task kpi:seed`. The check
  holds a lane's three-way match (variant, catalogue entry, baseline value) only once its baseline
  file exists, so the figures are specified before anything measures them. A lane story that finds
  it needs a figure id not in the table adds it to its own lane's enum and catalogue, regenerates,
  and states it as a departure. Rejected: A, each lane story creates its lane domain, which orders
  the six lane stories one after another on `ess/system.yaml`, `ess/ess-inputs.yaml` and the
  generated projections (D10); C, one enum `spindle.kpi.KpiId`, the same ordering on one file.
- D3: the job is the enum `spindle.kpi.Job`: `gate`, `macos`, `docs`, `postgres`, `release`,
  `release-image`. `gate`, `macos` and `docs` are required checks on `main` (inventory § 1.6);
  `postgres` and `release` are named in their lane stories; `release-image` holds the image sizes,
  which the release workflow measures only when its `image` job ran
  (`story:kpi-release-artefact-figures` D6).
- D4: values and tolerances are `Integer`: times in milliseconds, sizes in bytes, the rest counts.
  No `Decimal` is used by any spindle domain today, and an integer compares exactly.
- D5: a sampled figure carries `spread` in its baseline entry (`spindle.kpi.Spread`: `runs`,
  `median`, `min`, `max`, the first and last run id). Its band is `percent` = the smallest whole
  percent at which each of those runs lies within both edges: `ceil(100 * max(max - median, median -
  min) / median)`; its value is the median. Epic D2: "set from the spread of the last 20 `main`
  runs, recorded beside the figure"; the runs are read through `gh` when the lane story is
  implemented (`story:kpi-ratchet-check` D7). The bands in the table are the inventory's (§ 2.1,
  § 2.2), a starting value only.
- D6 (default A): A, a variable `KPI_ROOTS` (`--root spindle.kpi.KpiCatalogue --root
  spindle.kpi.KpiBaseline --root spindle.kpi.Measurement`) generates Rust types into a new crate
  `crates/spindle-kpi-api`, excluded from the workspace as `spindle-observe-api` is
  (`Cargo.toml:4`), with its own lines in `generate:observe` (`Taskfile.yml:341-346`) and
  `check:the_generated_types_have_no_drift` (`:354-360`) and no TypeScript projection. The lane
  enums are not roots: the check reads a lane's variants from its generated schema
  `ess/generated/jsonschema/schema/types/spindle.kpi_<lane>.Figure.schema.json` (`enum`). B: the
  roots join `OBSERVE_ROOTS` (`:7`) and land in `spindle-observe-api` and `ui/src/api/generated`.
- D7: `unit` stays a `String` newtype (D1); `spindle.observe.MetricUnit` (`ess/domains/observe.yaml:573-580`)
  is not reused, because it has no `count`, `allocations`, `calls` or `packages`.
- D8: invariants: `percent >= 0`, `absolute >= 0`, a spread has `runs >= 1` and `min <= median <=
  max`. ESS 0.99.2 states the first two on the optional fields as schema `minimum: 0` (probe, D10),
  so the invalid fixtures for them are refused by the schema. Where an invariant has no schema
  form (`min <= median <= max`), it is an `UNMAPPED:` comment in `kpi.yaml` and the check of
  `story:kpi-ratchet-check` refuses it.
- D9: `docs/design/spindle.md:193` ("latency and throughput budgets | no | overlay") gets one line:
  `spindle.kpi` declares figures of spindle itself (its build, tests, CI, artefacts and fixed
  workloads), not budgets of an application, which stay with the overlay (epic, "Not in this
  epic").
- D10, probe of ESS 0.99.2 on a copy of `ess/` with `kpi.yaml` and one lane domain (scratch, not
  committed): a shared domain and a lane domain with dotted variants (`runtime.notes.allocations`,
  `artefact.release.x86_64-unknown-linux-gnu.published_binary_bytes`,
  `artefact.release.image.linux-amd64.bytes`) validate; the schema's `enum` holds the dotted
  strings and the Rust projection renames each variant; an enum with no variant is refused
  (`ESS-TYPE-007`, `empty_declaration`), so every lane enum is declared with its figures; a domain
  not listed in `ess/system.yaml` is refused (`ESS-DOMAIN-004`) and `ess/ess-inputs.yaml` takes no
  glob, so both lists name each lane; `percent >= 0` on `Optional<Integer>` becomes `"minimum": 0`;
  a hyphenated variant (`release-image`) validates; adding a domain changes the source digests in
  `crates/spindle-kpi-api/types.rs`, `types-report.json`, `source.schema.json`, the observe
  projections and every `.ess-output/state.json`, and adds one schema file.
- D11: the fixture loop validates every existing `ess/kpi/*.json` as `KpiCatalogue` and every
  existing `kpi/baseline/*.json` as `KpiBaseline`, skipping a pattern with no match, so a lane story
  adds no line to the loop.

## Acceptance

`spindle.kpi` and the six lane domains validate and declare the 35 figures, their generated types have no drift, the six catalogues and the kpi fixtures validate against `spindle.kpi`, and the invalid fixtures are refused.

- `ess specify validate --path ess` and `--strict-requires` (`Taskfile.yml:23,351`) exit 0 with
  `spindle.kpi` and the six `spindle.kpi_<lane>` domains listed; `task check:conformance` passes
  with `conformance.toml` unchanged (the domains have no command).
- The `enum` of each `ess/generated/jsonschema/schema/types/spindle.kpi_<lane>.Figure.schema.json`
  holds exactly the ids of the table under Figures (35 in all), and each `ess/kpi/<lane>.json` holds
  one entry per id with the job, unit, `better`, kind and tolerance of that table.
- `task check:the_generated_types_have_no_drift` passes; `ess/generated/jsonschema` holds the
  `spindle.kpi.*` schemas and `crates/spindle-kpi-api/types.rs` defines `KpiCatalogue`, `Kpi`,
  `KpiBaseline`, `Measurement`, `Tolerance`, `Spread`, `Direction`, `MeasurementKind`, `Lane` and
  `Job`; `cargo check --manifest-path crates/spindle-kpi-api/Cargo.toml` passes.
- `task check:every_fixture_answer_validates_against_its_schema` validates the six catalogues and
  each fixture in `ess/fixtures/kpi/` (a baseline with a sampled entry and its `spread`, one
  measurement) against its document, and passes on this tree with no `kpi/baseline/*.json` yet;
  with a stub `ess/kpi/stub.json` that is not a `KpiCatalogue` it fails naming that file.
- A task `check:the_kpi_fixtures_refuse_what_they_must` fails when one of
  `ess/fixtures/kpi/invalid/*.json` validates: a negative `percent`, a negative `absolute`, an
  unknown lane, an unknown job, a `better` other than `lower` or `higher`, a value that is not an
  integer; each case under 1 s, all run by `task check`.
- `docs/design/spindle.md` holds the line of D9.
- No test added here runs longer than 60 s; the test step of `task check` stays within 120 s.

## Scope

Lines read at fca2e6444. Every line is **cited** or **inferred**.

- `ess/domains/kpi.yaml` and the six `ess/domains/kpi-<lane>.yaml` (new), modelled on
  `ess/domains/environment.yaml` and `console.yaml` — cited
- `ess/system.yaml` `domains:`, `ess/ess-inputs.yaml` `specification:` — cited
- `ess/kpi/` (new, six catalogues) — cited
- `Taskfile.yml`: `KPI_ROOTS` beside `OBSERVE_ROOTS` `:7`; `generate:observe` `:341-346`;
  `check:the_generated_types_have_no_drift` `:354-360`; the fixture check `:362-383` (D11); the new
  refusal task joins `check` `:11-41` — cited
- Rewritten by `generate:observe`: `ess/generated/jsonschema/`, `crates/spindle-kpi-api/` (new),
  and the digest headers of `crates/spindle-observe-api/` and `ui/src/api/generated/` (D10) —
  inferred from the probe
- `Cargo.toml:4` `exclude` gains `crates/spindle-kpi-api` — cited
- `ess/fixtures/kpi/` and `ess/fixtures/kpi/invalid/` (new) — cited
- `docs/design/spindle.md:193` — cited
- `CHANGELOG.md` `### Added`: one line — inferred; not a scope entry, as no story of this epic
  records it (each adds one line, merged in order)
- Would collide with: `story:macos-lanes-within-budget` on `Taskfile.yml` (planned beside this
  story; it adds `check:macos` after `check:postgres:run` `:201-219`, this story edits `:7`,
  `:11-41` and `:336-383`); `story:kpi-ratchet-check` on `Taskfile.yml` and through
  `crates/spindle-kpi-api` (ordered after this story); `story:kpi-test-figures`,
  `story:kpi-build-figures`, `story:kpi-docs-figures` and `story:kpi-ci-job-figures` on their own
  lane's `ess/kpi/<lane>.json`, which their `kpi:seed` rewrites (all ordered after this story) —
  cited; regenerate, never resolve generated files by hand

## Delivered

Wave 47, unit U3, merged into wave/47 at 6fc7661f7 (unit 20c9503cb, adversary merge a72c725d3 of 5ddb97d76, round 2 68f5472fe). The adversary's red cases: `task check` failed because the refusal task reused the fixture task's temporary directory; a catalogue could name an id no enum holds, miss a variant, list one twice or hold another lane's entry; a fixture whose name no pattern matched was never validated.

Changed from the plan, during the wave:

- `check:each_kpi_catalogue_matches_its_lane_enum` (POSIX sh, jq), run by the fixture check, holds each catalogue equal to its lane enum: the match is held in this story, not only once a lane has a baseline.
- Tolerance 0 is written `{"absolute": 0}`, an empty band `{}`; both documents carry a top-level `lane`; baseline entries are `spindle.kpi.BaselineEntry`.
- Each invalid fixture has a `.refused` file naming the pointer it must be refused at.
- Every top-level file of `ess/fixtures/kpi/` maps to a document by its name or fails.
- `crates/spindle-spec/tests/spindle-spec/load.rs` lists the seven kpi domains among spindle's own specification inputs; `AGENTS.md` names `crates/spindle-kpi-api/`.
- The generated `spindle-kpi-api` fails clippy and rustfmt as the generated `spindle-observe-api` does; both are outside the workspace and held byte-exact by the drift check.
- For `story:kpi-ratchet-check`: the generated types read every `Integer` as `serde_json::Number`, so parsing a baseline accepts `1.5` and `-1`; the check validates against the schema.
