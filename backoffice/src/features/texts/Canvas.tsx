import { onSettled } from "solid-js";
import { isTrusted, parseFromCanvas, type FromCanvas, type ToCanvas } from "./bridge";

export interface CanvasHandle {
  post: (msg: ToCanvas) => void;
}

/** The theme page, in a frame. Messages from the frame are checked (same origin, right window, expected shape). */
export function Canvas(props: {
  src: string;
  edit: boolean;
  title: string;
  onMessage: (m: FromCanvas) => void;
  handle: (h: CanvasHandle) => void;
}) {
  let frame!: HTMLIFrameElement;

  onSettled(() => {
    props.handle({ post: (msg) => frame.contentWindow?.postMessage({ ...msg, kura: 1 }, window.location.origin) });
    const listener = (e: MessageEvent) => {
      if (!isTrusted(e, frame.contentWindow)) return;
      const m = parseFromCanvas(e.data);
      if (m) props.onMessage(m);
    };
    window.addEventListener("message", listener);
    return () => window.removeEventListener("message", listener);
  });

  return <iframe ref={frame} src={props.src} title={props.title} class="size-full border-0 bg-white" data-edit={String(props.edit)} />;
}
