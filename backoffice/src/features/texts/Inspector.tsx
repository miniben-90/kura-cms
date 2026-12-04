import { Trash2 } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import { Button } from "@/components/ui/button";
import { Input, Label, Select, Textarea } from "@/components/ui/input";
import { Checkbox } from "@/components/ui/checkbox";
import { BLOCK_LABEL, type Align, type Block, type BlockFields } from "./doc";
import { PhotoPicker } from "./PhotoPicker";
import type { JSX } from "@solidjs/web";
import { aria } from "@/lib/utils";

function Row(props: { label: string; children: JSX.Element }) {
  return (
    <div class="space-y-1">
      <Label>{props.label}</Label>
      {props.children}
    </div>
  );
}

const ALIGNS: { v: Align; l: string }[] = [
  { v: "left", l: "Left" },
  { v: "center", l: "Center" },
  { v: "right", l: "Right" },
];

function AlignPicker(props: { value: Align; onChange: (a: Align) => void }) {
  return (
    <div class="grid grid-cols-3 gap-1" role="group" aria-label="Alignment">
      <For each={ALIGNS}>
        {(a) => (
          <Button
            size="sm"
            variant={props.value === a.v ? "secondary" : "outline"}
            aria-pressed={aria(props.value === a.v)}
            onClick={() => props.onChange(a.v)}
          >
            {a.l}
          </Button>
        )}
      </For>
    </div>
  );
}

/** The photo of a block as a list (the picker takes a list). */
const idList = (id: number | null | undefined): number[] => (id == null ? [] : [id]);

/** Settings of the selected block. The text is edited directly in the page; here: the rest (photo, size, link…). */
export function BlockInspector(props: {
  block: Block | undefined;
  onChange: (patch: Record<string, unknown>) => void;
  onDelete: () => void;
}) {
  const [picker, setPicker] = createSignal<"one" | "many" | null>(null);
  const b = () => props.block;

  return (
    <Show when={b()} fallback={<p class="p-4 text-sm text-muted-foreground">Click a block of the page to set its options.</p>}>
      {(block) => {
        const x = (): BlockFields => block();
        return (
          <div class="space-y-4 p-4">
            <div class="flex items-center justify-between">
              <h2 class="text-sm font-medium">{BLOCK_LABEL[block().type]}</h2>
              <Button variant="ghost" size="icon-sm" aria-label="Delete the block" onClick={props.onDelete}>
                <Trash2 />
              </Button>
            </div>

            <Show when={block().type === "heading"}>
              <Row label="Level">
                <Select value={String(x().level)} onChange={(e) => props.onChange({ level: Number(e.currentTarget.value) })}>
                  <option value="2">Main heading</option>
                  <option value="3">Subheading</option>
                  <option value="4">Small heading</option>
                </Select>
              </Row>
            </Show>

            <Show when={block().type === "paragraph" || block().type === "button" || block().type === "image"}>
              <Row label="Alignment">
                <AlignPicker value={x().align ?? "left"} onChange={(align) => props.onChange({ align })} />
              </Row>
            </Show>

            <Show when={block().type === "image" || block().type === "media_text"}>
              <Row label="Photo">
                <Button variant="outline" class="w-full" onClick={() => setPicker("one")}>
                  {x().photo_id ? "Change the photo" : "Choose a photo"}
                </Button>
              </Row>
              <PhotoPicker
                open={picker() === "one"}
                onOpenChange={(o) => !o && setPicker(null)}
                initial={idList(x().photo_id)}
                onPick={(ids) => props.onChange({ photo_id: ids[0] ?? null })}
              />
            </Show>

            <Show when={block().type === "image"}>
              <Row label="Size">
                <Select value={x().size} onChange={(e) => props.onChange({ size: e.currentTarget.value })}>
                  <option value="small">Small</option>
                  <option value="medium">Medium</option>
                  <option value="large">Large</option>
                  <option value="full">Full width</option>
                </Select>
              </Row>
              <Row label="Link (optional)">
                <Input
                  placeholder="https://…"
                  value={x().link ?? ""}
                  onChange={(e) => props.onChange({ link: e.currentTarget.value.trim() || null })}
                />
              </Row>
            </Show>

            <Show when={block().type === "media_text"}>
              <Row label="Photo position">
                <Select value={x().side} onChange={(e) => props.onChange({ side: e.currentTarget.value })}>
                  <option value="left">Left</option>
                  <option value="right">Right</option>
                </Select>
              </Row>
            </Show>

            <Show when={block().type === "gallery"}>
              <Row label={`Photos (${x().photo_ids?.length ?? 0})`}>
                <Button variant="outline" class="w-full" onClick={() => setPicker("many")}>
                  {x().photo_ids?.length ? "Edit the selection" : "Choose photos"}
                </Button>
              </Row>
              <PhotoPicker
                open={picker() === "many"}
                multiple
                onOpenChange={(o) => !o && setPicker(null)}
                initial={x().photo_ids}
                onPick={(ids) => props.onChange({ photo_ids: ids })}
              />
              <Row label="Columns">
                <Select value={String(x().columns)} onChange={(e) => props.onChange({ columns: Number(e.currentTarget.value) })}>
                  <option value="2">2</option>
                  <option value="3">3</option>
                  <option value="4">4</option>
                </Select>
              </Row>
            </Show>

            <Show when={block().type === "quote"}>
              <Row label="Author (optional)">
                <Input value={x().cite} onInput={(e) => props.onChange({ cite: e.currentTarget.value })} />
              </Row>
            </Show>

            <Show when={block().type === "list"}>
              <Checkbox checked={x().ordered ?? false} onChange={(v) => props.onChange({ ordered: v })}>
                Numbered list
              </Checkbox>
            </Show>

            <Show when={block().type === "button"}>
              <Row label="Button text">
                <Input value={x().label} onInput={(e) => props.onChange({ label: e.currentTarget.value })} />
              </Row>
              <Row label="Link address">
                <Input
                  placeholder="https://… or /page"
                  value={x().url}
                  onChange={(e) => props.onChange({ url: e.currentTarget.value.trim() })}
                />
              </Row>
              <Row label="Style">
                <Select value={x().style} onChange={(e) => props.onChange({ style: e.currentTarget.value })}>
                  <option value="solid">Solid</option>
                  <option value="outline">Outline</option>
                </Select>
              </Row>
            </Show>

            <Show when={block().type === "markdown"}>
              <p class="text-xs text-muted-foreground">
                Old content in Markdown format. To use the visual editor, recreate it with the other blocks.
              </p>
              <Textarea
                class="min-h-48 font-mono text-xs"
                value={x().source}
                onInput={(e) => props.onChange({ source: e.currentTarget.value })}
              />
            </Show>

            <Show when={block().type === "separator"}>
              <p class="text-xs text-muted-foreground">A simple separator line: no settings.</p>
            </Show>
          </div>
        );
      }}
    </Show>
  );
}
