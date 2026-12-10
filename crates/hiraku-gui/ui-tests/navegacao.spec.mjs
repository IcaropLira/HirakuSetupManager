// Cada aba abre sem erro, pelos botões e pelos atalhos de teclado.
import { test, expect, openHub, go } from "./fixtures.mjs";

const VIEWS = [
  ["home", "Control+1"],
  ["modules", "Control+2"],
  ["custom", "Control+3"],
  ["conflicts", "Control+4"],
  ["updates", "Control+5"],
  ["history", "Control+6"],
  ["profiles", "Control+7"],
  ["apps", "Control+8"],
  ["system", "Control+9"],
];

test("todas as abas abrem pelo menu", async ({ page }) => {
  await openHub(page);
  for (const [view] of VIEWS) {
    await go(page, view);
    await expect(page.locator("#view")).not.toBeEmpty();
  }
});

test("atalhos Ctrl+1…9, Ctrl+, e Esc", async ({ page }) => {
  await openHub(page);
  for (const [view, key] of VIEWS.slice().reverse()) {
    await page.keyboard.press(key);
    await expect(page.locator(`nav [data-v='${view}']`)).toHaveClass(/on/);
  }
  await page.keyboard.press("Control+,");
  await expect(page.locator(".st-panel h2")).toHaveText("Configurações");
  await page.keyboard.press("Escape");
  await expect(page.locator("#overlay")).toBeHidden();
});

test("tema claro/escuro alterna e persiste", async ({ page }) => {
  await openHub(page);
  const theme = () => page.evaluate(() => JSON.parse(localStorage.getItem("hsm.ui") || "{}").theme);
  const before = await theme();
  await page.locator("#btn-theme").click();
  await expect.poll(theme).not.toBe(before);
  await page.reload();
  await expect.poll(theme).not.toBe(before);
});

test("menu Arquivo abre e fecha", async ({ page }) => {
  await openHub(page);
  await page.locator(".menubar .nvt", { hasText: "Arquivo" }).click();
  await expect(page.locator(".nvm[data-m='file']")).toBeVisible();
  await page.keyboard.press("Escape");
});
