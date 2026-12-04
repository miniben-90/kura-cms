import { describe, expect, it } from "vitest";
import { diffSettings } from "./settings";

describe("diffSettings", () => {
  it("only keeps what really changes", () => {
    const base = { "site.title": "A", "image.jpeg_quality": 85, "import.published_from_capture": false, "extension.libre": { a: [1, 2] } };
    expect(diffSettings(base, { "site.title": "A", "image.jpeg_quality": 90 })).toEqual({ "image.jpeg_quality": 90 });
    expect(diffSettings(base, { "import.published_from_capture": true })).toEqual({ "import.published_from_capture": true });
    expect(diffSettings(base, { "extension.libre": { a: [1, 2] } })).toEqual({}); // equal structured values
    expect(diffSettings(base, { "extension.libre": { a: [1, 3] } })).toEqual({ "extension.libre": { a: [1, 3] } });
    expect(diffSettings(base, {})).toEqual({});
  });
  it("a setting never saved yet is compared with its default value", () => {
    expect(diffSettings({ "import.visibility": "private" }, { "import.visibility": "private" })).toEqual({});
    expect(diffSettings({ "import.visibility": "private" }, { "import.visibility": "public" })).toEqual({ "import.visibility": "public" });
  });
});
