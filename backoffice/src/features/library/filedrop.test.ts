import { describe, expect, it } from "vitest";
import { droppedFiles, hasFiles } from "./filedrop";

const file = (n: string) => new File(["x"], n);
const item = (f: File | null, dir = false) =>
  ({ kind: "file", getAsFile: () => f, webkitGetAsEntry: () => ({ isDirectory: dir }) }) as unknown as DataTransferItem;
const dt = (items: DataTransferItem[], files: File[] = []) => ({ items, files, types: ["Files"] }) as unknown as DataTransfer;

describe("droppedFiles", () => {
  it("keeps the files, discards and counts the folders", () => {
    const r = droppedFiles(dt([item(file("a.jpg")), item(file("Vacances"), true), item(file("b.png"))]));
    expect(r.files.map((f) => f.name)).toEqual(["a.jpg", "b.png"]);
    expect(r.folders).toBe(1);
  });
  it("ignores what is not a file (dragged text)", () => {
    const text = { kind: "string", getAsFile: () => null } as unknown as DataTransferItem;
    expect(droppedFiles(dt([text, item(file("a.jpg"))])).files).toHaveLength(1);
  });
  it("without `items`: falls back to `files`", () => {
    expect(droppedFiles({ files: [file("a"), file("b")] } as unknown as DataTransfer).files).toHaveLength(2);
  });
});

describe("hasFiles", () => {
  const ev = (types: string[] | null) => ({ dataTransfer: types ? { types } : null }) as unknown as DragEvent;
  it("recognizes a file drag, not text nor an image of the page", () => {
    expect(hasFiles(ev(["Files"]))).toBe(true);
    expect(hasFiles(ev(["text/plain", "Files"]))).toBe(true);
    expect(hasFiles(ev(["text/uri-list"]))).toBe(false);
    expect(hasFiles(ev(null))).toBe(false);
  });
});
