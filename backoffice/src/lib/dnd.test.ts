import { describe, expect, it } from "vitest";
import { edgeSpeed } from "./dnd";

describe("auto-scroll", () => {
  const top = 100;
  const bottom = 500;

  it("nothing until the pointer has stayed long enough in the edge zone", () => {
    expect(edgeSpeed(495, top, bottom, 0)).toBe(0);
    expect(edgeSpeed(495, top, bottom, 349)).toBe(0);
    expect(edgeSpeed(495, top, bottom, 350)).toBeGreaterThan(0);
  });

  it("nothing in the middle of the container, however long", () => {
    expect(edgeSpeed(300, top, bottom, 10_000)).toBe(0);
    expect(edgeSpeed(top + 41, top, bottom, 10_000)).toBe(0);
    expect(edgeSpeed(bottom - 41, top, bottom, 10_000)).toBe(0);
  });

  it("scrolls up or down, faster near the edge, with a cap", () => {
    expect(edgeSpeed(top + 5, top, bottom, 1000)).toBeLessThan(0);
    expect(edgeSpeed(bottom - 5, top, bottom, 1000)).toBeGreaterThan(0);
    expect(edgeSpeed(bottom - 30, top, bottom, 1000)).toBeLessThan(edgeSpeed(bottom - 3, top, bottom, 1000));
    expect(edgeSpeed(bottom + 500, top, bottom, 1000)).toBe(14);
    expect(edgeSpeed(top - 500, top, bottom, 1000)).toBe(-14);
  });
});
