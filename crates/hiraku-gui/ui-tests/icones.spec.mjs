// Logos e ícones: módulos e apps mostram o logo (ou um ícone do que fazem), nunca uma letra.
import { test, expect, openHub, go } from "./fixtures.mjs";

test("módulos e apps com logo, sem letra no lugar do ícone", async ({ page }) => {
  await openHub(page);
  await go(page, "modules");
  const tiles = page.locator(".pj-card .pj-tile");
  await expect(tiles.first()).toBeVisible();
  const n = await tiles.count();
  for (let i = 0; i < n; i++) {
    await expect(tiles.nth(i).locator("svg")).toHaveCount(1);
    expect((await tiles.nth(i).innerText()).trim(), "sem texto no ícone").toBe("");
  }
  await go(page, "apps");
  await expect(page.locator(".ap-card").first()).toBeVisible();
  // apps conhecidos usam o logo da marca, não o ícone genérico da categoria
  for (const id of ["firefox", "gimp", "vlc", "discord", "steam"]) {
    const html = await page.locator(`[data-apcard='${id}'] .lg-tile`).innerHTML();
    expect(html, id).toContain("<svg");
  }
  expect(await page.locator(".ap-card .lg-tile:not(:has(svg))").count()).toBe(0);
  // menu do topo sem símbolos soltos
  await expect(page.locator("nav [data-v='home']")).toHaveText("Início");
  await expect(page.locator("nav [data-v='custom']")).not.toHaveClass(/nv-accent/);
});
