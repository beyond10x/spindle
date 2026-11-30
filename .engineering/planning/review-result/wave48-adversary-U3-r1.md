---
format: aep.planning-md/3
id: review-result:wave48-adversary-U3-r1
kind: review-result
status: active
title: Adversary, round 1, on wave 48 U3
relations:
- reviews: story:kpi-ratchet-check
revision: 1
---
U3 adversary round 1 (kpi-ratchet-check), cases at 4d43dddc0 on adv/w48-u3: NEEDS-CHANGE, 6 red, all introduced.
1. blocker rules.rs:181: a baseline file the compared revision holds and the change deletes reads as 'not held yet'; all rules off, exit 0. Case adversary::a_baseline_file_deleted_since_the_compared_revision_is_not_a_lane_not_yet_held.
2. warning rules.rs:401: flipping better in the catalogue makes a worse baseline better. Case adversary::a_flipped_direction_does_not_make_a_worse_baseline_better.
3. warning rules.rs:394: an authorized_by carried from the compared revision excuses further worsening. Case adversary::a_decision_of_the_compared_revision_does_not_authorize_a_further_worsening.
4. note lib.rs:192: worse_by overflows on i64::MIN (exit 101). Case adversary::a_value_at_the_edge_of_i64_is_judged_not_panicked_on.
5. warning writers.rs:71: an fs::write split over lines by rustfmt is missed. Case writers::a_writer_split_over_lines_by_rustfmt_is_found.
6. note writers.rs:101: cp -t / mv --target-directory= missed. Case writers::a_cp_or_mv_naming_its_target_directory_by_flag_is_found.
