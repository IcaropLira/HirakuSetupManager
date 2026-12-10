// Configurações › Sistema: lembrar o sudo (consentimento próprio), registro de
// ações com root, integridade e desinstalar.
import { test, expect, openHub } from "./fixtures.mjs";

async function openSystem(page) {
  await page.keyboard.press("Control+,");
  await page.locator("[data-tab='system']").click();
  await expect(page.locator("#sudosave")).toBeAttached();
  await expect(page.locator(".sd-state")).not.toHaveText("verificando a regra…");
}

test("lembrar o sudo pede consentimento antes da senha", async ({ page }) => {
  await openHub(page);
  await openSystem(page);
  await expect(page.locator(".sd-state")).toContainText("desligado");
  await page.locator("#sudosave").click({ force: true });
  await expect(page.locator(".st-panel h2")).toHaveText("Lembrar a senha do sudo");
  await expect(page.locator(".sd-pk .tag")).toHaveCount(9);
  await expect(page.locator("#pwok")).toBeDisabled();
  await expect(page.locator("#pw")).toBeDisabled();
  await page.locator("#sd-ok").check();
  await page.locator("#pw").fill("senha");
  await page.locator("#pwok").click();
  await expect(page.locator(".sd-state")).toContainText("ligado: 9 pacote(s)");
  await page.locator("#sd-log").click();
  await expect(page.locator(".sd-log")).toContainText("sudoers.d/hiraku-icaro");
});

test("regra antiga e ampla: aviso e troca pela restrita", async ({ page }) => {
  await openHub(page, "&sudowide");
  await openSystem(page);
  await expect(page.locator(".sd-note.warn")).toContainText("ampla demais");
  await page.locator("#sd-fix").click();
  await page.locator("#sd-ok").check();
  await page.locator("#pw").fill("senha");
  await page.locator("#pwok").click();
  await expect(page.locator(".sd-state")).toContainText("ligado: 9 pacote(s)");
  await expect(page.locator(".sd-note.warn")).toHaveCount(0);

  // desligar = apagar a regra (com a senha)
  await page.locator("#sudosave").click({ force: true });
  await expect(page.locator("#pwok")).toHaveText("Apagar a regra");
  await page.locator("#pw").fill("senha");
  await page.locator("#pwok").click();
  await expect(page.locator(".sd-state")).toContainText("desligado");
});

test("verificar integridade e reparar", async ({ page }) => {
  await openHub(page);
  await page.keyboard.press("Control+i");
  await expect(page.locator("#hl-fix")).toBeEnabled({ timeout: 10_000 });
  await expect(page.locator(".st-panel")).toContainText("Arquivo antigo no lugar");
  await page.locator("#hl-fix").click();
  await expect.poll(() => page.evaluate(() => !!window.MOCK.repaired), { timeout: 10_000 }).toBe(true);
});

test("desinstalar tudo mostra o que voltou", async ({ page }) => {
  await openHub(page);
  await page.keyboard.press("Control+,");
  await page.locator("[data-tab='system']").click();
  await page.locator("#un-all").click();
  await page.locator("#un-go").click();
  // o resumo diz o que saiu e o que voltou (o .vimrc de antes do hiraku)
  await expect(page.locator(".st-panel")).toContainText(".config/kitty/a.conf");
});
