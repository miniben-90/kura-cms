import { describe, expect, it } from "vitest";
import { plural } from "./text";

describe("plural", () => {
  it("is singular for exactly one", () => {
    expect(plural(1, "photo")).toBe("1 photo");
    expect(plural(0, "photo")).toBe("0 photos");
    expect(plural(3, "photo")).toBe("3 photos");
  });
  it("takes an irregular plural", () => expect(plural(2, "category", "categories")).toBe("2 categories"));
});
