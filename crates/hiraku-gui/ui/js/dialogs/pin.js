// Fixar versão de um módulo.
import { closeModal, modal } from "../components/modal.js";
import { reload } from "../core/app.js";
import { call } from "../core/backend.js";
import { $, $$, esc } from "../core/dom.js";
import { fail, row, toast } from "../core/util.js";
import { icon } from "../core/icons.js";

export function pinDialog(id) {
  const cur = row(id)?.pin || "";
  const p = modal(`<div class="st-head"><h2>Fixar versão de ${esc(id)}</h2><button class="x" data-x aria-label="Fechar">${icon("x")}</button></div>
    <div class="st-pad"><p class="mut" style="margin-top:0">Trava o programa nessa versão (ex.: <code>0.10.*</code> ou <code>3.4</code>). As configs continuam sincronizando. Vazio = acompanhar o registry.</p>
    <input class="field" id="pin" value="${esc(cur)}" placeholder="ex.: 0.10.*" spellcheck="false">
    <div class="hx-cta" style="justify-content:flex-end">${cur ? '<button class="hx-btn ghost" id="unpin">Remover pin</button>' : ""}<button class="hx-btn ghost" data-x>Cancelar</button><button class="hx-btn" id="pinok">Salvar</button></div></div>`, "small");
  $$("[data-x]", p).forEach(b => b.onclick = closeModal);
  const save = async pin => { try { await call("set_pin", { module: id, pin }); toast(pin ? `${id}: fixado em ${pin}` : `${id}: volta a acompanhar o registry`); } catch (e) { fail(e); } closeModal(); reload(); };
  $("#pinok").onclick = () => save($("#pin").value.trim() || null);
  if ($("#unpin")) $("#unpin").onclick = () => save(null);
  $("#pin").onkeydown = e => { if (e.key === "Enter") $("#pinok").click(); };
  setTimeout(() => $("#pin").select(), 30);
}

// Configurações do app (mesmo modal do Comics Manager)
