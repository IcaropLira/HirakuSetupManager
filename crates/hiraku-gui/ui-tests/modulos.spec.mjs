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

test("filtro Para: só os do Vim, combina com a busca e limpa", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  const cards = page.locator(".md-grid .pj-card");
  const all = await cards.count();
  await page.locator(".md-tags [data-modtag='vim']").click();
  await expect(page.locator(".md-tags .chip.on")).toContainText("Vim e Neovim");
  await expect(cards.filter({ hasText: "Neovim com lazy.nvim" })).toHaveCount(1);
  await expect(cards.filter({ hasText: "Multiplexador de terminal" })).toHaveCount(0); // o tmux não é do Vim
  const vim = await cards.count();
  expect(vim).toBeLessThan(all);
  // a busca restringe dentro do filtro e não perde o foco ao digitar
  await page.locator("#modq").pressSequentially("lazy");
  await expect(page.locator("#modq")).toBeFocused();
  await expect(page.locator("#modq")).toHaveValue("lazy");
  await expect(cards).toHaveCount(2); // nvim (lazy.nvim) e lazygit
  await page.locator(".md-count [data-modclear]").click();
  await expect(cards).toHaveCount(all);
  // a etiqueta no card também filtra
  await cards.filter({ hasText: "Multiplexador de terminal" }).locator("[data-modtag='tmux']").click();
  await expect(cards.filter({ hasText: "Multiplexador de terminal" })).toHaveCount(1);
  await expect(cards.filter({ hasText: "Neovim com lazy.nvim" })).toHaveCount(0);
});

test("busca sem resultado oferece limpar", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  await page.locator("#modq").fill("nadaassimexiste");
  await expect(page.locator(".md-grid")).toContainText("Nenhum módulo");
  await page.locator(".md-grid [data-modclear]").click();
  await expect(page.locator("#modq")).toHaveValue("");
});
