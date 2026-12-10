// Sistema › Visão geral: processador, memória, vídeo, bateria, discos, temperaturas,
// rede e quem mais gasta. Lê a cada 2 s enquanto está aberto e guarda ~2 min de
// histórico para os gráficos (só nesta sessão).
import { closeModal, modal } from "../components/modal.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { icon, logo } from "../core/icons.js";
import { S } from "../core/state.js";
import { fail, toast } from "../core/util.js";

const EVERY = 2000, KEEP = 60;
let SNAP = null, ERR = "", timer = null, busy = false;
const HIST = { cpu: [], mem: [], rx: [], tx: [], gpu: [] };

const gb = b => b >= 1e12 ? `${(b / 1e12).toFixed(1)} TB` : b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`;
const rate = b => b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB/s` : b >= 1e3 ? `${Math.round(b / 1e3)} kB/s` : `${b} B/s`;
const pct = (a, b) => b > 0 ? a / b * 100 : 0;
const push = (k, v) => { HIST[k].push(v); if (HIST[k].length > KEEP) HIST[k].shift(); };
function since(s) {
  const d = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), m = Math.floor(s % 3600 / 60);
  return d ? `${d} d ${h} h` : h ? `${h} h ${m} min` : `${m} min`;
}

/** Gráfico de linha pequeno (0–max), em SVG. */
function spark(data, max = 100, cls = "") {
  if (data.length < 2) return `<svg class="hw-spark ${cls}" viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true"></svg>`;
  const top = Math.max(max, ...data) || 1, n = data.length;
  // poucas leituras ainda: ocupam a largura toda (não um risco na beirada)
  const pts = data.map((v, i) => `${(i / (n - 1) * 100).toFixed(1)},${(31 - v / top * 29).toFixed(1)}`);
  return `<svg class="hw-spark ${cls}" viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true"><polygon points="${pts[0].split(",")[0]},32 ${pts.join(" ")} 100,32"/><polyline points="${pts.join(" ")}"/></svg>`;
}
const bar = (p, cls = "") => `<div class="hw-bar ${cls} ${p >= 90 ? "err" : p >= 75 ? "warn" : ""}"><i style="width:${Math.min(100, Math.max(0, p)).toFixed(1)}%"></i></div>`;
const heat = t => t >= 90 ? "err" : t >= 75 ? "warn" : "";

function card(ic, title, big, sub, extra = "") {
  return `<div class="hw-card"><div class="hw-ch"><span class="ic-tile sm">${ic}</span><b>${esc(title)}</b></div><div class="hw-big">${big}</div><small class="mut">${sub}</small>${extra}</div>`;
}

