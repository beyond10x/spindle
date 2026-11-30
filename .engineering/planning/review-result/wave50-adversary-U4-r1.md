---
format: aep.planning-md/3
id: review-result:wave50-adversary-U4-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 50 U4
relations:
- reviews: story:kpi-release-artefact-figures
revision: 1
---
U4 adversary round 1 (kpi-release-artefact-figures), cases at a61dad5a7 on adv/w50-u4: NEEDS-CHANGE, 4 red

unit: story:kpi-release-artefact-figures at 7d0c75209 (base 5a7e689e5); cases at a61dad5a7
verdict: NEEDS-CHANGE
cases: executed 519→525, red 4
origin: introduced 5 / pre-existing 0 / undecided 0
wrote-outside-worktree: 1 directory (scratch, listed in part 6)
needs-coordinator: none

1. diff --stat (5a7e689e5 is not the base for this; 7d0c75209..a61dad5a7):
   scripts/release-linux-binary.adversary-test.sh | 66 +++++  (test file only)

2. Cases added (scripts/release-linux-binary.adversary-test.sh, block "wave 50 U4 adversary, round 1").
   Each makes a copy of release.yml with one mutation and wants at least one kpi_* predicate to refuse it.
   Red output, these cases run alone (header, permissions.awk and the kpi definitions only), before the suite:
     FAIL: adversary_w50_u4_r1_image_ran_not_success: a copy of release.yml with 'image-ran-not-success' passes every kpi predicate
     FAIL: adversary_w50_u4_r1_describe_keeps_distance: a copy of release.yml with 'describe-keeps-distance' passes every kpi predicate
     FAIL: adversary_w50_u4_r1_kpi_job_continue_on_error: a copy of release.yml with 'kpi-job-continue-on-error' passes every kpi predicate
     FAIL: adversary_w50_u4_r1_check_step_continue_on_error: a copy of release.yml with 'check-step-continue-on-error' passes every kpi predicate
     release-linux-binary-adversary: 6 cases, 4 failed   (exit 1)
   Green: adversary_w50_u4_r1_against_release_before_at_distance (2 cases): runs the check step on tag 0.44.0, two
   commits past 0.43.0, and wants --against 0.43.0; it passes on release.yml and refuses the describe copy. It is the fix
   for F2, offered beside it.

3. Suite: `slot sh scripts/release-linux-binary.adversary-test.sh` -> "525 cases, 4 failed", the same 4 lines, exit 1
   (ran 68 s on the build node). Executed before: 525 - 6 added = 519.
   Probe: the whole suite run with RELEASE_WORKFLOW set to each mutant copy: none of the 519 earlier cases refuses any of the four copies; only the round-1 cases fail (the describe copy is caught by the distance case alone)

4. Findings
   F1 warning NEEDS-CHANGE introduced, mutant: .github/workflows/release.yml:631, case adversary_w50_u4_r1_image_ran_not_success.
      IMAGE_RAN is read by no case (kpi_records and kpi_against set it themselves). With `needs.image.result == 'skipped'`
      every tag run records and checks no image size and passes; kpi-measured has 7 figures, not 9. Reaches: any edit of
      that line. Fix: assert the env line, or run the record/check steps with IMAGE_RAN taken from the job's env.
   F2 warning NEEDS-CHANGE introduced, mutant: .github/workflows/release.yml:730 (fixture adversary-test.sh:2305),
      case adversary_w50_u4_r1_describe_keeps_distance. In the fixture, HEAD^ of 0.43.0 sits on tag 0.42.0, so dropping
      --abbrev=0 changes nothing. On a real tag run HEAD^ is main past the previous release, so describe answers
      0.43.0-<n>-g<hash>. git resolves that to HEAD^, so the check compares against main's tip, not the release before (D3).
      Fix: the distance case above.
   F3 warning NEEDS-CHANGE introduced, mutant: .github/workflows/release.yml:619-623, case
      adversary_w50_u4_r1_kpi_job_continue_on_error. `continue-on-error: true` on the kpi job makes needs.kpi.result
      'success' on a red check, so image-push, image-manifest, sign and publish run. The suite refuses this only for
      provenance (:1886-1906).
   F4 warning NEEDS-CHANGE introduced, mutant: .github/workflows/release.yml:726, case
      adversary_w50_u4_r1_check_step_continue_on_error. The same as F3, for the check step.
   F5 note CONFIRMED introduced, judgement: AGENTS.md:359. A D11 take-in pull request of its own changes
      kpi/baseline/artefact.json, so release.yml runs on it. That run measures main's merge commit, not the failed tag,
      and when main moved after the tag the kpi job is red on exact figures. "as in step 3" then forbids the merge the
      recovery needs. Follows from D11 as written. No case.

5. Attacked and not broken: publish/sign/image-push/image-manifest guards (needs, if-tail, || forms); kpi if, needs and
   permissions; D4 member extraction (whole-archive and .tar.gz mutants refused); size step and upload on every event;
   D5 upload order and condition; D8 guard (baseline-only and crate-path mutants refused); D10 paths; D11 env, input and
   event gating (run-based); dropping pipefail in the check step (refused); backfills of 0.42.0 and 0.43.0 (crate
   present, catalogue holds the 9 ids, CLI has --bytes-of/--from-file and job release-image; no baseline means
   "not held"); 0.41.0 and older have no crate and are skipped by the D8 guard. Not run: dash and mawk (neither is on
   this host); by reading, no bashism in the new sh code and no gawk-only awk.

6. Written outside the worktree: <local path>
   (r1-alone.sh, probe.sh, probe.log, commit-msg.txt; work/ and mutants/ deleted) and this file. The probe copies in
   <worktree>/.adv-r1-mutants were removed by probe.sh.

```findings
- file: .github/workflows/release.yml
  line: 631
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: no case reads IMAGE_RAN, so a value that is never true drops both image figures from every tag run unrefused
- file: .github/workflows/release.yml
  line: 730
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: the describe fixture puts HEAD^ on a tag, so removing --abbrev=0 (against becomes a describe name of HEAD^) passes
- file: .github/workflows/release.yml
  line: 619
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: continue-on-error on the kpi job reports success to needs.kpi.result on a red check and no case refuses it
- file: .github/workflows/release.yml
  line: 726
  category: mutant
  severity: warning
  verdict: NEEDS-CHANGE
  origin: introduced
  message: continue-on-error on the kpi check step lets publication run on a red check and no case refuses it
- file: AGENTS.md
  line: 359
  category: judgement
  severity: note
  verdict: CONFIRMED
  origin: introduced
  message: a D11 take-in pull request runs release.yml on main's tree, not the failed tag, so its kpi job is red whenever main moved, while "as in step 3" requires it green
```
