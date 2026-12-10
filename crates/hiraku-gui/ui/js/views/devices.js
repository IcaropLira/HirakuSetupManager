// Sistema › Dispositivos: telas (com volta automática se não confirmar), perfil de
// energia, áudio, mouse/touchpad/teclado (configurações do GNOME, com Desfazer),
// mouses de jogo (Piper/ratbag) e iluminação RGB (OpenRGB). Cada ação diz o que muda.
import { control } from "../components/desktop-look.js";
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { icon, logoTile } from "../core/icons.js";
import { fail, toast } from "../core/util.js";

const KEEP_S = 15;
let OV = null, ERR = "", BUSY = "";
const DRAFT = new Map();   // tela -> { mode: "WxH", rate, rotation, scale }

const ROT = { normal: "Normal", left: "Girada à esquerda", inverted: "De cabeça para baixo", right: "Girada à direita" };
const PROFILE = {
  "power-saver": ["Economia", "Menos calor e barulho, a bateria dura mais. O computador fica mais lento em tarefas pesadas."],
  balanced: ["Equilibrado", "O padrão: rápido quando precisa, econômico parado."],
  performance: ["Desempenho", "O processador fica no máximo. Mais calor, ventoinha e gasto de bateria."],
};
const SCALES = [1, 1.25, 1.5, 1.75, 2];
const DPIS = [400, 800, 1200, 1600, 2400, 3200];

/** Lê tudo de novo na próxima vez (depois de um Desfazer ou de mudar algo). */
export function forgetDevices() { OV = null; }
/** As configurações do GNOME desta aba (para o editor de layouts do teclado). */
export function deviceSettings() { return OV?.settings || []; }

export async function loadDevices(force = false) {
  if (OV && !force) return;
  try { OV = await call("devices_overview"); ERR = ""; } catch (e) { ERR = String(e); OV = null; }
}

const modeKey = m => `${m.width}x${m.height}`;
const hz = r => r ? `${Math.round(r * 100) / 100} Hz`.replace(".00", "") : "";

function draftOf(d) {
  if (!DRAFT.has(d.name)) DRAFT.set(d.name, { mode: `${d.width}x${d.height}`, rate: d.refresh, rotation: d.rotation, scale: d.scale ?? null });
  return DRAFT.get(d.name);
}
function specOf(d, w) {
  const [W, H] = w.mode.split("x");
  return `${W}x${H}@${Number(w.rate || 0).toFixed(2)}|${w.rotation}|${d.x},${d.y}|${w.scale ?? ""}|on`;
}

