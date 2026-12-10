// Menus do topo e atalhos de teclado.
import { closeModal } from "../components/modal.js";
import { paletteOpen } from "../components/palette.js";
import { applyUI, go } from "./app.js";
import { checkAppUpdate } from "./appupdate.js";
import { T } from "./backend.js";
import { $, $$ } from "./dom.js";
import { action } from "./events.js";
import { S, saveUI, UI } from "./state.js";
import { runSync } from "./sync.js";
import { healthOpen } from "../dialogs/health.js";
import { reviewOpen } from "../dialogs/review.js";
import { settingsOpen } from "../views/settings.js";
import { wzOpen } from "../views/wizard.js";

export const MENUS = {
  file: [["Sincronizar tudo", "Ctrl+S", () => runSync(null)], ["Ver o que vai mudar (simular)", "Ctrl+Shift+S", () => reviewOpen(null)], ["Verificar integridade", "Ctrl+I", () => healthOpen()], ["Buscar registry novo", "", () => action("registry")], "-", ["Abrir pasta de configurações", "", () => action("opendir")], "-", ["Sair", "Ctrl+Q", () => T && T.process ? T.process.exit(0) : window.close()]],
  edit: [["Buscar opção, tema ou ação…", "Ctrl+K", () => paletteOpen()], ["Configurações…", "Ctrl+,", () => settingsOpen()]],
  view: [["Início", "Ctrl+1", () => go("home")], ["Módulos", "Ctrl+2", () => go("modules")], ["Personalizar", "Ctrl+3", () => go("custom")], ["Conflitos", "Ctrl+4", () => go("conflicts")], ["Atualizações", "Ctrl+5", () => go("updates")], ["Histórico", "Ctrl+6", () => go("history")], ["Perfis", "Ctrl+7", () => go("profiles")], ["Apps", "Ctrl+8", () => go("apps")], ["Sistema", "Ctrl+9", () => go("system")], "-", ["Alternar claro/escuro", "Ctrl+Shift+L", toggleDark]],
  go: [["Refazer instalação…", "", () => wzOpen(false)], ["Arquivo settings.toml", "", () => action("opendir")]],
  help: [["Verificar integridade (nada aplica?)", "Ctrl+I", () => healthOpen()], ["Desinstalar…", "", () => settingsOpen("system")], ["Atalhos de teclado", "", () => settingsOpen("keys")], ["Verificar atualizações", "", () => checkAppUpdate(true)], "-", ["Sobre o Hiraku Setup", "", () => settingsOpen("about")]],
};
export function buildMenus() {
  $$(".menubar .nvm").forEach(m => {
    m.innerHTML = MENUS[m.dataset.m].map((it, i) => it === "-" ? "<hr>" : `<button class="mbi" data-i="${i}"><span>${it[0]}</span><kbd>${it[1]}</kbd></button>`).join("");
    m.onclick = e => { const b = e.target.closest(".mbi"); if (!b) return; closeMenus(); MENUS[m.dataset.m][b.dataset.i][2](); };
  });
  $$(".menubar .nvt").forEach(b => {
    b.onclick = e => { e.stopPropagation(); const g = b.parentElement, was = g.classList.contains("open"); closeMenus(); if (!was) g.classList.add("open"); };
    b.onmouseenter = () => { if ($(".menubar .open") && !b.parentElement.classList.contains("open")) { closeMenus(); b.parentElement.classList.add("open"); } };
  });
  document.addEventListener("click", closeMenus);
}
export const closeMenus = () => $$(".nvg.open").forEach(g => g.classList.remove("open"));
export function toggleDark() {
  const dark = UI.theme === "auto" ? matchMedia("(prefers-color-scheme: dark)").matches : ["dark", "midnight", "ocean", "forest", "nord", "dracula", "mocha", "sunset"].includes(UI.theme);
  UI.theme = dark ? "light" : "dark"; saveUI(); applyUI();
}
document.addEventListener("keydown", e => {
  if (e.key === "Escape") { if (!$("#overlay").hidden) closeModal(); else closeMenus(); return; }
  if (!(e.ctrlKey || e.metaKey)) return;
  const k = e.key.toLowerCase();
  const map = { k: () => paletteOpen(), s: () => runSync(null), i: () => healthOpen(), ",": () => settingsOpen(), 1: () => go("home"), 2: () => go("modules"), 3: () => go("custom"), 4: () => go("conflicts"), 5: () => go("updates"), 6: () => go("history"), 7: () => go("profiles"), 8: () => go("apps"), 9: () => go("system") };
  if (e.shiftKey && k === "l") { e.preventDefault(); return toggleDark(); }
  if (e.shiftKey && k === "s" && !S.WZ) { e.preventDefault(); return reviewOpen(null); }
  if (map[k] && !S.WZ) { e.preventDefault(); map[k](); }
});
