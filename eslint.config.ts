import { defineConfig } from "eslint/config";
import eslint from "@eslint/js";
import ts from "typescript-eslint";
import globals from "globals";
import svelte from "eslint-plugin-svelte";
import svelteConfig from "./svelte.config";

export default defineConfig(
  { ignores: ["src/ipc_bindings.ts"] },
  {
    files: ["src/**/*.ts", "src/**/*.svelte"],
    extends: [eslint.configs.recommended, ts.configs.recommendedTypeChecked],
    languageOptions: { parserOptions: { projectService: true } },
    rules: {
      "@typescript-eslint/strict-boolean-expressions": "error",
    },
  },
  ...svelte.configs["flat/recommended"],
  {
    files: ["src/**/*.svelte", "src/**/*.svelte.ts"],
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
      parserOptions: {
        parser: ts.parser,
        extraFileExtensions: [".svelte"],
        svelteConfig,
        projectService: true,
      },
    },
  },
);
