import {expect, test, type Page} from "@playwright/test"
import {Address} from "@ton/core"

import type {JettonWallet} from "../../../explorer-core/src/api/types"

import mainnetPool from "../../../explorer-core/tests/fixtures/liquid-staking-pool.json" with {
  type: "json",
}
import ktonPool from "../../../explorer-core/tests/fixtures/kton-liquid-staking-pool.json" with {
  type: "json",
}
import {prepareVisualPage} from "../support/visual"

const POOL_ADDRESS = "EQCPzr5yEMsRQXs4NJv9rOKPcTuhFHnnRIPWEbyH_2uV8r3f"
const TOKEN_ADDRESS = "EQBZpoyfKdk6MzJS3R9sb7y5rGvFrJdRR9isfWYsDzDUnc6l"
const KTON_POOL_ADDRESS = "EQA9HwEZD_tONfVz6lJS0PVKR5viEiEGyj9AuQewGQVnXPg0"
const KTON_TOKEN_ADDRESS = "EQBuIhXNNkWf9AW9miNGNTSO_uFZ23ejfIWrieXge5f733mw"
const STAKING_MINTER_CODE_HASH = "93b438a335eebb4f152bedc0cf5b0650612b8219b53f23560c47c09f37bccaba"

function stakerWallet(index: number, balance: string): JettonWallet {
  return {
    address: `0:${(index + 2000).toString(16).padStart(64, "0")}`,
    owner: `0:${(index + 1000).toString(16).padStart(64, "0")}`,
    balance,
    jetton: TOKEN_ADDRESS,
    code_hash: "04".repeat(32),
    data_hash: "05".repeat(32),
    last_transaction_lt: "100",
  }
}

const STAKERS = [stakerWallet(0, "1000000000000"), stakerWallet(1, "500000000000")]

interface PoolFixtureOptions {
  readonly implementation?: "tonstakers" | "kton"
  readonly tokenDecimals?: unknown
  readonly minterCodeHash?: string
  readonly halted?: boolean
  readonly metadataFails?: boolean
  readonly failInitially?: boolean
  readonly ready?: Promise<void>
  readonly stakerPages?: readonly (readonly JettonWallet[])[]
  readonly stakersFailureOffset?: number
  readonly stakersReady?: Promise<void>
  readonly simplePoolAccounting?: boolean
  readonly zeroSupply?: boolean
}

function poolResponse(options: PoolFixtureOptions) {
  if (options.implementation === "kton") {
    return structuredClone(ktonPool)
  }
  const pool = structuredClone(mainnetPool)
  if (options.halted) {
    pool.stack[1] = {type: "num", value: "-0x1"}
  }
  if (options.simplePoolAccounting) {
    pool.stack[2] = {type: "num", value: "3000000000000"}
    pool.stack[13] = {type: "num", value: "2000000000000"}
    pool.stack[28] = {type: "num", value: "3000000000000"}
    pool.stack[29] = {type: "num", value: "2000000000000"}
  }
  if (options.zeroSupply) {
    pool.stack[13] = {type: "num", value: "0"}
    pool.stack[29] = {type: "num", value: "0"}
  }
  return pool
}

