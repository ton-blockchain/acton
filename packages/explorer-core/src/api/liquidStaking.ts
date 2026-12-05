import {Cell} from "@ton/core"

import type {V3RunGetMethodResponse, V3RunGetMethodStackEntry} from "./types"

/** Interest and governance fees are shares of 2^24 in the liquid staking protocol. */
export const LIQUID_STAKING_SHARE_BASE = 2 ** 24

export interface LiquidStakingPoolData {
  readonly state: number
  readonly halted: boolean
  readonly totalBalance: bigint
  readonly interestRate: number
  readonly depositsOpen: boolean
  readonly governanceFee: number
  readonly jettonMinter: string
  readonly supply: bigint
  readonly requestedForDeposit: bigint
  /** Withdrawals are denominated in liquid jetton units, not nanograms. */
  readonly requestedForWithdrawal: bigint
  readonly projectedBalance: bigint
  readonly projectedSupply: bigint
}

interface PoolStackLayout {
  readonly governanceFee: number
  readonly minter: number
  readonly projectedBalance: number
}

// KTON v2 adds an instant withdrawal fee before the rounds and three settings before the minter.
// Its SDK distinguishes these versions by the getter's 30- or 34-element stack.
const POOL_STACK_LAYOUTS: Readonly<Record<number, PoolStackLayout | undefined>> = {
  30: {governanceFee: 11, minter: 12, projectedBalance: 28},
  34: {governanceFee: 12, minter: 16, projectedBalance: 32},
}

/** Decode the get_pool_full_data layout shared by TON liquid staking pools. */
export function parseLiquidStakingPool(response: V3RunGetMethodResponse): LiquidStakingPoolData {
  if (response.exit_code !== 0) {
    throw new Error(`get_pool_full_data failed with exit code ${response.exit_code}`)
  }

  const {stack} = response
  const layout = POOL_STACK_LAYOUTS[stack.length]
  if (!layout) throw unexpectedStack()

  const minterEntry = stack[layout.minter]
  if (
    (minterEntry?.type !== "cell" && minterEntry?.type !== "slice") ||
    typeof minterEntry.value !== "string"
  ) {
    throw unexpectedStack()
  }

  let jettonMinter: string
  try {
    jettonMinter = Cell.fromBase64(minterEntry.value).beginParse().loadAddress().toString()
  } catch {
    throw unexpectedStack()
  }

  return {
    state: readBoundedNumber(stack[0], 255),
    halted: readBoolean(stack[1]),
    totalBalance: readAmount(stack[2]),
    interestRate: readBoundedNumber(stack[3], LIQUID_STAKING_SHARE_BASE - 1),
    depositsOpen: readBoolean(stack[5]),
    governanceFee: readBoundedNumber(stack[layout.governanceFee], LIQUID_STAKING_SHARE_BASE - 1),
    jettonMinter,
    supply: readAmount(stack[layout.minter + 1]),
    requestedForDeposit: readAmount(stack[layout.minter + 3]),
    requestedForWithdrawal: readAmount(stack[layout.minter + 5]),
    projectedBalance: readAmount(stack[layout.projectedBalance]),
    projectedSupply: readAmount(stack[layout.projectedBalance + 1]),
  }
}

/** Nanograms per whole liquid token, using projected end-of-round accounting. */
export function liquidStakingExchangeRate(
  pool: LiquidStakingPoolData,
  decimals = 9,
): bigint | undefined {
  if (pool.projectedSupply === 0n) return undefined
  return (pool.projectedBalance * 10n ** BigInt(decimals)) / pool.projectedSupply
}

/** Estimate a holder's stake without rounding the exchange rate first. */
export function liquidStakingTokenValue(
  pool: LiquidStakingPoolData,
  amount: bigint,
): bigint | undefined {
  if (pool.projectedSupply === 0n) return undefined
  return (amount * pool.projectedBalance) / pool.projectedSupply
}

/** Indexer metadata can encode decimals as either a JSON number or a string. */
export function liquidStakingTokenDecimals(value: unknown): number {
  if (typeof value !== "string" && typeof value !== "number") return 9
  if (typeof value === "string" && !/^\d+$/.test(value.trim())) return 9
  const decimals = Number(value)
  return Number.isInteger(decimals) && decimals >= 0 && decimals <= 36 ? decimals : 9
}

function readInteger(entry: V3RunGetMethodStackEntry | undefined): bigint {
  if (entry?.type !== "num") throw unexpectedStack()
  const {value} = entry
  if (typeof value === "number" && Number.isSafeInteger(value)) return BigInt(value)
  if (typeof value === "string" && /^-?(?:0x[\da-f]+|\d+)$/i.test(value)) {
    // Toncenter encodes TVM true as -0x1, which BigInt cannot parse directly.
    return value.startsWith("-") ? -BigInt(value.slice(1)) : BigInt(value)
  }
  throw unexpectedStack()
}

function readAmount(entry: V3RunGetMethodStackEntry | undefined): bigint {
  const value = readInteger(entry)
  if (value < 0n) throw unexpectedStack()
  return value
}

function readBoundedNumber(entry: V3RunGetMethodStackEntry | undefined, maximum: number): number {
  const value = readAmount(entry)
  if (value > BigInt(maximum)) throw unexpectedStack()
  return Number(value)
}

function readBoolean(entry: V3RunGetMethodStackEntry | undefined): boolean {
  const value = readInteger(entry)
  if (value !== 0n && value !== -1n) throw unexpectedStack()
  return value === -1n
}

function unexpectedStack(): Error {
  return new Error("get_pool_full_data returned an unexpected stack")
}
