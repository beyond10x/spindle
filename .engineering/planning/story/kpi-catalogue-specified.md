---
format: aep.planning-md/3
id: story:kpi-catalogue-specified
kind: story
status: draft
title: The key figures are specified in spindle.kpi and their baseline validates against it
relations:
- decomposes: epic:kpi-ratchet
- serves: vision:spindle
revision: 2
---
# The key figures are specified in spindle.kpi and their baseline validates against it

## Outcome

Guardrail 7: no ESS document of this repository has a type for a figure, a target, a direction, a
tolerance or a baseline (inventory § 1.4: `grep -niE 'slo|budget|threshold|baseline|tolerance|kpi'
ess/domains/*.yaml` hits only prose). A types-only domain `spindle.kpi` declares them before any
check or measurement is built around them:

- `ess/domains/kpi.yaml`, listed in `ess/system.yaml` `domains:` and in `ess/ess-inputs.yaml`
  `specification:`, owned by no component, as `spindle.environment` and `spindle.console` are
  (`ess/components.yaml` owns deployment, placement and observe only);
- a figure (`Kpi`): its id, lane (`runtime`, `test`, `build`, `ci`, `artefact`, `docs`), the job that
  measures and checks it, its unit, which way is better, its kind (`exact` or `sampled`), how it is
  measured, its tolerance, and for a sampled figure the spread its band was set from;
- one baseline entry per figure: the figure, its value, and the id of the decision that allowed a
  worse value;
- the measurements a run writes: the job, the commit, the runner, a value per figure id;
- `kpi/baseline.json`, the committed baseline, which validates against the schema of
  `spindle.kpi.KpiBaseline`; it holds no figure yet, each lane story adds its own;
- generated Rust types for the check (`story:kpi-ratchet-check`), held by the drift check.

Lines are read at 0ee48e922 (`wave/47`).

## Why

The owner, 2026-11-29: "make sure we have kpis on our spec where it makes sense". Epic D1: the
declaration is spindle's own domain `spindle.kpi`, generated and drift-checked like the observe
domain; its names follow `ratchet/1` where they overlap, so a later move is a rename.

## Domain relations

The epic introduces no entity: `spindle.kpi` is types-only, so no ESS `relations:` entry is
declared. The links between its value types, each read from the one ratchet in the tree:

- `KpiBaseline` → baseline entry, one-to-many (zero allowed), the baseline owns its entries and an
  entry exists only inside it, at most one entry per figure id — inferable (inferred from
  `website/ux/core/ratchet.ts:13-15`, `Baseline.scenarios` holds one `Entry` per key; no ess/1
  document declares this relation)
- baseline entry → decision, many-to-zero-or-one, the entry names the decision by id and owns
  nothing; the decision outlives the entry — inferable (inferred from
  `website/ux/core/ratchet.ts:7-11,63-66`, `Entry.decision`; no ess/1 document declares it)
- measurement → figure, many-to-one by id, a measurement owns no figure and a figure exists before
  any measurement of it — inferable (inferred from `website/ux/core/ratchet.ts:19,42-57`, `Measured`
  keyed by the same keys as the baseline; no ess/1 document declares it)
- figure → job, many-to-one, each figure is measured and checked in exactly one job — inferable
  (inferred from `Taskfile.yml:91-96`, the conformance counts of `conformance.toml` are held by one
  task the Gate runs; no ess/1 document declares it)

## Decisions

- D1, names from `ratchet/1` (read in the `beyond10x/ratchet` repository at b66f577,
  `spec/domains/specification.yaml`, `reference.yaml`): the epic's "direction" is the field
  `better` of the enum `spindle.kpi.Direction` (`lower`, `higher`; `ratchet.specification.Direction`
  `:158-160`, `Measurement.better` `:214`); the kind is `spindle.kpi.MeasurementKind` (`exact`,
  `sampled`; `:107-110`); `unit` is a newtype of `String` (`ratchet.specification.Unit` `:94-104`);
  `tolerance` is `spindle.kpi.Tolerance` with `percent` and `absolute`, both optional, the wider
  band applies (`:562-576`); the epic's "decision id" is `authorized_by`
  (`ratchet.reference.LastChange.authorized_by`, `reference.yaml:99`).
- D2 (default A): A, the domain declares the shapes and the closed vocabularies (lane, job, kind,
  direction); each figure, with its value, is an entry of `kpi/baseline.json`. B: the domain also
  lists every figure id as a variant of an enum `spindle.kpi.KpiId`, so the specification names
  each figure, and every lane story regenerates the schema and the types.
- D3: the job is the enum `spindle.kpi.Job`: `gate`, `macos`, `docs`, `postgres`, `release`. Only
  `gate`, `macos` and `docs` are required checks on `main` (inventory § 1.6); `postgres` and
  `release` are named in their lane stories.
- D4: values and tolerances are `Integer`: times in milliseconds, sizes in bytes, the rest counts.
  No `Decimal` is used by any spindle domain today, and an integer compares exactly.
