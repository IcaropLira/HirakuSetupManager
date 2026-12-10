// Primeira execução: o assistente leva do zero a um sync com tudo instalado.
import { test, expect, mockSettings } from "./fixtures.mjs";

test("assistente completo: modo, editor, módulos, aparência e instalação", async ({ page }) => {
  await page.goto("index.html");
  const next = page.locator("#wzn");
  await expect(page.locator(".wz-main h2")).toBeVisible();

  await page.locator("[data-wzmode='user']").click(); // sem sudo (PC de laboratório)
  await next.click();
  await page.locator("[data-wzed]").first().click();
  await next.click();
  await expect(page.locator(".wz-main h2")).toHaveText(/instalar/i);
  await next.click();

  // aparência: a paleta escolhida vai para o settings
  await expect(page.getByText("Passo 4 de 6")).toBeVisible(); // Aparência
  const palette = page.locator("[data-set='kitty.palette'][data-val='dracula']").first();
  await palette.click();
  await expect(palette).toHaveClass(/on/);
  while ((await next.textContent()).trim() !== "Instalar agora") await next.click();
  await expect(next).toBeEnabled();
  await next.click();

  // o sync roda e o Início aparece com o relatório
  await expect(page.locator("#view .hx-wrap")).toBeVisible();
  await expect.poll(() => page.evaluate(() => !!window.MOCK.report), { timeout: 15_000 }).toBe(true);
  const s = await mockSettings(page);
  expect(s.mode).toBe("user");
  expect(s.modules.length).toBeGreaterThan(3);
  expect(s.options.kitty?.palette).toBe("dracula");
});

test("pular o assistente abre o hub", async ({ page }) => {
  await page.goto("index.html");
  await page.locator("#wzx").click();
  await expect(page.locator("nav [data-v='home']")).toBeVisible();
});
