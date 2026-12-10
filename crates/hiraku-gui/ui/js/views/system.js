// Página Sistema: o que abre no login (XDG autostart) e os serviços (systemd).
// Cada ação diz o que muda, e tudo vai para o Histórico com Desfazer.
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";
import { guessLogo, icon, logoTile } from "../core/icons.js";
import { hardwareHTML, startHardware } from "./hardware.js";
import { bindDevices, devicesHTML } from "./devices.js";
import { bindMaintenance, maintenanceHTML } from "./maintenance.js";

const T = { tab: "overview", scope: "user", q: "", running: false };
let STARTUP = null, STARTUP_ERR = "";
const SVC = { user: null, system: null }, SVC_ERR = { user: "", system: "" };

/** Lê de novo na próxima vez (depois de um Desfazer no Histórico). */
export function forgetSystem() { STARTUP = null; SVC.user = null; SVC.system = null; }

async function loadStartup(force = false) {
  if (STARTUP && !force) return;
  try { STARTUP = await call("startup_list"); STARTUP_ERR = ""; } catch (e) { STARTUP = []; STARTUP_ERR = String(e); }
}
async function loadServices(scope, force = false) {
  if (SVC[scope] && !force) return;
  try { SVC[scope] = await call("services_list", { system: scope === "system" }); SVC_ERR[scope] = ""; } catch (e) { SVC[scope] = []; SVC_ERR[scope] = String(e); }
}

const ORIGIN = { user: ["seu", ""], system: ["do sistema", ""], both: ["do sistema, ajustado por você", ""] };

function startupHTML() {
  if (!STARTUP) return '<p class="mut">Lendo…</p>';
  const rows = STARTUP.map(a => `<div class="sy-row ${a.applies ? "" : "off"}">${logoTile(guessLogo(a.id, a.name) || "ui:app-window", "sm", "ui:app-window")}
    <div class="sy-main"><b>${esc(a.name)}</b><span class="tag">${ORIGIN[a.origin]?.[0] || a.origin}</span>${a.applies ? "" : '<span class="tag" title="OnlyShowIn/NotShowIn: este item é para outra área de trabalho">não vale aqui</span>'}
      ${a.comment ? `<small class="mut">${esc(a.comment)}</small>` : ""}<code class="sy-exec" title="${esc(a.exec)}">${esc(a.exec)}</code></div>
    <div class="sy-acts">${a.origin === "user" ? `<button class="ap-more" data-strm="${esc(a.id)}">Tirar</button>` : ""}
      <label class="sw" title="${a.enabled ? "Abre no login" : "Não abre no login"}"><input type="checkbox" data-ston="${esc(a.id)}" ${a.enabled ? "checked" : ""} aria-label="${esc(a.name)} abre no login"><i></i></label></div></div>`).join("");
  return `<p class="mut sy-info">Programas que abrem sozinhos quando você entra. Desligar um do sistema grava um ajuste só seu em <code>~/.config/autostart</code> (o arquivo do sistema não muda). <b>Risco:</b> desligar um item do próprio desktop (teclado, notificações, sincronização) pode tirar essa função até você religar. <b>Desfazer:</b> no Histórico.</p>
    <div class="hx-cta" style="margin:0 0 12px"><button class="hx-btn" data-stadd>${icon("plus")} Adicionar um app…</button></div>
    ${STARTUP_ERR ? `<p class="err-t">${esc(STARTUP_ERR)}</p>` : rows || '<p class="mut">Nada abre sozinho no login.</p>'}`;
}

const svcState = u => u.active === "active" ? ["rodando", "ok"] : u.active === "failed" ? ["falhou", "warn"] : u.active === "activating" ? ["iniciando", ""] : ["parado", ""];
const BOOT = { enabled: "liga no login", disabled: "não liga sozinho", static: "liga quando outro precisa", masked: "bloqueado", indirect: "liga por outro", generated: "gerado", alias: "apelido" };

