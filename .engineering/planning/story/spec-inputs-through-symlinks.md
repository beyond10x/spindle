---
format: aep.planning-md/3
id: story:spec-inputs-through-symlinks
kind: story
status: draft
title: A specification whose files are symlinks inside its directory loads
relations:
- serves: vision:spindle
scope:
- confidence: cited
  path: AGENTS.md
- confidence: inferred
  path: CHANGELOG.md
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/main.rs
- confidence: inferred
  path: crates/spindle-cli/tests/spindle-cli/spec_symlinks.rs
- confidence: cited
  path: crates/spindle-spec/src/lib.rs
- confidence: cited
  path: crates/spindle-spec/tests/spindle-spec/adversary_manifest.rs
- confidence: inferred
  path: crates/spindle-spec/tests/spindle-spec/main.rs
- confidence: inferred
  path: crates/spindle-spec/tests/spindle-spec/symlinks.rs
- confidence: cited
  path: website/docs/concepts/specification.md
revision: 13
---
# A specification whose files are symlinks inside its directory loads

## Outcome

`b10x-spindle run`, `check` and every other command that loads a specification load one whose
`ess-inputs.yaml`, `system.yaml` and domain files are symlinks, or chains of them, that resolve to
regular files inside the specification directory, as a Kubernetes ConfigMap volume mounts them
(`system.yaml -> ..data/system.yaml`, `..data -> ..2026_11_29_…`). A symlink that resolves outside
the directory stays refused, as does one that resolves nowhere. Without a manifest the walk follows
the same rule instead of skipping a symlinked `.yaml` file, and loads each file once under its
visible name. Lines are read at 8e674418b (`wave/49`).

## Why

The refusal is spindle's own, in `spindle-spec`, which mirrors the ESS CLI. With a manifest,
`listed` (`crates/spindle-spec/src/lib.rs:285-372`) refuses a symlinked root (`:339-344`) and every
entry with a symlink segment (`:354-355`, "lists {relative}, which passes a symlink", the line the
report quotes). Without one, `walk` (`:387-413`) reads `entry.file_type()`, which does not follow a
link (`:398-401`): a symlinked `.yaml` file is neither a directory nor a file there and is skipped
without a word (`:402-410`). In a ConfigMap mount the walk today reads the files through the
timestamped directory, a real one, under names such as `..2026_11_29_…/system.yaml`. The manifest
itself is read through any link (`discover`, `:263-265`: `is_file` follows), even one leading out
of the directory.

ESS 0.99.2, the pinned tag, refuses the same: `ess-cli/src/input_discovery.rs:274-280` (a symlinked
manifest), `:388-396` (a symlinked root), `:406-419` (an entry with a symlink segment). The
adversary cases `crates/spindle-spec/tests/spindle-spec/adversary_manifest.rs:52-67` and `:101-121`
assert the refusal of links that resolve outside the root.

Since cloudspec f2d90bcf its generated manifests mount each file by `subPath`, as a plain file
(`docs/layers/runtimes.md` § "ESS systems on Kubernetes"); a ConfigMap, Secret or projected volume
mounted whole, as a consumer writes it by hand, still mounts each file as a link into `..data/`.
Reported on 0.26.0; the refusal still holds at 8e674418b. Requested by a consumer running spindle
on Kubernetes from a ConfigMap.

## Decisions

- D1: departing from ESS. The repository rule "A document `ess specify validate` refuses must be
  refused here too" (`AGENTS.md:61`) covers this refusal. A: spindle loads a link that resolves
  inside the directory though `ess specify validate` refuses it; the rule gains one named exception
  for this case, and `website/docs/concepts/specification.md:16-24` says so. B: spindle stays as
  it is; an ESS story asks the ESS loader to accept such links first, and spindle follows at the
  next pin. C: links are followed only behind a flag. **A taken as the default**; it loosens a
  repository rule, so the operator confirms it before implementation starts. With B the consumer
  mounts by `subPath`, as cloudspec's own manifests now do.
