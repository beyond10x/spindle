---
title: The specification
sidebar_position: 1
description: What Spindle reads, how it compiles it, and what the kernel executes from it.
lede: A specification is a directory of ESS documents, compiled by ESS's own compiler into the program Spindle runs.
source: crates/spindle-spec/src/lib.rs, crates/spindle-spec/tests/spindle-spec/load.rs, crates/spindle-ingress/src/console.rs, crates/spindle-cli/tests/spindle-cli/served_operations.rs, crates/spindle-kernel/src/lib.rs, crates/spindle-kernel/src/supported.rs, crates/spindle-cli/src/conform.rs, crates/spindle-cli/tests/spindle-cli/conform.rs, docs/design/spindle.md §3a
---

The directory of [ESS](https://beyond10x.github.io/ess/)
([GitHub](https://github.com/beyond10x/ess)) source documents has a `system.yaml` at its root.
It states **semantics** only: entities and their lifecycles, commands and their outcomes, guards,
events, views, components and the bindings between them. It does not name a database, a protocol
or a queue.

## Loading

`spindle-spec` reads the files the directory's `ess-inputs.yaml` lists, in that order. Without
one, it reads every `.yaml` and `.yml` file under the directory in path order. A manifest `ess`
refuses is refused here too:

- a format other than `ess-inputs/1` or `ess-inputs/2`
- an entry that is absolute, climbs out with `..` or repeats another
- an entry that passes through a symlink

It parses the files together, so a type declared in one file may be used in another. It
assembles and compiles them with `ess-compiler` into the resolved IR that `ess specify compile`
also produces: every reference checked, every guard a typed ESS predicate.

Spindle does not re-implement ESS parsing or validation. A document `ess specify validate` refuses
is refused by `b10x-spindle check` too, with the compiler's own diagnostics. The ESS crates are
pinned to a released tag in the workspace `Cargo.toml`.

## Executing

`spindle-kernel` executes one command against the compiled model:

1. It reads the instance the command addresses from a store.
2. It selects the outcome in the order of ESS's precedence plan: input refusals, whether the
   instance exists, what it holds, causes outside the model (`external:`), then the default.
3. It applies the outcome's effect (`creates:`, `moves:`, `updates:`, `deletes:`); an `updates:`
   whose `sets:` writes the subject's identity re-keys the row (ess/23): it comes to rest under the
   identity written, every other field carried over, and the old identity names nothing. Then its
   secondary effects (`affects:`): each entry moves, updates or removes the rows of its entity its
   filter selects in the store as it was before the outcome, the subject excepted, in the order
   written. An entry over an input list (`each:`) acts on the row each element names instead, in
   list order: it updates a held row or creates one in the entity's `initial` state, and moves or
   removes only a held row. It checks every written value against its declared type and every row left in place
   against its entity's invariants, and commits every row in one write, or none.
4. It returns the events the outcome emits, or the error it declares.

An `Optional` event field whose source holds nothing is left out of the event, unless the field
declares `presence: null_when_absent`, which carries it as `null`. A stored field a row holds as
`null`, such as one a scenario's `establish` step wrote as `null`, is copied as `null`, so
`{subject: <field>}` carries `null` there, as ESS's interpreter carries it. A guard, a filter or an
invariant reads a held `null` as absent.

A guard that evaluates to *unknown* refuses the command. It does not take a branch by default.

An `external:` refusal declared `before_row: true` is asked among the input refusals, in the
order written, before step 1 reads the instance. When its cause holds, the command answers that
refusal and reads no row, whether the instance exists or not. When it does not, the command goes
on as above.

A `when_related: {via: input.<list>, exists: false}` guard over a `List` of references reads the
row each element names. It holds where any element names no row, and an empty list names none.
`{missing: input.<list>}` in the branch's error or events is the first such element, in list
order, as ESS's interpreter answers it.

A `when_related:` guard over a row set, `{entity, where: [...], count: {gte: 1}}` or `exists:` or
`forall:`, reads every stored row of the entity, as ESS's interpreter does. Its `where:` and its
`forall:` may walk the rows of another entity, `exists: {in: {entity: <E>}, as: r, that: ...}`:
every stored row of `<E>` is read with the candidates, and a write to `<E>` between that read and
the commit refuses the command as a conflict, as a write to the guard's own entity does.

A comparison with an `Optional` field a row does not hold, such as `box_id == input.id` on an
item in no box, is *unknown* for that row. It does not evaluate to false.

The row may or may not be in the set, so a count it could change refuses the command as
undecidable. The message gives the filter, the entity and the absent field, and no stored row. To
leave such a row out of the set, write `defined(<field>)` beside the comparison:
`where: [defined(box_id), box_id == input.id]`.

A value `{related: {entity, where: <predicate>, field}}` in `sets:` or an event payload reads
`field` of the one row of the entity that the predicate selects, such as
`where: email == input.email`. The predicate is read like a row-set guard's, over the store as it
was before the outcome, so a row the outcome itself creates is not a candidate. The identity field
reads the row's identity, and an `Optional` field the row does not hold is left out.

Where no row is selected, or more than one, the field has no value. The command is refused with
`no_value` and nothing is written. An `Optional` field does not turn that into an absent value. A
row the predicate leaves *unknown* refuses the command as undecidable. Guard the outcome with a
row-set guard to answer these cases yourself, as ESS's interpreter expects. A predicate that
reads `payload.`, a predicate that walks the rows of an entity, and this value in an error's
fields stay refused. The predicate is read only for the branch that reads the value, once that
branch is selected: a refusal reads no row for it.

A value, a `when_related:` guard or a row set over an entity another component owns is read from
the owner's store where both components run in one process: `run` reading stdin, a served `run`,
and `admit` without `--component`. It answers what ESS's interpreter answers, which holds every
entity in one store. Where the owner runs in another process (`play --component`, and
`admit --component`, which checks that run), the command reads only the store of the component
that runs it: such a guard refuses the whole command, and such a value refuses its outcome, as
unsupported, naming the entity, its owner and the running component, and `admit` lists it as not
served. A write of another component's entity, by an `affects:` entry, a subject or `instances:`,
is refused the same way in every run: the kernel writes only the store of the component that
runs the command.

A `creates:` outcome whose identity is neither an input nor a payload source (`generated: true`,
or no source) leaves the identity to the runtime, which mints it with the `identity.mint`
capability ([capabilities](/docs/concepts/capabilities)).

A `Uuid` identity, or a `Uuid` newtype without invariants, is minted as a UUIDv4. A bare
`String` identity is minted as a UUIDv4's text. A `String` newtype identity whose prefix and
alphabet admit a UUID's text, and whose invariants bound only its length, is minted as its prefix
and a UUIDv4's text. An `Integer` identity, or an `Integer` newtype without invariants, is minted
as an integer drawn from a UUIDv4's low 53 bits; one an instance already holds is drawn again, at
most one draw more than the entity's instances, as ESS's interpreter draws again. Any other
identity type is refused: a `Bytes` or `Timestamp` identity would repeat, and a `Boolean` or
`List` cannot hold distinct identities.

The kernel runs the constructs Spindle's own specification and the rally example use. Any other
construct is refused as unsupported before anything is written, with the construct in the
message.

- A construct that decides which outcome a request selects, a condition or an outcome's shape,
  refuses the whole command before it reads anything.
- A construct only the selected outcome reads refuses that outcome alone, such as a generated
  value of a type the runtime does not mint, or a compensating refusal (`compensates: true`). A
  request that selects the outcome is refused with the outcome in the message, and every other
  outcome of the command runs.

`admit` and `run` print each such outcome on stderr. A command none of whose outcomes runs is
printed once instead, as not served.

## Views

A view is answered from the store of the component that owns its source: one row by identity, or a
list over every instance of the entity, ranked by `order_by: [<field> asc|desc]`.

A field read through a reference, `field: {related: {via: resource_id, field: name}}`, answers what
the row the reference names holds now: a stored field, its identity or its `state`. The row may
belong to another component. Each row a list names is loaded once by its identity, however many
rows name it. The field is left out where the reference is empty or names no row, a removed one
included, as ESS's interpreter answers it.

A filter may read a field of the row a reference names, `person_id.state == Active`, from any
component. That row is loaded the same way, once per read by its identity, and the referenced
entity is not scanned. A row whose reference is empty or names no row is left out where the
filter is unknown only for that reason, as ESS's interpreter leaves it out.

A view whose source, or the row a reference names, belongs to a component that runs in another
process is refused by name before any row is read, whatever the stores hold:

```text
unsupported: view <view> reads <entity>, owned by component <component>, which runs in another process
```

That is the case on `run --component` and `play --component`, which run one component. Its route
answers `501` with that text. `run --component` and `admit --component` print one `not served` line for each
such view, and `run --front` prints the same lines, lists the view as not served in
`GET /api/served`, and passes the component's `501` on. Where every component runs in one process
(`run` reading stdin, a served `run`, `admit` without `--component`), each view is read from each
entity's owner's store as above.

A filter is read where each leaf does one of these:

- compares a field with a literal of its type: `archived == false`, `priority >= 3`. The ordered
  operators apply only where ESS orders the type. A timestamp also compares against `now`, or
  `now - 5m`, read on the host's clock.
- lists a field `in:` or `none_of:` literals
- compares a field with a parameter or another field: `person_id == param.viewer`,
  `person_id.name == holder`. The ordered operators apply where ESS orders both fields and they
  are of one kind: `started_at > person_id.joined_at`.
- asks `defined`
- tests a text field with `contains`, `starts_with` or `ends_with` against a text parameter or
  literal: `address: {contains: {param: text}}`. The match is byte for byte and case-sensitive,
  and the empty text matches every row. An optional parameter the read leaves out holds no row.
- compares a parameter with a literal of its type: `param.label == ""`,
  `param.assigned == false`, `param.direction == all`. The count of a list parameter is such a
  parameter: `param.kinds.count == 0`.
- tests a text field, a text parameter or an element of a list parameter with
  `equals_ignore_case` or `in_ignore_case` against text literals, alone or under `trimmed`:
  `param.open: {in_ignore_case: ["on", "true"]}`. The fold is ASCII only, and `trimmed` trims
  only the tested text.

A field here is a field of the row, or of the row a reference names. Inside `exists` or `forall`
over a list field, a member of the element is a field too: `g.id == param.group`,
`defined(g.name)`.

The leaves are combined by `any`, `all` and `not`, or quantified by `exists` or `forall` over a
list parameter, a list field or a map field of the row. Inside such a quantifier, a list member of
the element may be quantified over in turn: `exists g in slots: (exists w in g.words: w == "x")`.
A map's values are walked in key order, each of the map's value type: a timestamp is ordered by
the instant it names, not by its text. Each filter is evaluated as ESS evaluates it. A filter ESS
leaves unknown for a row, such as a comparison with an optional field the row does not hold,
refuses the read as ESS's interpreter does. To leave out a row that holds no value in an optional
field, write the filter `{all: [defined(<field>), <comparison>]}`, in either order, or add
`defined(<field>)` to a filter's top-level `all:`.

A view with aggregate fields, `open_sessions: {aggregate: {count: {}}}` or `sum` or `avg`, answers
the rows ESS's interpreter answers. The filter keeps the instances first. They are then grouped by
the `group_by` fields, one row per group in the order of the group keys. A view without `group_by`
answers one row, also over no instance. A measure's own `where:` counts only the instances it
keeps, and is read where it is a filter that is read.

A count and a sum over no instance are `0`, an average over none is `null`, as is an optional group
key a group holds no value for. Integers are answered as integers. An aggregate view has no row by
identity, and an aggregation beside a field read through a reference is refused.

A computed field, `score_change: {type: Integer, expr: "score - coalesce(previous_score, score)"}`,
answers what ESS's evaluator computes over the row's own fields, beside any field read through a
reference. An absent optional operand, or a zero divisor outside
`coalesce`, answers `null`. An `Integer` is answered as an integer, a `Decimal` as a decimal string,
as ESS's published schema types it.
A value ESS determines none of, such as an `Integer` past 64 bits, refuses the read.

A paged view, `paging: {page: page, size: size, total: true}`, reads its page and its size from
the query string under those parameters' names, as integers. A read that sends neither answers
every row. A read that sends both answers `size` rows in `order_by` order, rows tied on every key
in identity order, after the first `(page - first_page) * size`. With `total: true` the answer is
`{"rows": [...], "total": n}`, `n` the rows the filter keeps before the page is cut; without it,
`total` is left out. A page without its size, a size without its page, a negative value, a page
below `first_page` and an offset too large to count are refused with `400`. There is no default
size and no maximum.

A default row for an absent identity and any other filter are refused as unsupported, with the
construct in the message.

`run` prints each view and command it does not serve at startup, as
``not served: view `<name>` at GET <path>: <reason>``. `admit` prints the same line for each view
without serving. A served `run` also answers `GET /api/served`: one row per command and view it
routes, with `served` and, for one it does not serve, the same `reason`
(`spindle.observe.ServedOperations`).

## Scenarios

`b10x-spindle run <spec> --environment <env> --scenario <file>` replays an authored
`ess-scenario` document. ESS's own reader reads the document and checks it against the model.
ESS's conformance runner runs its steps against every component of the system in one process, on
empty in-memory stores whatever `store.durable` is bound to. It compares what happened with what
each step expects: the outcome, the error, the events, an identity captured as `$instance` for a
later step, and each view assertion.

A specification that declares no component replays as one implied component that owns every
domain, accepts every command and publishes every event, as `run` without `--scenario` executes it.
Admission then requires what that component needs, so an environment that lacks a capability
refuses the replay with exit 3 and prints what `run` prints: the capabilities it lacks, naming no
component. A specification that declares components replays unchanged, and a
command no component accepts diverges with `no component accepts <command>`.

Spindle prints what the document arranges, each timeline act and each assertion that holds. Each
act's line ends with what its command answered: `outcome <name>`, with `error <name>` where the
outcome carries a declared error, `undeclared` or `not granted`. An act that states no `outcome:`
compiles to no outcome check, so it holds when its command is refused, as ESS's runner passes it.
At the first step that does not hold, it prints what was expected and what was observed and exits 1.

That step is found by replaying ever shorter prefixes of the document from an empty system, halving each time.
The replay it prints ran no step after it. A document ESS refuses, such as one with an unknown
`type:` or one of more than 1000 steps, exits 1 before any step runs.

An entity the document arranges with `setup:`, an identity with its fields and a lifecycle state,
is checked by ESS. It is written as it rests into the store of the component that owns it, as
ESS's interpreter establishes it: no command runs, no event is published, and the acts after it
read it.

A replay forces no external cause, sends no command as an actor and reads no view with
parameters. A step that needs one is reported as unsupported, which also exits 1.

## Conformance

`b10x-spindle conform` runs the suite ESS synthesises from a specification, or one written for it,
against every component in one process. `task check` runs it on Spindle's own specification. It
lists every synthesis refusal with its code and holds the executed and skipped counts
([status](/docs/status)). Given a suite with `--suite`, it skips synthesis: ESS still checks
the authored scenarios the specification lists, and one line says the refusal report is left to
the synthesis that wrote the suite.
