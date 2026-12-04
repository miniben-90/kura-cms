import { ArrowDown, ArrowDownToLine, ArrowUp, ArrowUpToLine } from "@lucide/solid";
import { createMemo, For } from "solid-js";
import type { AlbumNode } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/input";
import type { MoveDirection } from "@/lib/selection";
import { descendantIds, findAlbumNode, flattenSets, siblingOrder } from "./albumTree";
import { Field } from "./inspectorParts";
import { useLibraryActions } from "./queries";
import { moveTarget } from "./reorder";

const MOVES = [
  { direction: "start", label: "Move first", icon: ArrowUpToLine },
  { direction: "earlier", label: "Move earlier", icon: ArrowUp },
  { direction: "later", label: "Move later", icon: ArrowDown },
  { direction: "end", label: "Move last", icon: ArrowDownToLine },
] as const;

/**
 * Where a collection is: its set and its position among the collections next to it, as the left column shows them.
 * The keyboard alternative to dragging it in the tree or among the cards (same server moves).
 */
export function CollectionPlace(props: { id: number; tree: AlbumNode[]; save: (fn: () => Promise<unknown>) => Promise<void> }) {
  const lib = useLibraryActions();
  const place = createMemo(() => siblingOrder(props.tree, props.id));
  const parent = () => place()?.parentId ?? null;
  const target = (d: MoveDirection) => {
    const p = place();
    return p ? moveTarget(p.display, [props.id], d, { global: p.global }) : undefined;
  };
  const move = (d: MoveDirection) => {
    const before = target(d);
    if (before !== undefined) void props.save(() => lib.moveAlbum(props.id, parent(), before));
  };
  /** Sets it can go into: not itself, nor one of its own sets (the server refuses a cycle too). */
  const sets = createMemo(() => {
    const node = findAlbumNode(props.tree, props.id);
    const excluded = node ? descendantIds(node) : new Set<number>();
    excluded.add(props.id);
    return flattenSets(props.tree).filter((s) => !excluded.has(s.id));
  });
  const changeSet = (value: string) => {
    const parentId = value === "" ? null : Number(value);
    // At the end of the new set (or of the top level).
    if (parentId !== parent()) void props.save(() => lib.moveAlbum(props.id, parentId, null));
  };
  return (
    <>
      <Field label="Set" for="col-ins-set">
        <Select id="col-ins-set" value={parent() === null ? "" : String(parent())} onChange={(e) => changeSet(e.currentTarget.value)}>
          <option value="">None (top level)</option>
          <For each={sets()} keyed={(s) => s.id}>
            {(s) => <option value={String(s().id)}>{s().label}</option>}
          </For>
        </Select>
      </Field>
      <Field label="Position">
        <div class="flex gap-1" role="group" aria-label="Position among the collections next to it">
          <For each={MOVES}>
            {(m) => (
              <Button
                variant="outline"
                size="sm"
                class="size-8 p-0"
                aria-label={m.label}
                title={m.label}
                disabled={target(m.direction) === undefined}
                onClick={() => move(m.direction)}
              >
                <m.icon class="size-4" />
              </Button>
            )}
          </For>
        </div>
      </Field>
    </>
  );
}
