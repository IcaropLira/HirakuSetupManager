// Janela modal.
import { $ } from "../core/dom.js";

export function modal(html, cls = "") {
  const o = $("#overlay");
  o.innerHTML = `<div class="st-panel ${cls}" role="dialog" aria-modal="true">${html}</div>`;
  o.hidden = false;
  o.onclick = e => { if (e.target === o) closeModal(); };
  return o.firstElementChild;
}
export function closeModal() { const o = $("#overlay"); o.hidden = true; o.innerHTML = ""; }
