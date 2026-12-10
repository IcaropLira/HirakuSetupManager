// Paleta de comandos e busca global (Ctrl+K): ações, páginas, qualquer opção de
// qualquer programa (leva até ela), valores de escolha (aplica na hora), estilos,
// módulos e mudanças recentes para desfazer. Tudo por teclado.
import { reload, go, render } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { catalog, enabled, fail, optValue, toast } from "../core/util.js";
import { CUSTOM_ORDER, liveChange, specLabel, valueLabel } from "./options.js";
import { applyPreset } from "./presets.js";

let ITEMS = [], SHOWN = [], SEL = 0, BACK = null;
const MAX = 60;
const GROUPS = ["Ações", "Ir para", "Perfis", "Estilos", "Opções", "Valores", "Módulos", "Desfazer"];
const WEIGHT = { "Ações": 8, "Ir para": 8, "Perfis": 6, "Estilos": 5, "Módulos": 4, "Opções": 3, "Valores": 2, "Desfazer": 1 };

export const norm = s => String(s ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** Pontua `item` para os termos da busca (-1 = não casa). Exportada para os testes. */
export function score(item, tokens) {
  const t = norm(item.title), h = item.hay;
  let sc = 0;
  for (const tok of tokens) {
    if (!h.includes(tok)) return -1;
    sc += t.startsWith(tok) ? 30 : t.includes(" " + tok) ? 22 : t.includes(tok) ? 14 : 5;
  }
  return sc + (WEIGHT[item.group] || 0) - t.length / 40;
}

// ações e páginas vêm dos módulos que as executam; importadas na hora para não criar ciclo
async function act(name) {
  const [{ runSync }, { reviewOpen }, { healthOpen }, { settingsOpen }, { wzOpen }, { toggleDark }, { action }] = await Promise.all([
    import("../core/sync.js"), import("../dialogs/review.js"), import("../dialogs/health.js"), import("../views/settings.js"),
    import("../views/wizard.js"), import("../core/menus.js"), import("../core/events.js")]);
  return {
    sync: () => runSync(null), review: () => reviewOpen(null), health: () => healthOpen(), repair: () => runSync(null, { repair: true }),
    settings: () => settingsOpen(), system: () => settingsOpen("system"), keys: () => settingsOpen("keys"), about: () => settingsOpen("about"),
    wizard: () => wzOpen(false), dark: () => toggleDark(), registry: () => action("registry"), appupdate: () => action("appupdate"),
    opendir: () => action("opendir"), undo: () => undoLast(),
  }[name]();
}

async function undoLast() {
  const e = (S.HIST || []).find(x => (x.kind === "settings" || x.kind === "restore") && x.before);
  if (!e) return toast("Nada para desfazer.");
  await undo(e.id);
}
async function undo(id) {
  try {
    const r = await call("history_restore", { id, undo: true });
    toast(r.message);
    await reload();
    if (r.modules.length) (await import("../core/sync.js")).runSync(r.modules.length === 1 ? r.modules[0] : null, { quiet: r.modules.length === 1 });
  } catch (e) { fail(e); }
}

/** Leva até a opção em Personalizar e destaca a linha. */
export function jumpToOption(module, key) {
  const m = catalog().find(x => x.id === module), spec = m && m.options.find(o => o.key === key);
  if (!spec) return;
  S.CZ_MOD = module; S.CZ_Q = "";
  S.CZ_SEC[module] = spec.section || "";
  go("custom");
  requestAnimationFrame(() => {
    const row = $(`[data-opt="${CSS.escape(module + "." + key)}"]`);
    if (!row) return;
    row.scrollIntoView({ block: "center" });
    row.classList.add("pal-flash");
    setTimeout(() => row.classList.remove("pal-flash"), 1600);
  });
}

function buildIndex() {
  const items = [];
  const add = (group, title, sub, run, extra = "", kbd = "") => items.push({ group, title, sub, run, kbd, hay: norm(`${title} ${sub} ${extra}`) });
  [["Sincronizar tudo", "instalar, atualizar e aplicar", "sync", "Ctrl+S", "atualizar aplicar"],
    ["Ver o que vai mudar", "simular o sync sem fazer nada", "review", "Ctrl+Shift+S", "simulacao dry run diff revisar"],
    ["Verificar integridade", "conferir arquivos, programas e o PATH", "health", "Ctrl+I", "reparar saude diagnostico"],
    ["Reparar", "gravar de novo tudo como o app manda (com backup)", "repair", "", "integridade consertar"],
    ["Desfazer a última mudança", "volta a última mudança de preferências", "undo", "", "historico voltar"],
    ["Alternar claro/escuro", "tema do app", "dark", "Ctrl+Shift+L", "tema dark light"],
    ["Configurações", "aparência do app, sistema, atalhos", "settings", "Ctrl+,", "preferencias"],
    ["Lembrar a senha do sudo", "Configurações › Sistema", "system", "", "sudo senha root"],
    ["Atalhos de teclado", "Configurações › Atalhos", "keys", "", "teclas"],
    ["Refazer a instalação", "abre o assistente com as escolhas atuais", "wizard", "", "assistente"],
    ["Buscar registry novo", "versões novas dos programas", "registry", "", "atualizar"],
    ["Atualizar o app", "procura versão nova do Hiraku", "appupdate", "", "update versao"],
    ["Abrir a pasta de configurações", "settings.toml", "opendir", "", "pasta arquivo"],
    ["Sobre", "versão, registry, pasta de estado", "about", "", "versao"],
  ].forEach(([t, sub, name, kbd, extra]) => add("Ações", t, sub, () => act(name), extra, kbd));
  [["Início", "home", "Ctrl+1"], ["Módulos", "modules", "Ctrl+2"], ["Personalizar", "custom", "Ctrl+3"], ["Conflitos", "conflicts", "Ctrl+4"], ["Atualizações", "updates", "Ctrl+5"], ["Histórico", "history", "Ctrl+6"], ["Perfis", "profiles", "Ctrl+7"], ["Apps", "apps", "Ctrl+8"], ["Sistema", "system", "Ctrl+9"]]
    .forEach(([t, v, kbd]) => add("Ir para", t, "página", () => go(v), v, kbd));
  add("Ir para", "Área de trabalho", "tema do sistema, ícones, cursor, papel de parede, fontes", () => { S.CZ_MOD = "__desktop"; go("custom"); }, "desktop gnome kde wallpaper papel de parede cursor icones");
  add("Ir para", "Inicialização", "apps que abrem no login", () => go("system"), "autostart login startup");

  // Programas principais primeiro (kitty, tmux, editores...): no empate, "dracula" acha
  // a paleta do kitty antes do tema do bat ou do delta.
  const rank = id => { const i = CUSTOM_ORDER.indexOf(id); return i < 0 ? 99 : i; };
  for (const m of catalog().filter(x => x.supported).sort((a, b) => rank(a.id) - rank(b.id))) {
    const on = enabled(m.id);
    add("Módulos", `${on ? "Desabilitar" : "Habilitar"} ${m.name}`, m.description, async () => {
      try { const now = await call("toggle_module", { id: m.id }); toast(`${m.name}: ${now ? "habilitado (vale no próximo sync)" : "desabilitado (o que foi instalado continua)"}`); } catch (e) { fail(e); }
      reload();
    }, m.id);
    if (m.options.length) add("Módulos", `Personalizar ${m.name}`, `${m.options.length} opções`, () => { S.CZ_MOD = m.id; S.CZ_Q = ""; go("custom"); }, m.id);
    for (const p of m.presets || []) add("Estilos", `Estilo ${p.name}`, `${m.name} · ${p.description || p.group || ""}`, () => applyPreset(m.id, p.id), `${p.id} ${p.tag || ""} preset`);
    for (const o of m.options) {
      const label = specLabel(o);
      add("Opções", label, `${m.name} · ${o.section || "Geral"}`, () => jumpToOption(m.id, o.key), `${o.key} ${o.description || ""}`);
      if (o.kind.type !== "choice") continue;
      const cur = optValue(o, S.SNAP.settings);
      for (const v of o.kind.data) {
        const vl = valueLabel(o, v);
        add("Valores", vl, `${m.name} · ${label}${v === cur ? " · atual" : ""}`, () => {
          liveChange(o, v);
          toast(`${m.name} · ${label}: ${vl}`);
          if (S.VIEW === "custom" || S.VIEW === "home") render();
        }, `${v} ${o.key}`);
      }
    }
  }
  for (const a of S.APPS?.apps || []) add("Apps", `${a.installed.length ? "Ver" : "Instalar"} ${a.name}`, `${a.category} · ${a.description}`, async () => { (await import("../views/apps.js")).appsFind(a.name); go("apps"); }, `app ${a.id} ${a.category}`);
  for (const p of S.PROFILES || []) add("Perfis", `Usar o perfil ${p.name}`, p.description || (p.builtin ? "perfil pronto" : "seu perfil"), async () => { go("profiles"); (await import("../views/profiles.js")).profilesClick({ dataset: { pfuse: p.slug } }); }, `perfil ${p.slug}`);
  (S.HIST || []).filter(e => (e.kind === "settings" || e.kind === "restore") && e.before).slice(0, 8)
    .forEach(e => add("Desfazer", e.title, `mudança #${e.id}`, () => undo(e.id), "desfazer voltar historico"));
  return items;
}

function results(q) {
  const tokens = norm(q).split(/\s+/).filter(Boolean);
  if (!tokens.length) return ITEMS.filter(i => i.group === "Ações" || i.group === "Ir para" || i.group === "Desfazer").slice(0, MAX);
  return ITEMS.map(i => [i, score(i, tokens)]).filter(([, s]) => s >= 0).sort((a, b) => b[1] - a[1]).slice(0, MAX).map(([i]) => i);
}

function draw() {
  const list = $("#pal-list");
  if (!list) return;
  // agrupa mantendo a ordem do primeiro resultado de cada grupo
  const order = [...new Set(SHOWN.map(i => i.group))].sort((a, b) => SHOWN.findIndex(i => i.group === a) - SHOWN.findIndex(i => i.group === b) || GROUPS.indexOf(a) - GROUPS.indexOf(b));
  const flat = [];
  list.innerHTML = SHOWN.length ? order.map(g => `<div class="pal-g">${esc(g)}</div>` + SHOWN.filter(i => i.group === g).map(i => {
    const n = flat.push(i) - 1;
    return `<button class="pal-it ${n === SEL ? "on" : ""}" data-i="${n}" role="option" aria-selected="${n === SEL}"><span class="pal-t">${esc(i.title)}</span><small>${esc(i.sub || "")}</small>${i.kbd ? `<kbd>${esc(i.kbd)}</kbd>` : ""}</button>`;
  }).join("")).join("") : `<div class="pal-none">Nada encontrado. Tente o nome de uma opção, de um tema ou de um programa.</div>`;
  SHOWN = flat;
  $(".pal-it.on", list)?.scrollIntoView({ block: "nearest" });
}

function run(i) {
  const it = SHOWN[i];
  if (!it) return;
  paletteClose();
  Promise.resolve().then(it.run).catch(fail);
}

export function paletteOpen(q = "") {
  if (S.WZ || !S.SNAP) return;
  if ($("#palette")) { $("#pal-q").select(); return; }
  BACK = document.activeElement;
  ITEMS = buildIndex();
  const el = document.createElement("div");
  el.id = "palette";
  el.className = "pal-ov";
  el.innerHTML = `<div class="pal" role="dialog" aria-modal="true" aria-label="Buscar e executar">
    <div class="pal-in"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
    <input id="pal-q" type="search" placeholder="Buscar opção, tema, estilo, programa ou ação…" autocomplete="off" spellcheck="false" aria-controls="pal-list" value="${esc(q)}"></div>
    <div class="pal-list" id="pal-list" role="listbox"></div>
    <div class="pal-foot"><span><kbd>↑</kbd><kbd>↓</kbd> navegar</span><span><kbd>Enter</kbd> executar</span><span><kbd>Esc</kbd> fechar</span></div></div>`;
  document.body.appendChild(el);
  const input = $("#pal-q");
  const update = () => { SHOWN = results(input.value); SEL = 0; draw(); };
  input.oninput = update;
  input.onkeydown = e => {
    if (e.key === "ArrowDown") { e.preventDefault(); SEL = Math.min(SEL + 1, SHOWN.length - 1); draw(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); SEL = Math.max(SEL - 1, 0); draw(); }
    else if (e.key === "Enter") { e.preventDefault(); run(SEL); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); paletteClose(); }
  };
  el.onmousedown = e => { if (e.target === el) paletteClose(); };
  $("#pal-list").onclick = e => { const b = e.target.closest(".pal-it"); if (b) run(Number(b.dataset.i)); };
  $("#pal-list").onmousemove = e => { const b = e.target.closest(".pal-it"); if (b && Number(b.dataset.i) !== SEL) { SEL = Number(b.dataset.i); $$(".pal-it", el).forEach(x => x.classList.toggle("on", x === b)); } };
  update();
  input.focus();
}

export function paletteClose() {
  $("#palette")?.remove();
  if (BACK && document.contains(BACK)) BACK.focus();
  BACK = null;
}
