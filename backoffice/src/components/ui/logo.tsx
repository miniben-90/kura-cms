import type { JSX } from "@solidjs/web";
import { omit } from "solid-js";

/**
 * Logo of the administration (top bar). Used like an icon: `<Logo class="size-5 text-primary" />`, the classes set its
 * size and its color.
 *
 * To use your own logo, replace the content of `LogoSvg` with the shapes of your SVG file:
 * - keep its `viewBox` (from the file) and drop `width` / `height` (the `size-*` class sets them);
 * - colors: `fill="currentColor"` (or `stroke="currentColor"`) on the shapes that take the text color (`text-primary`);
 *   a fixed color stays as written;
 * - **no `style="…"` attribute nor `<style>` element**: the CSP of the administration (`style-src 'self'`) blocks them.
 *   Convert them to attributes (`fill="#f97316"`, `stroke-width="2"`, `opacity="0.6"`…); SVGO or the editor's
 *   "presentation attributes" export does it.
 */
function LogoSvg(props: JSX.SvgSVGAttributes<SVGSVGElement>) {
  return (
    <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 310 310" {...props}>
      <defs />
      <title>Artboard 1</title>
      <g id="Layer_1" data-name="Layer 1">
        <g>
          <path d="M14 5 L296 5 C302 5 305 8 305 14 L305 39 C305 43.418 301.418 47 297 47 L103.964 47 C99.013 47 95 51.013 95 55.964 L95 296 C95 302 92 305 86 305 L14 305 C8 305 5 302 5 296 L5 14 C5 8 8 5 14 5 Z" />
          <path d="M145 80 L296 80 C302 80 305 83 305 89 L305 107 C305 110 303.5 112.502 300.5 114.5 L168.582 200.428 C154.991 209.281 137 199.528 137 183.309 L137 88 C137 83.582 140.582 80 145 80 Z" />
          <path d="M146.008 260.074 L183.57 235.362 C189.953 231.163 198.17 230.967 204.745 234.856 L300.5 291.5 C303.5 293.498 305 296 305 299 C305 303.002 302.498 305 297.5 305 L146 305 C140 305 137 302 137 296 L137 276.782 C137 270.052 140.385 263.773 146.008 260.074 Z" />
        </g>
      </g>
    </svg>
  );
}

export function Logo(props: JSX.SvgSVGAttributes<SVGSVGElement> & { title?: string }) {
  // Decorative next to the product name; with `title`, announced by screen readers.
  return (
    <LogoSvg
      role={props.title ? "img" : undefined}
      aria-label={props.title}
      aria-hidden={props.title ? undefined : "true"}
      {...omit(props, "title")}
    />
  );
}
