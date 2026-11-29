---
format: aep.planning-md/3
id: story:command-input-custody
kind: story
status: draft
title: A command input marked for custody goes to a write-only secret store
relations:
- serves: vision:spindle
revision: 1
---
# A command input marked for custody goes to a write-only secret store

## Outcome

A command's input field can be marked for custody (an ESS annotation, not yet defined). Spindle
writes its value to a `custody` capability the environment binds (a Kubernetes Secret, Vault, or a
file store for a local run) under (instance, name, version), never into an entity field, event,
view, log line or answer. Another component reads it only through a granted reference, such as the
`secret_env` route of an outbound HTTP call. Example: a component that stores named credentials
with `StoreSecret` and `RotateSecret`, each taking a `value`; today no field takes it and the value
is dropped.

## Why

Requested by a model author for credential-holding components. Needs the ESS annotation first.
