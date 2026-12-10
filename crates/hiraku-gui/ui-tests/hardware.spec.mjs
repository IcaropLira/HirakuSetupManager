// Sistema › Visão geral: leituras do hardware, alertas, gráficos e encerrar processo.
import { test, expect, openHub, go } from "./fixtures.mjs";

test("visão geral mostra o hardware e atualiza sozinha", async ({ page }) => {
  await openHub(page);
  await go(page, "system");
  // é a primeira aba
  await expect(page.locator("[data-sytab='overview'].on")).toBeVisible();
  const cards = page.locator(".hw-card");
  await expect(cards).toHaveCount(5); // processador, memória, vídeo, bateria, rede
  await expect(cards.nth(0)).toContainText("AMD Ryzen 7 5800U");
  await expect(page.locator(".hw-cores i")).toHaveCount(8);
  await expect(page.locator(".hw-card", { hasText: "Bateria" })).toContainText("saúde 88%");
  await expect(page.locator(".hw-al.warn")).toContainText("92% usado");
  await expect(page.locator(".hw-row", { hasText: "nvme0n1p3" })).toContainText("41.0 GB livres");
  await expect(page.locator(".hw-row", { hasText: "cpu_fan" })).toContainText("rpm");
  // o gráfico cresce com as leituras (uma a cada 2 s)
  await expect.poll(async () => (await page.locator(".hw-card").first().locator("polyline").getAttribute("points"))?.split(" ").length ?? 0, { timeout: 9000 }).toBeGreaterThanOrEqual(3);
  // o cargo passa de metade do processador: em destaque
  await expect(page.locator(".hw-procs tr.hot", { hasText: "cargo" })).toBeVisible();
  // processo de outro usuário não tem Encerrar
  await expect(page.locator(".hw-procs tr", { hasText: "NetworkManager" }).locator("[data-hwkill]")).toHaveCount(0);
});

test("encerrar um processo pede confirmação e explica o que acontece", async ({ page }) => {
  await openHub(page);
  await go(page, "system");
  await page.locator("[data-hwkill='5120']").click();
  await expect(page.locator(".st-panel")).toContainText("O que não foi salvo nele pode se perder");
  await page.locator("#hwok").click();
  await expect(page.locator(".hw-procs tr", { hasText: "cargo" })).toHaveCount(0);
  // sair da página para de ler
  await go(page, "home");
  const n = await page.evaluate(() => window.MOCK.hwT);
  await page.waitForTimeout(4500);
  expect(await page.evaluate(() => window.MOCK.hwT)).toBe(n);
});
