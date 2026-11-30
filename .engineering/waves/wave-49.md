# Wave 49

**In progress.** Planned by the coordinator on 2026-11-29 for a consumer that runs spindle on
Kubernetes behind a generated deployment and calls it from an ESS-generated client. Each story is
one gap that consumer named, checked against the code at 8e674418b. The repository's rule orders a
wave for a waiting consumer by that consumer's gaps.

Integration branch `wave/49`, forked from `wave/48` after its approval (8e674418b). It merges
`wave/48` after that wave's close. Release 0.43.0 follows this wave.

## Selection

- `story:probes-answer-without-a-caller` (U1)
- `story:run-reads-cloudspec-environment` (U2), which depends on U1
- `story:value-source-through-a-stored-reference` (U3)
- `story:view-filter-on-optional-field` (U4)
- `story:command-input-decimal-text` (U5)

Left out: `story:spec-inputs-through-symlinks`, which waits for ESS to accept a linked
specification input (spindle refuses what `ess specify validate` refuses); and
`story:command-input-custody`, which waits for ESS to declare a write-only command input.

## Units

| unit | story | lands on |
|---|---|---|
| U1 | `story:probes-answer-without-a-caller` | `crates/spindle-ingress/src/{listener,observe,surface}.rs`, `crates/spindle-cli/src/cli.rs` (help), four probe test files, the release image check, `website/docs/concepts/{observe,capabilities}.md`, `status.rs`, `AGENTS.md:38`, `:287`, `CHANGELOG.md` |
| U2 | `story:run-reads-cloudspec-environment` | `crates/spindle-cli/src/{cli,main,serve}.rs`, a new `cloudspec.rs`, `crates/spindle-ingress/src/{surface,listener}.rs` (the secret header builder), `Taskfile.yml` (the test line), a new cli and a new ingress test module, `deployment-targets.md`, `status.rs`, `AGENTS.md:40`, `CHANGELOG.md` |
| U3 | `story:value-source-through-a-stored-reference` | `crates/spindle-kernel/src/{supported,values,execute}.rs`, a new kernel test module and fixture, `status.rs:278`, `CHANGELOG.md` |
| U4 | `story:view-filter-on-optional-field` | `crates/spindle-host/src/view.rs`, the `view-field-filters` fixture and its test, `specification.md:178-180`, `CHANGELOG.md` |
| U5 | `story:command-input-decimal-text` | `crates/spindle-kernel/src/{typed,execute}.rs`, `crates/spindle-ingress/src/{wire,answer,lib}.rs`, `crates/spindle-cli/src/{console,egress,cli}.rs`, the locker fixture, new kernel and ingress test modules, docs naming the egress format, `AGENTS.md:40`, `CHANGELOG.md` |

The five units run side by side; each story's Scope states its shared hunks. They merge in the
order probes, cloudspec, value source, view filter, decimal. The coordinator regenerates the
generated pages after each merge and resolves the one shared line (`AGENTS.md:40`) at the decimal
merge.
