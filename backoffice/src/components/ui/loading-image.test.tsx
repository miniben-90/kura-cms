import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal, flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { LoadingImage } from "./loading-image";

const placeholder = (c: HTMLElement) => c.querySelector("[data-loading-placeholder]");

describe("LoadingImage", () => {
  it("shows a placeholder until the image has loaded, then fades it in", () => {
    const { container } = render(() => <LoadingImage src="/a.jpg" alt="A" />);
    const img = screen.getByAltText("A");
    expect(placeholder(container)).not.toBeNull();
    expect(img.className).toContain("opacity-0");
    fireEvent.load(img);
    flush();
    expect(placeholder(container)).toBeNull();
    expect(img.className).toContain("opacity-100");
  });

  it("shows the fallback when the image cannot be loaded", () => {
    render(() => <LoadingImage src="/missing.jpg" alt="B" />);
    fireEvent.error(screen.getByAltText("B"));
    flush();
    expect(screen.queryByAltText("B")).toBeNull();
    expect(screen.getByRole("img", { name: "Preview unavailable" })).toBeDefined();
  });

  it("starts over when the source changes (another photo in the same element)", () => {
    const [src, setSrc] = createSignal("/a.jpg");
    const { container } = render(() => <LoadingImage src={src()} alt="C" />);
    fireEvent.load(screen.getByAltText("C"));
    flush();
    expect(placeholder(container)).toBeNull();
    setSrc("/b.jpg");
    flush();
    expect(placeholder(container)).not.toBeNull();
    // A failure of the new source, then a source that works again: the image comes back.
    fireEvent.error(screen.getByAltText("C"));
    flush();
    expect(screen.queryByAltText("C")).toBeNull();
    setSrc("/c.jpg");
    flush();
    expect(screen.getByAltText("C")).toBeDefined();
  });
});
