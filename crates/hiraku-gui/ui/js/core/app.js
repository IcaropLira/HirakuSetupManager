// Casca do app: aparência, carga do estado, navegação e render.
import { hydrateCustom, liveChange } from "../components/options.js";
import { call } from "./backend.js";
import { FONTS, THEME_ACC } from "./consts.js";
import { $, $$, esc } from "./dom.js";
import { bindView } from "./events.js";
import { PREV, S, UI } from "./state.js";
import { fail } from "./util.js";
import { loadDiff, viewConflicts } from "../views/conflicts.js";
import { viewCustom } from "../views/custom.js";
import { viewHistory } from "../views/history.js";
import { viewProfiles } from "../views/profiles.js";
import { bindApps, viewApps } from "../views/apps.js";
import { bindSystem, viewSystem } from "../views/system.js";
import { viewHome } from "../views/home.js";
import { viewModules } from "../views/modules.js";
import { viewUpdates } from "../views/updates.js";

// ------------------------------------------------------------------ aparência do app
export function applyUI() {
  const r = document.documentElement;
  if (UI.theme === "auto") r.removeAttribute("data-theme"); else r.dataset.theme = UI.theme;
  r.style.setProperty("--acc", UI.accent || THEME_ACC[UI.theme] || "#c2577f");
  r.style.setProperty("--serif", FONTS[UI.font] || FONTS.serif);
}

// ------------------------------------------------------------------ carga
export async function reload() {
  try {
    [S.INFO, S.SNAP, S.HIST] = await Promise.all([call("info"), call("snapshot"), call("history", { limit: 300 }).catch(() => []), call("profiles").then(p => { S.PROFILES = p; }).catch(() => {})]);
  } catch (e) { fail(e); return; }
  $("#envbadge").textContent = `${S.INFO.env_label}`;
  $("#appver").textContent = "v" + S.INFO.version;
  if (S.SNAP.catalog.some(m => m.id === "vim")) call("vim_alias").then(a => { const was = JSON.stringify(S.ALIAS); S.ALIAS = a; if (was !== JSON.stringify(a) && S.VIEW === "custom") render(); }).catch(() => {});
  const n = S.SNAP.conflicts.length;
  $("#nconf").hidden = !n; $("#nconf").textContent = n;
  render();
}
export async function previews(module, key) {
  const k = module + "." + key;
  if (!PREV[k]) {
    try { PREV[k] = await call("previews", { module, key }); } catch { PREV[k] = {}; }
  }
  return PREV[k];
}

// ------------------------------------------------------------------ navegação
export function go(v) { S.VIEW = v; render(); $("#view").scrollTop = 0; }
export function render() {
  if (!S.SNAP) return;
  $$("nav button[data-v]").forEach(b => b.classList.toggle("on", b.dataset.v === S.VIEW));
  const fn = { home: viewHome, modules: viewModules, custom: viewCustom, conflicts: viewConflicts, updates: viewUpdates, history: viewHistory, profiles: viewProfiles, apps: viewApps, system: viewSystem }[S.VIEW];
  $("#view").innerHTML = fn();
  bindView();
  if (S.VIEW === "custom") hydrateCustom($("#view"), S.SNAP.settings, liveChange);
  if (S.VIEW === "conflicts") loadDiff();
  if (S.VIEW === "apps") bindApps();
  if (S.VIEW === "system") bindSystem();
}

export function ring(frac, label) {
  const C = 2 * Math.PI * 28, f = Math.max(0, Math.min(1, frac));
  return `<div class="hx-ring"><svg viewBox="0 0 64 64"><circle class="trk" cx="32" cy="32" r="28"/>${f > 0 ? `<circle class="arc" cx="32" cy="32" r="28" stroke-dasharray="${(C * f).toFixed(1)} ${C}"/>` : ""}</svg><b>${esc(label)}</b></div>`;
}