export function hardwareHTML() {
  if (!SNAP) return ERR ? `<p class="err-t">${esc(ERR)}</p>` : '<p class="mut">Lendo o hardware…</p>';
  const s = SNAP, c = s.cpu, m = s.mem;
  const head = `<p class="mut hw-host">${icon("monitor")} <b>${esc(s.host)}</b> · ${esc(s.os)} · kernel ${esc(s.kernel)} · ligado há ${since(s.uptime)}</p>`;
  const alerts = s.alerts.length
    ? `<div class="hw-alerts">${s.alerts.map(a => `<div class="hw-al ${a.level}">${icon(a.level === "err" ? "circle-x" : "triangle-alert")}<span>${esc(a.text)}</span></div>`).join("")}</div>`
    : `<div class="hw-alerts"><div class="hw-al ok">${icon("circle-check")}<span>Tudo bem por aqui: nada quente, cheio ou no limite.</span></div></div>`;

  const cores = `<div class="hw-cores" title="Uso de cada núcleo">${c.per_core.map((u, i) => `<i style="--h:${Math.max(4, u).toFixed(0)}%" title="núcleo ${i + 1}: ${u.toFixed(0)}%"></i>`).join("")}</div>`;
  const cards = [
    card(icon("cpu"), "Processador", `${c.usage.toFixed(0)}<small>%</small>`, `${esc(c.brand || "—")} · ${c.logical} núcleos${c.freq ? ` · ${(c.freq / 1000).toFixed(1)} GHz` : ""}${s.load ? ` · carga ${s.load[0].toFixed(2)}` : ""}`, spark(HIST.cpu) + cores),
    card(icon("memory-stick"), "Memória", `${pct(m.used, m.total).toFixed(0)}<small>%</small>`, `${gb(m.used)} de ${gb(m.total)} · ${gb(m.available)} livres${m.swap_total ? ` · swap ${gb(m.swap_used)}` : ""}`, spark(HIST.mem)),
  ];
  for (const g of s.gpus) {
    const vlogo = { nvidia: "os:nvidia", amd: "os:amd", intel: "os:intel" }[g.vendor];
    const big = g.usage != null ? `${g.usage.toFixed(0)}<small>%</small>` : g.temp != null ? `${g.temp.toFixed(0)}<small>°C</small>` : `<span class="hw-na">—</span>`;
    const sub = [g.temp != null && g.usage != null ? `${g.temp.toFixed(0)} °C` : "", g.mem_total ? `${gb(g.mem_used || 0)} de ${gb(g.mem_total)}` : "", g.power ? `${g.power.toFixed(0)} W` : ""].filter(Boolean).join(" · ");
    cards.push(card(vlogo ? logo(vlogo, "ui:monitor") : icon("monitor"), "Vídeo", big, `${esc(g.name)}${sub ? ` · ${sub}` : g.usage == null ? " · o driver não informa uso" : ""}`, g.usage != null ? spark(HIST.gpu) : ""));
  }
  if (s.battery) {
    const b = s.battery;
    const left = b.minutes != null ? ` · ${Math.floor(b.minutes / 60)}h${String(b.minutes % 60).padStart(2, "0")} ${b.status === "carregando" ? "para encher" : "restantes"}` : "";
    cards.push(card(icon(b.status === "carregando" ? "battery-charging" : "battery"), "Bateria", `${b.percent.toFixed(0)}<small>%</small>`, `${esc(b.status)}${left}${b.health != null ? ` · saúde ${b.health.toFixed(0)}%` : ""}${b.cycles ? ` · ${b.cycles} ciclos` : ""}${b.power ? ` · ${b.power.toFixed(1)} W` : ""}`, bar(100 - b.percent, "inv")));
  }
  const n0 = s.net[0];
  if (n0) cards.push(card(icon(/^w/.test(n0.iface) ? "wifi" : "network"), "Rede", `<span class="hw-net">↓ ${rate(n0.rx_rate)}</span>`, `↑ ${rate(n0.tx_rate)} · ${esc(n0.iface)} · ${gb(n0.rx_total)} recebidos nesta sessão do sistema`, spark(HIST.rx, 1, "rx")));

  const disks = s.disks.map(d => {
    const used = 100 - pct(d.free, d.total);
    return `<div class="hw-row"><span class="hw-rl">${icon(d.removable ? "usb" : "hard-drive")}<b>${esc(d.mount)}</b><small class="mut">${esc(d.name)} · ${esc(d.fs)}${d.kind ? ` · ${d.kind}` : ""}</small></span>${bar(used)}<span class="hw-rv">${gb(d.free)} livres de ${gb(d.total)}</span></div>`;
  }).join("");
  const temps = s.temps.map(t => `<div class="hw-row"><span class="hw-rl">${icon("thermometer")}<b>${esc(t.label)}</b></span>${bar(t.value, heat(t.value))}<span class="hw-rv ${heat(t.value)}">${t.value.toFixed(0)} °C</span></div>`).join("")
    + s.fans.map(f => `<div class="hw-row"><span class="hw-rl">${icon("fan")}<b>${esc(f.label)}</b></span><span></span><span class="hw-rv">${f.rpm ? `${f.rpm} rpm` : "parada"}</span></div>`).join("");
  const procs = s.procs.map(p => `<tr class="${p.cpu >= 50 || pct(p.mem, m.total) >= 15 ? "hot" : ""}"><td><b>${esc(p.name)}</b><small class="mut">pid ${p.pid}${p.mine ? "" : " · outro usuário"}</small></td><td class="num">${p.cpu.toFixed(1)}%</td><td class="num">${gb(p.mem)}</td>
    <td>${p.mine ? `<button class="ap-more" data-hwkill="${p.pid}" data-name="${esc(p.name)}">${icon("x")} Encerrar</button>` : ""}</td></tr>`).join("");

  return `${head}${alerts}<div class="hw-cards">${cards.join("")}</div>
    <div class="hw-cols"><section><div class="st-sec">Discos</div>${disks || '<p class="mut">Nenhum disco encontrado.</p>'}</section>
    <section><div class="st-sec">Temperaturas${s.fans.length ? " e ventoinhas" : ""}</div>${temps || '<p class="mut">Este computador não informa temperaturas (comum em máquina virtual).</p>'}</section></div>
    <section><div class="st-sec">Quem mais gasta agora</div><p class="mut sy-info">Os que mais usam processador e memória. Em destaque, os que passam de metade do processador ou de 15% da memória. <b>Encerrar</b> pede para o programa fechar, como clicar no X: o que não foi salvo nele pode se perder.</p>
    <table class="hw-procs"><thead><tr><th>Programa</th><th class="num">Processador</th><th class="num">Memória</th><th></th></tr></thead><tbody>${procs}</tbody></table></section>`;
}

async function tick() {
  if (busy) return;
  if (S.VIEW !== "system" || !$("#hw-body")) return stop();
  if (document.hidden) return;
  busy = true;
  try {
    SNAP = await call("hw_sample"); ERR = "";
    push("cpu", SNAP.cpu.usage); push("mem", pct(SNAP.mem.used, SNAP.mem.total));
    push("rx", SNAP.net[0]?.rx_rate || 0); push("tx", SNAP.net[0]?.tx_rate || 0);
    if (SNAP.gpus[0]?.usage != null) push("gpu", SNAP.gpus[0].usage);
  } catch (e) { ERR = String(e); }
  busy = false;
  const el = $("#hw-body");
  if (el) el.innerHTML = hardwareHTML();
}

/** Começa a ler (chamado ao abrir a aba); para sozinho ao sair da página. */
export function startHardware() {
  if (timer) return;
  tick();
  timer = setInterval(tick, EVERY);
}
export function stop() { clearInterval(timer); timer = null; }

/** Cliques da visão geral. */
export async function hardwareClick(t) {
  const d = t.dataset;
  if (!d.hwkill) return false;
  const p = modal(`<div class="st-head"><h2>Encerrar ${esc(d.name)}?</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div><div class="st-pad">
    <p style="margin-top:0">Pede para o <b>${esc(d.name)}</b> (pid ${esc(d.hwkill)}) fechar, como clicar no X da janela. O que não foi salvo nele pode se perder. Não dá para desfazer: para voltar, abra o programa de novo.</p>
    <div class="hx-cta" style="justify-content:flex-end"><button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn danger" id="hwok">Encerrar</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  $("#hwok", p).onclick = async () => {
    closeModal();
    try { toast(await call("hw_kill", { pid: Number(d.hwkill) })); } catch (e) { fail(e); }
    tick();
  };
  $("#hwok", p).focus();
  return true;
}
