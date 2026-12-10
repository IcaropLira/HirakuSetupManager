// Configurações (aparência, sistema, atalhos, sobre).
import { closeModal, modal } from "../components/modal.js";
import { applyUI, reload } from "../core/app.js";
import { checkAppUpdate } from "../core/appupdate.js";
import { call } from "../core/backend.js";
import { ACCS, applogo, MODES, THEMES } from "../core/consts.js";
import { $, $$, esc } from "../core/dom.js";
import { S, saveUI, UI } from "../core/state.js";
import { fail, toast } from "../core/util.js";
import { rootLogOpen, sudoConsent, sudoDialog, sudoRefresh, sudoRow } from "../dialogs/sudo.js";
import { uninstallAppDialog, uninstallDialog } from "../dialogs/uninstall.js";
import { wzOpen } from "./wizard.js";
import { icon } from "../core/icons.js";

export function settingsOpen(tab) {
  if (tab) S.ST_TAB = tab;
  const p = modal(`<div class="st-head"><h2>Configurações</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-main"><div class="st-rail">${[["look", "Aparência"], ["system", "Sistema"], ["keys", "Atalhos"], ["about", "Sobre"]].map(([k, t]) => `<button data-tab="${k}" class="${k === S.ST_TAB ? "on" : ""}">${t}</button>`).join("")}</div>
    <div class="st-body" id="stb"></div></div>`);
  $("[data-x]", p).onclick = closeModal;
  $$("[data-tab]", p).forEach(b => b.onclick = () => { S.ST_TAB = b.dataset.tab; settingsOpen(); });
  const body = $("#stb");
  if (S.ST_TAB === "look") {
    body.innerHTML = `<div class="st-sec">Tema</div><div class="th-grid">${THEMES.map(([k, n, bg, pn, ac]) => `<button class="th-card ${UI.theme === k ? "on" : ""}" data-theme="${k}"><div class="th-prev" style="background:${bg}"><i style="background:${pn};width:80%"></i><i style="background:${ac};width:25%"></i></div><span>${n}</span></button>`).join("")}</div>
      <div class="st-row"><div class="st-lbl"><b>Cor de destaque</b><small>Substitui a cor do tema</small></div><div class="acc-sw">${ACCS.map(c => `<button data-acc="${c}" class="${(UI.accent || "") === c ? "on" : ""}" style="background:${c || "conic-gradient(from 0deg,#c2577f,#7a6db0,#3a86c8,#3f9d77,#d9822b,#c2577f)"}" title="${c || "do tema"}"></button>`).join("")}<input type="color" id="accpick" value="${UI.accent || "#c2577f"}"></div></div>
      <div class="st-row"><div class="st-lbl"><b>Fonte dos títulos</b></div><div class="seg">${[["serif", "Serifada"], ["book", "Livro"], ["sans", "Sans"], ["mono", "Mono"]].map(([k, t]) => `<button data-font="${k}" class="${UI.font === k ? "on" : ""}">${t}</button>`).join("")}</div></div>`;
    body.onclick = e => {
      const t = e.target.closest("[data-theme],[data-acc],[data-font]");
      if (!t) return;
      if (t.dataset.theme) UI.theme = t.dataset.theme;
      if ("acc" in t.dataset) UI.accent = t.dataset.acc;
      if (t.dataset.font) UI.font = t.dataset.font;
      saveUI(); applyUI(); settingsOpen();
    };
    $("#accpick").oninput = e => { UI.accent = e.target.value; saveUI(); applyUI(); };
  } else if (S.ST_TAB === "system") {
    const m = S.SNAP.settings.mode || null;
    body.innerHTML = `<div class="st-sec">Instalação</div>
      <div class="st-row col"><div class="st-lbl"><b>Modo</b><small>Onde e como os programas são instalados.</small></div><div class="opt-grid">${MODES.map(([k, t, d, ic]) => `<button class="opt ${m === k ? "on" : ""}" data-mode="${k ?? ""}"><span class="ic">${ic}</span><b>${t}</b><small>${d}</small>${k === "system" && !S.INFO.can_root ? '<span class="warn">sudo não detectado nesta máquina</span>' : ""}</button>`).join("")}</div></div>
      ${sudoRow()}
      <div class="st-sec">Este app</div>
      <div class="st-row"><div class="st-lbl"><b>Mostrar o que vai mudar antes de sincronizar</b><small>Antes de cada sync, uma simulação mostra o que seria instalado e cada arquivo que mudaria (com o diff). Você confirma ou desiste. O "Aplicar ao vivo" do Personalizar não passa por aqui.</small></div><label class="sw"><input type="checkbox" id="reviewpref" ${UI.review ? "checked" : ""}><i></i></label></div>
      <div class="st-row"><div class="st-lbl"><b>Atualizar o app sozinho</b><small>Procura versão nova ao abrir e a cada 6 h, baixa em segundo plano e só pede para reiniciar.</small></div><label class="sw"><input type="checkbox" id="autoapp" ${UI.autoApp !== false ? "checked" : ""}><i></i></label></div>
      <div class="st-row"><div class="st-lbl"><b>Arquivo de configurações</b><small style="font-family:var(--mono)">${esc(S.INFO.settings_file)}</small></div><button class="hx-btn ghost sm" id="od">Abrir pasta</button></div>
      <div class="st-row"><div class="st-lbl"><b>Refazer a instalação</b><small>Abre o assistente com as escolhas atuais.</small></div><button class="hx-btn ghost sm" id="rw">Abrir assistente</button></div>
      <div class="st-sec">Desinstalar</div>
      <div class="st-row"><div class="st-lbl"><b>Desinstalar tudo</b><small>Tira as configurações, plugins e programas que o hiraku instalou; os arquivos de antes do hiraku voltam. O app continua.</small></div><button class="hx-btn ghost sm danger" id="un-all">Desinstalar tudo</button></div>
      <div class="st-row"><div class="st-lbl"><b>Desinstalar o Hiraku Setup Manager</b><small>Desinstala tudo, apaga os dados do app (opções, registry, agendamento) e remove o próprio app.</small></div><button class="hx-btn ghost sm danger" id="un-app">Desinstalar o app</button></div>`;
    body.onclick = async e => {
      const t = e.target.closest("[data-mode]");
      if (t) { try { await call("set_mode", { mode: t.dataset.mode || null }); toast("Modo salvo. Vale no próximo sync."); } catch (err) { fail(err); } await reload(); settingsOpen(); }
    };
    const sw = $("#sudosave");
    if (sw) sw.onchange = async e => {
      const on = e.target.checked;
      e.target.checked = !on; // só muda de verdade se o sudo aceitar
      if (on ? await sudoConsent() : await sudoDialog([], { forget: true })) await reload();
      settingsOpen();
    };
    if ($("#sd-fix")) $("#sd-fix").onclick = async () => { if (await sudoConsent()) await reload(); settingsOpen(); };
    if ($("#sd-show")) $("#sd-show").onclick = () => sudoConsent(true);
    if ($("#sd-log")) $("#sd-log").onclick = rootLogOpen;
    // A regra é consultada no sudo (leva um instante): mostra o estado quando chegar.
    if (sw && !S.SUDO) sudoRefresh().then(() => { if (S.ST_TAB === "system" && $("#sudosave")) settingsOpen(); });
    $("#un-all").onclick = () => uninstallDialog([]);
    $("#un-app").onclick = () => uninstallAppDialog();
    $("#od").onclick = () => call("open_config_dir").catch(fail);
    $("#autoapp").onchange = e => { UI.autoApp = e.target.checked; saveUI(); };
    $("#reviewpref").onchange = e => { UI.review = e.target.checked; saveUI(); };
    $("#rw").onclick = () => { closeModal(); wzOpen(false); };
  } else if (S.ST_TAB === "keys") {
    body.innerHTML = `<div class="st-sec">Atalhos</div>${[["Ctrl+K", "Buscar qualquer opção, tema, estilo ou ação"], ["Ctrl+S", "Sincronizar tudo"], ["Ctrl+Shift+S", "Ver o que vai mudar (simular, sem fazer nada)"], ["Ctrl+1…9", "Início, Módulos, Personalizar, Conflitos, Atualizações, Histórico, Perfis, Apps, Sistema"], ["Ctrl+,", "Configurações"], ["Ctrl+Shift+L", "Alternar claro/escuro"], ["Esc", "Fechar janela"]].map(([k, t]) => `<div class="st-row"><span>${t}</span><kbd class="tag">${k}</kbd></div>`).join("")}`;
  } else {
    body.innerHTML = `<div style="display:flex;gap:18px;align-items:center;padding:20px 0"><div style="width:96px;height:96px">${applogo()}</div><div><h2 style="margin:0;font:700 24px var(--serif)">Hiraku Setup Manager</h2><p class="mut" style="margin:4px 0">v${esc(S.INFO.version)} · Criado por Ícaro Pinto Lira</p><p class="mut" style="margin:0">Instala kitty, tmux, Vim/Neovim, o shell e utilitários — e depois mantém tudo em dia e configurável.</p></div></div>
      <div class="st-row"><span>Registry</span><span class="mut">v${S.INFO.registry_version} (${esc(S.INFO.registry_source)})</span></div><div class="st-row"><span>Estado</span><span class="mut" style="font-family:var(--mono);font-size:12px">${esc(S.INFO.state_dir)}</span></div>
      <div class="hx-cta"><button class="hx-btn" id="au">Verificar atualizações</button></div>`;
    $("#au").onclick = () => checkAppUpdate(true);
  }
}

// Atualização do próprio app (tauri-plugin-updater, releases do GitHub).
// Automático: procura ao abrir e a cada 6 h, baixa em segundo plano e pergunta só
// na hora de reiniciar (no Windows o instalador fecha o app, então nunca instala sem
// você clicar).
