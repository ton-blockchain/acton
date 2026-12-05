import {useCallback, useEffect, useState} from "react"

import type {TonClient} from "../api/client"
import type {LiquidStakingPoolData} from "../api/liquidStaking"
import type {JettonContent} from "../api/types"

export type LiquidStakingPoolDetailsState =
  | {readonly status: "loading"}
  | {
      readonly status: "success"
      readonly data: LiquidStakingPoolData
      readonly token?: Pick<JettonContent, "symbol" | "decimals">
    }
  | {readonly status: "error"; readonly message: string}

interface PoolSnapshot {
  readonly address: string
  readonly client: TonClient
  readonly state: LiquidStakingPoolDetailsState
}

const LOADING: LiquidStakingPoolDetailsState = {status: "loading"}

/** One pool snapshot and token metadata shared by the overview and Stakers tab. */
export function useLiquidStakingPool(client: TonClient, address: string | undefined) {
  const [snapshot, setSnapshot] = useState<PoolSnapshot>()
  const [reloadKey, setReloadKey] = useState(0)
  const onRetry = useCallback(() => setReloadKey(key => key + 1), [])
  const state =
    snapshot?.address === address && snapshot?.client === client ? snapshot.state : LOADING

  useEffect(() => {
    if (address === undefined) return
    let active = true
    setSnapshot({address, client, state: LOADING})

    void client
      .getLiquidStakingPool(address)
      .then(data => {
        if (active) setSnapshot({address, client, state: {status: "success", data}})
      })
      .catch(error => {
        if (active) {
          setSnapshot({
            address,
            client,
            state: {
              status: "error",
              message: error instanceof Error ? error.message : String(error),
            },
          })
        }
      })

    return () => {
      active = false
    }
  }, [address, client, reloadKey])

  const jettonMinter = state.status === "success" ? state.data.jettonMinter : undefined
  useEffect(() => {
    if (!jettonMinter) return
    let active = true

    // Missing metadata must not hide on-chain amounts or the holder list.
    void client
      .getJettonMasters([jettonMinter])
      .then(masters => {
        if (!active) return
        setSnapshot(current =>
          current?.client === client &&
          current.address === address &&
          current.state.status === "success" &&
          current.state.data.jettonMinter === jettonMinter
            ? {...current, state: {...current.state, token: masters[0]?.jetton_content}}
            : current,
        )
      })
      .catch(() => {})

    return () => {
      active = false
    }
  }, [address, client, jettonMinter])

  return {state, onRetry}
}
