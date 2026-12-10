// Sistema › Manutenção: diagnóstico com conserto, limpeza escolhida (com o que apaga,
// risco e volta), arquivos grandes para a lixeira com desfazer, apps sem uso.
import { test, expect, openHub, go } from "./fixtures.mjs";

async function open(page) {
  await openHub(page);
  await go(page, "system");
  await page.locator("[data-sytab='maint']").click();
  await expect(page.locator(".mt-chk").first()).toBeVisible();
}
const mt = page => page.evaluate(() => JSON.parse(JSON.stringify(window.MOCK.mt)));

test("diagnóstico: problema com conserto, que fica no Histórico", async ({ page }) => {
  await open(page);
  const links = page.locator(".mt-chk", { hasText: "Atalhos de programas" });
  await expect(links).toHaveClass(/warn/);
  await links.locator("[data-mtfix]").click();
  await expect(page.locator(".mt-chk", { hasText: "Atalhos de programas" })).toHaveClass(/ok/);
  await go(page, "history");
  await expect(page.locator(".hs-it", { hasText: "atalho(s) quebrado(s)" })).toHaveCount(1);
});

test("limpeza: só as partes escolhidas, com confirmação que explica", async ({ page }) => {
  await open(page);
  const cache = page.locator(".mt-card", { hasText: "Cache dos programas" });
  await expect(cache.locator(".mt-dl")).toContainText("risco");
  await cache.locator("summary").click();
  await cache.locator("[data-mtpart='cache'][value='mozilla']").uncheck();
  await expect(page.locator(".mt-card", { hasText: "Cache dos programas" }).locator("[data-mtclean]")).toHaveText("Limpar 600 MB");
  await page.locator(".mt-card", { hasText: "Cache dos programas" }).locator("[data-mtclean]").click();
  await expect(page.locator(".st-panel")).toContainText("Partes: pip, yarn");
  await page.locator("#mtok").click();
  await expect.poll(async () => Object.keys((await mt(page)).cache)).toEqual(["mozilla"]);
  // lixeira: botão de perigo e o aviso de que não volta
  await page.locator(".mt-card", { hasText: "Lixeira" }).locator("[data-mtclean]").click();
  await expect(page.locator(".st-panel")).toContainText("Não dá para desfazer");
  await page.locator(".st-panel [data-x]").last().click();
  expect((await mt(page)).trash).toBeGreaterThan(0);
  // registros do sistema pedem a senha antes
  await page.locator(".mt-card", { hasText: "Registros antigos" }).locator("[data-mtclean]").click();
  await page.locator("#mtok").click();
  await expect(page.locator("#pw")).toBeVisible();
});

test("arquivos grandes vão para a lixeira e voltam pelo Histórico", async ({ page }) => {
  await open(page);
  await page.locator("[data-mtbig]").click();
  await expect(page.locator(".mt-file")).toHaveCount(3);
  await expect(page.locator(".mt-file").first()).toContainText("ubuntu-24.04.iso");
  await expect(page.locator(".mt-file", { hasText: "x.pak" })).toContainText("pasta de um programa");
  await page.locator(".mt-file", { hasText: "ubuntu" }).locator("input").check();
  await page.locator("[data-mttrash]").click();
  await expect(page.locator(".st-panel")).toContainText("Desfazer no Histórico");
  await page.locator("#mtok").click();
  await expect.poll(async () => (await mt(page)).big.some(f => f.path.includes("ubuntu"))).toBe(false);
  await go(page, "history");
  await page.locator(".hs-it", { hasText: "para a lixeira" }).locator("[data-hundo]").click();
  await expect.poll(async () => (await mt(page)).big.some(f => f.path.includes("ubuntu"))).toBe(true);
});

test("apps sem uso levam para a página Apps", async ({ page }) => {
  await open(page);
  await expect(page.locator(".sy-row", { hasText: "Spotify" })).toContainText("sem abrir há 143 dias");
  await expect(page.locator(".sy-row", { hasText: "GIMP" })).toContainText("nunca aberto");
  await page.locator("[data-mtapp='Spotify']").click();
  await expect(page.locator("nav [data-v='apps'].on")).toBeVisible();
  await expect(page.locator("#apq")).toHaveValue("Spotify");
});

test("botão de perigo é legível (texto claro sobre o vermelho)", async ({ page }) => {
  await open(page);
  await page.locator(".mt-card", { hasText: "Lixeira" }).locator("[data-mtclean]").click();
  const color = await page.locator("#mtok").evaluate(el => getComputedStyle(el).color);
  expect(color).toBe("rgb(255, 255, 255)");
});
