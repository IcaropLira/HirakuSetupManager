// Apps: catálogo por categoria, fonte de cada app, instalar vários de uma vez,
// atualizar, duplicados, detalhes com permissões e busca no Flathub.
import { test, expect, openHub, go } from "./fixtures.mjs";

const runs = page => page.evaluate(() => JSON.parse(JSON.stringify(window.MOCK.appsRuns || [])));
const card = (page, id) => page.locator(`[data-apcard='${id}']`);

async function open(page) {
  await openHub(page);
  await go(page, "apps");
  await expect(page.locator(".ap-card").first()).toBeVisible();
}

test("catálogo por categoria, com a origem de cada app", async ({ page }) => {
  await open(page);
  for (const c of ["Navegadores", "Produtividade", "Desenvolvimento", "Design", "Multimídia", "Jogos", "Utilitários"]) {
    await expect(page.locator(".hx-sec", { hasText: c })).toBeVisible();
  }
  // o Inkscape existe no Flathub e no apt: dá para escolher, Flathub primeiro
  const ink = card(page, "inkscape");
  await expect(ink.locator(".ap-src button.on")).toHaveText("Flathub");
  await ink.locator(".ap-src button", { hasText: "Distro (apt)" }).click();
  await expect(card(page, "inkscape").locator(".ap-src button.on")).toHaveText("Distro (apt)");
  // categoria e busca
  await page.locator("[data-apcat='Jogos']").click();
  await expect(page.locator(".ap-card")).toHaveCount(await page.locator(".ap-card", { hasText: /Steam|Lutris|Heroic|Prism/ }).count());
  await page.locator("[data-apcat='Todas']").click();
  await page.locator("#apq").fill("vetorial");
  await expect(page.locator(".ap-card")).toHaveCount(1);
  await expect(page.locator(".ap-card b").first()).toHaveText("Inkscape");
});

test("marca vários e instala de uma vez (pede a senha só para os da distro)", async ({ page }) => {
  await open(page);
  await card(page, "obs").locator("[data-apsel]").check();
  await card(page, "krita").locator(".ap-src button", { hasText: "Distro (apt)" }).click();
  await card(page, "krita").locator("[data-apsel]").check();
  await expect(page.locator(".ap-bar")).toContainText("2 apps marcados");
  await page.locator("[data-apbatch]").click();
  // o Krita vem do apt: senha do sudo antes de começar
  await expect(page.locator("#pw")).toBeVisible();
  await page.locator("#pw").fill("segredo");
  await page.locator("#pwok").click();
  await expect(page.locator(".ap-run li.ok")).toHaveCount(2);
  await page.locator("#apdone").click();
  expect((await runs(page)).map(j => [j.action, j.kind, j.package])).toEqual([["install", "flatpak", "com.obsproject.Studio"], ["install", "native", "krita"]]);
  await expect(card(page, "obs").locator(".tag.ok")).toHaveText("Instalado");
  await expect(page.locator(".ap-bar")).toHaveCount(0);
});

test("atualizações, duplicados e detalhes com permissões", async ({ page }) => {
  await open(page);
  // GIMP e a calculadora (fora do catálogo) têm versão nova
  await page.locator("[data-aptab='atualizacoes']").click();
  await expect(card(page, "gimp")).toContainText("→ 3.0.4");
  await expect(page.locator(".hx-sec", { hasText: "Outros Flatpaks" })).toBeVisible();
  await page.locator("[data-apall]").click();
  await expect(page.locator(".ap-run li.ok")).toHaveCount(2);
  await page.locator("#apdone").click();
  await expect(page.locator(".ap-empty")).toContainText("Tudo em dia");
  // VLC instalado pelo apt e pelo Flathub: Duplicado, remove um nos detalhes
  await page.locator("[data-aptab='instalados']").click();
  await expect(card(page, "vlc").locator(".tag.warn")).toHaveText("Duplicado");
  await card(page, "vlc").locator("[data-apinfo]").click();
  await expect(page.locator("#apperm")).toContainText("Internet");
  await expect(page.locator(".ap-dsrc").first()).toContainText("sandbox");
  await page.locator(".ap-drow", { hasText: "Distro (apt)" }).locator("[data-drm]").click();
  await page.locator("#pw").fill("segredo");
  await page.locator("#pwok").click();
  await page.locator("#apdone").click();
  await expect(card(page, "vlc").locator(".tag.warn")).toHaveCount(0);
  expect((await runs(page)).at(-1)).toMatchObject({ action: "remove", kind: "native", package: "vlc" });
});

test("busca no Flathub inteiro e mostra as permissões antes de instalar", async ({ page }) => {
  await open(page);
  await page.locator("#apq").fill("algo que não está no catálogo");
  await expect(page.locator(".ap-empty")).toBeVisible();
  await page.locator("[data-apflh]").click();
  await expect(page.locator("[data-aphit]")).toHaveCount(1);
  await page.locator("[data-aphitinfo]").click();
  await expect(page.locator("#apperm")).toContainText("Janela na tela");
  await page.locator(".st-panel [data-x]").last().click();
  await page.locator("[data-aphit]").click();
  await expect(page.locator(".ap-run li.ok")).toHaveCount(1);
  expect((await runs(page)).at(-1)).toMatchObject({ action: "install", kind: "flatpak", package: "io.github.exemplo.Teste" });
});
