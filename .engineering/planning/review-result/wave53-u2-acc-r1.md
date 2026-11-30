---
format: aep.planning-md/3
id: review-result:wave53-u2-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 53 U2
relations:
- reviews: story:kpi-sampled-band-holds-runner-spread
revision: 1
---
needs-revision

story:kpi-sampled-band-holds-runner-spread — For the two figures that get a fresh seed, the acceptance names no expected value and no rule to check against. "The page check and `ci.docs.wall_ms` show the percent their fresh seed wrote" holds for any percent in the catalogue, so it cannot fail; it should say each percent equals ceil(150 × max(max − median, median − min) / median) of the committed spread — <local path>

story:kpi-sampled-band-holds-runner-spread — The `check` case passes at 18336e24e too, so it shows no change. It sets `{ "percent": 40 }` on a stub tree itself, and the story leaves `rules.rs` and `band` unchanged (lib.rs:203-206: band(76299, 40) = 30520 today). It should hold 103033 against the committed `ess/kpi/test.json` and `kpi/baseline/test.json`: red before the change, green after — <local path>

story:kpi-sampled-band-holds-runner-spread — The D1 report line cannot be checked against its own expected numbers. It asks for median and lowest for the test sets 2680, 2723, 2749 and 2756 and says "At drafting the numbers are those of Why § 1". But Why § 1 gives three groups (2393-2680, 2721-2723, 2749-2756), and the line leaves the 2393-2679 and 2721 runs unplaced — <local path> against :40-44

story:kpi-sampled-band-holds-runner-spread — "The case runs under 1 s" does not say where the time is read. If the test asserts it with a timer, that is a wall-time test in the test step, which the budget forbids. The line should name the nextest timing (or the report) as the source — <local path>

story:kpi-sampled-band-holds-runner-spread — No acceptance line checks D6's promise. D6 says the pull request's own Gate attempts are reported beside the Gate band, and an attempt outside the new band is a finding. A line should have the report list each Gate attempt's `test.workspace.step_ms` against the edge 106819 — <local path>

What I read:
- 1 drafted story, read in full from the scratch body. It is not in the store yet: `aep plan artifact show story:...` reports no such file.
- `aep plan artifact show epic:kpi-ratchet`.
- In the tree at 18336e24e:
  - `kpi/baseline/*.json`, and the `ess/kpi/*.json` tolerances through the story's own `jq`;
  - `baseline.rs:200-275`, `lib.rs:190-212` and `rules.rs:235-303`;
  - rows 56-75 of `scripts/kpi-catalogue.adversary-test.sh`, `Taskfile.yml:585-596` and `AGENTS.md:40-46`;
  - a `git grep` for the four generated schemas.
- I reran `probe/backtest.sh` with N = 20 and factors 1 and 1.5: 4 of 79 fall outside the band, then 0 of 79, as the body states.
- I recomputed all seven new band percents from the committed spreads (40, 111, 35, 59, 258, 22, 59): every one matches.
- The other numbers the acceptance cites also check out:
  - the check case's edges: band 30520, 106819 passes, 106820 fails;
  - the `grep` for `kpi:reband\|150` prints nothing today.

What I could not establish:
- Which decision id "this change's decision" (D5) will be. The body makes it conditional on the wave approval, so the authorized_by line can only be checked once that approval exists.
- Out of my lane: the acceptance cannot show that the D1 investigation ran before any band changed, which is the ordering in the workspace rule "find the commit before any other work". That is for scope or process review.

```findings
- file: <local path>
  line: 246
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance names no expected value or rule for the two freshly seeded figures: 'show the percent their fresh seed wrote' holds for any percent in the catalogue, so it cannot fail; it should say each equals ceil(150 * max(max - median, median - min) / median) of its committed spread"
- file: <local path>
  line: 241
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the check case sets percent 40 on a stub tree and rules.rs and band stay unchanged, so it passes at 18336e24e as well and shows no transition; it should hold 103033 against the committed ess/kpi/test.json and kpi/baseline/test.json, red before and green after"
- file: <local path>
  line: 222
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the D1 report line asks for median and lowest per test set 2680, 2723, 2749, 2756 and says the numbers are those of Why § 1, but Why § 1 gives three groups (2393-2680, 2721-2723, 2749-2756), so no expected number exists to compare against and the 2393-2679 and 2721 runs are unplaced"
- file: <local path>
  line: 234
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "'The case runs under 1 s' does not say where the time is read; asserted in the test, it would be a wall-time test in the test step, which the budget forbids; it should name nextest's timing or the report as the source"
- file: <local path>
  line: 212
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "D6 promises that the pull request's Gate attempts are reported beside the rebanded Gate band and that one outside it is a finding, but no acceptance line checks it; the report should list each attempt's test.workspace.step_ms against the edge 106819"
```
