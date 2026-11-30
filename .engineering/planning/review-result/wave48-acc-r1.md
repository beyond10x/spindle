---
format: aep.planning-md/3
id: review-result:wave48-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 48
relations:
- reviews: story:run-component-answers-external-causes
- reviews: story:deploy-launches-any-model
- reviews: story:kpi-ratchet-check
revision: 1
---
needs-revision (acceptance critic, round 1, wave 48)

1. blocker, story:run-component-answers-external-causes (:153): "Unchanged and passing" lists run_component.rs, but a_served_flag_with_component_is_refused asserts --decisions and --answer-default conflict with --component (run_component.rs:1048-1049, :1100-1115); D2 removes them (cli.rs:1210-1211). Fix: list as changed (REFUSED_WITH_COMPONENT 29 -> 27 entries), acceptance line, add to Scope.
2. blocker, story:deploy-launches-any-model (:100-101, :104-105): samples read from GET /api/deployment, which carries no samples (crates/spindle-control/src/lib.rs:45). Samples: /api/stream (lib.rs:46) or /__spindle/metrics. Fix: name the endpoint.
3. warning, deploy (:98): deploy_runs_a_second_specification passes before the change. Fix: observe something differing between play and run (e.g. launched command line names run), or call it a guard; rally_still_deploys carries red-before.
4. warning, deploy (:67, :85): D1 help sentence and D4 observe.md:384 correction have no acceptance line. Fix: deploy --help contains "run <spec> --environment" and not "play <spec>"; observe.md no longer says a deployed component read MatchState.
5. warning, external causes (:150-152): unit test unnamed, feeds bindings itself, passes today (calls.rs:104-112). Fix: name it; two-component case: run --component of the component without the cause, the other's cause bound to a call with unset secret_env, must listen; call it a guard.
6. warning, external causes (:137): run_component_answers_from_flags_and_the_decisions_table holds three outcomes. Fix: three cases, one per source.
7. warning, story:kpi-ratchet-check (:146): headline joins two outcomes; "spindle-kpi record is the one way a measurement is written" has no case. Fix: split and add a check that no writer of target/kpi/measured exists outside spindle-kpi, or drop the clause.

Not recorded: kpi-ratchet-check citations at fca2e6444 (Taskfile check :11-44, AGENTS.md:46 -> :47).
