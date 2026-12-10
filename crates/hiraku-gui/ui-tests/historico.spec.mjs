// Histórico: cada mudança aparece na linha do tempo e dá para desfazer.
import { test, expect, openHub, go, mockSettings } from "./fixtures.mjs";

async function changePalette(page, value) {
  await go(page, "custom");
  await page.locator("[data-czmod='kitty']").click();
  await page.locator(`[data-set='kitty.palette'][data-val='${value}']`).first().click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe(value);
}

test("mudança aparece no histórico e desfazer volta só ela", async ({ page }) => {
  await openHub(page);
  await changePalette(page, "dracula"); // a do hub de exemplo é nord
  await changePalette(page, "gruvbox");

  await page.keyboard.press("Control+6");
  await expect(page.locator("nav [data-v='history']")).toHaveClass(/on/);
  // com "Aplicar ao vivo", cada mudança também roda um sync (que entra no histórico)
  const items = page.locator(".hs-it").filter({ hasText: "Paleta de cores" });
  await expect(items.first()).toContainText("dracula → gruvbox");

  // a mudança antiga (nord -> dracula) mexeu na paleta, que foi mudada de novo depois:
  // desfazer ela não passa por cima da mais nova
  await items.filter({ hasText: "→ dracula" }).first().locator("[data-hundo]").click();
  await expect(page.locator(".toast").last()).toContainText("Nada a desfazer");
  expect((await mockSettings(page)).options.kitty?.palette).toBe("gruvbox");

  // desfazer a mais nova volta para dracula e marca a entrada como desfeita
  await items.filter({ hasText: "dracula → gruvbox" }).first().locator("[data-hundo]").click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("dracula");
  await expect(page.locator(".hs-it").filter({ hasText: "Desfeito:" })).toHaveCount(1);
  await expect(page.locator(".hs-it.undone")).toHaveCount(1);
  await expect(page.locator(".hs-it.undone [data-hundo]")).toBeDisabled();
});

test("voltar a um ponto pede confirmação e restaura tudo", async ({ page }) => {
  await openHub(page);
  await changePalette(page, "dracula");
  await changePalette(page, "gruvbox");
  await go(page, "history");
  await page.locator(".hs-it").filter({ hasText: "→ dracula" }).first().locator("[data-hpoint]").click();
  await expect(page.locator(".st-panel h2")).toHaveText("Voltar a este ponto");
  await page.locator("#hok").click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("dracula");
  await expect(page.locator(".hs-it").filter({ hasText: "Voltou para:" })).toHaveCount(1);
});

test("sync registra os arquivos e mostra o diff", async ({ page }) => {
  await openHub(page);
  await page.locator("#btn-sync").click();
  await expect.poll(() => page.evaluate(() => window.MOCK.hist.some(e => e.kind === "sync")), { timeout: 10_000 }).toBe(true);
  await go(page, "history");
  const sync = page.locator(".hs-it").filter({ hasText: "Sync:" }).first();
  await expect(sync.locator(".hs-file").first()).toBeVisible();
  await sync.locator("[data-hdiff]").first().click();
  await expect(page.locator("#hdiff .a")).toContainText("background_opacity 0.85");
  await page.keyboard.press("Escape");
  // filtro "Preferências" esconde o sync
  await page.locator("[data-hfilter='settings']").click();
  await expect(page.locator(".hs-it").filter({ hasText: "Sync:" })).toHaveCount(0);
});

test("Início mostra as mudanças recentes", async ({ page }) => {
  await openHub(page);
  await changePalette(page, "dracula");
  await go(page, "home");
  await expect(page.locator(".hx-panel", { hasText: "Mudanças recentes" })).toContainText("Paleta de cores");
});
