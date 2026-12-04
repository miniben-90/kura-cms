import { beforeEach, describe, expect, it } from "vitest";
import { featuredSlot } from "./FeaturedAlbums";

/** Three 100 px cards on one row (jsdom does no layout: geometry simulated): albums 1, 2, 3. */
function cards(): HTMLElement[] {
  const list = document.createElement("ol");
  document.body.appendChild(list);
  return [1, 2, 3].map((id, i) => {
    const li = document.createElement("li");
    li.dataset.featuredAlbum = String(id);
    const box = { left: i * 100, top: 0, width: 100, height: 40 };
    li.getBoundingClientRect = () => ({ ...box, right: box.left + 100, bottom: 40, x: box.left, y: 0, toJSON() {} });
    list.appendChild(li);
    return li;
  });
}

describe("featured albums: drop slot", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
  });

  it("left half: before the card; right half: before the next one, or at the end", () => {
    const [, second, third] = cards();
    expect(featuredSlot(1, second!, 120)).toEqual({ beforeId: 2, anchorId: 2, side: "before" });
    expect(featuredSlot(1, second!, 180)).toEqual({ beforeId: 3, anchorId: 2, side: "after" });
    expect(featuredSlot(1, third!, 290)).toEqual({ beforeId: null, anchorId: 3, side: "after" });
  });

  it("skips the dragged card and refuses dropping it on itself", () => {
    const [first, second] = cards();
    expect(featuredSlot(2, first!, 80)).toEqual({ beforeId: 3, anchorId: 1, side: "after" });
    expect(featuredSlot(2, second!, 120)).toBeNull();
    expect(featuredSlot(2, document.body, 0)).toBeNull();
  });
});
