---
format: aep.planning-md/3
id: story:kernel-single-backend-features-build
kind: story
status: draft
title: spindle-kernel builds with one storage backend feature alone
relations:
- serves: vision:spindle
revision: 1
---
## Outcome

`spindle-kernel` builds and its tests compile with only the `postgres` feature and with only the
`sqlite` feature, and the gate checks both.

## Why

Found by wave 39's U3 implementor: with one backend feature alone the library fails on
`FEED_PAGE` and an unused `EventStore` import, and test files fail too. No gate builds those
feature sets, so the breakage went unseen.

## Acceptance

- `cargo check -p spindle-kernel --no-default-features --features postgres --all-targets` and the
  same with `sqlite` exit 0.
- `task check` runs both and fails when either breaks.
