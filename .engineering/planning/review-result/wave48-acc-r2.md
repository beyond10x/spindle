---
format: aep.planning-md/3
id: review-result:wave48-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 48
relations:
- reviews: story:run-component-answers-external-causes
- reviews: story:deploy-launches-any-model
- reviews: story:kpi-ratchet-check
revision: 1
---
needs-revision, warnings only (acceptance critic, round 2, wave 48)

Round-1: 1,2,3,5,6 resolved; 4,7 partly.
1. deploy (:131-133): deploy_help_names_run matches clap-wrapped help; collapse whitespace, quote the fragment.
2. external causes (:158-161): play_component_still_refuses_external_causes passes before; label it a guard.
3. external causes (:175-176): run --help check has no named case and no fragment; name run_help_names_the_call_wait, give both fragments, collapse whitespace.
4. kpi-ratchet-check (:195-201): the scan fails read-only mentions (MEASURED default, kpi-measured upload path); scan for writers (>, tee, cp, mv, fs::write, File::create aimed at the path) or list accepted mentions with green cases.
5. kpi-ratchet-check (:155-156, :208-210): statement 1 says task check:kpi fails on each rule but cases run spindle-kpi check on temp dirs; reword to spindle-kpi check exits 1; add a case on the task check command list (removal first, check:kpi last).
