import {expect, mock, test} from "bun:test"
import {Address} from "@ton/core"

import {TonClient} from "../src/api/client"
import legacyPool from "./fixtures/liquid-staking-pool.json"
import ktonPool from "./fixtures/kton-liquid-staking-pool.json"

const MASTER = "EQBZpoyfKdk6MzJS3R9sb7y5rGvFrJdRR9isfWYsDzDUnc6l"
const POOL = "EQCPzr5yEMsRQXs4NJv9rOKPcTuhFHnnRIPWEbyH_2uV8r3f"

async function withClient(
  fetchResponse: (input: RequestInfo | URL, init?: RequestInit) => Promise<Response>,
  run: (client: TonClient) => Promise<void>,
) {
  const originalFetch = globalThis.fetch
  globalThis.fetch = Object.assign(mock(fetchResponse), {preconnect: originalFetch.preconnect})
  try {
    await run(
      new TonClient({
        v2BaseUrl: "https://toncenter.example/api/v2",
        v3BaseUrl: "https://toncenter.example/api/v3",
        addressNameBaseUrl: "https://toncenter.example/api",
      }),
    )
  } finally {
    globalThis.fetch = originalFetch
  }
}

for (const fixture of [
  {name: "Tonstakers", master: MASTER, pool: POOL, response: legacyPool},
  {
    name: "KTON v2",
    master: "EQBuIhXNNkWf9AW9miNGNTSO_uFZ23ejfIWrieXge5f733mw",
    pool: "EQA9HwEZD_tONfVz6lJS0PVKR5viEiEGyj9AuQewGQVnXPg0",
    response: ktonPool,
  },
]) {
  test(`confirms the ${fixture.name} minter and pool reference each other`, async () => {
    const requests: string[] = []
    await withClient(
      async (input, init) => {
        const url = new URL(input.toString())
        requests.push(url.pathname)
        if (url.pathname.endsWith("/accountStates")) {
          expect(url.searchParams.get("address")).toBe(fixture.pool)
          expect(url.searchParams.get("include_boc")).toBe("false")
          return Response.json({
            accounts: [
              {
                address: Address.parse(fixture.pool).toRawString().toUpperCase(),
                interfaces: ["tonstake_pool"],
              },
            ],
          })
        }
        expect(JSON.parse(String(init?.body))).toEqual({
          address: fixture.pool,
          method: "get_pool_full_data",
          stack: [],
        })
        return Response.json(fixture.response)
      },
      async client => {
        expect(
          await client.getJettonStakingPoolAddress({
            address: Address.parse(fixture.master).toRawString(),
            admin_address: fixture.pool,
          }),
        ).toBe(fixture.pool)
      },
    )
    expect(requests).toEqual(["/api/v3/accountStates", "/api/v3/runGetMethod"])
  })
}

test("does not look up absent or self-administered jetton admins", async () => {
  await withClient(
    async () => {
      throw new Error("Unexpected request")
    },
    async client => {
      for (const admin of [null, MASTER]) {
        expect(
          await client.getJettonStakingPoolAddress({address: MASTER, admin_address: admin}),
        ).toBeUndefined()
      }
    },
  )
})

test("does not present an ordinary admin account as a staking pool", async () => {
  await withClient(
    async input => {
      expect(new URL(input.toString()).pathname).toBe("/api/v3/accountStates")
      return Response.json({accounts: [{address: POOL, interfaces: ["wallet_v5r1"]}]})
    },
    async client => {
      expect(
        await client.getJettonStakingPoolAddress({address: MASTER, admin_address: POOL}),
      ).toBeUndefined()
    },
  )
})

test("rejects a pool that points to another minter", async () => {
  await withClient(
    async input => {
      return new URL(input.toString()).pathname.endsWith("/accountStates")
        ? Response.json({accounts: [{address: POOL, interfaces: ["tonstake_pool"]}]})
        : Response.json(ktonPool)
    },
    async client => {
      expect(
        await client.getJettonStakingPoolAddress({address: MASTER, admin_address: POOL}),
      ).toBeUndefined()
    },
  )
})

test("ignores unrelated accounts returned by the admin lookup", async () => {
  await withClient(
    async input => {
      expect(new URL(input.toString()).pathname).toBe("/api/v3/accountStates")
      return Response.json({accounts: [{address: MASTER, interfaces: ["tonstake_pool"]}]})
    },
    async client => {
      expect(
        await client.getJettonStakingPoolAddress({address: MASTER, admin_address: POOL}),
      ).toBeUndefined()
    },
  )
})
