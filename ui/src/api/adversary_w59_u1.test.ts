// Adversary cases for story:trace-nouns-specified on the UI side: the request record with and
// without trace_id through requestLogShape, and traceShape refusing what the Trace schema refuses.
import { describe, expect, test } from "vitest";
import { conform } from "../lib/conform";
import { raw } from "../../dev/observe-fixtures";
import { requestLogShape, traceShape } from "./shapes";

const trace = () =>
  structuredClone(raw("traces/rally-open-match.json")) as Record<
    string,
    unknown
  >;
const spans = (value: Record<string, unknown>) =>
  value.spans as Record<string, unknown>[];

describe("adversary_w59_u1", () => {
  test("a request record reads with and without trace_id, and not with a null one", () => {
    const traced = structuredClone(raw("requests/traced.json")) as {
      requests: Record<string, unknown>[];
    };
    expect(conform(traced, requestLogShape)).toEqual([]);
    delete traced.requests[0]!.trace_id;
    expect(conform(traced, requestLogShape)).toEqual([]);
    traced.requests[0]!.trace_id = null;
    expect(conform(traced, requestLogShape)).toEqual([
      "$.requests[0].trace_id: not a string",
    ]);
  });

  test("traceShape refuses what the Trace schema refuses", () => {
    const cases: [string, (value: Record<string, unknown>) => void, string][] =
      [
        [
          "a span without result",
          (v) => delete spans(v)[1]!.result,
          "$.spans[1].result: missing",
        ],
        [
          "an undeclared key",
          (v) => (spans(v)[1]!.extra = 1),
          "$.spans[1].extra: not declared",
        ],
        [
          "a kind outside the vocabulary",
          (v) => (spans(v)[1]!.kind = "queue"),
          '$.spans[1].kind: "queue" is not one of binding, command, console, entity, event, external, view',
        ],
        [
          "an access other than read or append",
          (v) => (spans(v)[2]!.access = "write"),
          '$.spans[2].access: "write" is not one of append, read',
        ],
        [
          "another format",
          (v) => (v.format = "spindle-trace/2"),
          '$.format: "spindle-trace/2" is not one of spindle-trace/1',
        ],
        [
          "a start as text",
          (v) => (spans(v)[0]!.start_us = "0"),
          "$.spans[0].start_us: not a number",
        ],
      ];
    for (const [what, change, line] of cases) {
      const value = trace();
      change(value);
      expect(conform(value, traceShape), what).toEqual([line]);
    }
  });
});
