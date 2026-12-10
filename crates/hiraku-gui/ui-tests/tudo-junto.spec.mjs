// Personalizar › Tudo junto: tema global, fonte e ícones.
import { test, expect, openHub, go, mockSettings } from "./fixtures.mjs";

async function open(page) {
  await go(page, "custom");
  await page.locator("[data-czmod='__tudo']").click();
  await expect(page.locator("#cz-global h2")).toHaveText("Tudo junto");
  await expect(page.locator(".gl-th").first()).toBeVisible();
}

test("tema global muda kitty, Neovim, Vim e tmux de uma vez", async ({ page }) => {
  await openHub(page);
  await open(page);
  await page.locator(".gl-th[data-glth='dracula']").click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("dracula");
  const s = await mockSettings(page);
  expect(s.options.nvim?.colorscheme).toBeTruthy();
  expect(s.options.vim?.colorscheme).toBeTruthy();
  expect(s.options.tmux?.accent).toMatch(/^#/);
  await expect(page.locator(".gl-th.on")).toContainText("Dracula");
  // filtro claros/escuros
  await page.locator("[data-glfilter='claros']").click();
  await expect(page.locator(".gl-th[data-glth='dracula']")).toHaveCount(0);
  // fica no histórico, num passo só
  await page.keyboard.press("Control+6");
  await expect(page.locator(".hs-it", { hasText: "Tema global «Dracula»" })).toHaveCount(1);
});

test("Iogurte vem primeiro, em destaque como Popular", async ({ page }) => {
  await openHub(page);
  await open(page);
  const first = page.locator(".gl-th").first();
  await expect(first).toHaveAttribute("data-glth", "indigo");
  await expect(first).toHaveClass(/hot/);
  await expect(first.locator(".gl-name b")).toHaveText("Iogurte");
  await expect(first.locator(".tag.hot")).toHaveText("★ Popular");
  await expect(page.locator(".tag.hot")).toHaveCount(1);
  // os nomes vêm do registry de verdade: o colorscheme "sassa" se chama Iogurte
  await expect(first.locator(".gl-eds")).toContainText("Iogurte");
  expect(await page.locator(".gl-name, .gl-eds").allInnerTexts()).not.toContainEqual(expect.stringMatching(/sassa/i));
  // ...e o nome antigo fica só como easter egg na prévia do Iogurte
  await expect(first.locator(".gl-prev")).toContainText("let sassa = 42");
  await expect(page.locator(".gl-prev", { hasText: "sassa" })).toHaveCount(1);
  await first.click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("indigo");
  const s = await mockSettings(page);
  expect([s.options.nvim?.colorscheme, s.options.vim?.colorscheme]).toEqual(["sassa", "sassa"]);
});

test("fonte e ícones", async ({ page }) => {
  await openHub(page);
  await open(page);
  await page.locator("[data-glfont='FiraCode Nerd Font']").click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.font_family).toBe("FiraCode Nerd Font");
  expect((await mockSettings(page)).modules).toContain("font-fira-code");
  await expect(page.locator(".gl-font.on")).toContainText("FiraCode");
  // clica no interruptor visível (o checkbox fica escondido por baixo dele)
  const sw = page.locator("label.sw:has(#glicons)");
  await sw.scrollIntoViewIfNeeded();
  await sw.click();
  await expect.poll(async () => (await mockSettings(page)).options.nvim?.nerd_font).toBe("false");
  expect((await mockSettings(page)).options.vim?.nerd_font).toBe("false");
});