- D2: the rule. An entry the manifest lists, or a file the walk finds, loads when its real path
  (every link of every segment resolved, as `realpath` does) lies under the real path of the root
  and is a regular file. A chain of any length counts by where it ends; a hop outside that leads
  back inside counts as inside. A link that ends outside is refused, "lists {relative}, a symlink
  that resolves outside the specification directory"; one that ends nowhere, "lists {relative},
  which does not exist"; a loop the system cannot resolve, "lists {relative}, a symlink that does
  not resolve". The walk's refusals name the path relative to the root the same way.
- D3: the manifest. An `ess-inputs.yaml` that is a link loads under D2's rule; one that resolves
  outside the directory is refused (today it is read, `lib.rs:263-265`): a new refusal, as ESS
  refuses every symlinked manifest.
- D4: the root. A: unchanged in both forms: a symlinked root is refused with a manifest
  (`lib.rs:339-344`, as ESS does) and followed without one, as today. B: follow it in both. **A
  taken**: a volume's mount point is a real directory, and the root's handling is not what was
  reported. D2's "inside" is measured against the root's real path in both forms.
- D5: the walk. A: it follows a link to a file or a directory under D2's rule and refuses one that
  resolves outside or nowhere (exit 1, naming the path). B: it skips such a link silently, as
  today. C: it skips it with a warning. **A taken**: one rule for both forms. ESS 0.99.2's own walk without a manifest
  follows links to files and directories, each real directory once, with no containment check
  (`ess-cli/src/input_discovery.rs:491-512`), so spindle's silent skip already differs from ESS;
  A follows as ESS does and adds D2's containment, so a walked link out of the directory,
  which ESS reads, is refused here: in this one case spindle refuses more than ESS. Each real file
  loads once: paths that resolve to one real file are one file, named by the path of fewest segments,
  then the first in byte order, so a ConfigMap's `system.yaml`, `..data/system.yaml` and
  `..2026_11_29_…/system.yaml` load once as `system.yaml`. Each real directory is walked once, so a
  link to an ancestor ends the descent.
- D6: the tests that assert the refusal. `an_entry_through_a_symlink_is_refused`
  (`adversary_manifest.rs:52-67`) and `a_scenario_entry_through_a_symlink_is_refused` (`:101-121`)
  link outside the root; they stay as they are and guard D2. No case at 8e674418b asserts the
  refusal of a link that resolves inside (`grep symlink crates/spindle-spec/tests` finds only these
  two), so none changes. The module comment (`:1-5`) gains that ESS refuses inside links too and
  spindle does not.
- D7: documents: the doc comments of `MANIFEST` (`lib.rs:276-283`) and `contained` (`:374-376`);
  `website/docs/concepts/specification.md:16-24`; `AGENTS.md:23` (spindle-spec row) and `:61` (the
  rule, D1).

## Acceptance

Cases in a new module `crates/spindle-spec/tests/spindle-spec/symlinks.rs`, each on a temporary
directory under `CARGO_TARGET_TMPDIR` laid out as a ConfigMap volume: a real `..2026_11_29_00_00_00.000000001/`
holding the files, `..data -> ..2026_11_29_00_00_00.000000001`, and one link per visible name into
`..data/` (`ess-inputs.yaml`, `system.yaml`, `domains -> ..data/domains`).

- `a_configmap_layout_loads_through_its_links`: with the manifest listing `system.yaml` and
  `domains/table.yaml`, `spindle_spec::load` succeeds and its files are those two, by those names.
  Fails before: "lists system.yaml, which passes a symlink".
- `a_scenario_listed_through_a_link_inside_loads`: the manifest's `scenarios:` entry is a link into
  `..data/`; `load` returns it among the scenarios. Fails before.
- `the_walk_loads_each_file_once_by_its_visible_name`: the same layout without a manifest loads
  `system.yaml` and `domains/table.yaml`, each once, and no path under `..data/` or `..2026_…/`.
  Fails before: the files load as `..2026_…/system.yaml` and `..2026_…/domains/table.yaml`.
- `a_walked_link_that_resolves_outside_is_refused`: without a manifest, `extra.yaml -> ../outside.yaml`
  makes `load` fail naming `extra.yaml` and "outside the specification directory". Fails before:
  the link is skipped and the load succeeds.
