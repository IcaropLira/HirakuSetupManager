// Conflitos: diff colorido e resolução.
import { test, expect, openHub, go } from "./fixtures.mjs";

test("mostra o diff e resolve", async ({ page }) => {
  await openHub(page);
  await go(page, "conflicts");
  await expect(page.locator(".cf-item")).toHaveCount(1);
  await expect(page.locator("#diff .a")).toContainText("eza");
  await expect(page.locator("#diff .d")).toContainText("ls -la");
  await page.locator("[data-resolve='mine']").click();
  await expect(page.locator(".toast").last()).toBeVisible();
});
