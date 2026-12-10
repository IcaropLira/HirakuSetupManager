// Personalizar: as opções de cada programa são independentes (o Neovim não mexe no
// Vim), estilos aplicam e marcam, e todo tema tem prévia.
import { test, expect, openHub, go, mockSettings } from "./fixtures.mjs";

async function openModule(page, id) {
  await go(page, "custom");
  await page.locator(`[data-czmod='${id}']`).click();
  await expect(page.locator(`[data-czmod='${id}']`)).toHaveClass(/on/);
}

test("paleta do kitty muda e é gravada", async ({ page }) => {
  await openHub(page);
  await openModule(page, "kitty");
  await page.locator("[data-set='kitty.palette'][data-val='gruvbox']").first().click();
  await expect.poll(async () => (await mockSettings(page)).options.kitty?.palette).toBe("gruvbox");
});

test("tema do Neovim não altera o Vim (e vice-versa)", async ({ page }) => {
  await openHub(page);
  await page.evaluate(() => { window.MOCK.settings.modules.push("vim"); });
  await page.reload();
  await openModule(page, "nvim");
  const nvimTheme = page.locator("[data-set='nvim.colorscheme']").nth(3);
  const nv = await nvimTheme.getAttribute("data-val");
  await nvimTheme.click();
  await expect.poll(async () => (await mockSettings(page)).options.nvim?.colorscheme).toBe(nv);
  expect((await mockSettings(page)).options.vim?.colorscheme).toBeUndefined();

  await openModule(page, "vim");
  const vimTheme = page.locator("[data-set='vim.colorscheme']").nth(5);
  const vv = await vimTheme.getAttribute("data-val");
  await vimTheme.click();
  await expect.poll(async () => (await mockSettings(page)).options.vim?.colorscheme).toBe(vv);
  expect((await mockSettings(page)).options.nvim?.colorscheme).toBe(nv);
});

test("estilos: um de recursos e um de aparência se combinam", async ({ page }) => {
  await openHub(page);
  await openModule(page, "nvim");
  await page.locator("[data-preset='competicao']").click();
  await expect(page.locator("[data-preset='competicao']")).toHaveClass(/on/);
  const lookId = await page.evaluate(() => window.MOCK.cat().find(m => m.id === "nvim").presets.find(p => p.group === "aparencia").id);
  await page.locator(`[data-preset='${lookId}']`).click();
  await expect(page.locator(`[data-preset='${lookId}']`)).toHaveClass(/on/);
  await expect(page.locator("[data-preset='competicao']")).toHaveClass(/on/);
  expect((await mockSettings(page)).options.nvim?.perfil).toBe("competicao");
});

test("todo tema do Vim e do Neovim tem prévia de cores", async ({ page }) => {
  await openHub(page);
  await page.evaluate(() => { window.MOCK.settings.modules.push("vim"); });
  await page.reload();
  for (const id of ["nvim", "vim"]) {
    await openModule(page, id);
    await expect(page.locator(`[data-pal='${id}.colorscheme'] .th-prev`).first()).toBeVisible();
    // "auto" (o último escolhido no próprio editor) não tem cores fixas: mostra ↺
    const missing = await page
      .locator(`[data-pal='${id}.colorscheme'] .th-prev.none`)
      .evaluateAll(els => els.map(e => e.dataset.pv).filter(v => v !== "auto"));
    expect(missing, `${id}: temas sem prévia`).toEqual([]);
  }
});

test("alias vim=nvim: aviso e correção", async ({ page }) => {
  await openHub(page, "&alias");
  await page.evaluate(() => { window.MOCK.settings.modules.push("vim"); });
  await page.reload();
  await openModule(page, "nvim");
  await expect(page.locator(".ps-alias")).toBeVisible();
  await page.locator("[data-fixalias]").click();
  await expect(page.locator(".ps-alias")).toHaveCount(0);
});

test("tmux: estilos de uso e aparência sem prévia de editor, e plugins novos no Descobrir", async ({ page }) => {
  await openHub(page);
  await openModule(page, "tmux");
  await expect(page.locator(".ps .ep")).toHaveCount(0); // a prévia é só do Vim/Neovim
  await expect(page.locator(".ps-group h4").first()).toContainText("Uso");
  await page.locator("[data-preset='classico']").click();
  await expect(page.locator("[data-preset='classico']")).toHaveClass(/on/);
  await page.locator("[data-preset='barra-nord']").click();
  await expect(page.locator("[data-preset='barra-nord']")).toHaveClass(/on/);
  await expect(page.locator("[data-preset='classico']")).toHaveClass(/on/);
  const o = (await mockSettings(page)).options.tmux;
  expect([o.prefix, o.mouse, o.accent]).toEqual(["C-b", "false", "#88c0d0"]);
  await page.locator("[data-czcat='Recursos']").click();
  await page.locator("[data-czsec='Descobrir']").click();
  // A aba pode ainda estar sendo redesenhada pelos cliques de antes: tenta de novo só
  // enquanto a opção não mudou (clicar de novo depois desligaria).
  const on = async () => (await mockSettings(page)).options.tmux?.plugin_sessionist === "true";
  await expect(async () => {
    if (!(await on())) {
      await page.locator(".dc-card", { hasText: "sessionist" }).locator("label.sw").click();
      await page.waitForTimeout(400);
    }
    expect(await on()).toBe(true);
  }).toPass({ timeout: 10000 });
});

test("Personalizar: filtro Para no menu de programas", async ({ page }) => {
  await openHub(page);
  await go(page, "custom");
  const items = page.locator(".cz-item:not(.gl-item)");
  const all = await items.count();
  await page.locator("#czfor").selectOption("git");
  await expect(items).toHaveCount(2);
  await expect(items.filter({ hasText: "delta" })).toHaveCount(1);
  await expect(page.locator(".cz-item.on")).toContainText("lazygit"); // abre o primeiro da lista filtrada
  await page.locator("#czfor").selectOption("");
  await expect(items).toHaveCount(all);
});
