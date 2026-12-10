// Testes de interface do app desktop: a página roda no navegador com o MOCK do
// ui/js/dev/mock.js no lugar do backend Tauri, alimentado pelo catálogo real do registry
// (crates/hiraku-hub/examples/mock_data.rs). Rode com `npm run test:ui`.
import { defineConfig } from "@playwright/test";

const chrome = process.env.PW_CHROME; // navegador já instalado (sem `playwright install`)

export default defineConfig({
  testDir: "crates/hiraku-gui/ui-tests",
  testMatch: "*.spec.mjs",
  globalSetup: "./crates/hiraku-gui/ui-tests/global-setup.mjs",
  timeout: 30_000,
  expect: { timeout: 5_000 },
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["list"], ["html", { open: "never", outputFolder: "target/ui-report" }]] : "list",
  outputDir: "target/ui-results",
  use: {
    baseURL: "http://127.0.0.1:4317/",
    viewport: { width: 1360, height: 880 },
    colorScheme: "dark",
    locale: "pt-BR",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
    launchOptions: chrome ? { executablePath: chrome, args: ["--no-sandbox"] } : {},
  },
  webServer: {
    command: "python3 -m http.server 4317 --bind 127.0.0.1 --directory crates/hiraku-gui/ui",
    url: "http://127.0.0.1:4317/index.html",
    reuseExistingServer: !process.env.CI,
    stdout: "ignore",
    stderr: "ignore",
  },
});
