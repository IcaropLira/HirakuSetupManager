// Ligar/desligar módulos e fixar versão.
import { test, expect, openHub, go, mockSettings } from "./fixtures.mjs";

test("ligar e desligar um módulo grava no settings", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  const before = (await mockSettings(page)).modules.includes("bat");
  const card = page.locator(".pj-card, .md-card, [data-mod]").filter({ hasText: "Substituto do cat" }).first();
  await card.locator("input[type=checkbox]").first().click({ force: true });
  await expect.poll(async () => (await mockSettings(page)).modules.includes("bat")).toBe(!before);
});
