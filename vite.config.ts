import { fileURLToPath, URL } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

function create_package_alias(name: string, entry_file: string) {
  const pkg_path = fileURLToPath(new URL(`wasm/${name}/pkg/`, import.meta.url));
  return [
    {
      find: new RegExp(`^@pupu/${name}$`),
      replacement: `${pkg_path}${entry_file}`,
    },
    {
      find: new RegExp(`^@pupu/${name}/(.*)$`),
      replacement: `${pkg_path}$1`,
    },
  ];
}

export default defineConfig({
  clearScreen: false,
  plugins: [tailwindcss(), svelte()],
  build: {
    target: "esnext",
  },
  worker: {
    format: "es",
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  resolve: {
    alias: [
      {
        find: "~",
        replacement: fileURLToPath(new URL("src", import.meta.url)),
      },
      ...create_package_alias("endpoint", "endpoint_wasm.js"),
      ...create_package_alias("sqlite-worker", "sqlite_worker.js"),
    ],
  },
});
