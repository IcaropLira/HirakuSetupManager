// Lembrar o sudo: estado, consentimento, registro de root e pedido de senha.
import { closeModal, modal } from "../components/modal.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";
import { icon } from "../core/icons.js";

// "Lembrar o sudo": regra do sudoers que deixa instalar sem senha SÓ os pacotes do
// registry, um comando exato por pacote. Ligar tem consentimento próprio (sudoConsent),
// separado do pedido de senha na hora de instalar.
export function sudoRow() {
  if (S.INFO.os !== "linux" || !S.INFO.pkg_needs_root || S.INFO.is_root) return "";
  if (!S.INFO.can_root) return `<div class="st-row"><div class="st-lbl"><b>Senha do sudo</b><small>Esta máquina não tem sudo para você: use o modo "Só no meu usuário" e tudo vai para ~/.local, sem senha.</small></div></div>`;
  const st = S.SUDO?.status, on = S.SUDO ? st.on : S.INFO.sudo_saved;
  const state = !S.SUDO ? "verificando a regra…"
    : st.wide ? "ligado, com a regra antiga e ampla"
    : on ? `ligado: ${st.covered.length} pacote(s) sem senha` : "desligado: instalar pede senha";
  let note = "";
  if (S.SUDO && st.wide) note = `<div class="sd-note warn"><b>A regra gravada por uma versão antiga é ampla demais.</b> Ela deixa instalar <i>qualquer</i> pacote sem senha, até um arquivo <code>.deb</code>/<code>.rpm</code> qualquer — ou seja, qualquer programa seu poderia rodar algo como root. Troque pela regra restrita (só os pacotes do hiraku).<div class="sd-act"><button class="hx-btn sm" id="sd-fix">Trocar pela regra restrita</button></div></div>`;
  else if (S.SUDO && on && st.missing.length) note = `<div class="sd-note">Pacotes novos no registry ainda pedem senha: <code>${st.missing.map(esc).join("</code> <code>")}</code>.<div class="sd-act"><button class="hx-btn ghost sm" id="sd-fix">Atualizar a regra</button></div></div>`;
  return `<div class="st-row col"><div class="sd-top"><div class="st-lbl"><b>Lembrar a senha do sudo</b><small>Deixa o hiraku instalar os pacotes dele sem pedir senha. A senha não é guardada: uma regra em /etc/sudoers.d libera só esses pacotes, um por um. O resto do sudo continua pedindo senha.</small><small class="sd-state ${st?.wide ? "warn" : on ? "ok" : ""}">${state}</small></div><label class="sw"><input type="checkbox" id="sudosave" ${on ? "checked" : ""}><i></i></label></div>
    ${note}<div class="sd-act"><button class="hx-btn ghost sm" id="sd-show" ${S.SUDO ? "" : "disabled"}>Ver a regra e os pacotes</button><button class="hx-btn ghost sm" id="sd-log">Registro de ações com root</button></div></div>`;
}
export async function sudoRefresh() {
  try { S.SUDO = await call("sudo_status"); S.INFO.sudo_saved = !!S.SUDO.status?.on; } catch { S.SUDO = null; }
}
// Consentimento: o que a regra libera, o risco, o texto exato e como desfazer.
// `ro` = só mostrar (sem gravar). Resolve true se a regra foi gravada.
export function sudoConsent(ro = false) {
  const R = S.SUDO; // regra: { available, pm, file, rule, packages, status }
  if (!R || !R.available) { toast("Aqui não há o que lembrar: o gerenciador de pacotes não pede sudo."); return Promise.resolve(false); }
  if (!R.rule) { fail(`Não consegui montar a regra (o ${R.pm} está fora de /usr/bin?).`); return Promise.resolve(false); }
  const st = R.status;
  return new Promise(resolve => {
    const p = modal(`<div class="st-head"><h2>${ro ? "Regra do sudo" : "Lembrar a senha do sudo"}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
      <div class="st-pad sd-consent">
        <p style="margin-top:0">${ro && st.on ? "A regra ligada" : "A regra"} deixa você instalar <b>sem senha só estes ${R.packages.length} pacotes</b> do ${esc(R.pm)} — os que os módulos do hiraku usam. Um comando exato por pacote, sem curinga: um arquivo <code>.deb</code>/<code>.rpm</code> ou qualquer outro pacote continua pedindo senha.</p>
        <div class="sd-pk">${R.packages.map(k => `<span class="tag ${st.on && !st.wide && st.missing.includes(k) ? "warn" : ""}">${esc(k)}</span>`).join("")}</div>
        <div class="sd-note warn"><b>O que você está liberando.</b> Qualquer programa que rode como você poderá instalar esses pacotes sem perguntar, e instalar um pacote roda os scripts de instalação dele como root. Os pacotes vêm do repositório oficial da sua distro, mas é um privilégio real: ligue só numa máquina sua.</div>
        <details><summary>Ver o texto exato que vai para <code>${esc(R.file)}</code></summary><pre class="sd-rule">${esc(R.rule)}</pre></details>
        <p class="mut" style="font-size:12.5px">Para desfazer: desligue aqui, rode <code>hiraku sudo forget</code> ou apague o arquivo com <code>sudo rm ${esc(R.file)}</code>. Toda ação feita com root fica no registro (Configurações › Sistema).</p>
        ${ro ? "" : `<label class="chk"><input type="checkbox" id="sd-ok"> Entendi o que a regra libera e quero gravá-la</label>
        <input class="field" type="password" id="pw" placeholder="sua senha do sudo" autocomplete="current-password" disabled>
        <div class="err-t" id="pwerr"></div><small class="mut">A senha vai direto para o <code>sudo</code> (para gravar a regra) e não é guardada.</small>`}
        <div class="hx-cta" style="justify-content:flex-end">${ro ? '<button class="hx-btn" data-x>Fechar</button>' : '<button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="pwok" disabled>Gravar a regra</button>'}</div></div>`, "wide");
    const done = v => { closeModal(); resolve(v); };
    $$("[data-x]", p).forEach(b => b.onclick = () => done(false));
    if (ro) return;
    const ok = $("#sd-ok"), pw = $("#pw"), go = $("#pwok");
    ok.onchange = () => { pw.disabled = go.disabled = !ok.checked; if (ok.checked) pw.focus(); };
    const save = async () => {
      if (!ok.checked) return;
      go.disabled = true;
      try { toast(await call("sudo_remember", { password: pw.value, on: true })); await sudoRefresh(); done(true); }
      catch (e) { $("#pwerr").textContent = String(e); go.disabled = false; pw.select(); }
    };
    go.onclick = save;
    pw.onkeydown = e => { if (e.key === "Enter") save(); if (e.key === "Escape") done(false); };
  });
}
export async function rootLogOpen() {
  let lines = [];
  try { lines = await call("root_log"); } catch (e) { return fail(e); }
  const p = modal(`<div class="st-head"><h2>Registro de ações com root</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><p class="mut" style="margin-top:0">Tudo o que o hiraku fez com sudo nesta máquina: instalar pacotes, gravar ou apagar a regra, hooks com root. Hora em UTC, mais recente embaixo.</p>
    ${lines.length ? `<pre class="sd-rule sd-log">${lines.map(esc).join("\n")}</pre>` : '<p class="mut">Nada ainda.</p>'}
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn" data-x>Fechar</button></div></div>`, "wide");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  const pre = $(".sd-log", p); if (pre) pre.scrollTop = pre.scrollHeight;
}
// Senha na hora de instalar (ou para apagar a regra: mode.forget). Lembrar a senha
// não é oferecido aqui: tem consentimento próprio em Configurações.
export function sudoDialog(mods, mode = {}) {
  const what = mode.forget ? "Para apagar a regra e voltar a pedir a senha ao instalar, confirme uma última vez."
    : mods.length ? `Para instalar com o gerenciador de pacotes do sistema: <b>${esc(mods.join(", "))}</b>.`
    : "Para continuar com permissão de administrador.";
  const hint = !mode.forget && S.INFO.os === "linux" && S.INFO.pkg_needs_root && !S.INFO.sudo_saved ? ' Para não digitar sempre, veja "Lembrar a senha do sudo" em Configurações › Sistema.' : "";
  return new Promise(resolve => {
    const p = modal(`<div class="st-head"><h2>Senha de administrador</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
      <div class="st-pad"><p class="mut" style="margin-top:0">${what}</p>
      <input class="field" type="password" id="pw" placeholder="sua senha do sudo" autocomplete="current-password">
      <div class="err-t" id="pwerr"></div><small class="mut">A senha vai direto para o <code>sudo</code> e não é guardada.${hint} Prefere sem sudo? Mude o modo para "Só no meu usuário".</small>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="pwok">${mode.forget ? "Apagar a regra" : "Continuar"}</button></div></div>`, "small");
    const done = v => { closeModal(); resolve(v); };
    $$("[data-x]", p).forEach(b => b.onclick = () => done(false));
    const go = async () => {
      $("#pwok").disabled = true;
      const password = $("#pw").value;
      try {
        if (mode.forget) { toast(await call("sudo_remember", { password, on: false })); await sudoRefresh(); }
        else await call("sudo_auth", { password });
        done(true);
      } catch (e) { $("#pwerr").textContent = String(e); $("#pwok").disabled = false; $("#pw").select(); }
    };
    $("#pwok").onclick = go;
    $("#pw").onkeydown = e => { if (e.key === "Enter") go(); if (e.key === "Escape") done(false); };
    setTimeout(() => $("#pw").focus(), 30);
  });
}