async function mockPool(page: Page, options: PoolFixtureOptions = {}) {
  const isKton = options.implementation === "kton"
  const poolAddress = isKton ? KTON_POOL_ADDRESS : POOL_ADDRESS
  const tokenAddress = isKton ? KTON_TOKEN_ADDRESS : TOKEN_ADDRESS
  const tokenDecimals = options.tokenDecimals === undefined ? "9" : options.tokenDecimals
  const minterCodeHash = options.minterCodeHash ?? STAKING_MINTER_CODE_HASH
  let getterFails = options.failInitially ?? false
  let stakersFail = options.stakersFailureOffset !== undefined
  const requests: unknown[] = []
  const stakerRequests: URL[] = []
  const poolAccountRequests: URL[] = []
  page.on("request", request => {
    const url = new URL(request.url())
    if (
      url.pathname.endsWith("/accountStates") &&
      url.searchParams.get("address") === poolAddress
    ) {
      poolAccountRequests.push(url)
    }
  })
  const codeHashForAddress = (address: string) =>
    Address.parse(address).equals(Address.parse(tokenAddress))
      ? minterCodeHash
      : "0ab1fc1ade2541a1467af5b71a8d43bc0fce6dde1c6af0b6f9961097faae2df6"
  const interfacesForAddress = (address: string) => {
    const parsed = Address.parse(address)
    if (parsed.equals(Address.parse(poolAddress))) {
      return ["tonstake_pool"]
    }
    if (parsed.equals(Address.parse(tokenAddress))) {
      return ["jetton_master"]
    }
    return []
  }
  await page.route(
    url => url.pathname.startsWith("/api/"),
    async route => {
      const url = new URL(route.request().url())
      const address = url.searchParams.get("address") ?? poolAddress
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
        code_hash: codeHashForAddress(address),
        interfaces: interfacesForAddress(address),
        contract_methods: [],
        extra_currencies: {},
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
              address: tokenAddress,
              admin_address: poolAddress,
              jetton_content: {
                name: isKton ? "KTON" : "Tonstakers",
                symbol: isKton ? "KTON" : "tsTON",
                decimals: tokenDecimals,
              },
              total_supply: isKton ? "1865400348538323" : "10355007165855293",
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
  await page.route(
    url => url.pathname.endsWith("/runGetMethod"),
    async route => {
      requests.push(route.request().postDataJSON())
      await options.ready
      await route.fulfill({
        json: getterFails ? {...mainnetPool, exit_code: 11} : poolResponse(options),
      })
    },
  )
  await page.route(
    url => url.pathname.endsWith("/wallets") && url.searchParams.has("jetton_address"),
    async route => {
      const url = new URL(route.request().url())
      stakerRequests.push(url)
      const offset = Number(url.searchParams.get("offset") ?? 0)
      await options.stakersReady
      if (stakersFail && offset === options.stakersFailureOffset) {
        await route.fulfill({status: 503, json: {error: "Stakers temporarily unavailable"}})
        return
      }
      await route.fulfill({
        json: {
          jetton_wallets: (options.stakerPages?.[offset / 50] ?? (offset === 0 ? STAKERS : [])).map(
            wallet => ({...wallet, jetton: tokenAddress}),
          ),
          metadata: {},
        },
      })
    },
  )
  return {
    requests,
    stakerRequests,
    poolAccountRequests,
    allowGetter: () => {
      getterFails = false
    },
    allowStakers: () => {
      stakersFail = false
    },
  }
}

test.describe("Liquid staking pool", () => {
  test.beforeEach(async ({page}) => {
    await prepareVisualPage(page, {app: "explorer"})
  })

  for (const token of [
    {
      label: "ordinary",
      codeHash: "6bf8f48ca97d3fd9c8e553344efe7af030c322459e2ee2197a052162f1961bfb",
    },
    {label: "unknown", codeHash: "01".repeat(32)},
  ]) {
    test(`does not probe staking pools for an ${token.label} jetton master`, async ({page}) => {
      const {requests, poolAccountRequests} = await mockPool(page, {minterCodeHash: token.codeHash})
      await page.goto(`/address/${TOKEN_ADDRESS}?network=mainnet#history`)
      const card = page.locator('[data-account-context-card="jetton"]')
      await expect(card.getByRole("button", {name: "Metadata", exact: true})).toBeVisible()
      const methods = page.getByRole("button", {name: "Methods", exact: true})
      await expect(methods).toBeVisible()
      await methods.click()
      await expect(page).toHaveURL(/#get-methods$/)
      await page.getByRole("button", {name: "History", exact: true}).click()
      await expect(page).toHaveURL(/#history$/)
      await expect(card.getByText("Staking pool", {exact: true})).toHaveCount(0)
      expect(poolAccountRequests).toHaveLength(0)
      expect(requests).toHaveLength(0)
    })
  }

  for (const implementation of ["tonstakers", "kton"] as const) {
    test(`links the ${implementation} minter to its verified staking pool`, async ({page}) => {
      await mockPool(page, {implementation})
      const tokenAddress = implementation === "kton" ? KTON_TOKEN_ADDRESS : TOKEN_ADDRESS
      const poolAddress = implementation === "kton" ? KTON_POOL_ADDRESS : POOL_ADDRESS
      await page.goto(`/address/${tokenAddress}?network=mainnet#history`)
      const card = page.locator('[data-account-context-card="jetton"]')
      const poolRow = card.getByText("Staking pool", {exact: true}).locator("..")
      await expect(poolRow).toBeVisible()
      await poolRow.getByRole("button").first().click()
      await expect(page).toHaveURL(new RegExp(`/address/${poolAddress}`))
      await expect(
        page.getByRole("heading", {name: "Liquid staking pool", exact: true}),
      ).toBeVisible()
    })
  }

  for (const adminLookup of ["ordinary", "unavailable"] as const) {
    test(`keeps the minter card usable with an ${adminLookup} pool lookup`, async ({page}) => {
      const {requests} = await mockPool(page)
      const isAdminLookup = (url: URL) =>
        url.pathname.endsWith("/accountStates") && url.searchParams.get("address") === POOL_ADDRESS
      await page.route(isAdminLookup, async route => {
        if (adminLookup === "unavailable") {
          await route.fulfill({status: 503, json: {error: "Index unavailable"}})
        } else {
          await route.fulfill({
            json: {accounts: [{address: POOL_ADDRESS, interfaces: ["wallet_v5r1"]}]},
          })
        }
      })
      const lookup = page.waitForResponse(response => isAdminLookup(new URL(response.url())))
      await page.goto(`/address/${TOKEN_ADDRESS}?network=mainnet#history`)
      await lookup
      const card = page.locator('[data-account-context-card="jetton"]')
      await card.getByRole("button", {name: "Metadata", exact: true}).click()
      await expect(page.getByRole("dialog", {name: "Metadata", exact: true})).toBeVisible()
      await expect(card.getByText("Staking pool", {exact: true})).toHaveCount(0)
      expect(requests).toHaveLength(0)
    })
  }

  test("keeps the minter's pool link within a narrow card", async ({page}, testInfo) => {
    await page.setViewportSize({width: 390, height: 844})
    await mockPool(page)
    await page.goto(`/address/${TOKEN_ADDRESS}?network=mainnet#history`)
    const card = page.locator('[data-account-context-card="jetton"]')
    await expect(card.getByText("Staking pool", {exact: true})).toBeVisible()
    expect(await card.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true)
    await page.screenshot({
      path: testInfo.outputPath("minter-staking-pool-mobile.png"),
      fullPage: true,
    })
  })

  test("renders KTON v2 overview and stakers from its extended getter reply", async ({
    page,
  }, testInfo) => {
    const {stakerRequests} = await mockPool(page, {implementation: "kton", tokenDecimals: 9})
    await page.goto(`/address/${KTON_POOL_ADDRESS}?network=mainnet#stakers`)
    const pool = page.getByRole("region", {name: "Liquid staking pool", exact: true})
    await expect(pool.getByText("Active", {exact: true})).toBeVisible()
    await expect(pool.getByText("2,047,836.17", {exact: false})).toBeVisible()
    await expect(pool.getByText("1 KTON =", {exact: false})).toBeVisible()
    await expect(pool.getByText("1,865,400.35 KTON", {exact: false})).toBeVisible()
    await expect(pool.getByText("16%", {exact: true})).toBeVisible()
    const row = page
      .getByRole("table", {name: "Liquid staking pool stakers"})
      .getByRole("row")
      .nth(1)
    await expect(row.getByRole("cell").nth(1)).toHaveText("1,000 KTON")
    await expect(row.getByRole("cell").nth(2)).toHaveText("1,098.346 GRAM")
    await expect(row.getByRole("cell").nth(3)).toHaveText("0.053%")
    expect(stakerRequests[0]?.searchParams.get("jetton_address")).toBe(KTON_TOKEN_ADDRESS)
    await page.screenshot({path: testInfo.outputPath("kton-pool-stakers.png"), fullPage: true})
  })

  for (const metadata of [
    {
      label: "numeric",
      decimals: 6,
      supply: "2,000,000 tsTON",
      balance: "1,000,000 tsTON",
      rate: "0.0015 GRAM",
    },
    {
      label: "null",
      decimals: null,
      supply: "2,000 tsTON",
      balance: "1,000 tsTON",
      rate: "1.5 GRAM",
    },
  ]) {
    test(`handles ${metadata.label} token decimals in the overview and Stakers`, async ({page}) => {
      await mockPool(page, {simplePoolAccounting: true, tokenDecimals: metadata.decimals})
      await page.goto(`/address/${POOL_ADDRESS}?network=mainnet#stakers`)
      const pool = page.getByRole("region", {name: "Liquid staking pool", exact: true})
      await expect(pool.getByText(metadata.supply, {exact: true})).toBeVisible()
      await expect(pool.getByText(`1 tsTON = ${metadata.rate}`, {exact: true})).toBeVisible()
      const row = page
        .getByRole("table", {name: "Liquid staking pool stakers"})
        .getByRole("row")
        .nth(1)
      await expect(row.getByRole("cell").nth(1)).toHaveText(metadata.balance)
      await expect(row.getByRole("cell").nth(2)).toHaveText("1,500 GRAM")
    })
  }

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
    await page.getByRole("button", {name: "Stakers", exact: true}).click()
    await expect(page.getByRole("table", {name: "Liquid staking pool stakers"})).toContainText(
      "1,000 tokens",
    )
  })

  test("loads holders only when Stakers opens and links to owners", async ({page}, testInfo) => {
    const {requests, stakerRequests} = await mockPool(page, {simplePoolAccounting: true})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet`)
    await expect(
      page.getByRole("heading", {name: "Liquid staking pool", exact: true}),
    ).toBeVisible()
    const poolRequests = requests.length
    expect(stakerRequests).toHaveLength(0)
    await page.getByRole("button", {name: "Stakers", exact: true}).click()
    await expect(page).toHaveURL(/#stakers$/)
    const table = page.getByRole("table", {name: "Liquid staking pool stakers"})
    await expect(table.getByRole("row")).toHaveCount(3)
    await expect(table.getByRole("columnheader")).toHaveText([
      "Address",
      "Token balance",
      "Estimated stake",
      "Share",
    ])
    const first = table.getByRole("row").nth(1)
    await expect(first.getByRole("cell").nth(1)).toHaveText("1,000 tsTON")
    await expect(first.getByRole("cell").nth(2)).toHaveText("1,500 GRAM")
    await expect(first.getByRole("cell").nth(3)).toHaveText("50%")
    await expect(table.getByRole("row").nth(2).getByRole("cell").nth(3)).toHaveText("25%")
    expect(requests).toHaveLength(poolRequests)
    expect(stakerRequests[0]?.searchParams.get("jetton_address")).toBe(TOKEN_ADDRESS)
    expect(stakerRequests[0]?.searchParams.get("sort")).toBe("desc")
    expect(stakerRequests[0]?.searchParams.get("exclude_zero_balance")).toBe("true")
    await page.screenshot({path: testInfo.outputPath("liquid-staking-stakers.png"), fullPage: true})
    await first.getByRole("button").first().click()
    await expect(page).toHaveURL(
      new RegExp(`/address/${Address.parse(STAKERS[0].owner).toString()}`),
    )
    await expect(page.getByRole("button", {name: "Stakers", exact: true})).toHaveCount(0)
  })

  test("keeps loaded stakers on a page error and deduplicates overlapping pages", async ({
    page,
  }) => {
    const firstPage = Array.from({length: 50}, (_, index) =>
      stakerWallet(index, String(1000 - index)),
    )
    const {stakerRequests, allowStakers} = await mockPool(page, {
      stakerPages: [firstPage, [firstPage[49] as JettonWallet, stakerWallet(50, "1")]],
      stakersFailureOffset: 50,
    })
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet#stakers`)
    const table = page.getByRole("table", {name: "Liquid staking pool stakers"})
    await expect(table.getByRole("row")).toHaveCount(51)
    await page.getByRole("button", {name: "Load more", exact: true}).click()
    await expect(page.getByRole("alert")).toHaveText(/Stakers temporarily unavailable/)
    await expect(table.getByRole("row")).toHaveCount(51)
    allowStakers()
    await page.getByRole("button", {name: "Retry", exact: true}).click()
    await expect(table.getByRole("row")).toHaveCount(52)
    await expect(page.getByRole("button", {name: "Load more", exact: true})).toHaveCount(0)
    expect(stakerRequests.map(url => url.searchParams.get("offset") ?? "0")).toEqual([
      "0",
      "50",
      "50",
    ])
  })

  test("retries the first holder page and shows the empty state", async ({page}) => {
    const {allowStakers} = await mockPool(page, {stakerPages: [[]], stakersFailureOffset: 0})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet#stakers`)
    await expect(page.getByRole("alert")).toHaveText(/Stakers temporarily unavailable/)
    await expect(page.getByText("No stakers found", {exact: true})).toHaveCount(0)
    allowStakers()
    await page.getByRole("button", {name: "Retry", exact: true}).click()
    await expect(page.getByText("No stakers found", {exact: true})).toBeVisible()
  })

  test("supports direct Stakers links and zero pool supply", async ({page}) => {
    await mockPool(page, {zeroSupply: true})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet#stakers`)
    const table = page.getByRole("table", {name: "Liquid staking pool stakers"})
    const row = table.getByRole("row").nth(1)
    await expect(row.getByRole("cell").nth(2)).toHaveText("—")
    await expect(row.getByRole("cell").nth(3)).toHaveText("—")
    await page.reload()
    await expect(row.getByRole("cell").nth(3)).toHaveText("—")
    await expect(page).toHaveURL(/#stakers$/)
  })

  test("ignores a late holders response after leaving Stakers", async ({page}) => {
    let release: (() => void) | undefined
    const stakersReady = new Promise<void>(resolve => {
      release = resolve
    })
    await mockPool(page, {stakersReady})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet#stakers`)
    const table = page.getByRole("table", {name: "Liquid staking pool stakers"})
    await expect(table).toHaveAttribute("aria-busy", "true")
    await page.getByRole("button", {name: "History", exact: true}).click()
    await expect(page).toHaveURL(/#history$/)
    release?.()
    await expect(table).toHaveCount(0)
    await page.getByRole("button", {name: "Stakers", exact: true}).click()
    await expect(page).toHaveURL(/#stakers$/)
    await expect(table.getByRole("row")).toHaveCount(3)
  })

  test("shows halted deposits on mobile without horizontal overflow", async ({page}, testInfo) => {
    await page.setViewportSize({width: 390, height: 844})
    await mockPool(page, {halted: true})
    await page.goto(`/address/${POOL_ADDRESS}?network=mainnet#stakers`)
    const pool = page.getByRole("region", {name: "Liquid staking pool", exact: true})
    await expect(pool.getByText("Halted", {exact: true})).toBeVisible()
    await expect(pool.getByText("Closed", {exact: true})).toBeVisible()
    expect(await pool.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true)
    await expect(page.getByRole("table", {name: "Liquid staking pool stakers"})).toBeVisible()
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
    ).toBe(true)
    await page.screenshot({path: testInfo.outputPath("liquid-staking-mobile.png"), fullPage: true})
  })
})