function displayHTML(D, d) {
  const w = draftOf(d);
  const mode = d.modes.find(m => modeKey(m) === w.mode) || d.modes[0];
  const head = `<div class="dv-dh">${logoTile("ui:monitor", "sm", "ui:monitor")}<div><b>${esc(d.name)}</b>${d.primary ? ' <span class="tag acc">principal</span>' : ""}${d.enabled ? "" : ' <span class="tag">desligada</span>'}
    <small class="mut">${d.enabled ? `${d.width}×${d.height}${d.refresh ? ` · ${hz(d.refresh)}` : ""}${d.rotation !== "normal" ? ` · ${ROT[d.rotation] || d.rotation}` : ""}${d.scale ? ` · escala ${d.scale}×` : ""}` : "conectada, mas sem imagem"}</small></div></div>`;
  if (!D.can_change || !d.modes.length) return `<article class="dv-disp">${head}</article>`;
  const changed = specOf(d, w) !== specOf(d, { mode: `${d.width}x${d.height}`, rate: d.refresh, rotation: d.rotation, scale: d.scale ?? null }) || !d.enabled;
  const rates = (mode?.rates || []).filter(r => r > 0);
  return `<article class="dv-disp">${head}
    <div class="dv-grid">
      <label>Resolução<select class="field" data-dvmode="${esc(d.name)}">${d.modes.map(m => `<option value="${modeKey(m)}" ${modeKey(m) === w.mode ? "selected" : ""}>${m.width}×${m.height}${m.preferred ? " (ideal)" : ""}</option>`).join("")}</select></label>
      ${rates.length ? `<label>Atualização<select class="field" data-dvrate="${esc(d.name)}">${rates.map(r => `<option value="${r}" ${Math.abs(r - w.rate) < 0.05 ? "selected" : ""}>${hz(r)}</option>`).join("")}</select></label>` : ""}
      <label>Rotação<select class="field" data-dvrot="${esc(d.name)}">${Object.entries(ROT).map(([k, v]) => `<option value="${k}" ${k === w.rotation ? "selected" : ""}>${v}</option>`).join("")}</select></label>
      ${D.backend === "kscreen" || d.scale != null ? `<label>Escala<select class="field" data-dvscale="${esc(d.name)}">${[...new Set([...SCALES, ...(w.scale ? [w.scale] : [])])].sort((a, b) => a - b).map(s => `<option value="${s}" ${s === w.scale ? "selected" : ""}>${Math.round(s * 100)}%</option>`).join("")}</select></label>` : ""}
    </div>
    <div class="dv-foot"><small class="mut">${icon("undo-2")} Se você não confirmar em ${KEEP_S} s, volta sozinho.</small>
      <span>${d.enabled && D.displays.filter(x => x.enabled).length > 1 ? `<button class="hx-btn ghost sm" data-dvoff="${esc(d.name)}">${icon("power")} Desligar</button>` : ""}
      <button class="hx-btn sm" data-dvapply="${esc(d.name)}" ${changed && !BUSY ? "" : "disabled"}>${d.enabled ? "Aplicar" : "Ligar"}</button></span></div></article>`;
}

function screensHTML() {
  const D = OV.displays;
  return `<section><div class="st-sec">Telas</div>${D.note ? `<p class="mut sy-info">${esc(D.note)}</p>` : ""}
    ${D.displays.length ? `<div class="dv-disps">${D.displays.map(d => displayHTML(D, d)).join("")}</div>` : '<p class="mut">Nenhuma tela encontrada.</p>'}</section>`;
}

function settingsRows(sec) {
  const list = OV.settings.filter(s => s.section === sec);
  return list.map(d => `<div class="st-row dk-row"><div class="st-lbl"><b>${esc(d.label)}</b>${d.help ? `<small>${esc(d.help)}</small>` : ""}</div>${control(d)}</div>`).join("");
}

function powerHTML() {
  const P = OV.power, rows = settingsRows("Energia");
  if (!P && !rows) return "";
  const prof = P ? `<div class="dv-prof" role="radiogroup" aria-label="Perfil de energia">${P.profiles.map(p => {
    const [name, what] = PROFILE[p] || [p, ""];
    return `<button class="dv-pf ${p === P.current ? "on" : ""}" role="radio" aria-checked="${p === P.current}" data-dvpower="${esc(p)}" ${p === P.current ? "disabled" : ""}><b>${esc(name)}</b><small>${esc(what)}</small></button>`;
  }).join("")}</div>${P.degraded ? `<p class="mut sy-info">${icon("triangle-alert")} O modo Desempenho está limitado agora (${esc(P.degraded)}).</p>` : ""}` : "";
  return `<section><div class="st-sec">Energia</div>${prof ? `<p class="mut sy-info">Perfil do sistema (power-profiles-daemon). Fica no Histórico, com Desfazer.</p>${prof}` : ""}${rows}</section>`;
}

function audioList(what, list) {
  if (!list.length) return `<p class="mut">Nenhum${what === "output" ? "a saída" : "a entrada"}.</p>`;
  return list.map(a => `<div class="dv-au ${a.default ? "on" : ""}">
    <label class="dv-def"><input type="radio" name="dv-${what}" data-dvdef="${what}" value="${esc(a.name)}" ${a.default ? "checked" : ""}><span><b>${esc(a.description || a.name)}</b><small class="mut">${a.default ? "em uso" : "usar esta"}</small></span></label>
    <button class="ic-btn" data-dvmute="${what}" data-name="${esc(a.name)}" data-on="${a.mute ? "1" : ""}" aria-label="${a.mute ? "Ligar o som" : "Silenciar"}" title="${a.mute ? "Ligar o som" : "Silenciar"}">${icon(a.mute ? (what === "output" ? "volume-x" : "mic-off") : what === "output" ? "volume-2" : "mic")}</button>
    <input type="range" min="0" max="150" step="5" value="${a.volume}" data-dvvol="${what}" data-name="${esc(a.name)}" aria-label="Volume de ${esc(a.description || a.name)}"><span class="dv-vol ${a.mute ? "mut" : ""}">${a.mute ? "mudo" : `${a.volume}%`}</span></div>`).join("");
}

