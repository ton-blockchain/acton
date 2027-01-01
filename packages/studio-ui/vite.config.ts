import path from "node:path"

import react from "@vitejs/plugin-react"
import {defineConfig} from "vite"

import {gzipEmbeddedAssets} from "../ui/vite/embeddedAssets.ts"
import {browserPolyfills} from "../ui/vite/browserPolyfills.ts"
import {themeBootstrap} from "../ui/vite/themeBootstrap.ts"

const outputDirectory = path.resolve(import.meta.dirname, "dist")

export default defineConfig({
  plugins: [
    themeBootstrap({storageKey: "acton-studio-theme"}),
    react(),
    browserPolyfills(),
    gzipEmbeddedAssets(outputDirectory),
  ],
  resolve: {
    alias: {
      "@acton/transaction-ui": path.resolve(import.meta.dirname, "../transaction-ui/src"),
    },
  },
  build: {
    outDir: outputDirectory,
    emptyOutDir: true,
  },
  server: {
    host: "127.0.0.1",
    port: 3015,
    proxy: {
      "/api": "http://127.0.0.1:3016",
    },
  },
  preview: {
    port: 3015,
  },
})
