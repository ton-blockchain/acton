import {expect, test, type Page} from "@playwright/test"

import mainnetPool from "../../../explorer-core/tests/fixtures/liquid-staking-pool.json" with {
  type: "json",
}
import {prepareVisualPage} from "../support/visual"

const POOL_ADDRESS = "EQCPzr5yEMsRQXs4NJv9rOKPcTuhFHnnRIPWEbyH_2uV8r3f"
const TOKEN_ADDRESS = "EQBZpoyfKdk6MzJS3R9sb7y5rGvFrJdRR9isfWYsDzDUnc6l"

interface PoolFixtureOptions {
  readonly halted?: boolean
  readonly metadataFails?: boolean
  readonly failInitially?: boolean
  readonly ready?: Promise<void>
}

async function mockPool(page: Page, options: PoolFixtureOptions = {}) {
  let getterFails = options.failInitially ?? false
  const requests: unknown[] = []
  await page.route(
    url => url.pathname.startsWith("/api/"),
    async route => {
      const url = new URL(route.request().url())
      const address = url.searchParams.get("address") ?? POOL_ADDRESS
      const state = {
        address,
        balance: "777972702835209",
        code: null,
        data: null,
        frozen_hash: null,
        last_transaction_hash: "02".repeat(32),
        last_transaction_lt: "100",
        status: "active",
        account_state_hash: "03".repeat(32),
        code_hash: "0ab1fc1ade2541a1467af5b71a8d43bc0fce6dde1c6af0b6f9961097faae2df6",
        interfaces: ["tonstake_pool"],
        contract_methods: [],
        extra_currencies: {},
      }
      if (url.pathname.endsWith("/runGetMethod")) {
        requests.push(route.request().postDataJSON())
        await options.ready
        if (getterFails) {
          await route.fulfill({json: {...mainnetPool, exit_code: 11}})
          return
        }
        const pool = structuredClone(mainnetPool)
        if (options.halted) {
          pool.stack[1] = {type: "num", value: "-0x1"}
        }
        await route.fulfill({json: pool})
        return
      }
      if (url.pathname.endsWith("/masters") && options.metadataFails) {
        await route.fulfill({status: 503, json: {error: "Metadata unavailable"}})
        return
      }
      const responses: Record<string, unknown> = {
        addressInformation: state,
        accountStates: {accounts: [state], address_book: {}, metadata: {}},
        transactions: {transactions: [], address_book: {}},
        actions: {actions: [], address_book: {}, metadata: {}},
        getConfigParam: {config: {bytes: ""}},
        records: {records: []},
        wallets: {jetton_wallets: [], metadata: {}},
        masters: {
          jetton_masters: [
            {
              address: TOKEN_ADDRESS,
              jetton_content: {name: "Tonstakers", symbol: "tsTON", decimals: "9"},
              total_supply: "10355007165855293",
              mintable: true,
            },
          ],
          metadata: {},
        },
        items: {nft_items: []},
        source: {verified: false, bundle: null},
        abi: {},
      }
      const response = responses[url.pathname.split("/").at(-1) ?? ""]
      await route.fulfill({json: response ?? {}})
    },
  )
  return {
    requests,
    allowGetter: () => {
      getterFails = false
    },
  }
}

test.describe("Liquid staking pool", () => {
  test.beforeEach(async ({page}) => {
    await prepareVisualPage(page, {app: "explorer"})
  })

  test("loads on-chain metrics for a pool identified by its interface", async ({
    page,
  }, testInfo) => {
    const {requests} = await mockPool(page)
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet`)
    const pool = page.getByRole("region", {name: "Liquid staking pool", exact: true})
    await expect(pool.getByText("Active", {exact: true})).toBeVisible()
    await expect(pool.getByText("1 tsTON =", {exact: false})).toBeVisible()
    await expect(pool.getByText("10,377,941.25", {exact: false})).toBeVisible()
    await expect(pool.getByText("10,355,007.17 tsTON", {exact: false})).toBeVisible()
    await expect(pool.getByText("0.063%", {exact: true})).toBeVisible()
    await expect(pool.getByText("Open", {exact: true})).toBeVisible()
    expect(requests.length).toBeGreaterThan(0)
    for (const request of requests) {
      expect(request).toEqual({address: POOL_ADDRESS, method: "get_pool_full_data", stack: []})
    }
    await page.screenshot({path: testInfo.outputPath("liquid-staking-desktop.png"), fullPage: true})
    await pool.getByRole("button").first().click()
    await expect(page).toHaveURL(new RegExp(`/address/${TOKEN_ADDRESS}`))
  })

  test("shows loading and allows retry after a failed getter", async ({page}) => {
    let release: (() => void) | undefined
    const ready = new Promise<void>(resolve => {
      release = resolve
    })
    const {allowGetter} = await mockPool(page, {ready, failInitially: true})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet`)
    await expect(page.getByRole("region", {name: "Loading liquid staking pool"})).toBeVisible()
    release?.()
    const error = page.getByRole("region", {name: "Liquid staking pool details are unavailable"})
    await expect(error.getByText("get_pool_full_data failed with exit code 11")).toBeVisible()
    allowGetter()
    await error.getByRole("button", {name: "Retry"}).click()
    await expect(
      page.getByRole("heading", {name: "Liquid staking pool", exact: true}),
    ).toBeVisible()
  })

  test("keeps pool details available without token metadata", async ({page}) => {
    await mockPool(page, {metadataFails: true})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet`)
    const pool = page.getByRole("region", {name: "Liquid staking pool", exact: true})
    await expect(pool.getByText("1 token =", {exact: false})).toBeVisible()
    await expect(pool.getByText("10,377,941.25", {exact: false})).toBeVisible()
  })

  test("shows halted deposits on mobile without horizontal overflow", async ({page}, testInfo) => {
    await page.setViewportSize({width: 390, height: 844})
    await mockPool(page, {halted: true})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet`)
    const pool = page.getByRole("region", {name: "Liquid staking pool", exact: true})
    await expect(pool.getByText("Halted", {exact: true})).toBeVisible()
    await expect(pool.getByText("Closed", {exact: true})).toBeVisible()
    expect(await pool.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true)
    await page.screenshot({path: testInfo.outputPath("liquid-staking-mobile.png"), fullPage: true})
  })
})
