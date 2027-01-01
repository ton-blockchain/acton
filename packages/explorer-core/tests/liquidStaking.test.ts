import {describe, expect, test} from "bun:test"

import {
  liquidStakingExchangeRate,
  liquidStakingTokenDecimals,
  liquidStakingTokenValue,
  parseLiquidStakingPool,
} from "../src/api/liquidStaking"
import type {V3RunGetMethodResponse} from "../src/api/types"
import mainnetPool from "./fixtures/liquid-staking-pool.json"
import ktonPool from "./fixtures/kton-liquid-staking-pool.json"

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

  test("decodes the extended KTON v2 stack captured from EQA9HwEZ…GQVnXPg0", () => {
    const pool = parseLiquidStakingPool(ktonPool as V3RunGetMethodResponse)
    expect(pool).toEqual({
      state: 0,
      halted: false,
      totalBalance: 2_047_836_174_202_587n,
      interestRate: 10_000,
      depositsOpen: true,
      governanceFee: 2_684_355,
      jettonMinter: "EQBuIhXNNkWf9AW9miNGNTSO_uFZ23ejfIWrieXge5f733mw",
      supply: 1_865_400_348_538_323n,
      requestedForDeposit: 0n,
      requestedForWithdrawal: 0n,
      projectedBalance: 2_048_854_939_449_749n,
      projectedSupply: 1_865_400_348_538_323n,
    })
    expect(liquidStakingExchangeRate(pool)).toBe(1_098_345_961n)
    expect(liquidStakingTokenValue(pool, 1_000_000_000_000n)).toBe(1_098_345_961_527n)
  })

  test("reads KTON v2 payout amounts independently of the extra governance fields", () => {
    const stack = [...(ktonPool as V3RunGetMethodResponse).stack]
    stack[13] = {type: "num", value: "999"}
    stack[15] = {type: "num", value: "123"}
    stack[19] = {type: "num", value: "2500000000"}
    stack[21] = {type: "num", value: "1750000000"}
    const pool = parseLiquidStakingPool({...ktonPool, stack} as V3RunGetMethodResponse)
    expect(pool.requestedForDeposit).toBe(2_500_000_000n)
    expect(pool.requestedForWithdrawal).toBe(1_750_000_000n)
  })

  test("rejects unknown layouts and incomplete KTON v2 replies", () => {
    const extended = ktonPool as V3RunGetMethodResponse
    for (const length of [0, 29, 30, 31, 32, 33, 35]) {
      const stack = Array.from(
        {length},
        (_, index) => extended.stack[index] ?? {type: "num", value: "0x0"},
      )
      expect(() => parseLiquidStakingPool({...extended, stack})).toThrow("unexpected stack")
    }
    const stack = [...extended.stack]
    stack[16] = {type: "num", value: "0"}
    expect(() => parseLiquidStakingPool({...extended, stack})).toThrow("unexpected stack")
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
    expect(liquidStakingTokenDecimals(6)).toBe(6)
    expect(liquidStakingTokenDecimals(0)).toBe(0)
    expect(liquidStakingTokenDecimals(36)).toBe(36)
    for (const decimals of [
      undefined,
      null,
      "",
      " ",
      "37",
      "-1",
      "1.5",
      "invalid",
      -1,
      37,
      1.5,
      Number.NaN,
      Number.POSITIVE_INFINITY,
      true,
      false,
      {},
      [],
      9n,
    ]) {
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