function servicesHTML() {
  const list = SVC[T.scope];
  const head = `<div class="ap-tools"><div class="seg"><button class="${T.scope === "user" ? "on" : ""}" data-syscope="user">Seus</button><button class="${T.scope === "system" ? "on" : ""}" data-syscope="system">Do sistema (só ver)</button></div>
    <input class="field ap-q" id="syq" type="search" placeholder="Filtrar serviços" aria-label="Filtrar serviços" value="${esc(T.q)}">
    <label class="sy-chk"><input type="checkbox" id="syrun" ${T.running ? "checked" : ""}> só os rodando</label></div>`;
  const info = T.scope === "user"
    ? '<p class="mut sy-info">Serviços do seu usuário (<code>systemctl --user</code>): não pedem senha e só afetam a sua sessão. <b>Risco:</b> parar um que você usa desliga a função dele (ex.: <code>pipewire</code> é o som). <b>Desfazer:</b> no Histórico, ou ligue de novo aqui.</p>'
    : '<p class="mut sy-info">Serviços do sistema, só para ver: mexer neles pede root e pode deixar o computador sem rede, som ou login. Se precisar, use <code>sudo systemctl</code> sabendo o que o serviço faz.</p>';
  if (!list) return head + info + '<p class="mut">Lendo…</p>';
  if (SVC_ERR[T.scope]) return head + info + `<p class="err-t">${esc(SVC_ERR[T.scope])}</p>`;
  return head + info + `<div id="sy-list">${svcRows()}</div>`;
}

function svcRows() {
  const q = T.q.toLowerCase();
  const rows = SVC[T.scope].filter(u => (!q || (u.unit + " " + u.description).toLowerCase().includes(q)) && (!T.running || u.active === "active"));
  if (!rows.length) return '<p class="mut">Nenhum serviço com esse filtro.</p>';
  const user = T.scope === "user";
  return rows.map(u => {
    const [st, cls] = svcState(u), name = u.unit.replace(/\.service$/, "");
    const canBoot = user && ["enabled", "disabled"].includes(u.state);
    const acts = !user ? "" : `${u.active === "active"
      ? `<button class="hx-btn ghost sm" data-svact="stop" data-unit="${esc(u.unit)}">Parar</button><button class="hx-btn ghost sm" data-svact="restart" data-unit="${esc(u.unit)}">Reiniciar</button>`
      : `<button class="hx-btn ghost sm" data-svact="start" data-unit="${esc(u.unit)}">Iniciar</button>`}${canBoot ? `<button class="hx-btn ghost sm" data-svact="${u.state === "enabled" ? "disable" : "enable"}" data-unit="${esc(u.unit)}">${u.state === "enabled" ? "Não ligar no login" : "Ligar no login"}</button>` : ""}`;
    return `<div class="sy-row"><span class="ic-tile sm ${u.active === "active" ? "on" : ""}">${icon(u.hiraku ? "refresh-cw" : "server-cog")}</span><div class="sy-main"><b>${esc(name)}</b><span class="tag ${cls}">${st}</span><span class="tag">${esc(BOOT[u.state] || u.state)}</span>${u.hiraku ? '<span class="tag acc">do Hiraku</span>' : ""}
      ${u.description ? `<small class="mut">${esc(u.description)}</small>` : ""}</div><div class="sy-acts">${acts}</div></div>`;
  }).join("");
}

export function viewSystem() {
  if (T.tab === "startup" && !STARTUP) loadStartup().then(() => rerender());
  if (T.tab === "services" && !SVC[T.scope]) loadServices(T.scope).then(() => rerender());
  return `<div class="hx-wrap one"><div class="hx-main">
    <section class="hx-hero sm"><div class="hx-hmain"><h2>Sistema</h2>
      <p class="mut">Como o computador está agora: hardware, manutenção, dispositivos, o que abre quando você entra e o que roda em segundo plano. Cada mudança diz o que faz e o que volta (pelo Histórico); o que pede senha avisa antes. A aparência da área de trabalho fica em Personalizar › Área de trabalho.</p></div></section>
    <div class="ap-tools"><div class="seg sy-tabs"><button class="${T.tab === "overview" ? "on" : ""}" data-sytab="overview">${icon("gauge")} Visão geral</button><button class="${T.tab === "maint" ? "on" : ""}" data-sytab="maint">${icon("wrench")} Manutenção</button><button class="${T.tab === "devices" ? "on" : ""}" data-sytab="devices">${icon("monitor-cog")} Dispositivos</button><button class="${T.tab === "startup" ? "on" : ""}" data-sytab="startup">${icon("rocket")} Inicialização${STARTUP ? ` (${STARTUP.filter(a => a.enabled && a.applies).length})` : ""}</button><button class="${T.tab === "services" ? "on" : ""}" data-sytab="services">${icon("server-cog")} Serviços</button></div>
      ${T.tab === "overview" ? '<small class="mut hw-live">atualiza a cada 2 s</small>' : T.tab === "devices" ? `<button class="hx-btn ghost sm" data-dvreload title="Ler de novo">${icon("rotate-cw")} Recarregar</button>` : T.tab === "maint" ? `<button class="hx-btn ghost sm" data-mtreload title="Verificar de novo">${icon("rotate-cw")} Verificar de novo</button>` : `<button class="hx-btn ghost sm" data-syreload title="Ler de novo">${icon("rotate-cw")} Recarregar</button>`}</div>
    <div class="cz-sec glass sy-body">${T.tab === "overview" ? `<div id="hw-body">${hardwareHTML()}</div>` : T.tab === "devices" ? `<div id="dv-body">${devicesHTML()}</div>` : T.tab === "maint" ? `<div id="mt-body">${maintenanceHTML()}</div>` : T.tab === "startup" ? startupHTML() : servicesHTML()}</div></div></div>`;
}

