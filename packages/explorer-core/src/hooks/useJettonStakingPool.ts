import {useEffect, useState} from "react"

import type {TonClient} from "../api/client"
import type {JettonMaster} from "../api/types"

interface StakingPoolLink {
  readonly client: TonClient
  readonly masterAddress: string
  readonly adminAddress: string
  readonly poolAddress?: string
}

export function useJettonStakingPool(client: TonClient, master: JettonMaster | undefined) {
  const [link, setLink] = useState<StakingPoolLink>()
  const masterAddress = master?.address
  const adminAddress = master?.admin_address

  useEffect(() => {
    if (!masterAddress || !adminAddress) return
    let active = true

    void client
      .getJettonStakingPoolAddress({address: masterAddress, admin_address: adminAddress})
      .then(poolAddress => {
        if (active) setLink({client, masterAddress, adminAddress, poolAddress})
      })
      .catch(() => {})

    return () => {
      active = false
    }
  }, [adminAddress, client, masterAddress])

  return link?.client === client &&
    link?.masterAddress === masterAddress &&
    link?.adminAddress === adminAddress
    ? link.poolAddress
    : undefined
}
