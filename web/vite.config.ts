// Build configuration for the swcirc browser application.
//
// The production site is fully static: `base: "./"` keeps every asset URL
// relative so the built `dist/` directory can be served from any path,
// including the `file://`-adjacent custom schemes used by packaged
// applications.

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import packageJson from "./package.json";

/**
 * Serve the repository fixtures to the dev server so the UI can be reviewed
 * with `?mock=1` before the WebAssembly engine has been built. This plugin is
 * only active for `vite` (dev / serve); it is not part of a production build
 * and the application never fetches the fixtures itself outside DEV.
 */
function fixturesForDev(): Plugin {
  return {
    name: "swcirc-dev-fixtures",
    apply: "serve",
    configureServer(server) {
      // `pnpm dev` normally runs from `web/`, but tolerate being started from
      // the repository root as well.
      const candidates = [
        resolve(process.cwd(), "../docs/fixtures"),
        resolve(process.cwd(), "docs/fixtures"),
      ];
      const fixtures =
        candidates.find((directory) =>
          existsSync(resolve(directory, "half-adder.result.json")),
        ) ?? candidates[0];
      server.middlewares.use("/docs/fixtures/", (request, response, next) => {
        const path = (request.url ?? "").split("?")[0] ?? "";
        const name = decodeURIComponent(path.replace(/^\/+/, ""));
        if (!/^[A-Za-z0-9._-]+\.json$/.test(name)) {
          next();
          return;
        }
        try {
          const body = readFileSync(resolve(fixtures, name));
          response.statusCode = 200;
          response.setHeader("Content-Type", "application/json; charset=utf-8");
          response.setHeader("Cache-Control", "no-store");
          response.end(body);
        } catch {
          next();
        }
      });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [fixturesForDev()],
  define: {
    __APP_VERSION__: JSON.stringify(packageJson.version),
  },
  build: {
    outDir: "dist",
    target: "es2020",
    sourcemap: false,
    emptyOutDir: true,
  },
  server: {
    port: 5173,
  },
});
