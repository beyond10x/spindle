---
format: aep.planning-md/3
id: review-result:wave49-acc-r2
kind: review-result
status: active
title: Plan critic (acceptance), round 2, on wave 49
relations:
- reviews: story:probes-answer-without-a-caller
- reviews: story:run-reads-cloudspec-environment
- reviews: story:value-source-through-a-stored-reference
- reviews: story:view-filter-on-optional-field
- reviews: story:command-input-decimal-text
revision: 1
---
needs-revision (acceptance critic, round 2, wave 49)
Round-1 findings resolved except decimal 3.
1. blocker, decimal (:194-198): response case fills a Decimal response from the input, but responses are minted (execute.rs:2484-2536) and Decimal is not mintable (mint.rs:396-400); would answer Unsupported. Fix: an ingress unit case on Written::response (answer.rs:1106-1108) / wire::fields with a hand-built Map holding a Decimal number, fails-before; drop the response: fixture claim.
2. blocker, decimal (:192-193, :207-208, scope :243-246): published payload and console cases read rent, but LockerRented has only locker_id (cabinet.yaml:117-120) and RentLocker publishes {locker_id} (:74-76). Fix: LockerRented gains rent: Decimal, RentLocker publishes rent: input.rent; scope both lines.
3. warning, decimal (:199-203): refusing branch names no when guard or payload; must leave existing TouchLocker callers on touched. Name the guard (e.g. rent < 0, case sends -12.50), payload shape as examples/rally/ess/domains/table.yaml:105-109.
4. warning, decimal (D7 :166-169, :217-221): status row has no fails-before case; add one like value-source's; fold the binding_shapes.rs:14-16 line in.
5. warning, view-filter (:98-104): guard hedge; decide from view.rs:943-979 and label plainly.
6. warning, view-filter (:67-84): D2 keeps text for nested/not/optional-param/now shapes but only any has a case; add a nested or not guard, or state any stands for all.
7. warning, value-source (:73-96): D1-D4 have no case (list ref refused, identity via, creates non-input fill, malformed ref). Add or mark untested.
8. warning, cloudspec (:185-192): first case bundles five outcomes incl. the dependency's /livez; split /livez out.
