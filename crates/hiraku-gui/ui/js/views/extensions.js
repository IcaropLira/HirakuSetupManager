// Módulos › Extensões locais: módulos do próprio usuário em <config>/extensions/<id>.
// Nenhuma roda sem permissão; a permissão mostra tudo o que ela pode fazer e cai
// sozinha quando algum arquivo da extensão muda.
import { closeModal, modal } from "../components/modal.js";
import { reload, render } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, esc } from "../core/dom.js";
import { icon } from "../core/icons.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";

let LIST = null, ERR = "", LOADING = false;

export function forgetExtensions() { LIST = null; }

async function load() {
  if (LOADING) return;
  LOADING = true;
  try { LIST = await call("extensions_list"); ERR = ""; } catch (e) { ERR = String(e); LIST = []; }
  LOADING = false;
  if (S.VIEW === "modules") render();
}

const STATE = {
  allowed: ["ok", "check", "permitida"],
  pending: ["warn", "shield-check", "precisa de permissão"],
  changed: ["warn", "triangle-alert", "mudou desde a permissão"],
  broken: ["err", "x", "com problema"],
};

/** O que a extensão pode fazer, em frases. `risk` marca o que pede mais atenção. */
export function permissionLines(p) {
  const out = [];
  for (const [pm, names] of Object.entries(p.packages || {}))
    out.push({ icon: "package", text: `Instalar pacotes pelo ${pm}: ${names.join(", ")}`, risk: ["apt", "dnf", "pacman", "zypper"].includes(pm) ? "pede a senha do sudo; pacotes podem rodar scripts como root" : "" });
  if ((p.downloads || []).length) out.push({ icon: "download", text: `Baixar de: ${p.downloads.join(", ")}` });
  if (p.remote_scripts) out.push({ icon: "triangle-alert", text: "Rodar um script baixado da internet", risk: "só no sync manual, nunca no agendado" });
  for (const c of p.commands || []) out.push({ icon: "terminal", text: `Rodar: ${c}`, risk: "roda com o seu usuário: leia o script antes de permitir" });
  if (p.root_commands) out.push({ icon: "lock", text: "Algum comando usa sudo", risk: "roda como administrador" });
  if ((p.files || []).length) out.push({ icon: "square-pen", text: `Escrever em: ${p.files.join(", ")}`, risk: p.outside_home ? "inclui lugares fora da sua pasta pessoal" : "" });
  if (!out.length) out.push({ icon: "check", text: "Nada além de ler o próprio manifest" });
  return out;
}

export function extensionsHTML() {
  if (!LIST) { load(); return `<div class="hx-sec">Extensões locais</div><p class="mut">Lendo as extensões…</p>`; }
  const head = `<div class="hx-sec">Extensões locais <span class="n">${LIST.length}</span></div>
    <div class="ex-intro"><p class="mut">Módulos seus, no mesmo formato dos oficiais, na pasta <code>extensions</code> da configuração do hiraku. Nenhuma roda antes de você ver o que ela pode fazer e permitir; se algum arquivo dela mudar, a permissão cai até você rever.</p>
    <div class="ex-acts"><button class="hx-btn sm" data-exnew>${icon("plus")} Nova extensão</button><button class="hx-btn ghost sm" data-exopen="">${icon("folder-open")} Abrir a pasta</button></div></div>`;
  if (ERR) return head + `<p class="err-t">${esc(ERR)}</p>`;
  if (!LIST.length) return head + `<div class="hx-panel mut ex-empty">Nenhuma extensão ainda. <b>Nova extensão</b> cria um esqueleto comentado para você editar.</div>`;
  const cards = LIST.map(e => {
    const [cls, ic, label] = STATE[e.state] || STATE.broken;
    const lines = e.state === "broken" ? [] : permissionLines(e.permissions);
    const risky = lines.some(l => l.risk);
    const act = e.state === "allowed"
      ? `<button class="hx-btn ghost sm" data-exrevoke="${esc(e.id)}">${icon("shield-off")} Retirar permissão</button>`
      : e.state === "broken" ? "" : `<button class="hx-btn sm" data-exreview="${esc(e.id)}">${icon("shield-check")} ${e.state === "changed" ? "Rever e permitir de novo" : "Ver e permitir"}</button>`;
    return `<article class="pj-card ex-card ${e.state === "allowed" && e.enabled ? "on" : ""}">
      <div class="pj-top"><span class="pj-tile lg-tile">${icon("puzzle")}</span><div class="pj-main"><b>${esc(e.name)}</b><small><code>${esc(e.id)}</code></small></div></div>
      ${e.description ? `<div class="pj-desc">${esc(e.description)}</div>` : ""}
      <div class="pj-tags"><span class="tag ${cls}">${icon(ic)} ${label}</span>${risky ? `<span class="tag warn">${icon("triangle-alert")} pede atenção</span>` : ""}${e.enabled ? `<span class="tag">habilitada</span>` : ""}</div>
      ${e.problem ? `<p class="ex-prob">${esc(e.problem)}</p>` : ""}
      ${lines.length ? `<ul class="ex-perm">${lines.slice(0, 3).map(l => `<li>${icon(l.icon)}<span>${esc(l.text)}</span></li>`).join("")}${lines.length > 3 ? `<li class="mut">e mais ${lines.length - 3}…</li>` : ""}</ul>` : ""}
      <div class="pj-foot"><div class="pj-act">${act}</div><div class="lnk-row"><button data-exopen="${esc(e.id)}">${icon("folder-open")} Abrir a pasta</button></div></div></article>`;
  }).join("");
  return head + `<div class="pj-grid">${cards}</div>`;
}

