import {useEffect, useState, type MouseEvent} from "react"

import {
  Button,
  DataTable,
  DataTableBody,
  DataTableCell,
  DataTableEmpty,
  DataTableHead,
  DataTableHeaderCell,
  DataTableRow,
  DataTableSkeletonRows,
  DataTableTable,
  GramAmount,
  TokenAmount,
} from "@acton/ui"

import type {TonClient} from "../api/client"
import {addressKey} from "../api/compilerAbi"
import {liquidStakingTokenDecimals, liquidStakingTokenValue} from "../api/liquidStaking"
import type {JettonWallet} from "../api/types"
import type {LiquidStakingPoolDetailsState} from "../hooks/useLiquidStakingPool"
import {ExplorerAddressChip} from "./ExplorerAddressChip"
import styles from "./StakingPoolDetails.module.css"

const STAKERS_PAGE_SIZE = 50

interface LiquidStakingPoolStakersTabProps {
  readonly state: LiquidStakingPoolDetailsState
  readonly client: TonClient
  readonly onRetry: () => void
  readonly onAddressClick?: (address: string, event?: MouseEvent<HTMLElement>) => void
}

interface StakersState {
  readonly status: "loading" | "success" | "error"
  readonly wallets: readonly JettonWallet[]
  readonly nextOffset: number
  readonly hasMore: boolean
  readonly error?: string
}

export function LiquidStakingPoolStakersTab({
  state,
  client,
  onRetry,
  onAddressClick,
}: LiquidStakingPoolStakersTabProps) {
  if (state.status === "loading") return <StakersTableSkeleton />
  if (state.status === "error") {
    return (
      <div className={styles.tabFooter}>
        <span role="alert">Stakers are unavailable: {state.message}</span>
        <Button type="button" size="sm" variant="outline" onClick={onRetry}>
          Retry
        </Button>
      </div>
    )
  }

  return (
    <LiquidStakingPoolStakers
      key={state.data.jettonMinter}
      state={state}
      client={client}
      onAddressClick={onAddressClick}
    />
  )
}

function LiquidStakingPoolStakers({
  state: {data, token},
  client,
  onAddressClick,
}: Omit<LiquidStakingPoolStakersTabProps, "state" | "onRetry"> & {
  readonly state: Extract<LiquidStakingPoolDetailsState, {status: "success"}>
}) {
  const [request, setRequest] = useState({offset: 0, reloadKey: 0})
  const [stakers, setStakers] = useState<StakersState>({
    status: "loading",
    wallets: [],
    nextOffset: 0,
    hasMore: false,
  })

  useEffect(() => {
    let active = true
    setStakers(current => ({...current, status: "loading", error: undefined}))

    void client
      .getJettonWallets(undefined, [data.jettonMinter], {
        limit: STAKERS_PAGE_SIZE,
        offset: request.offset,
        sort: "desc",
        excludeZeroBalance: true,
      })
      .then(wallets => {
        if (!active) return
        setStakers(current => {
          // Offset pages can overlap as live balances change. Keep the latest wallet record.
          const merged = new Map(
            [...(request.offset === 0 ? [] : current.wallets), ...wallets].map(wallet => [
              addressKey(wallet.address),
              wallet,
            ]),
          )
          return {
            status: "success",
            wallets: [...merged.values()]
              .filter(wallet => BigInt(wallet.balance) > 0n)
              .sort((left, right) => {
                const leftBalance = BigInt(left.balance)
                const rightBalance = BigInt(right.balance)
                return leftBalance === rightBalance ? 0 : leftBalance > rightBalance ? -1 : 1
              }),
            nextOffset: request.offset + wallets.length,
            hasMore: wallets.length === STAKERS_PAGE_SIZE,
          }
        })
      })
      .catch(error => {
        if (active) {
          setStakers(current => ({
            ...current,
            status: "error",
            error: error instanceof Error ? error.message : String(error),
          }))
        }
      })

    return () => {
      active = false
    }
  }, [client, data.jettonMinter, request])

  const decimals = liquidStakingTokenDecimals(token?.decimals)

  return (
    <div>
      <p className={styles.tabDescription}>
        Current holders of the pool's liquid token. Stake is estimated at the pool's projected
        exchange rate.
      </p>
      <DataTable className={styles.flushTable} minWidth="44rem">
        <DataTableTable
          aria-label="Liquid staking pool stakers"
          aria-busy={stakers.status === "loading"}
        >
          <StakersTableHead />
          <DataTableBody>
            {stakers.wallets.map(wallet => {
              const balance = BigInt(wallet.balance)
              const stake = liquidStakingTokenValue(data, balance)
              return (
                <DataTableRow key={wallet.address} hover>
                  <DataTableCell>
                    <ExplorerAddressChip address={wallet.owner} onAddressClick={onAddressClick} />
                  </DataTableCell>
                  <DataTableCell align="right">
                    <TokenAmount
                      decimals={decimals}
                      maximumFractionDigits={3}
                      symbol={token?.symbol || "tokens"}
                      useGrouping
                      value={balance}
                    />
                  </DataTableCell>
                  <DataTableCell align="right" tone="strong">
                    {stake === undefined ? (
                      "—"
                    ) : (
                      <GramAmount maximumFractionDigits={3} useGrouping value={stake} />
                    )}
                  </DataTableCell>
                  <DataTableCell align="right" tone="muted">
                    {formatShare(balance, data.supply)}
                  </DataTableCell>
                </DataTableRow>
              )
            })}
            {stakers.status === "loading" && <DataTableSkeletonRows columns={4} rows={3} />}
            {stakers.status === "success" && stakers.wallets.length === 0 && !stakers.hasMore && (
              <DataTableEmpty colSpan={4}>No stakers found</DataTableEmpty>
            )}
          </DataTableBody>
        </DataTableTable>
      </DataTable>
      {(stakers.hasMore || stakers.status === "error") && (
        <div className={styles.tabFooter}>
          {stakers.error && <span role="alert">Stakers are unavailable: {stakers.error}</span>}
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={stakers.status === "loading"}
            onClick={() =>
              setRequest(current => ({
                offset: stakers.status === "error" ? current.offset : stakers.nextOffset,
                reloadKey: current.reloadKey + 1,
              }))
            }
          >
            {stakers.status === "loading" ? "Loading..." : stakers.error ? "Retry" : "Load more"}
          </Button>
        </div>
      )}
    </div>
  )
}

function StakersTableHead() {
  return (
    <DataTableHead>
      <DataTableRow>
        <DataTableHeaderCell>Address</DataTableHeaderCell>
        <DataTableHeaderCell align="right" columnWidth="12rem">
          Token balance
        </DataTableHeaderCell>
        <DataTableHeaderCell align="right" columnWidth="12rem">
          Estimated stake
        </DataTableHeaderCell>
        <DataTableHeaderCell align="right" columnWidth="7rem">
          Share
        </DataTableHeaderCell>
      </DataTableRow>
    </DataTableHead>
  )
}

function StakersTableSkeleton() {
  return (
    <DataTable className={styles.flushTable} minWidth="44rem">
      <DataTableTable aria-label="Loading stakers" aria-busy="true">
        <StakersTableHead />
        <DataTableBody>
          <DataTableSkeletonRows columns={4} rows={3} />
        </DataTableBody>
      </DataTableTable>
    </DataTable>
  )
}

function formatShare(balance: bigint, supply: bigint): string {
  if (supply === 0n) return "—"
  const percent = Number((balance * 100_000n) / supply) / 1000
  return `${percent.toLocaleString("en-US", {maximumFractionDigits: 3})}%`
}
