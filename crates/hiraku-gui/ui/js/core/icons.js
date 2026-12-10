// Ícones e logos (dados em icons-data.js, gerado por scripts/gen-icons.mjs).
//   icon("search")          ícone de linha da interface (cor do texto)
//   logo("app:firefox")     logo de um app, módulo ou sistema (cores da marca)
//   logoTile(key, cls)      o logo num quadradinho neutro, como numa loja de apps
import { ICONS } from "./icons-data.js";

export const hasIcon = key => Object.prototype.hasOwnProperty.call(ICONS, key);

/** SVG de uma chave ("ui:x", "app:x", "mod:x", "os:x", "cat:x"); vazio se não houver. */
export function svg(key, cls = "") {
  const d = ICONS[key];
  if (!d) return "";
  const color = d[2] ? ` style="color:${d[2]}"` : "";
  return `<svg class="${cls}" viewBox="${d[0]}" aria-hidden="true" focusable="false"${color}>${d[1]}</svg>`;
}

/** Ícone de linha da interface (Lucide). */
export const icon = (name, cls = "") => svg(`ui:${name}`, `i ${cls}`.trim());

/** Logo (cores da marca); `fallback` é outra chave, usada quando não houver logo. */
export const logo = (key, fallback = "ui:package", cls = "") => svg(hasIcon(key) ? key : fallback, `lgo ${cls}`.trim());

/** Logo num quadradinho: `cls` = "sm" | "lg" | "" ; `off` deixa em cinza (desligado). */
export const logoTile = (key, cls = "", fallback = "ui:package") => `<span class="lg-tile ${cls}">${logo(key, fallback)}</span>`;

/** O sistema desta máquina ("ubuntu", "fedora", "macos"...) a partir do rótulo do ambiente. */
export function osKey(label = "") {
  const l = label.toLowerCase();
  for (const k of ["ubuntu", "debian", "fedora", "arch", "opensuse", "macos", "windows"]) if (l.includes(k)) return `os:${k}`;
  if (l.includes("suse")) return "os:opensuse";
  if (l.includes("darwin") || l.includes("mac")) return "os:macos";
  return "os:linux";
}

/** Logo de um programa pelo nome do arquivo ou do app ("org.mozilla.firefox.desktop",
 *  "Discord"); `null` se não reconhecer. */
export function guessLogo(...texts) {
  const t = texts.join(" ").toLowerCase();
  const keys = Object.keys(ICONS).filter(k => k.startsWith("app:") || k.startsWith("mod:"));
  const hit = keys.filter(k => { const n = k.split(":")[1]; return n.length > 2 && new RegExp(`(^|[^a-z])${n.replace(/[^a-z0-9]/g, ".")}([^a-z]|$)`).test(t); });
  return hit.sort((a, b) => b.length - a.length)[0] || null;
}
