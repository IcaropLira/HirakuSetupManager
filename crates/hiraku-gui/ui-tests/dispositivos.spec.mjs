// Sistema › Dispositivos: telas com "manter?" e volta automática, perfil de energia com
// Desfazer, áudio, configurações de mouse/teclado (GNOME) e RGB pelo OpenRGB.
import { test, expect, openHub, go } from "./fixtures.mjs";

async function open(page) {
  await openHub(page);
  await go(page, "system");
  await page.locator("[data-sytab='devices']").click();
  await expect(page.locator(".dv-disp").first()).toBeVisible();
}
const dv = page => page.evaluate(() => JSON.parse(JSON.stringify(window.MOCK.sysState().dv)));
const disp = (s, n) => s.displays.find(d => d.name === n);

test("tela: só registra se confirmar; sem resposta, volta sozinha", async ({ page }) => {
  await page.clock.install();
  await open(page);
  const hdmi = page.locator(".dv-disp", { hasText: "HDMI-1" });
  await expect(hdmi.locator("[data-dvapply]")).toBeDisabled();
  await hdmi.locator("[data-dvmode='HDMI-1']").selectOption("1920x1080");
  await page.locator("[data-dvapply='HDMI-1']").click();
  await expect(page.locator(".st-panel")).toContainText("Manter esta configuração?");
  expect(disp(await dv(page), "HDMI-1").width).toBe(1920);
  // ninguém responde: em 15 s volta como estava
  await page.clock.runFor(16000);
  await expect(page.locator(".st-panel")).toHaveCount(0);
  await expect.poll(async () => disp(await dv(page), "HDMI-1").width).toBe(2560);
  // agora confirma: fica, e vai para o Histórico com Desfazer
  await page.locator("[data-dvmode='HDMI-1']").selectOption("1920x1080");
  await page.locator("[data-dvapply='HDMI-1']").click();
  await page.locator("#dvkeep").click();
  await expect.poll(async () => disp(await dv(page), "HDMI-1").width).toBe(1920);
  await go(page, "history");
  const it = page.locator(".hs-it", { hasText: "Tela HDMI-1" });
  await expect(it).toHaveCount(1);
  await it.locator("[data-hundo]").click();
  await expect.poll(async () => disp(await dv(page), "HDMI-1").width).toBe(2560);
});

test("desligar a tela pergunta antes e mantém uma ligada", async ({ page }) => {
  await open(page);
  await page.locator("[data-dvoff='eDP-1']").click();
  await expect(page.locator(".st-panel")).toContainText("Volta:");
  await page.locator("#dvok").click();
  await page.locator("#dvback").click();
  await expect.poll(async () => disp(await dv(page), "eDP-1").enabled).toBe(true);
});

test("energia: perfil explica o efeito e volta pelo Histórico", async ({ page }) => {
  await open(page);
  const perf = page.locator(".dv-pf", { hasText: "Desempenho" });
  await expect(perf).toContainText("Mais calor");
  await perf.click();
  await expect.poll(async () => (await dv(page)).power).toBe("performance");
  await expect(page.locator(".dv-pf.on")).toContainText("Desempenho");
  await go(page, "history");
  await page.locator(".hs-it", { hasText: "Energia" }).locator("[data-hundo]").click();
  await expect.poll(async () => (await dv(page)).power).toBe("balanced");
});

test("áudio: escolher a saída, silenciar e volume", async ({ page }) => {
  await open(page);
  await page.locator(".dv-au", { hasText: "Fone Bluetooth" }).locator(".dv-def").click();
  await expect.poll(async () => (await dv(page)).out.find(o => o.default).description).toBe("Fone Bluetooth");
  await page.locator(".dv-au", { hasText: "Microfone interno" }).locator("[data-dvmute]").click();
  await expect.poll(async () => (await dv(page)).in[0].mute).toBe(true);
  await expect(page.locator(".dv-au", { hasText: "Microfone interno" }).locator(".dv-vol")).toHaveText("mudo");
  await page.locator(".dv-au", { hasText: "Alto-falantes" }).locator("input[type=range]").fill("90");
  await expect.poll(async () => (await dv(page)).out[0].volume).toBe(90);
});

test("teclado: layouts com padrão, e mouse no Histórico", async ({ page }) => {
  await open(page);
  const st = () => page.evaluate(() => window.MOCK.sysState().desktop);
  await page.locator("[data-dklayadd='kb_layouts']").selectOption("pt");
  await expect.poll(async () => (await st()).kb_layouts).toBe("br,us,pt");
  await page.locator("[data-dklay='kb_layouts'][data-op='first'][data-lv='us']").click();
  await expect.poll(async () => (await st()).kb_layouts).toBe("us,br,pt");
  await page.locator("[data-dklay='kb_layouts'][data-op='rm'][data-lv='pt']").click();
  await expect.poll(async () => (await st()).kb_layouts).toBe("us,br");
  await page.locator("[data-dkseg='mouse_speed'][data-val='0.5']").click();
  await expect.poll(async () => (await st()).mouse_speed).toBe("0.5");
});

test("RGB: cor do tema e aviso de que não volta pelo Histórico; Piper aponta para Apps", async ({ page }) => {
  await open(page);
  await expect(page.locator("#dv-body")).toContainText("não");
  await page.locator("[data-dvrgb='theme']").click();
  await expect.poll(() => page.evaluate(() => window.MOCK.rgbLast)).toEqual({ device: null, color: "#7c5cff" });
  await page.locator("#dvrgbdev").selectOption("1");
  await page.locator("[data-dvrgb='off']").click();
  await expect.poll(() => page.evaluate(() => window.MOCK.rgbLast)).toEqual({ device: 1, color: "#000000" });
  await page.locator("[data-dvapp='Piper']").click();
  await expect(page.locator("nav [data-v='apps']")).toHaveClass(/on/);
});
