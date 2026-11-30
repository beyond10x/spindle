---
format: aep.planning-md/3
id: story:commands-as-fast-as-0-25
kind: story
status: archived
title: A served run answers a command mix as fast as 0.25 did
relations:
- serves: vision:spindle
- informed_by: story:kpi-runtime-figures
revision: 3
transitions:
- {from: "draft", to: "archived", at: "2026-11-30T06:20:58Z", actor: "human:operator", revision: 3}
---
# A served run answers a command mix as fast as 0.25 did

## Outcome

A consumer measured a served `run` on 0.43.0 answering a fixed mix of 40 commands in 684 ms where 0.25 answered the same mix in 517 ms, on the same specification (about 30 % slower). After this story a benchmark of such a mix, on a fixture of this repository with the same shape (commands with `affects:`, guarded `updates:`, views read between commands), runs in the test step and holds the time 0.25 takes, within a stated band, against a committed figure; the commit that made it slower is found by bisecting with that benchmark and named, and the cause is fixed or the departure is stated.

## Why

Reported by a consumer running spindle in production behind a proxy; it reads every request through a served `run`. A 30 % slowdown across 18 releases has no test that would have shown it: the runtime figures of `story:kpi-runtime-figures` count work exactly but hold no wall time and start at 0.44.0.

## Acceptance

- The benchmark fixture and command mix are committed; the benchmark runs under 60 s and inside the test step's 120 s.
- The bisect names the commit (or commits) between 0.25.0 and 0.43.0 with the time before and after each.
- The benchmark is red on 0.43.0 against the 0.25.0 figure and green after the fix, or the story states the departure and the new figure.

## Withdrawn

Withdrawn on 2026-11-30 at the reporter's request. The 30 % figure came from one probe run per binary, back to back, on a loaded shared machine without a build pool, measuring wall time of 40 sequential requests each started as a new process; the responses were not compared. The reporter's own gate shows no slowdown between 0.25.0 and 0.43.0, and a planning probe here found the two release binaries using the same server CPU within noise. Runtime cost is held from 0.44.0 by `story:kpi-runtime-figures`.
