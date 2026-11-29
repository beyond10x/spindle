---
format: aep.planning-md/3
id: review-result:wave43-u2-des-r2
kind: review-result
status: active
title: Plan critic (design), round 2, on wave 43 U2
relations:
- reviews: story:qemu-pair-reply-acknowledged
revision: 1
---
Verdict: approve, no findings. Both round-1 blockers are fixed.

The race is closed: `call` reads to the server's end of stream before it sends its own, so its end
of stream carries a cumulative acknowledgement of the reply and the server's end of stream (the 21
bytes of the CI log); `SIOCOUTQ` reaching 0 on the caller means the server took it in, and a lost
end of stream is sent again within `LINGER` while the server still waits. No hang: the read keeps
the 30 s `EXCHANGE` timeout, the new wait is capped at `LINGER` and fits the pair deadline (50 s)
and the 60 s test bound. No other user of `call` breaks (`adversary.rs:491` fails at connect).

Notes passed on: D2 does not say whether a timeout while reading to the end of stream ends in an
error or OK, nor what a failed `SIOCOUTQ` call does during the wait.
