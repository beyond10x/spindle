---
format: aep.planning-md/3
id: story:probes-answer-without-a-caller
kind: story
status: draft
title: The liveness and readiness routes answer a probe that carries no caller
relations:
- serves: vision:spindle
revision: 2
---
# The liveness and readiness routes answer a probe that carries no caller

## Outcome

With `--trusted-caller-header` and `--trusted-caller-secret`, `GET /__spindle/live` and
`GET /__spindle/ready` answer a request that carries neither the header nor the secret, as they do
under `--caller-token`, and answer nothing beyond their status and the readiness body. The same
holds for `/livez` and `/readyz`, the paths cloudspec's generated Kubernetes manifests probe, served
as aliases of the two. A Kubernetes `httpGet` probe then works behind the trusted proxy. Seen on
0.26.0: both answered 403 without the secret, so the probes fell back to `tcpSocket`. The first
step checks the current release.

## Why

Requested by a model author rendering a Kubernetes deployment of one component.
