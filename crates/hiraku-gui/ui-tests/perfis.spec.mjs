// Perfis: salvar, usar (inteiro ou parte), comparar, duplicar, importar.
import { test, expect, openHub, mockSettings } from "./fixtures.mjs";

const goProfiles = async page => {
  await page.keyboard.press("Control+7");
  await expect(page.locator("nav [data-v='profiles']")).toHaveClass(/on/);
};

test("salvar o atual, trocar para um pronto e voltar com desfazer", async ({ page }) => {
  await openHub(page);
  await goProfiles(page);
  await page.locator("[data-pfnew]").click();
  await page.locator("#pfname").fill("Meu setup");
  await page.locator(".pf-icb").nth(2).click();
  await page.locator("#pfok").click();
  await expect(page.locator(".pf-card.on")).toContainText("Meu setup");

  await page.locator("[data-pfuse='pronto-escrita']").click();
  await expect(page.locator(".pf-diff")).toContainText("glow habilitado");
  await page.locator("#pfok").click();
  await expect.poll(async () => (await mockSettings(page)).options.nvim?.perfil).toBe("escrita");
  await expect(page.locator(".pf-card.on")).toContainText("Escrita");

  // fica no histórico e dá para desfazer
  await page.keyboard.press("Control+6");
  const e = page.locator(".hs-it", { hasText: "Perfil «Escrita» aplicado" });
  await e.locator("[data-hundo]").click();
  await expect.poll(async () => (await mockSettings(page)).options.nvim?.perfil).toBeUndefined();
});

test("pegar só uma parte de um perfil", async ({ page }) => {
  await openHub(page);
  await goProfiles(page);
  const kittyBefore = (await mockSettings(page)).options.kitty?.palette;
  await page.locator("[data-pfpart='pronto-escrita']").click();
  await expect(page.locator(".pf-part input[value='nvim']")).toBeChecked();
  await page.locator("#pfok").click();
  await expect.poll(async () => (await mockSettings(page)).options.nvim?.perfil).toBe("escrita");
  expect((await mockSettings(page)).options.kitty?.palette).toBe(kittyBefore); // kitty não mudou
  expect((await mockSettings(page)).modules).not.toContain("glow");
});

test("comparar, duplicar, renomear, apagar e importar", async ({ page }) => {
  await openHub(page);
  await goProfiles(page);
  await page.locator("[data-pfcmp]").click();
  await page.locator("#pfb").selectOption("pronto-competicao");
  await expect(page.locator("#pfres")).toContainText("habilitado");
  await page.keyboard.press("Escape");

  await page.locator("[data-pfdup='pronto-minimalista']").click();
  const copy = page.locator(".pf-card", { hasText: "Minimalista (cópia)" });
  await expect(copy).toBeVisible();
  await copy.locator("[data-pfren]").click();
  await page.locator("#pfname").fill("Laboratório");
  await page.locator("#pfok").click();
  await expect(page.locator(".pf-card", { hasText: "Laboratório" })).toBeVisible();
  await page.locator(".pf-card", { hasText: "Laboratório" }).locator("[data-pfdel]").click();
  await page.locator("#pfok").click();
  await expect(page.locator(".pf-card", { hasText: "Laboratório" })).toHaveCount(0);

  await page.locator("[data-pfimp]").click();
  await page.locator("#pftext").fill('hiraku_profile = 1\nname = "Do Amigo"\nmodules = ["nvim", "sumiu"]');
  await page.locator("#pfok").click();
  await expect(page.locator(".pf-card", { hasText: "Do Amigo" })).toBeVisible();
  await expect(page.locator(".toast", { hasText: "sumiu" })).toBeVisible();

  // arquivo inválido: erro no próprio diálogo
  await page.locator("[data-pfimp]").click();
  await page.locator("#pftext").fill("isto não é um perfil");
  await page.locator("#pfok").click();
  await expect(page.locator("#pferr")).toContainText("não é um perfil");
});

test("perfil pela busca (Ctrl+K)", async ({ page }) => {
  await openHub(page);
  await page.keyboard.press("Control+k");
  await page.locator("#pal-q").fill("perfil minimalista");
  await page.keyboard.press("Enter");
  await expect(page.locator(".st-panel h2")).toHaveText("Usar «Minimalista»");
});
