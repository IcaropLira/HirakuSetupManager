// Base dos testes: injeta o catálogo real, fixa o tema e falha o teste em qualquer
// erro de JavaScript ou de console da página.
import { test as base, expect } from "@playwright/test";
import fs from "node:fs";

const MOCK_DATA = fs.readFileSync("target/ui-mock.json", "utf8");
const UI_PREFS = { theme: "dark", accent: "#c2577f", font: "serif", live: true, every: 86400 };

export const test = base.extend({
  page: async ({ page }, use) => {
    const errors = [];
    page.on("pageerror", e => errors.push(`pageerror: ${e.message}`));
    page.on("console", m => {
      if (m.type() === "error" && !m.text().startsWith("Failed to load resource")) errors.push(`console: ${m.text()}`);
    });
    page.on("response", r => {
      if (r.status() >= 400 && !r.url().endsWith("/favicon.ico")) errors.push(`HTTP ${r.status()} ${r.url()}`);
    });
    await page.addInitScript(`window.MOCK_EXTRA = ${MOCK_DATA};
      if (!sessionStorage.getItem("ui-test")) { sessionStorage.setItem("ui-test", "1"); localStorage.setItem("hsm.ui", ${JSON.stringify(JSON.stringify(UI_PREFS))}); }`);
    await use(page);
    expect(errors, "a página não pode ter erro de JavaScript").toEqual([]);
  },
});
export { expect };

/** Abre o app já configurado (hub), sem o assistente. `q` vai na URL (ex.: "&sudowide"). */
export async function openHub(page, q = "") {
  await page.goto(`index.html?hub${q}`);
  await expect(page.locator("#view .hx-wrap, #view .hx-main").first()).toBeVisible();
}

/** Estado do backend simulado (o que o app gravaria no settings.toml). */
export const mockSettings = page => page.evaluate(() => JSON.parse(JSON.stringify(window.MOCK.settings)));

/** Vai para uma aba do topo pelo menu principal. */
export async function go(page, view) {
  await page.locator(`nav [data-v='${view}']`).click();
  await expect(page.locator(`nav [data-v='${view}']`)).toHaveClass(/on|active|sel/);
}
