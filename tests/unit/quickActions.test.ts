import { describe, expect, it } from "vitest";
import { availableActions } from "../../src/lib/quickActions";

const ids = (...args: Parameters<typeof availableActions>) => availableActions(...args).map((a) => a.id);

describe("availableActions", () => {
  it("offers what the access allows", () => {
    expect(ids("off", false)).toEqual([]);
    expect(ids("read", false)).toEqual(["summarize", "pending"]);
    expect(ids("ask", false)).toEqual(["summarize", "pending", "reply"]);
    expect(ids("auto", false)).toEqual(["summarize", "pending", "reply"]);
  });

  it("puts the actions about the selection first", () => {
    expect(ids("read", true)).toEqual(["explain", "translate", "improve", "summarize", "pending"]);
  });
});