- `a_manifest_link_that_resolves_outside_is_refused`: `ess-inputs.yaml -> ../elsewhere/ess-inputs.yaml`
  is refused. Fails before: it is read.
- `a_chain_that_ends_outside_is_refused`: `system.yaml -> ..data/system.yaml`, `..data -> ../outside`;
  the load fails naming `system.yaml`. Guard: refused before as passing a symlink.
- `a_dangling_link_is_refused_naming_it`: with and without a manifest, a link to a missing file is
  refused naming it. Fails before without a manifest: skipped.
- `a_directory_link_to_an_ancestor_ends`: without a manifest, `loop -> .` beside `system.yaml`: the
  load ends and reads `system.yaml` once. Guard: the link is not followed today.
- `a_symlinked_root_with_a_manifest_stays_refused`: guard of D4.
- Guard: `an_entry_through_a_symlink_is_refused` and `a_scenario_entry_through_a_symlink_is_refused`
  (`adversary_manifest.rs`) pass unchanged, and every other case of `crates/spindle-spec/tests`.
- `check_loads_a_configmap_layout` (`crates/spindle-cli/tests/spindle-cli/spec_symlinks.rs`, new):
  `b10x-spindle check` on rally's specification copied into the ConfigMap layout, with an
  `ess-inputs.yaml` listing its files, exits 0. Fails before: exits 1 naming the symlink.
- Each case is filesystem only, makes no network request and ends within 60 s; the crates' test
  steps stay within 120 s.

## Scope

Derived 2026-11-29 by one scoping pass at 8e674418b (`wave/49`) and ESS 0.99.2. Every line is
**cited** (read from the tree) or **inferred**.

- Primary surface: `crates/spindle-spec`, how a specification directory selects its files — cited
- `crates/spindle-spec/src/lib.rs`: `discover` `:251-272` (the manifest read `:263-265`), the
  `MANIFEST` comment `:276-283`, `listed` `:285-372` (root `:339-344`, entry segments `:345-367`,
  the refusal `:354-355`), `contained`'s comment `:374-376`, `walk` `:387-413`, `identity`
  `:416-424` (read) — cited
- `crates/spindle-spec/tests/spindle-spec/adversary_manifest.rs:1-5` (module comment), `:52-67`,
  `:101-121` (read, guards) — cited
- `crates/spindle-spec/tests/spindle-spec/symlinks.rs` (new) and its `mod` line in
  `crates/spindle-spec/tests/spindle-spec/main.rs` — inferred
- One case in a new module `crates/spindle-cli/tests/spindle-cli/spec_symlinks.rs` and its `mod`
  line in `crates/spindle-cli/tests/spindle-cli/main.rs` — inferred
- Documents: `website/docs/concepts/specification.md:16-24`, `AGENTS.md:23`, `:61` — cited;
  `CHANGELOG.md` — inferred
- Read, not changed: ESS 0.99.2 `ess-cli/src/input_discovery.rs:274-280`, `:388-396`, `:406-419`,
  `:491-512` — cited
- Not touched: the loaders' callers (`spindle_spec::load` from `run`, `check`, `conform` and the
  rest read through `discover`) — inferred

Collisions and merge order (wave 49):

- No other wave 49 story touches `crates/spindle-spec` (their recorded scopes) — cited.
- `website/docs/concepts/specification.md`: this story `:16-24` (Loading);
  `story:view-filter-on-optional-field` `:178-180`; `story:command-input-decimal-text` `:195`:
  separate hunks, any order.
- `AGENTS.md`: this story `:23`, `:61`; `story:probes-answer-without-a-caller` `:38`, `:287`;
  `story:run-reads-cloudspec-environment` `:40`: separate hunks. `CHANGELOG.md` `[Unreleased]`: one
  bullet per story. The spindle-cli test is a new module, its `mod` line beside
  `story:run-reads-cloudspec-environment`'s in `tests/spindle-cli/main.rs`: adjacent lines, a
  trivial rebase.
- Merge order of the three Kubernetes stories: `story:probes-answer-without-a-caller`, then this
  story, then `story:run-reads-cloudspec-environment`. D1 waits for the operator's confirmation;
  the rest does not depend on it.