function reviewDialog(e) {
  return new Promise(res => {
    const lines = permissionLines(e.permissions);
    const p = modal(`<div class="st-head"><h2>Permitir «${esc(e.name)}»?</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
      <div class="st-pad"><p style="margin-top:0">${e.state === "changed" ? "Os arquivos desta extensão mudaram desde que você permitiu. Confira de novo o que ela pode fazer:" : "Esta extensão não é do registry oficial. Com permissão, quando estiver habilitada, ela pode:"}</p>
      <ul class="ex-perm big">${lines.map(l => `<li class="${l.risk ? "risk" : ""}">${icon(l.icon)}<span>${esc(l.text)}${l.risk ? `<small>${esc(l.risk)}</small>` : ""}</span></li>`).join("")}</ul>
      <p class="mut">A permissão vale para os arquivos como estão agora, em <code>${esc(e.dir)}</code>. <b>Volta:</b> Retirar permissão aqui, ou Desfazer no Histórico. O que ela já tiver instalado continua; para tirar, use Desinstalar.</p>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="exok">Permitir</button></div></div>`, "small");
    p.querySelectorAll("[data-x]").forEach(b => { b.onclick = () => { closeModal(); res(false); }; });
    $("#exok", p).onclick = () => { closeModal(); res(true); };
    $("#exok", p).focus();
  });
}

function newDialog() {
  return new Promise(res => {
    const p = modal(`<div class="st-head"><h2>Nova extensão</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
      <div class="st-pad"><p style="margin-top:0">Cria uma pasta com um <code>module.toml</code> comentado e um arquivo de exemplo. Depois é só editar e permitir aqui.</p>
      <label class="ex-field">Nome<input class="txt" id="exname" placeholder="Meu htop" autocomplete="off"></label>
      <label class="ex-field">Id (nome da pasta)<input class="txt" id="exid" placeholder="meu-htop" autocomplete="off" spellcheck="false"><small class="mut">Minúsculas, números e hífen. Não pode ser o de um módulo oficial.</small></label>
      <p class="err-t" id="exerr" hidden></p>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="exmk">Criar</button></div></div>`, "small");
    const name = $("#exname", p), id = $("#exid", p), err = $("#exerr", p);
    let touched = false;
    const slug = s => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 64);
    name.oninput = () => { if (!touched) id.value = slug(name.value); };
    id.oninput = () => { touched = true; };
    p.querySelectorAll("[data-x]").forEach(b => { b.onclick = () => { closeModal(); res(null); }; });
    $("#exmk", p).onclick = async () => {
      if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(id.value)) { err.hidden = false; err.textContent = "Id inválido: use minúsculas, números e hífen."; id.focus(); return; }
      try { const dir = await call("extension_new", { id: id.value, name: name.value }); closeModal(); res({ id: id.value, dir }); }
      catch (e) { err.hidden = false; err.textContent = String(e); }
    };
    name.focus();
  });
}

/** Cliques da seção. Devolve true se tratou. */
export async function extensionsClick(t) {
  const d = t.dataset;
  if (d.exreview) {
    const e = LIST.find(x => x.id === d.exreview);
    if (!e || !(await reviewDialog(e))) return true;
    try { toast(await call("extension_allow", { id: e.id })); } catch (err) { fail(err); }
    LIST = null; await reload(); return true;
  }
  if (d.exrevoke) {
    try { toast(await call("extension_revoke", { id: d.exrevoke })); } catch (err) { fail(err); }
    LIST = null; await reload(); return true;
  }
  if (d.exnew !== undefined) {
    const made = await newDialog();
    if (!made) return true;
    toast(`Extensão criada em ${made.dir}`);
    call("extension_open", { id: made.id }).catch(() => {});
    LIST = null; await reload(); return true;
  }
  if (d.exopen !== undefined) { call("extension_open", { id: d.exopen || null }).catch(fail); return true; }
  return false;
}
