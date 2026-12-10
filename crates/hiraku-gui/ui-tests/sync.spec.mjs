// Feedback do sync: progresso por módulo, resumo no fim e o que fazer em cada falha.
import { test, expect, openHub, go } from "./fixtures.mjs";

test("progresso por módulo e resumo que some sozinho quando tudo deu certo", async ({ page }) => {
  await openHub(page);
  await page.locator("#btn-sync").click();
  await expect(page.locator("#dock .dk-mods .dk-m")).toHaveCount(5);
  await expect(page.locator("#dock .dk-now")).toContainText(":"); // "<módulo>: o que está fazendo"
  // o contador só conta o que terminou (nunca "5 de 5" com módulo rodando)
  const header = await page.locator("#dock header small").textContent();
  const running = await page.locator("#dock .dk-m.running").count();
  if (running) expect(header).not.toMatch(/^5 de 5/);
  await expect(page.locator("#dock.done")).toBeVisible({ timeout: 10_000 });
  await expect(page.locator("#dock header b")).toHaveText("Sync concluído ✓");
  await expect(page.locator("#dock .dk-counts")).toContainText("1 atualizado");
  await expect(page.locator("#dock .dk-counts")).toContainText("1 instalado");
  await expect(page.locator("#dock")).toBeHidden({ timeout: 9_000 });
});

test("falha: o resumo fica, explica e oferece a ação", async ({ page }) => {
  await openHub(page, "&falha=nvim");
  await page.locator("#btn-sync").click();
  await expect(page.locator("#dock.done")).toBeVisible({ timeout: 10_000 });
  await expect(page.locator("#dock header b")).toContainText("precisa de você");
  const issue = page.locator(".dk-issue", { hasText: "nvim" });
  await expect(issue).toContainText("Sem conexão com a internet");
  await expect(page.locator("#dock .dk-counts .failed")).toContainText("1 com falha");
  await page.waitForTimeout(6500);
  await expect(page.locator("#dock")).toBeVisible(); // com problema, não some sozinho

  // "Tentar de novo" roda o sync só desse módulo
  const before = await page.evaluate(() => window.MOCK.syncs);
  await issue.locator("[data-adv='retry']").click();
  await expect.poll(() => page.evaluate(() => window.MOCK.syncs)).toBe(before + 1);
});

test("a sugestão também aparece em Atualizações", async ({ page }) => {
  await openHub(page, "&falha=nvim");
  await page.locator("#btn-sync").click();
  await expect(page.locator("#dock.done")).toBeVisible({ timeout: 10_000 });
  await page.locator("#dock-x").click();
  await go(page, "updates");
  await expect(page.locator(".hx-li", { hasText: "nvim" }).locator(".adv")).toContainText("internet");
  await page.locator(".hx-li", { hasText: "nvim" }).locator("[data-adv='retry']").click();
  await expect(page.locator("#dock")).toBeVisible();
});
