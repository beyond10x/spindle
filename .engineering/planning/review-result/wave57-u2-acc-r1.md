---
format: aep.planning-md/3
id: review-result:wave57-u2-acc-r1
kind: review-result
status: active
title: Plan critic (acceptance), round 1, on wave 57 U2
relations:
- reviews: story:ci-downloads-retry-every-error
revision: 1
---
needs-revision

story:ci-downloads-retry-every-error — the acceptance requires the guard to report `scripts/firecracker-fetch.sh:98` (as one of the 19 lines, and again in `adversary_a_script_curl_without_retry_max_time`), but D2 counts `curl` as a call only at a line start or after `$(`, `|`, `&&`, `||` or `;`, and line 98 reads `if ! curl --fail ...`; the body therefore gives two answers to whether those cases can pass, and D2 needs `if`/`!`/keyword positions added (or the acceptance must drop line 98) — .engineering/planning/story/ci-downloads-retry-every-error.md:133 (D2 rule) against :192-193 and :199-200; tree `scripts/firecracker-fetch.sh:98`.

What I read: one ID, read in full from the brief's plan file (`aep plan artifact show` reports the story is not in the store yet, as the brief says). In the tree at 5e8eac381 I checked:
- `git grep -n curl` over the workflows and the scripts that are not tests: exactly 11 calls in `ci.yml`, 7 in `release.yml` and 1 in `firecracker-fetch.sh:98` (19 in all), plus five `$(curl` probes in `release-linux-binary.sh` that carry both `--max-time` and `--write-out`.
- `firecracker-fetch.sh` and `firecracker-fetch.test.sh`: the test reads `FIRECRACKER_FETCH`, so the new case can be run against the base script. No existing case makes curl fail, so the 31 s of retry waits adds to no existing case.
- `Taskfile.yml:24` and `:328-342`.
- `release.yml` triggers and runners (`:18-24`, matrix `:206-219`, the `if:` lines at `:858`, `:962` and `:1086`) and the `ci.yml` job names.

I also ran one curl test in the session scratch directory, no network: curl 8.22 on a `file://` source that does not exist. Plain `--retry 3` makes one attempt and exits 37. Adding `--retry-all-errors` makes it try again, and every attempt writes a `* Could not open file` line to the `--trace-ascii` file. That confirms the guess at body line 155 on this host's curl, not on the runners'.

What I could not establish:
- How curl 8.5 (ubuntu-24.04) and 8.7 (macOS) write the trace line for a failed `file://` open. Only the local curl 8.22 was tested.
- Whether "a copy of the tree" in the `test` mode copies the whole checkout including `target/`. The acceptance still bounds this, with each case ending within 60 s and each new check timed.
- Out of my lane (design): D2's "on its own line" match on `--retry 5` would also accept `--retry 50`.

```findings
[{"file": ".engineering/planning/story/ci-downloads-retry-every-error.md", "line": 133, "category": "acceptance", "severity": "warning", "verdict": "needs-revision", "origin": "introduced", "message": "the acceptance requires the guard to name scripts/firecracker-fetch.sh:98 (one of the 19 lines and adversary_a_script_curl_without_retry_max_time), but D2 counts curl as a call only at a line start or after $(, |, &&, || or ;, and :98 reads `if ! curl`, so the body gives two answers to whether those cases pass"}]
```
