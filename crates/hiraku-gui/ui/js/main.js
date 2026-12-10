// Ponto de entrada.
import { paletteOpen } from "./components/palette.js";
import { applyUI, go, previews, reload, render } from "./core/app.js";
import { checkAppUpdate } from "./core/appupdate.js";
import { applogo } from "./core/consts.js";
import { $, $$ } from "./core/dom.js";
import { buildMenus, toggleDark } from "./core/menus.js";
import { S } from "./core/state.js";
import { listenSync, runSync } from "./core/sync.js";
import { catalog } from "./core/util.js";
import { settingsOpen } from "./views/settings.js";
import { wzOpen } from "./views/wizard.js";

export async function boot() {
  applyUI();
  $(".brand-mark").innerHTML = applogo();
  buildMenus();
  listenSync();
  $$("nav button[data-v], .brand-mark").forEach(b => b.onclick = () => go(b.dataset.v));
  $("#btn-sync").onclick = () => runSync(null);
  $("#btn-theme").onclick = toggleDark;
  $("#btn-settings").onclick = () => settingsOpen();
  $("#btn-search").onclick = () => paletteOpen();
  $("#chkup").onclick = e => { e.preventDefault(); checkAppUpdate(true); };
  await reload();
  if (!S.INFO) return;
  if (catalog().some(m => m.id === "kitty")) previews("kitty", "palette").then(() => { if (S.VIEW === "home") render(); });
  if (S.INFO.first_run) wzOpen(true);
  setTimeout(() => checkAppUpdate(false), 4000);
  setInterval(() => checkAppUpdate(false), 6 * 3600 * 1000);
}

boot();
