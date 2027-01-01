import path from "node:path"

import react from "@vitejs/plugin-react"
import {defineConfig} from "vite"

import {browserPolyfills} from "../ui/vite/browserPolyfills.ts"
import {themeBootstrap} from "../ui/vite/themeBootstrap.ts"

export default defineConfig({
  plugins: [
    themeBootstrap({defaultTheme: "light", storageKey: "acton-ui-gallery-theme"}),
    react(),
    browserPolyfills(),
  ],
  resolve: {
    alias: {
      "@acton/transaction-ui": path.resolve(import.meta.dirname, "../transaction-ui/src"),
      "@acton/ui": path.resolve(import.meta.dirname, "../ui/src"),
    },
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
  server: {
    host: "127.0.0.1",
    port: 3008,
  },
})
