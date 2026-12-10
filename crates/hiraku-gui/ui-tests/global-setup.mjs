// Gera target/ui-mock.json (catálogo e prévias reais do registry) antes dos testes.
import { execFileSync } from "node:child_process";

export default function globalSetup() {
  if (process.env.UI_MOCK_SKIP) return;
  execFileSync("cargo", ["run", "-q", "-p", "hiraku-hub", "--example", "mock_data", "--", "registry/modules", "target/ui-mock.json"], {
    stdio: "inherit",
  });
}
