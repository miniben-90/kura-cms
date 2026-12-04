import { describe, expect, it } from "vitest";
import { isoToLocalInput, localInputToIso, publishLabel, textStatus } from "./status";

const NOW = Date.parse("2026-11-14T12:00:00Z");

describe("textStatus", () => {
  it("draft, scheduled, published", () => {
    expect(textStatus({ published: false, published_at: "2020-01-01T00:00:00Z" }, NOW)).toBe("draft");
    expect(textStatus({ published: true, published_at: "2026-12-01T00:00:00Z" }, NOW)).toBe("scheduled");
    expect(textStatus({ published: true, published_at: "2026-01-01T00:00:00Z" }, NOW)).toBe("published");
    expect(textStatus({ published: true, published_at: null }, NOW)).toBe("published");
    expect(textStatus({ published: true, published_at: "not a date" }, NOW)).toBe("published");
  });
});

describe("form dates", () => {
  it("empty or unreadable → null / empty string", () => {
    expect(localInputToIso("")).toBeNull();
    expect(localInputToIso("anything")).toBeNull();
    expect(isoToLocalInput(null)).toBe("");
    expect(isoToLocalInput("zzz")).toBe("");
  });
  it("round trip without loss (to the minute)", () => {
    const iso = localInputToIso("2026-03-04T09:30")!;
    expect(new Date(iso).getMinutes()).toBe(30);
    expect(isoToLocalInput(iso)).toBe("2026-03-04T09:30");
  });
});

describe("publishLabel", () => {
  it("offers the right action", () => {
    expect(publishLabel("draft", true)).toEqual({ label: "Publish", disabled: false });
    expect(publishLabel("published", true)).toEqual({ label: "Publish the changes", disabled: false });
    expect(publishLabel("published", false)).toEqual({ label: "Up to date", disabled: true });
    expect(publishLabel("scheduled", false)).toEqual({ label: "Scheduled", disabled: true });
  });
});
