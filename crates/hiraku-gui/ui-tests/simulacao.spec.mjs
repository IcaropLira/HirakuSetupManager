// Simulação do sync: mostra o que mudaria (com diff) sem fazer nada; aplicar roda o sync.
import { test, expect, openHub, go, mockSettings } from "./fixtures.mjs";

test("ver o que vai mudar não faz nada e aplicar sincroniza", async ({ page }) => {
  await openHub(page);
  await page.locator("[data-act='review']").first().click();
  await expect(page.locator(".st-panel h2")).toHaveText("O que vai mudar");
  await expect(page.locator(".rv .hl-sum")).toContainText("mudanças");
  await expect(page.locator(".rv-mod", { hasText: "kitty" })).toContainText("criar");
  await expect(page.locator(".rv-mod", { hasText: "kitty" })).toContainText("instalar");
  const syncs = () => page.evaluate(() => window.MOCK.syncs || 0);
  expect(await syncs()).toBe(0); // nada foi feito
  await page.locator("#rvgo").click();
  await expect.poll(syncs).toBe(1);
  await expect.poll(() => page.evaluate(() => !!window.MOCK.synced), { timeout: 10_000 }).toBe(true);

  // depois do sync, simular de novo: nada a fazer
  await page.keyboard.press("Control+Shift+S");
  await expect(page.locator(".rv .hl-sum")).toContainText("Nada a fazer");
});

test("sem aplicar ao vivo: revisar e aplicar mostra o diff da opção", async ({ page }) => {
  await openHub(page);
  await page.locator("#btn-sync").click(); // estado de partida aplicado
  await expect.poll(() => page.evaluate(() => !!window.MOCK.synced), { timeout: 10_000 }).toBe(true);
  await go(page, "custom");
  await page.locator("[data-czmod='kitty']").click();
  await page.locator("#live").uncheck({ force: true });
  await page.locator("[data-set='kitty.palette'][data-val='dracula']").first().click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("dracula");
  await page.locator(".cz-review").click();
  await expect(page.locator(".st-panel h2")).toContainText("kitty");
  await page.locator(".rv-diff summary").first().click();
  await expect(page.locator(".rv-diff .a", { hasText: "dracula" })).toBeVisible();
});

test("preferência: sempre mostrar antes de sincronizar", async ({ page }) => {
  await openHub(page);
  await page.keyboard.press("Control+,");
  await page.locator("[data-tab='system']").click();
  await page.locator("#reviewpref").check({ force: true });
  await page.keyboard.press("Escape");
  await page.locator("#btn-sync").click();
  await expect(page.locator(".st-panel h2")).toHaveText("O que vai mudar");
  await expect(page.locator("#rvgo")).toBeEnabled();
  await page.locator(".st-panel [data-x]").last().click();
  expect(await page.evaluate(() => window.MOCK.syncs || 0)).toBe(0); // desistiu: nada feito
});
