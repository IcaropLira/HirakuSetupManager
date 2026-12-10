// ESLint só para pegar erro de verdade na interface (nome não declarado, import
// esquecido ou sobrando), sem regras de estilo. `npm run lint`.
import globals from "globals";

const rules = {
  "no-undef": "error",
  "no-unused-vars": ["error", { args: "none", caughtErrors: "none" }],
  "no-redeclare": "error",
  "no-dupe-keys": "error",
  "no-unreachable": "error",
  "no-const-assign": "error",
  "no-import-assign": "error",
};

export default [
  {
    files: ["crates/hiraku-gui/ui/js/**/*.js"],
    languageOptions: { ecmaVersion: 2024, sourceType: "module", globals: globals.browser },
    rules,
  },
  {
    files: ["crates/hiraku-gui/ui-tests/**/*.mjs", "*.config.mjs"],
    languageOptions: { ecmaVersion: 2024, sourceType: "module", globals: { ...globals.node, ...globals.browser } },
    rules,
  },
];
