// Utilidades: toasts, datas, catálogo e opções.
import { $ } from "./dom.js";
import { S } from "./state.js";

export function toast(msg, kind = "", ms = 4200) {
  const t = document.createElement("div");
  t.className = "toast " + kind;
  t.textContent = msg;
  $("#toasts").appendChild(t);
  setTimeout(() => t.remove(), ms);
}
export const fail = e => toast(String(e), "err", 7000);
export function ago(secs) {
  if (!secs) return "nunca";
  const d = Math.max(0, Date.now() / 1000 - secs);
  if (d < 60) return "agora há pouco";
  if (d < 3600) return `há ${Math.round(d / 60)} min`;
  if (d < 86400) return `há ${Math.round(d / 3600)} h`;
  return `há ${Math.round(d / 86400)} dias`;
}
export const catalog = () => (S.SNAP ? S.SNAP.catalog : []);
export const modInfo = id => catalog().find(m => m.id === id);
export const row = id => (S.SNAP ? S.SNAP.modules.find(m => m.id === id) : null);
export const enabled = id => !!S.SNAP && S.SNAP.settings.modules.includes(id);
export function optValue(spec, settings) {
  const v = settings.options?.[spec.module]?.[spec.key];
  return v === undefined ? spec.default : v;
}
export function sortedSpecs(mods) {
  const rank = s => ({ choice: 0, number: 1, bool: 2, text: 3, color: 3, lines: 4, keymaps: 4 })[s.kind.type];
  // Módulos com seções (vim, nvim, tmux) seguem a ordem do manifest.
  return mods.flatMap(m => m.options.some(o => o.section) ? [...m.options]
    : [...m.options].sort((a, b) => rank(a) - rank(b) || a.key.localeCompare(b.key)));
}
export function withDeps(ids) {
  const out = new Set(), stack = [...ids];
  while (stack.length) {
    const id = stack.pop();
    if (out.has(id)) continue;
    out.add(id);
    (modInfo(id)?.requires || []).forEach(r => stack.push(r));
  }
  return catalog().filter(m => out.has(m.id)).map(m => m.id);
}
export const hasFailures = r => r.modules.some(m => m.status === "failed");