/** Abre uma aba da página (de outro lugar do app). */
export function systemTab(tab) { T.tab = tab; if (S.VIEW === "system") rerender(); else import("../core/app.js").then(m => m.go("system")); }

function rerender() { const v = $("#view"); if (S.VIEW !== "system" || !v) return; const y = v.scrollTop; v.innerHTML = viewSystem(); bindSystem(); v.scrollTop = y; }

export function bindSystem() {
  if (T.tab === "overview") startHardware();
  if (T.tab === "maint") bindMaintenance();
  if (T.tab === "devices") bindDevices();
  const q = $("#syq");
  if (q) q.oninput = () => { T.q = q.value.trim(); const l = $("#sy-list"); if (l) l.innerHTML = svcRows(); };
  const r = $("#syrun");
  if (r) r.onchange = () => { T.running = r.checked; const l = $("#sy-list"); if (l) l.innerHTML = svcRows(); };
  const body = $(".sy-body");
  if (body) body.onchange = async e => {
    const c = e.target.closest("[data-ston]"); if (!c) return;
    c.disabled = true;
    try { toast(await call("startup_set", { id: c.dataset.ston, on: c.checked })); } catch (err) { fail(err); }
    await after(() => loadStartup(true));
  };
}

async function after(load) { await load(); await reload(); }

function addDialog() {
  const p = modal(`<div class="st-head"><h2>Abrir no login</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad">
    <p class="mut" style="margin-top:0">Escolha um app instalado: ele passa a abrir quando você entra (grava em <code>~/.config/autostart</code>).</p>
    <input class="field" id="stq" type="search" placeholder="Buscar app" aria-label="Buscar app"><div class="sy-pick" id="stlist"><p class="mut">Lendo os apps…</p></div>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Fechar</button></div></div>`, "ap-dlg");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  let apps = [];
  const draw = () => {
    const q = ($("#stq", p).value || "").toLowerCase();
    const have = new Set((STARTUP || []).map(a => a.id));
    const list = apps.filter(a => !q || (a.name + " " + a.comment).toLowerCase().includes(q)).slice(0, 80);
    $("#stlist", p).innerHTML = list.length ? list.map(a => `<button class="sy-app" data-stpick="${esc(a.id)}" ${have.has(a.id) ? "disabled" : ""}>${logoTile(guessLogo(a.id, a.name) || "ui:app-window", "sm", "ui:app-window")}<span><b>${esc(a.name)}</b><small class="mut">${esc(have.has(a.id) ? "já está na inicialização" : a.comment || a.id)}</small></span></button>`).join("") : '<p class="mut">Nenhum app com esse nome.</p>';
  };
  $("#stq", p).oninput = draw;
  $("#stlist", p).onclick = async e => {
    const b = e.target.closest("[data-stpick]"); if (!b) return;
    b.disabled = true;
    try { toast(await call("startup_add", { id: b.dataset.stpick })); closeModal(); await after(() => loadStartup(true)); } catch (err) { fail(err); b.disabled = false; }
  };
  call("installed_apps").then(a => { apps = a; draw(); }).catch(e => { $("#stlist", p).innerHTML = `<p class="err-t">${esc(String(e))}</p>`; });
  setTimeout(() => $("#stq", p)?.focus(), 30);
}

/** Cliques da página. Devolve true se tratou. */
export async function systemClick(t) {
  const d = t.dataset;
  if (d.sytab) { T.tab = d.sytab; rerender(); return true; }
  if (d.syscope) { T.scope = d.syscope; rerender(); return true; }
  if (t.hasAttribute("data-syreload")) { if (T.tab === "startup") STARTUP = null; else SVC[T.scope] = null; rerender(); return true; }
  if (t.hasAttribute("data-stadd")) { addDialog(); return true; }
  if (d.strm) {
    t.disabled = true;
    try { toast(await call("startup_remove", { id: d.strm })); } catch (e) { fail(e); }
    await after(() => loadStartup(true)); return true;
  }
  if (d.svact) {
    t.disabled = true;
    try { toast(await call("service_action", { unit: d.unit, action: d.svact })); } catch (e) { fail(e); }
    await after(() => loadServices("user", true)); return true;
  }
  return false;
}
