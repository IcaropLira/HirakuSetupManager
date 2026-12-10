// Área de trabalho (Personalizar), inicialização e serviços (Sistema): cada mudança
// vai para o Histórico e o Desfazer de lá volta.
import { test, expect, openHub, go } from "./fixtures.mjs";

const sys = page => page.evaluate(() => JSON.parse(JSON.stringify(window.MOCK.sysState())));

test("área de trabalho: estilo, cor de destaque, fonte e desfazer no Histórico", async ({ page }) => {
  await openHub(page);
  await go(page, "custom");
  await page.locator("[data-czmod='__desktop']").click();
  await expect(page.locator("#cz-desktop h2")).toContainText("Área de trabalho");
  await page.locator("[data-dkseg='color_scheme'][data-val='prefer-dark']").click();
  await expect.poll(async () => (await sys(page)).desktop.color_scheme).toBe("prefer-dark");
  await expect(page.locator("[data-dkseg='color_scheme'].on")).toHaveText("Escuro");
  await page.locator("[data-dkseg='accent_color'][data-val='purple']").click();
  await expect.poll(async () => (await sys(page)).desktop.accent_color).toBe("purple");
  // fonte sem tamanho: recusa com explicação
  await page.locator("#dkv-font").fill("Inter");
  await page.locator("[data-dkapply='font']").click();
  await expect(page.locator(".toast").last()).toContainText("família e o tamanho");
  await page.locator("#dkv-font").fill("Inter 11");
  await page.locator("[data-dkapply='font']").click();
  await expect.poll(async () => (await sys(page)).desktop.font).toBe("Inter 11");
  // interruptor de animações
  await page.locator("label.sw:has([data-dk='animations'])").click();
  await expect.poll(async () => (await sys(page)).desktop.animations).toBe("false");
  // desfazer o estilo escuro pelo Histórico (filtro Sistema)
  await go(page, "history");
  await page.locator("[data-hfilter='system']").click();
  const it = page.locator(".hs-it", { hasText: "Área de trabalho: color_scheme" });
  await it.locator("[data-hundo]").click();
  await expect.poll(async () => (await sys(page)).desktop.color_scheme).toBe("default");
  expect((await sys(page)).desktop.accent_color).toBe("purple"); // o resto fica
  await expect(page.locator(".hs-it", { hasText: "Desfeito: Área de trabalho: color_scheme" })).toHaveCount(1);
});

test("inicialização: desligar, adicionar, tirar", async ({ page }) => {
  await openHub(page);
  await go(page, "system");
  await page.locator("[data-sytab='startup']").click();
  await expect(page.locator(".sy-row").first()).toBeVisible();
  // item de outro desktop aparece apagado
  await expect(page.locator(".sy-row.off")).toContainText("Clipman");
  await page.locator("label.sw:has([data-ston='org.gnome.Evolution-alarm-notify.desktop'])").click();
  await expect.poll(async () => (await sys(page)).startup.find(x => x.id.startsWith("org.gnome.Evo")).enabled).toBe(false);
  await expect(page.locator(".sy-row", { hasText: "Lembretes" }).locator(".tag").first()).toHaveText("do sistema, ajustado por você");
  await page.locator("[data-stadd]").click();
  await page.locator("#stq").fill("fire");
  await page.locator("[data-stpick='org.mozilla.firefox.desktop']").click();
  await expect(page.locator(".sy-row", { hasText: "Firefox" })).toBeVisible();
  await page.locator(".sy-row", { hasText: "Firefox" }).locator("[data-strm]").click();
  await expect(page.locator(".sy-row", { hasText: "Firefox" })).toHaveCount(0);
});

test("serviços: parar, ligar no login, e os do sistema só para ver", async ({ page }) => {
  await openHub(page);
  await go(page, "system");
  await page.locator("[data-sytab='services']").click();
  const pw = page.locator(".sy-row", { hasText: "pipewire" });
  await expect(pw.locator(".tag.ok")).toHaveText("rodando");
  await pw.locator("[data-svact='stop']").click();
  await expect.poll(async () => (await sys(page)).services[0].active).toBe("inactive");
  await page.locator(".sy-row", { hasText: "syncthing" }).locator("[data-svact='enable']").click();
  await expect.poll(async () => (await sys(page)).services[1].state).toBe("enabled");
  await expect(page.locator(".sy-row", { hasText: "hiraku-sync" }).locator(".tag.acc")).toHaveText("do Hiraku");
  await page.locator("#syq").fill("sync");
  await expect(page.locator("#sy-list .sy-row")).toHaveCount(2);
  await page.locator("#syq").fill("");
  await page.locator("[data-syscope='system']").click();
  await expect(page.locator(".sy-row", { hasText: "NetworkManager" })).toBeVisible();
  await expect(page.locator("[data-svact]")).toHaveCount(0);
  // desfazer o "parar" no Histórico volta a rodar
  await go(page, "history");
  await page.locator(".hs-it", { hasText: "Serviço pipewire parado" }).locator("[data-hundo]").click();
  await expect.poll(async () => (await sys(page)).services[0].active).toBe("active");
});