- D5: a sampled figure carries `spread` (`spindle.kpi.Spread`: `runs`, `median`, `min`, `max`, the
  first and last run id). Its band is `percent` = the smallest whole percent at which each of those
  runs lies within both edges: `ceil(100 * max(max - median, median - min) / median)`; its value is
  the median. Epic D2: "set from the spread of the last 20 `main` runs, recorded beside the figure".
- D6 (default A): A, a variable `KPI_ROOTS` (`--root spindle.kpi.KpiBaseline --root
  spindle.kpi.KpiMeasurements`) generates Rust types into a new crate `crates/spindle-kpi-api`,
  excluded from the workspace as `spindle-observe-api` is (`Cargo.toml:4`), with its own lines in
  `generate:observe` (`Taskfile.yml:341-346`) and `check:the_generated_types_have_no_drift`
  (`:354-360`) and no TypeScript projection. B: the two roots join `OBSERVE_ROOTS` (`:7`) and land in
  `spindle-observe-api` and `ui/src/api/generated`.
- D7: `unit` stays a `String` newtype (D1); `spindle.observe.MetricUnit` (`ess/domains/observe.yaml:573-580`)
  is not reused, because it has no `count`, `allocations`, `calls` or `packages`.
- D8: invariants: `percent >= 0`, `absolute >= 0`, a spread has `runs >= 1` and `min <= median <=
  max`. Where ESS 0.99.2 cannot state one, it is an `UNMAPPED:` comment in `kpi.yaml` and the check
  of `story:kpi-ratchet-check` refuses it instead.
- D9: `docs/design/spindle.md:193` ("latency and throughput budgets | no | overlay") gets one line:
  `spindle.kpi` declares figures of spindle itself (its build, tests, CI, artefacts and fixed
  workloads), not budgets of an application, which stay with the overlay (epic, "Not in this
  epic").

## Acceptance

`spindle.kpi` validates and its generated types have no drift; `kpi/baseline.json` and the kpi fixtures validate against it, and the invalid fixtures are refused.

- `ess specify validate --path ess` and `--strict-requires` (`Taskfile.yml:23,351`) exit 0 with
  `spindle.kpi` listed; `task check:conformance` passes with `conformance.toml` unchanged (the
  domain has no command).
- `task check:the_generated_types_have_no_drift` passes; `ess/generated/jsonschema` holds the
  `spindle.kpi.*` schemas and `crates/spindle-kpi-api/types.rs` defines `KpiBaseline`,
  `KpiMeasurements`, `Kpi`, `Tolerance`, `Spread`, `Direction`, `MeasurementKind`, `Lane` and `Job`;
  `cargo check --manifest-path crates/spindle-kpi-api/Cargo.toml` passes.
- `task check:every_fixture_answer_validates_against_its_schema` validates `kpi/baseline.json`
  and each fixture in `ess/fixtures/kpi/` (one figure of each lane and each kind, one measurements
  file) against `spindle.kpi.KpiBaseline` or `spindle.kpi.KpiMeasurements`.
- A task `check:the_kpi_fixtures_refuse_what_they_must` fails when one of
  `ess/fixtures/kpi/invalid/*.json` validates: a negative `percent`, a negative `absolute`, an
  unknown lane, an unknown job, a `better` other than `lower` or `higher`, a value that is not an
  integer; each case under 1 s, all run by `task check`.
- `docs/design/spindle.md` holds the line of D9.
- No test added here runs longer than 60 s; the test step of `task check` stays within 120 s.

## Scope

Lines read at 0ee48e922. Every line is **cited** or **inferred**.

- `ess/domains/kpi.yaml` (new), modelled on `ess/domains/environment.yaml` and `console.yaml` — cited
- `ess/system.yaml` `domains:`, `ess/ess-inputs.yaml` `specification:` — cited
- `Taskfile.yml`: `KPI_ROOTS` beside `OBSERVE_ROOTS` `:7`; `generate:observe` `:341-346`;
  `check:the_generated_types_have_no_drift` `:354-360`; the fixture check `:362-383` gets
  import-document and validate-bundle lines for the two kpi roots; the new refusal task joins
  `check` `:11-41` — cited
- Rewritten by `generate:observe`: `ess/generated/jsonschema/`, `crates/spindle-kpi-api/` (new:
  `Cargo.toml`, `types.rs`, `source.schema.json`, `types-report.json`, `.ess-output/`) — inferred
  from `crates/spindle-observe-api`
- `Cargo.toml:4` `exclude` gains `crates/spindle-kpi-api` — cited
- `kpi/baseline.json` (new), `ess/fixtures/kpi/` and `ess/fixtures/kpi/invalid/` (new) — cited
- `docs/design/spindle.md:193` — cited; `CHANGELOG.md` `### Added` — inferred
- Not touched: `crates/spindle-observe-api`, `ui/src/api/generated` (D6 A) — inferred
- Would collide with: anything that regenerates `ess/generated/jsonschema` or edits the fixture
  check of `Taskfile.yml`; regenerate, never resolve generated files by hand — cited

