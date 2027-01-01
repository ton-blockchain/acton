import path from "node:path"
import process from "node:process"

import {defineConfig, devices} from "@playwright/test"

const repositoryRoot = path.resolve(import.meta.dirname, "../..")
const localnetNodePort = Number(process.env.ACTON_UI_E2E_NODE_PORT ?? 15_411)
const explorerUiPort = Number(process.env.ACTON_UI_E2E_EXPLORER_UI_PORT ?? 14_307)
const tonConnectDappPort = Number(process.env.ACTON_UI_E2E_TONCONNECT_DAPP_PORT ?? 14_308)
const tonConnectBridgePort = Number(process.env.ACTON_UI_E2E_TONCONNECT_BRIDGE_PORT ?? 14_309)
const studioUiPort = Number(process.env.ACTON_UI_E2E_STUDIO_UI_PORT ?? 14_310)
const faucetUiPort = Number(process.env.ACTON_UI_E2E_FAUCET_UI_PORT ?? 14_311)
const tonConnectBridgeUrl = `http://127.0.0.1:${tonConnectBridgePort}/bridge`
const actonBinary = process.env.ACTON_E2E_BIN ?? path.join(repositoryRoot, "target/debug/acton")
const studioProjectRoot = path.join(repositoryRoot, "packages/ui-e2e/fixtures/studio-project")

export default defineConfig({
  testDir: "./e2e",
  outputDir: path.join(repositoryRoot, "test-results/acton-ui-e2e"),
  fullyParallel: false,
  timeout: 45_000,
  expect: {
    timeout: 5000,
    toHaveScreenshot: {
      pathTemplate:
        "{testDir}/__image_snapshots__/{projectName}/{testFileName}/{arg}{-snapshotSuffix}{ext}",
    },
  },
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  reporter: "list",
  use: {
    actionTimeout: 5000,
    colorScheme: "light",
    locale: "en-US",
    screenshot: "only-on-failure",
    timezoneId: "UTC",
    trace: "retain-on-failure",
  },
  projects: [
    {
      name: "faucet-desktop",
      testMatch: /faucet\/.*\.spec\.ts/,
      use: {
        ...devices["Desktop Chrome"],
        baseURL: `http://127.0.0.1:${faucetUiPort}`,
        viewport: {width: 1440, height: 1000},
      },
    },
    {
      name: "explorer-desktop",
      testMatch: /explorer\/.*\.spec\.ts/,
      use: {
        ...devices["Desktop Chrome"],
        baseURL: `http://127.0.0.1:${explorerUiPort}`,
        viewport: {width: 1440, height: 1000},
      },
    },
    {
      name: "studio-desktop",
      testMatch: /studio\/.*\.spec\.ts/,
      use: {
        ...devices["Desktop Chrome"],
        baseURL: `http://127.0.0.1:${studioUiPort}`,
        viewport: {width: 1440, height: 1000},
      },
    },
  ],
  webServer: [
    {
      command: `bun run build && bun run preview --port ${faucetUiPort}`,
      cwd: path.join(repositoryRoot, "packages/faucet-ui"),
      port: faucetUiPort,
      reuseExistingServer: false,
      timeout: 60_000,
    },
    {
      command: "bun run packages/ui-e2e/fixtures/localnet/start.ts",
      cwd: repositoryRoot,
      env: {
        ACTON_E2E_BIN: actonBinary,
        ACTON_UI_E2E_NODE_PORT: String(localnetNodePort),
      },
      wait: {stdout: /Snapshot fixture ready/},
      reuseExistingServer: false,
      timeout: 180_000,
    },
    {
      command: `bun run build && XDG_CONFIG_HOME=../../target/wrangler-config WRANGLER_LOG_PATH=../../target/wrangler-logs bunx wrangler pages dev dist --ip 127.0.0.1 --port ${explorerUiPort} --compatibility-date 2026-06-18`,
      cwd: path.join(repositoryRoot, "packages/explorer-ui"),
      env: process.env.CHECK_UI_SNAPSHOTS === "1" ? {VITE_EXPLORER_NEW_YEAR: "off"} : {},
      port: explorerUiPort,
      reuseExistingServer: false,
      timeout: 60_000,
    },
    {
      command: `ACTON_UI_E2E_TONCONNECT_BRIDGE_PORT=${tonConnectBridgePort} bun run bridge-server.ts`,
      cwd: path.join(repositoryRoot, "packages/ui-e2e/fixtures/tonconnect-dapp"),
      url: `http://127.0.0.1:${tonConnectBridgePort}/health`,
      reuseExistingServer: false,
      timeout: 30_000,
    },
    {
      command: `VITE_TON_CONNECT_BRIDGE_URL=${tonConnectBridgeUrl} bunx vite --host 127.0.0.1 --port ${tonConnectDappPort}`,
      cwd: path.join(repositoryRoot, "packages/ui-e2e/fixtures/tonconnect-dapp"),
      port: tonConnectDappPort,
      reuseExistingServer: false,
      timeout: 30_000,
    },
    {
      command: `bun run build && ${JSON.stringify(actonBinary)} studio --project-root ${JSON.stringify(studioProjectRoot)} start --port ${studioUiPort} --no-open`,
      cwd: path.join(repositoryRoot, "packages/studio-ui"),
      env: {
        VITE_TON_CONNECT_BRIDGE_URL: tonConnectBridgeUrl,
        XDG_CONFIG_HOME: path.join(repositoryRoot, "target/ui-e2e/studio-config"),
      },
      url: `http://127.0.0.1:${studioUiPort}/api/v1/health`,
      reuseExistingServer: false,
      timeout: 90_000,
    },
  ],
})