function audioHTML() {
  const A = OV.audio;
  if (!A.available) return `<section><div class="st-sec">Áudio</div><p class="mut sy-info">${esc(A.note || "Áudio indisponível.")}</p></section>`;
  return `<section><div class="st-sec">Áudio</div><p class="mut sy-info">Muda na hora (como no controle de volume do sistema); não vai para o Histórico.</p>
    <div class="dv-cols"><div><h4>${icon("volume-2")} Saída</h4>${audioList("output", A.outputs)}</div><div><h4>${icon("mic")} Entrada</h4>${audioList("input", A.inputs)}</div></div></section>`;
}

function inputHTML() {
  const secs = ["Mouse", "Touchpad", "Teclado"].filter(s => OV.settings.some(x => x.section === s));
  if (!secs.length) return `<section><div class="st-sec">Mouse, touchpad e teclado</div><p class="mut sy-info">Por enquanto estas opções são do GNOME. No KDE, use as Configurações do Sistema › Dispositivos de entrada.</p></section>`;
  return secs.map(s => `<section><div class="st-sec">${esc(s)}</div>${settingsRows(s)}</section>`).join("");
}

function gamingHTML() {
  if (!OV.mice) return `<section><div class="st-sec">Mouse de jogo</div><div class="dv-ext">${logoTile("app:piper", "sm", "ui:mouse")}<div><b>DPI, botões e luzes de mouses de jogo</b><small class="mut">Com o Piper (Logitech, Razer, SteelSeries e outros, pelo libratbag). Instalado, o DPI aparece aqui também.</small></div><button class="ap-more" data-dvapp="Piper">Instalar em Apps ${icon("chevron-right")}</button></div></section>`;
  return `<section><div class="st-sec">Mouse de jogo</div>${OV.mice.length ? OV.mice.map(m => `<div class="sy-row">${logoTile("ui:mouse", "sm", "ui:mouse")}<div class="sy-main"><b>${esc(m.name)}</b><small class="mut">${m.dpi ? `${m.dpi} DPI agora` : "DPI não informado"} · botões e luzes no Piper</small></div>
    <div class="sy-acts"><select class="field" data-dvdpi="${esc(m.id)}" aria-label="DPI de ${esc(m.name)}">${[...new Set([...DPIS, ...(m.dpi ? [m.dpi] : [])])].sort((a, b) => a - b).map(v => `<option value="${v}" ${v === m.dpi ? "selected" : ""}>${v} DPI</option>`).join("")}</select></div></div>`).join("") : '<p class="mut">Nenhum mouse compatível com o libratbag conectado.</p>'}</section>`;
}

