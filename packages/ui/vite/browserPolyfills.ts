// biome-ignore lint/correctness/noNodejsModules: Vite plugins run in Node.js during builds
import {createRequire} from "node:module"

import inject from "@rollup/plugin-inject"

const require = createRequire(import.meta.url)
const buffer = require.resolve("buffer/")
const path = require.resolve("path-browserify")
const globals = {
  Buffer: ["buffer", "Buffer"] as [string, string],
  process: "process",
}

/** Provide the Node globals and module imports used by TON libraries in browser builds. */
export function browserPolyfills() {
  const transform = {inject: globals}

  return [
    {
      name: "acton:browser-polyfills",
      config: () => ({
        define: {global: "globalThis"},
        resolve: {
          alias: {
            buffer,
            "node:buffer": buffer,
            path,
            "node:path": path,
            process: require.resolve("process/browser"),
          },
        },
        build: {rolldownOptions: {transform}},
        optimizeDeps: {include: ["buffer", "process", "path"], rolldownOptions: {transform}},
      }),
    },
    // The dev server serves application modules outside the dependency optimizer.
    {...inject(globals), apply: "serve" as const, enforce: "post" as const},
  ]
}
