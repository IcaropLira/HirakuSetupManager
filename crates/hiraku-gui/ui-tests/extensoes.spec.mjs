// Módulos › Extensões locais: nada roda sem permissão, a permissão mostra o que a
// extensão pode fazer, volta pelo Histórico, e dá para criar uma nova.
import { test, expect, openHub, go } from "./fixtures.mjs";

const ext = (page, id) => page.evaluate(i => (window.MOCK.sysState().ext || []).find(e => e.id === i), id);

test("ver o que pode fazer, permitir e desfazer no Histórico", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  const card = page.locator(".ex-card", { hasText: "Meu htop" });
  await expect(card).toContainText("precisa de permissão");
  await expect(card).toContainText("pede atenção");
  await card.locator("[data-exreview]").click();
  const dlg = page.locator(".st-panel");
  await expect(dlg).toContainText("Instalar pacotes pelo apt: htop");
  await expect(dlg).toContainText("pede a senha do sudo");
  await expect(dlg).toContainText("Rodar: hooks/cores.sh");
  await dlg.locator("[data-x]").last().click(); // Cancelar não permite
  expect((await ext(page, "meu-htop")).state).toBe("pending");
  await card.locator("[data-exreview]").click();
  await page.locator("#exok").click();
  await expect.poll(async () => (await ext(page, "meu-htop")).state).toBe("allowed");
  await expect(page.locator(".ex-card", { hasText: "Meu htop" })).toContainText("permitida");
  await go(page, "history");
  await page.locator(".hs-it", { hasText: "Extensão «Meu htop» permitida" }).locator("[data-hundo]").click();
  await expect.poll(async () => (await ext(page, "meu-htop")).state).toBe("pending");
});

test("extensão com problema não tem como permitir; retirar permissão", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  const broken = page.locator(".ex-card", { hasText: "quebrada" });
  await expect(broken).toContainText("falta o module.toml");
  await expect(broken.locator("[data-exreview]")).toHaveCount(0);
  await page.locator("[data-exrevoke='notas']").click();
  await expect.poll(async () => (await ext(page, "notas")).state).toBe("pending");
});

test("nova extensão: id sugerido pelo nome, recusa id ruim e abre a pasta", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  await page.locator("[data-exnew]").click();
  await page.locator("#exname").fill("Minhas Coisas Ótimas");
  await expect(page.locator("#exid")).toHaveValue("minhas-coisas-otimas");
  await page.locator("#exid").fill("Ruim!");
  await page.locator("#exmk").click();
  await expect(page.locator("#exerr")).toBeVisible();
  await page.locator("#exid").fill("kitty");
  await page.locator("#exmk").click();
  await expect(page.locator("#exerr")).toContainText("já existe");
  await page.locator("#exid").fill("minhas-coisas");
  await page.locator("#exmk").click();
  await expect(page.locator(".ex-card", { hasText: "minhas-coisas" })).toContainText("precisa de permissão");
  expect(await page.evaluate(() => window.MOCK.opened)).toBe("minhas-coisas");
});
