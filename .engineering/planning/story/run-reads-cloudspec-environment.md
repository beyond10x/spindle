---
format: aep.planning-md/3
id: story:run-reads-cloudspec-environment
kind: story
status: draft
title: run reads the environment a generated Kubernetes deployment sets
relations:
- serves: vision:spindle
- informed_by: story:probes-answer-without-a-caller
revision: 1
---
# run reads the environment a generated Kubernetes deployment sets

## Outcome

`b10x-spindle run` takes the `CLOUDSPEC_ESS_*` environment variables that cloudspec's generated
Kubernetes manifests set for an ESS system (cloudspec `docs/layers/runtimes.md`, section "ESS
systems on Kubernetes") as defaults of its flags, a flag on the command line winning, and serves
`/livez` and `/readyz` as those manifests probe them (see
`story:probes-answer-without-a-caller`). Each variable maps to one flag, named in the help and the
CLI reference; a variable spindle does not know is named in one stderr line, not refused.

## Why

Requested by a model author: cloudspec main f0b606e (#64) generates Kubernetes manifests for ESS
systems and passes the runtime its settings through these variables.
