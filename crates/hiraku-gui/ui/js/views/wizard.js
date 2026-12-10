// Assistente da primeira execução.
import { customHTML, hydrateCustom, setLocalOption } from "../components/options.js";
import { go, reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { applogo, EDITORS, MODES, RECOMMENDED, UPDATES } from "../core/consts.js";
import { icon } from "../core/icons.js";
import { $, esc } from "../core/dom.js";
import { S, saveUI, UI } from "../core/state.js";
import { runSync } from "../core/sync.js";
import { catalog, fail, modInfo, toast, withDeps } from "../core/util.js";

// Seções que o passo "Aparência" do assistente mostra (o resto fica em Personalizar).
export const WZ_LOOK_SECTIONS = new Set(["Aparência", "Estilo", "Tema e cores", "Cores e fundo", "Fonte"]);
export const WZ_STEPS = [["mode", "Permissões"], ["editor", "Editor"], ["modules", "O que instalar"], ["look", "Aparência"], ["updates", "Atualizações"], ["review", "Revisar e instalar"]];
export function wzOpen(first) {
  const s = JSON.parse(JSON.stringify(S.SNAP.settings));
  const sup = catalog().filter(m => m.supported).map(m => m.id);
  if (first) s.modules = RECOMMENDED.filter(id => sup.includes(id));
  S.WZ = { step: 0, first, draft: s, every: first ? 86400 : S.SNAP.scheduled ? UI.every : null };
  let w = $("#wz");
  if (!w) { w = document.createElement("div"); w.id = "wz"; w.className = "wz"; document.body.appendChild(w); }
  wzRender();
}
export function wzClose() { S.WZ = null; $("#wz")?.remove(); }
export function wzSteps() { return WZ_STEPS.filter(([k]) => k !== "look" || catalog().some(m => withDeps(S.WZ.draft.modules).includes(m.id) && m.options.length)); }
export function wzRender() {
  const w = $("#wz"), steps = wzSteps(), cur = steps[S.WZ.step][0], d = S.WZ.draft;
  const rail = `<div class="wz-rail"><div class="lg">${applogo()}</div><h1>${S.WZ.first ? "Bem-vindo ao Hiraku" : "Refazer instalação"}</h1>
    ${steps.map(([k, t], i) => `<button class="wz-step ${i === S.WZ.step ? "on" : i < S.WZ.step ? "done" : ""}" data-wzgo="${i}"><i>${i < S.WZ.step ? "✓" : i + 1}</i>${t}</button>`).join("")}
    <div class="foot">${esc(S.INFO.env_label)}<br>Nada é gravado até o último passo.</div></div>`;
  let title = "", sub = "", body = "";
  if (cur === "mode") {
    title = S.WZ.first ? "Vamos montar seu setup" : "Permissões";
    sub = "kitty, tmux, Vim/Neovim, o shell e utilitários — instalados agora e mantidos em dia depois. Primeiro: você tem acesso a sudo nesta máquina?";
    body = `<div class="opt-grid">${MODES.map(([k, t, dd, ic]) => `<button class="opt ${(d.mode || null) === k ? "on" : ""}" data-wzmode="${k ?? ""}"><span class="ic">${ic}</span><b>${t}</b><small>${dd}</small>${k === "system" && !S.INFO.can_root ? '<span class="warn">sudo não detectado</span>' : ""}</button>`).join("")}</div>`;
  } else if (cur === "editor") {
    title = "Qual editor?"; sub = "Os dois usam os mesmos atalhos, temas e templates.";
    const has = id => d.modules.includes(id);
    const sel = EDITORS.findIndex(([, ids]) => ids.length === ["vim", "nvim"].filter(has).length && ids.every(has));
    body = `<div class="opt-grid">${EDITORS.map(([t, ids, dd, ic], i) => `<button class="opt ${i === sel ? "on" : ""}" data-wzed="${i}"><span class="ic">${ic}</span><b>${t}</b><small>${dd}</small></button>`).join("")}</div>`;
  } else if (cur === "modules") {
    const mods = catalog().filter(m => m.supported);
    const all = mods.every(m => d.modules.includes(m.id));
    title = "O que instalar?"; sub = `${d.modules.length} marcados. Dependências entram sozinhas.`;
    body = `<div class="bar"><button class="chip" data-wzall>${all ? "Desmarcar tudo" : "Marcar tudo"}</button><button class="chip" data-wzrec>Recomendado</button></div>
      <div class="mod-grid">${mods.map(m => `<button class="mod ${d.modules.includes(m.id) ? "on" : ""}" data-wzmod="${m.id}"><span class="ck">${d.modules.includes(m.id) ? "✓" : ""}</span><span><b>${esc(m.name)}</b><small>${esc(m.description)}</small>${m.requires.length ? `<span class="dep">+ ${esc(m.requires.join(", "))}</span>` : ""}</span></button>`).join("")}</div>`;
  } else if (cur === "look") {
    title = "Deixe com a sua cara"; sub = "Dá para mudar tudo isso depois em Personalizar — e ver na hora.";
    const ids = withDeps(d.modules);
    body = customHTML(catalog().filter(m => ids.includes(m.id)), d, { wizard: true });
  } else if (cur === "updates") {
    title = "Atualizações automáticas"; sub = "O hiraku pode buscar versões novas dos programas e das configs sozinho, em segundo plano.";
    body = `<div class="opt-grid">${UPDATES.map(([v, t, dd]) => `<button class="opt ${S.WZ.every === v ? "on" : ""}" data-wzevery="${v ?? ""}"><span class="ic">${icon(v ? "refresh-cw" : "clock")}</span><b>${t}</b><small>${dd}</small></button>`).join("")}</div>
      <p class="mut" style="max-width:720px">Programas com versão fixada não mudam. Se você editou um arquivo que o hiraku também quer mudar, ele vira um conflito para você decidir — nada é sobrescrito.</p>`;
  } else {
    title = "Tudo pronto"; sub = "Confira e instale. Depois disso esta janela vira o seu hub de configuração.";
    const ids = withDeps(d.modules), extra = ids.filter(i => !d.modules.includes(i));
    const opts = Object.entries(d.options || {}).flatMap(([m, o]) => Object.entries(o).map(([k, v]) => `${m}.${k} = ${v}`));
    body = `<dl class="sum glass"><dt>Modo</dt><dd>${MODES.find(x => x[0] === (d.mode || null))[1]}</dd>
      <dt>Módulos</dt><dd>${d.modules.length ? esc(d.modules.join(", ")) : '<span class="warn">nenhum — volte e escolha algo</span>'}${extra.length ? `<br><small class="mut">+ dependências: ${esc(extra.join(", "))}</small>` : ""}</dd>
      <dt>Personalização</dt><dd>${opts.length ? esc(opts.join(" · ")) : "padrões"}</dd>
      <dt>Atualizações</dt><dd>${UPDATES.find(x => x[0] === S.WZ.every)[1]}</dd>
      <dt>Arquivo</dt><dd style="font:12px var(--mono)">${esc(S.INFO.settings_file)}</dd></dl>`;
  }
  const last = S.WZ.step === steps.length - 1;
  w.innerHTML = `${rail}<div class="wz-main"><h2>${title}</h2><p>${sub}</p><div class="wz-body" id="wzb">${body}</div>
    <div class="wz-foot"><span class="sp">Passo ${S.WZ.step + 1} de ${steps.length}</span>
    <button class="hx-btn ghost" id="wzx">${S.WZ.first ? "Pular por agora" : "Cancelar"}</button>
    ${S.WZ.step ? '<button class="hx-btn ghost" id="wzb-back">Voltar</button>' : ""}
    <button class="hx-btn" id="wzn" ${last && !d.modules.length ? "disabled" : ""}>${last ? "Instalar agora" : "Continuar"}</button></div></div>`;
  if (cur === "look") hydrateCustom($("#wzb"), d, (spec, v) => setLocalOption(d, spec, v));
  w.onclick = e => {
    const t = e.target.closest("[data-wzgo],[data-wzmode],[data-wzed],[data-wzmod],[data-wzall],[data-wzrec],[data-wzevery]");
    if (!t) return;
    const x = t.dataset;
    if (x.wzgo !== undefined) { if (Number(x.wzgo) < S.WZ.step) { S.WZ.step = Number(x.wzgo); wzRender(); } return; }
    if (x.wzmode !== undefined) d.mode = x.wzmode || undefined;
    if (x.wzed !== undefined) { const want = EDITORS[Number(x.wzed)][1]; ["vim", "nvim"].forEach(id => { d.modules = d.modules.filter(m => m !== id); if (want.includes(id) && modInfo(id)?.supported) d.modules.push(id); }); }
    if (x.wzmod) d.modules = d.modules.includes(x.wzmod) ? d.modules.filter(m => m !== x.wzmod) : [...d.modules, x.wzmod];
    if (x.wzall !== undefined) { const mods = catalog().filter(m => m.supported).map(m => m.id); d.modules = mods.every(id => d.modules.includes(id)) ? [] : mods; }
    if (x.wzrec !== undefined) d.modules = RECOMMENDED.filter(id => modInfo(id)?.supported);
    if (x.wzevery !== undefined) S.WZ.every = x.wzevery ? Number(x.wzevery) : null;
    wzRender();
  };
  $("#wzx").onclick = () => { wzClose(); if (S.WZ === null) toast(S.INFO.first_run ? "Assistente fechado sem gravar. Reabra em Ir → Refazer instalação." : "Nada mudou."); };
  if ($("#wzb-back")) $("#wzb-back").onclick = () => { S.WZ.step--; wzRender(); };
  $("#wzn").onclick = async () => {
    if (!last) { S.WZ.step++; wzRender(); $(".wz-main").scrollTop = 0; return; }
    const settings = JSON.parse(JSON.stringify(d));
    if (!settings.mode) delete settings.mode;
    $("#wzn").disabled = true;
    try {
      await call("save_settings", { settings });
      const note = await call("set_schedule", { every: S.WZ.every }).catch(e => "agendamento não configurado: " + e);
      if (S.WZ.every) { UI.every = S.WZ.every; saveUI(); }
      toast("Configurações gravadas · " + note);
    } catch (e) { $("#wzn").disabled = false; return fail(e); }
    wzClose();
    await reload();
    go("home");
    runSync(null);
  };
}
