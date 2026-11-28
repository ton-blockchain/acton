import {readFile, writeFile} from "node:fs/promises"
import process from "node:process"
import {parseArgs} from "node:util"

import {fetchWithRetry} from "../../address-registry/scripts/network/fetch-with-retry"
import type {NftItem, V3Transaction, V3TransactionDetailsResponse} from "../src/api/types"
import {nftAddressKey} from "../src/nfts/ecosystemCollections"

const FRAGMENT_GIFT_MINTER = "0:158136239adb15dd59df90c641f9efd312cfeb8664f218f4c3e5fce9d95e6c07"
const FRAGMENT_NFT_URL_PREFIX = "https://nft.fragment.com/"
const TELEGRAM_GIFT_COLLECTIONS_FILE = new URL(
  "../src/nfts/telegramGiftCollections.json",
  import.meta.url,
)

export function findCandidates(
  items: readonly NftItem[],
  known: readonly string[],
): Map<string, string> {
  const candidates = new Map<string, string>()

  for (const item of items) {
    const address = nftAddressKey(item.collection_address)
    if (address === undefined) {
      continue
    }

    if (known.includes(address) || candidates.has(address)) {
      continue
    }

    if (nftAddressKey(item.collection?.address) !== address) {
      continue
    }

    const uri = item.collection?.collection_content?.uri
    if (typeof uri !== "string") {
      continue
    }

    const collectionUri = URL.parse(uri)
    if (!collectionUri?.href.startsWith(FRAGMENT_NFT_URL_PREFIX)) {
      continue
    }

    if (!collectionUri.pathname.endsWith(".json")) {
      continue
    }

    candidates.set(address, uri)
  }

  return candidates
}

export function wasFundedByMinter(tx: V3Transaction): boolean {
  if (tx.prev_trans_lt !== "0") {
    return false
  }

  // Funding an uninitialized account can skip compute with no_state and still credit the TON.
  if (tx.end_status !== "uninit" && tx.end_status !== "active") {
    return false
  }

  const msg = tx.in_msg
  if (msg === null || msg === undefined) {
    return false
  }

  if (msg.bounced) {
    return false
  }

  if (nftAddressKey(msg.source) !== FRAGMENT_GIFT_MINTER) {
    return false
  }

  return BigInt(msg.value) > 0n
}

async function query<T>(path: string, params: Record<string, string>): Promise<T> {
  const url = new URL(path, "https://toncenter.com/api/v3/")
  url.search = new URLSearchParams(params).toString()

  const apiKey = process.env.TONCENTER_MAINNET_API_KEY || process.env.TONCENTER_API_KEY
  const response = await fetchWithRetry(url, {apiKey})

  if (!response.ok) {
    throw new Error(`TON Center returned HTTP ${response.status} for ${url}`)
  }

  return (await response.json()) as Promise<T>
}

async function readCollectionList(): Promise<string[]> {
  return JSON.parse(await readFile(TELEGRAM_GIFT_COLLECTIONS_FILE, "utf8"))
}

async function updateCollectionList(addresses: readonly string[]) {
  const current = await readCollectionList()
  const updated = [...new Set([...current, ...addresses])].sort()

  await writeFile(TELEGRAM_GIFT_COLLECTIONS_FILE, `${JSON.stringify(updated, null, 2)}\n`)
}

async function main() {
  const {values} = parseArgs({options: {check: {type: "boolean"}, update: {type: "boolean"}}})
  if (values.check && values.update) {
    throw new Error("Choose either --check or --update")
  }

  const {nft_items: items} = await query<{nft_items: NftItem[]}>("nft/items", {
    owner_address: FRAGMENT_GIFT_MINTER,
    sort_by_last_transaction_lt: "true",
    limit: "1000",
  })

  const known = await readCollectionList()
  const candidates = findCandidates(items, known)

  const collections: {address: string; uri: string; fundingTxHash: string}[] = []
  for (const [address, uri] of candidates) {
    const {transactions} = await query<V3TransactionDetailsResponse>("transactions", {
      account: address,
      sort: "asc",
      limit: "1",
    })

    const first = transactions[0]
    if (first && wasFundedByMinter(first)) {
      collections.push({address, uri, fundingTxHash: first.hash})
    }
  }

  console.log(
    JSON.stringify({itemsScanned: items.length, candidates: candidates.size, collections}, null, 2),
  )

  if (collections.length === 0) {
    return
  }

  if (values.update) {
    await updateCollectionList(collections.map(collection => collection.address))
  } else {
    process.exitCode = 1
  }
}

if (import.meta.main) await main()