function rgbHTML() {
  const R = OV.rgb;
  if (!R.installed) return `<section><div class="st-sec">Iluminação RGB</div><div class="dv-ext">${logoTile("app:openrgb", "sm", "ui:lightbulb")}<div><b>Luzes de placa-mãe, memória, teclado, mouse e ventoinhas</b><small class="mut">${esc(R.note || "")}</small></div><button class="ap-more" data-dvapp="OpenRGB">Instalar em Apps ${icon("chevron-right")}</button></div></section>`;
  const tc = OV.theme_color;
  return `<section><div class="st-sec">Iluminação RGB</div><p class="mut sy-info">Pelo OpenRGB. Muda as luzes na hora; <b>não</b> fica no Histórico (o OpenRGB não informa a cor de antes). Para voltar, carregue um perfil salvo no OpenRGB.</p>
    ${R.note ? `<p class="mut sy-info">${esc(R.note)}</p>` : ""}
    ${R.devices.length ? `<div class="dv-rgb">
      <label>Aparelho<select class="field" id="dvrgbdev"><option value="">Todos (${R.devices.length})</option>${R.devices.map(d => `<option value="${d.id}">${esc(d.name)}${d.kind ? ` · ${esc(d.kind)}` : ""}</option>`).join("")}</select></label>
      <label>Cor<input type="color" id="dvrgbc" value="${esc(tc || "#7c5cff")}"></label>
      <span class="dv-rgbb"><button class="hx-btn sm" data-dvrgb="pick" ${BUSY ? "disabled" : ""}>${icon("lightbulb")} Aplicar cor</button>
      ${tc ? `<button class="hx-btn ghost sm" data-dvrgb="theme" ${BUSY ? "disabled" : ""}><i class="dv-sw" style="background:${esc(tc)}"></i> Cor do tema</button>` : ""}
      <button class="hx-btn ghost sm" data-dvrgb="off" ${BUSY ? "disabled" : ""}>${icon("power")} Apagar</button></span></div>` : '<p class="mut">O OpenRGB não achou nenhum aparelho. Ele pode precisar das regras do udev (veja a ajuda do OpenRGB) ou do servidor dele aberto.</p>'}
    ${R.profiles.length ? `<div class="dv-rgbp"><small class="mut">Perfis salvos:</small>${R.profiles.map(p => `<button class="hx-btn ghost sm" data-dvrgbp="${esc(p)}">${esc(p)}</button>`).join("")}</div>` : ""}</section>`;
}

export function devicesHTML() {
  if (!OV) return ERR ? `<p class="err-t">${esc(ERR)}</p>` : '<p class="mut">Lendo os dispositivos…</p>';
  return screensHTML() + powerHTML() + audioHTML() + inputHTML() + gamingHTML() + rgbHTML();
}

function redraw() { const el = $("#dv-body"); if (el) { const v = $("#view"), y = v?.scrollTop; el.innerHTML = devicesHTML(); bindDevices(); if (v) v.scrollTop = y; } }

let volTimer = null;
export function bindDevices() {
  if (!OV) { loadDevices().then(redraw); return; }
  const body = $("#dv-body");
  if (!body) return;
  body.onchange = async e => {
    const t = e.target, d = t.dataset;
    const disp = OV.displays.displays.find(x => x.name === (d.dvmode || d.dvrate || d.dvrot || d.dvscale));
    if (disp) {
      const w = draftOf(disp);
      if (d.dvmode) {
        w.mode = t.value;
        const m = disp.modes.find(x => modeKey(x) === t.value);
        if (m?.rates?.length && !m.rates.some(r => Math.abs(r - w.rate) < 0.05)) w.rate = m.rates[0];
      }
      if (d.dvrate) w.rate = Number(t.value);
      if (d.dvrot) w.rotation = t.value;
      if (d.dvscale) w.scale = Number(t.value);
      redraw(); return;
    }
    if (d.dvdef) { await audio(d.dvdef, t.value, "default", 0); return; }
    if (d.dvvol) { clearTimeout(volTimer); await audio(d.dvvol, d.name, "volume", Number(t.value)); return; }
    if (d.dvdpi) {
      t.disabled = true;
      try { toast(await call("mouse_dpi", { id: d.dvdpi, dpi: Number(t.value) })); } catch (err) { fail(err); }
      await loadDevices(true); redraw();
    }
  };
  // volume: mostra o número enquanto arrasta e aplica quando para
  body.oninput = e => {
    const t = e.target;
    if (!t.dataset.dvvol) return;
    const lab = t.nextElementSibling; if (lab) lab.textContent = `${t.value}%`;
    clearTimeout(volTimer);
    volTimer = setTimeout(() => audio(t.dataset.dvvol, t.dataset.name, "volume", Number(t.value), false), 250);
  };
}

async function audio(what, name, action, value, redrawAfter = true) {
  try { await call("audio_set", { what, name, action, value }); } catch (e) { fail(e); }
  if (redrawAfter) { await loadDevices(true); redraw(); }
}

