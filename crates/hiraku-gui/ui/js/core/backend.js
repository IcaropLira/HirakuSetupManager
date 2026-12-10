// Fala com o backend Rust (Tauri) por `call`/`on`. Sem Tauri (navegador comum,
// testes de interface), carrega o backend simulado de dev/mock.js só quando precisa:
// no app de verdade ele nunca é baixado.

export const T = window.__TAURI__;
let mock = null;
const getMock = () => (mock ||= import("../dev/mock.js").then(m => m.MOCK));

export async function call(cmd, args = {}) {
  if (T && T.core) return T.core.invoke(cmd, args);
  return (await getMock()).call(cmd, args);
}
export function on(event, fn) {
  if (T && T.event) return T.event.listen(event, e => fn(e.payload));
  return getMock().then(m => { m.listeners[event] = fn; });
}
