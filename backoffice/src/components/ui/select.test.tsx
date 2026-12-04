import { render, screen } from "@solidjs/testing-library";
import { createSignal, flush, For } from "solid-js";
import { describe, expect, it } from "vitest";
import { Select } from "./input";

describe("Select", () => {
  it("shows the given value, not the first option", () => {
    render(() => (
      <Select aria-label="vis" value="unlisted">
        <For each={["public", "unlisted", "private"]}>{(v) => <option value={v}>{v}</option>}</For>
      </Select>
    ));
    expect((screen.getByLabelText("vis") as HTMLSelectElement).value).toBe("unlisted");
  });

  it("follows value changes", () => {
    const [v, setV] = createSignal("public");
    render(() => (
      <Select aria-label="vis" value={v()}>
        <option value="public">public</option>
        <option value="private">private</option>
      </Select>
    ));
    const el = screen.getByLabelText("vis") as HTMLSelectElement;
    expect(el.value).toBe("public");
    setV("private");
    flush(); // Solid 2: writes apply on the next microtask
    expect(el.value).toBe("private");
  });

  it("applies the value when the options arrive afterwards", () => {
    const [list, setList] = createSignal<string[]>([]);
    render(() => (
      <Select aria-label="vis" value="b">
        <For each={list()} keyed={(v) => v}>
          {(v) => <option value={v()}>{v()}</option>}
        </For>
      </Select>
    ));
    setList(["a", "b", "c"]);
    flush();
    expect((screen.getByLabelText("vis") as HTMLSelectElement).value).toBe("b");
  });
});
