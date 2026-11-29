---
format: aep.planning-md/3
id: story:spec-inputs-through-symlinks
kind: story
status: draft
title: A specification whose files are symlinks inside its directory loads
relations:
- serves: vision:spindle
revision: 1
---
# A specification whose files are symlinks inside its directory loads

## Outcome

`b10x-spindle run` loads an ESS system whose `ess-inputs.yaml`, `system.yaml` and domain files are
symlinks that resolve inside the specification's directory, as a Kubernetes ConfigMap volume
mounts them (each file a symlink into a `..data` directory). A symlink that resolves outside the
directory stays refused. Seen on 0.26.0: "ess-inputs.yaml: lists system.yaml, which passes a
symlink". The first step finds whether the refusal is spindle's or the ESS loader's, and checks the
current release.

## Why

Requested by a model author running a component on Kubernetes from a ConfigMap.
