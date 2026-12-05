import {describe, expect, test} from "bun:test"

import {
  liquidStakingExchangeRate,
  liquidStakingTokenDecimals,
  liquidStakingTokenValue,
  parseLiquidStakingPool,
} from "../src/api/liquidStaking"
import type {V3RunGetMethodResponse} from "../src/api/types"
import mainnetPool from "./fixtures/liquid-staking-pool.json"

// Toncenter get_pool_full_data for EQCPzr5y…_2uV8r3f, captured 2026-12-05.
const response = mainnetPool as V3RunGetMethodResponse

describe("liquid staking pool", () => {
  test("decodes the live stack without rounding balances above Number.MAX_SAFE_INTEGER", () => {
    expect(parseLiquidStakingPool(response)).toEqual({
      state: 0,
      halted: false,
      totalBalance: 10_377_941_248_817_916n,
      interestRate: 10_500,
      depositsOpen: true,
      governanceFee: 0,
      jettonMinter: "EQBZpoyfKdk6MzJS3R9sb7y5rGvFrJdRR9isfWYsDzDUnc6l",
      supply: 10_355_007_165_855_293n,
      requestedForDeposit: 0n,
      requestedForWithdrawal: 0n,
      projectedBalance: 10_380_944_322_914_594n,
      projectedSupply: 10_355_007_165_855_293n,
    })
  })

  test("uses projected accounting for the token exchange rate", () => {
    const pool = parseLiquidStakingPool(response)
    expect(liquidStakingExchangeRate(pool)).toBe(1_002_504_793n)
    expect(liquidStakingExchangeRate(pool, 6)).toBe(1_002_504n)
    expect(liquidStakingExchangeRate({...pool, projectedSupply: 0n})).toBeUndefined()
  })

  test("values a holder's tokens before rounding the exchange rate", () => {
    const pool = parseLiquidStakingPool(response)
    expect(liquidStakingTokenValue(pool, 5_400_000_000_000_000n)).toBe(5_413_525_886_160_857n)
    expect(liquidStakingTokenValue(pool, 0n)).toBe(0n)
    expect(liquidStakingTokenValue({...pool, projectedSupply: 0n}, 1n)).toBeUndefined()
  })

  test("normalizes token decimals for both the overview and stakers", () => {
    expect(liquidStakingTokenDecimals("6")).toBe(6)
    expect(liquidStakingTokenDecimals(" 0 ")).toBe(0)
    for (const decimals of [undefined, "", " ", "37", "-1", "1.5", "invalid"]) {
      expect(liquidStakingTokenDecimals(decimals)).toBe(9)
    }
  })

  test("accepts decimal TVM booleans and keeps withdrawals in jetton units", () => {
    const updated = structuredClone(response)
    const stack = [...updated.stack]
    stack[1] = {type: "num", value: "-1"}
    stack[5] = {type: "num", value: "0"}
    stack[15] = {type: "num", value: "2500000000"}
    stack[17] = {type: "num", value: "1750000000"}
    const pool = parseLiquidStakingPool({...updated, stack})
    expect(pool.halted).toBe(true)
    expect(pool.depositsOpen).toBe(false)
    expect(pool.requestedForDeposit).toBe(2_500_000_000n)
    expect(pool.requestedForWithdrawal).toBe(1_750_000_000n)
  })

  test("rejects a failed getter and truncated replies", () => {
    expect(() => parseLiquidStakingPool({...response, exit_code: 11})).toThrow("exit code 11")
    expect(() => parseLiquidStakingPool({...response, stack: response.stack.slice(0, 29)})).toThrow(
      "unexpected stack",
    )
  })

  test.each([
    [1, {type: "num", value: "1"}],
    [2, {type: "num", value: Number.MAX_SAFE_INTEGER + 1}],
    [2, {type: "num", value: "-0x1"}],
    [3, {type: "num", value: "0x1000000"}],
    [11, {type: "num", value: "invalid"}],
    [12, {type: "cell", value: "invalid"}],
    [13, {type: "null", value: null}],
  ] as const)("rejects malformed or unsafe field %s", (index, entry) => {
    const stack = [...response.stack]
    stack[index] = entry
    expect(() => parseLiquidStakingPool({...response, stack})).toThrow("unexpected stack")
  })
})
