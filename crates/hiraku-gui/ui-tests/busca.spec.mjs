// Busca global / paleta de comandos (Ctrl+K).
import { test, expect, openHub, mockSettings } from "./fixtures.mjs";

const open = async page => {
  await page.keyboard.press("Control+k");
  await expect(page.locator("#pal-q")).toBeFocused();
};

test("achar um tema pelo nome e aplicar com Enter", async ({ page }) => {
  await openHub(page);
  await open(page);
  await page.locator("#pal-q").fill("dracula");
  const first = page.locator(".pal-it").first();
  await expect(first).toContainText("Paleta de cores");
  await page.keyboard.press("Enter");
  await expect(page.locator("#palette")).toHaveCount(0);
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("dracula");
});

test("achar uma opção leva até ela em Personalizar", async ({ page }) => {
  await openHub(page);
  await open(page);
  await page.locator("#pal-q").fill("numeracao relativa"); // sem acento também acha
  const opt = page.locator(".pal-it", { hasText: "Neovim · Margem" }).first();
  await expect(opt).toBeVisible();
  await opt.click();
  await expect(page.locator("nav [data-v='custom']")).toHaveClass(/on/);
  await expect(page.locator("[data-czmod='nvim']")).toHaveClass(/on/);
  await expect(page.locator("[data-opt='nvim.relativenumber']")).toBeInViewport();
});

test("ações e navegação por teclado", async ({ page }) => {
  await openHub(page);
  await open(page);
  // vazio: ações e páginas
  await expect(page.locator(".pal-g").first()).toHaveText("Ações");
  await page.locator("#pal-q").fill("histor");
  await expect(page.locator(".pal-it.on")).toContainText("Histórico");
  await page.keyboard.press("Enter");
  await expect(page.locator("nav [data-v='history']")).toHaveClass(/on/);

  // setas mudam a seleção; Esc fecha sem fazer nada
  await page.locator("#btn-search").click();
  await page.locator("#pal-q").fill("estilo competicao");
  await expect(page.locator(".pal-it.on")).toContainText("Estilo Competição");
  await page.keyboard.press("ArrowDown");
  await expect(page.locator(".pal-it").nth(1)).toHaveClass(/on/);
  await page.keyboard.press("Escape");
  await expect(page.locator("#palette")).toHaveCount(0);
});

test("estilo pela busca é aplicado", async ({ page }) => {
  await openHub(page);
  await open(page);
  await page.locator("#pal-q").fill("estilo competicao neovim");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await mockSettings(page)).options.nvim?.perfil).toBe("competicao");
});

test("nada encontrado", async ({ page }) => {
  await openHub(page);
  await open(page);
  await page.locator("#pal-q").fill("xyzzy-nao-existe");
  await expect(page.locator(".pal-none")).toBeVisible();
});