/** Pergunta "manter?" com contagem; sem resposta, volta. */
function keepDialog(name) {
  return new Promise(res => {
    let left = KEEP_S, done = false;
    const p = modal(`<div class="st-head"><h2>Manter esta configuração?</h2></div><div class="st-pad"><p style="margin-top:0">A tela <b>${esc(name)}</b> mudou. Se a imagem ficou ruim ou sumiu, é só esperar: volta como estava em <b id="dvleft">${left}</b> s.</p>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" id="dvback">Voltar como estava</button><button class="hx-btn" id="dvkeep">Manter</button></div></div>`, "small");
    const end = v => { if (done) return; done = true; clearInterval(iv); closeModal(); res(v); };
    const iv = setInterval(() => { left -= 1; const el = $("#dvleft", p); if (el) el.textContent = left; if (left <= 0) end(false); }, 1000);
    $("#dvkeep", p).onclick = () => end(true);
    $("#dvback", p).onclick = () => end(false);
    $("#dvkeep", p).focus();
  });
}

async function applyDisplay(name, spec) {
  BUSY = name; redraw();
  let before;
  try { before = await call("display_apply", { output: name, spec }); } catch (e) { fail(e); BUSY = ""; redraw(); return; }
  const keep = await keepDialog(name);
  try {
    if (keep) { await call("display_confirm", { output: name, before, after: spec }); toast(`${name}: configuração mantida (Desfazer no Histórico)`); }
    else { await call("display_revert", { output: name, before }); toast(`${name}: voltou como estava`); }
  } catch (e) { fail(e); }
  BUSY = ""; DRAFT.delete(name);
  await loadDevices(true); redraw(); if (keep) await reload();
}

function confirmBox(title, html, ok) {
  return new Promise(res => {
    const p = modal(`<div class="st-head"><h2>${esc(title)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad"><div style="margin-top:0">${html}</div>
      <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="dvok">${esc(ok)}</button></div></div>`, "small");
    $$("[data-x]", p).forEach(b => b.onclick = () => { closeModal(); res(false); });
    $("#dvok", p).onclick = () => { closeModal(); res(true); };
    $("#dvok", p).focus();
  });
}

async function rgb(device, color) {
  BUSY = "rgb"; redraw();
  try { toast(await call("rgb_color", { device, color })); } catch (e) { fail(e); }
  BUSY = ""; redraw();
}

/** Cliques da aba. Devolve true se tratou. */
export async function devicesClick(t) {
  const d = t.dataset;
  if (d.dvapply) {
    const disp = OV.displays.displays.find(x => x.name === d.dvapply);
    await applyDisplay(disp.name, specOf(disp, draftOf(disp))); return true;
  }
  if (d.dvoff) {
    const ok = await confirmBox(`Desligar ${d.dvoff}?`, `<p>A tela fica sem imagem; as janelas dela passam para as outras.</p><p class="mut"><b>Volta:</b> sozinho em ${KEEP_S} s se você não confirmar, ou depois pelo Histórico.</p>`, "Desligar");
    if (ok) await applyDisplay(d.dvoff, "off");
    return true;
  }
  if (d.dvpower) {
    t.disabled = true;
    try { toast(await call("power_set", { profile: d.dvpower })); } catch (e) { fail(e); }
    await loadDevices(true); redraw(); await reload(); return true;
  }
  if (d.dvmute) { await audio(d.dvmute, d.name, "mute", d.on ? 0 : 1); return true; }
  if (d.dvrgb) {
    const dev = $("#dvrgbdev")?.value, device = dev === "" || dev == null ? null : Number(dev);
    const color = d.dvrgb === "theme" ? OV.theme_color : d.dvrgb === "off" ? "#000000" : $("#dvrgbc")?.value;
    await rgb(device, color); return true;
  }
  if (d.dvrgbp) {
    try { toast(await call("rgb_profile", { name: d.dvrgbp })); } catch (e) { fail(e); }
    return true;
  }
  if (d.dvapp) { (await import("./apps.js")).appsFind(d.dvapp); (await import("../core/app.js")).go("apps"); return true; }
  return false;
}
