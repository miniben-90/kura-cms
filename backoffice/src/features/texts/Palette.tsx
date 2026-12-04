import { AlignLeft, Heading, Image as ImageIcon, Images, LayoutPanelLeft, List, Minus, MousePointerClick, Quote } from "@lucide/solid";
import { For, type Component } from "solid-js";
import { PALETTE, type BlockType } from "./doc";

const ICONS: Record<(typeof PALETTE)[number]["type"], Component<{ class?: string }>> = {
  heading: Heading,
  paragraph: AlignLeft,
  image: ImageIcon,
  gallery: Images,
  media_text: LayoutPanelLeft,
  quote: Quote,
  list: List,
  button: MousePointerClick,
  separator: Minus,
};

export const BLOCK_MIME = "application/x-kura-block";

/** Blocks to add: a click places them after the selected block, a drag and drop places them anywhere in the page. */
export function Palette(props: { onAdd: (type: BlockType) => void }) {
  return (
    <div class="grid grid-cols-2 gap-2 p-3">
      <For each={PALETTE}>
        {(item) => {
          const Icon = ICONS[item.type];
          return (
            <button
              type="button"
              draggable="true"
              title={item.hint}
              class="flex flex-col items-center gap-1.5 rounded-lg border border-border bg-background px-2 py-3 text-xs hover:border-ring hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
              onClick={() => props.onAdd(item.type)}
              onDragStart={(e) => {
                e.dataTransfer?.setData(BLOCK_MIME, `new:${item.type}`);
                if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
              }}
            >
              <Icon class="size-5 text-muted-foreground" />
              {item.label}
            </button>
          );
        }}
      </For>
    </div>
  );
}
