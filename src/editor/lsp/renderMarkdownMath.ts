import katex from "katex";
import "katex/dist/katex.min.css";
import "./markdownMath.css";
import { declaresMathMacros } from "./markdownMath";

/** Renders every `[data-math]` placeholder inside `root` synchronously using KaTeX. */
export function renderMath(root: ParentNode): void {
  const inputs = [...root.querySelectorAll<HTMLElement>("[data-math]")];
  if (!inputs.length) return;
  const hasMacros = inputs.some((el) => declaresMathMacros(el.textContent ?? ""));
  const macros: Record<string, string> = {};
  const copies = hasMacros ? null : new Map<string, HTMLElement>();
  for (const el of inputs) {
    const mode = el.getAttribute("data-math");
    el.removeAttribute("data-math");
    if (mode !== "inline" && mode !== "display") continue;
    const tex = (el.textContent ?? "").trim();
    if (!tex) continue;
    const key = `${mode}:${tex}`;
    const cached = copies?.get(key);
    if (cached) {
      el.replaceChildren(...Array.from(cached.childNodes, (node) => node.cloneNode(true)));
      continue;
    }
    katex.render(tex, el, {
      displayMode: mode === "display",
      globalGroup: hasMacros,
      macros,
      throwOnError: false,
      strict: false,
      trust: false,
    });
    copies?.set(key, el);
  }
}
