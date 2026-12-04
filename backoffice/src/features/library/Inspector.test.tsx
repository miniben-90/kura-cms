import { render, screen } from "@solidjs/testing-library";
import { QueryClient, QueryClientProvider } from "@tanstack/solid-query";
import { captureArtifact, expectNoDiagnostics } from "@solidjs/diagnostics";
import { createSignal, flush } from "solid-js";
import { describe, expect, it } from "vitest";
import type { Photo } from "@/api/client";
import { Inspector } from "./Inspector";
import { common } from "./inspectorParts";

const photo = (id: number, over: Partial<Photo> = {}): Photo =>
  ({
    id,
    title: `Photo ${id}`,
    slug: `photo-${id}`,
    caption: null,
    filename: `img-${id}.jpg`,
    visibility: "public",
    max_download: "none",
    license: "all",
    featured: false,
    favorite: false,
    width: 600,
    height: 400,
    filesize: 1000,
    captured_at: null,
    uploaded_at: "2024-01-01T00:00:00Z",
    urls: { small: "/s.jpg", medium: "/m.jpg" },
    ...over,
  }) as unknown as Photo;

const wrap = (ui: () => any) => render(() => <QueryClientProvider client={new QueryClient()}>{ui()}</QueryClientProvider>);

describe("Inspector — multiple selection", () => {
  it('every menu with a mixed value shows "Mixed values" (not only the last one)', () => {
    wrap(() => (
      <Inspector
        selected={[photo(1), photo(2, { visibility: "private", license: "y,y", max_download: "original" })]}
        total={2}
        viewLabel="Content"
        tree={[]}
      />
    ));
    for (const label of ["License", "Visibility", "Download"]) {
      const select = screen.getByLabelText(label) as HTMLSelectElement;
      expect(select.selectedOptions[0]?.textContent, label).toBe("Mixed values");
    }
  });

  it("identical values: they are shown", () => {
    wrap(() => (
      <Inspector
        selected={[photo(1, { visibility: "unlisted" }), photo(2, { visibility: "unlisted" })]}
        total={2}
        viewLabel="Content"
        tree={[]}
      />
    ));
    expect((screen.getByLabelText("Visibility") as HTMLSelectElement).value).toBe("unlisted");
    expect(screen.getByText("2 photos selected")).toBeInTheDocument();
  });

  it("no selection: summary of the view", () => {
    wrap(() => <Inspector selected={[]} total={42} viewLabel="Favorites" latestUpload="2024-05-11T10:00:00Z" tree={[]} />);
    expect(screen.getByText("42")).toBeInTheDocument();
    expect(screen.getByText("Favorites")).toBeInTheDocument();
    expect(screen.getByText("11 May 2024")).toBeInTheDocument();
  });
});

describe("Inspector — single photo", () => {
  // Behaviour only: jsdom does not reproduce the EFFECT_RELAY_TEAR of the old reset effect (seen in Chrome); the browser
  // sweep checks that part (docs/BACKOFFICE.md, "Solid diagnostics").
  it("another photo: its values replace the form, nothing typed is carried over", async () => {
    const [selected, setSelected] = createSignal([photo(1, { caption: "Première" })]);
    wrap(() => <Inspector selected={selected()} total={2} viewLabel="Content" tree={[]} />);
    flush();
    const title = () => (screen.getByLabelText("Title") as HTMLInputElement).value;
    expect(title()).toBe("Photo 1");
    // Something typed in the first photo's form is not carried to the next one.
    const input = screen.getByLabelText("Title") as HTMLInputElement;
    input.value = "Typed";
    input.dispatchEvent(new InputEvent("input", { bubbles: true }));
    flush();
    const { artifact } = await captureArtifact(() => {
      setSelected([photo(2, { caption: "Seconde" })]);
    });
    expect(title()).toBe("Photo 2");
    expect((screen.getByLabelText("Caption") as HTMLTextAreaElement).value).toBe("Seconde");
    expectNoDiagnostics(artifact);
  });
});

describe("helpers", () => {
  it("common: shared value or undefined", () => {
    expect(common([photo(1), photo(2)], (p) => p.visibility)).toBe("public");
    expect(common([photo(1), photo(2, { visibility: "private" })], (p) => p.visibility)).toBeUndefined();
    expect(common([], (p: Photo) => p.visibility)).toBeUndefined();
  });
});
