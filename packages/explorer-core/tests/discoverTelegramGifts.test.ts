import {expect, test} from "bun:test"
import {Address} from "@ton/core"

import {findCandidates, wasFundedByMinter} from "../scripts/discover-telegram-gifts"
import type {NftItem, V3Message, V3Transaction} from "../src/api/types"

const minter = "EQAVgTYjmtsV3VnfkMZB-e_TEs_rhmTyGPTD5fzp2V5sBwm6"
const horse = "0:a0d216c63d98d105d72b138cb23df32476966c62557395641f7ea813d2bfabff"
const uri = "https://nft.fragment.com/collection/hoarsehorse.json"
const item = {
  collection_address: Address.parse(horse).toString(),
  collection: {address: horse.toUpperCase(), collection_content: {uri}},
}

test("groups only unknown collections with Fragment metadata belonging to that address", () => {
  const items = [item, {...item, collection_address: horse}] as NftItem[]
  const invalid = [
    {...item, collection_address: minter},
    {...item, collection: null},
    ...[
      "http://nft.fragment.com/collection/horse.json",
      "https://nft.fragment.com.example/horse.json",
      "https://nft.fragment.com@example.com/horse.json",
    ].map(fake => ({...item, collection: {...item.collection, collection_content: {uri: fake}}})),
  ] as NftItem[]
  expect([...findCandidates(items, [])]).toEqual([[horse, uri]])
  expect(findCandidates(items, [horse]).size).toBe(0)
  expect(findCandidates(invalid, []).size).toBe(0)
})

test.each([
  ["horse.json?v=2#metadata", true],
  ["horse.webp", false],
  ["horse.webp?name=horse.json", false],
  ["horse.webp#horse.json", false],
] as const)("checks the collection metadata file extension in %s", (file, expected) => {
  const collection = {
    ...item.collection,
    collection_content: {uri: `https://nft.fragment.com/collection/${file}`},
  }
  expect(findCandidates([{...item, collection} as NftItem], []).has(horse)).toBe(expected)
})

test("requires an original positive, non-bounced funding from the minter to the collection", () => {
  const msg = {source: minter, value: "5000000000", bounced: false} as V3Message
  const tx = {
    prev_trans_lt: "0",
    end_status: "uninit",
    in_msg: msg,
  } as V3Transaction
  expect(wasFundedByMinter(tx)).toBe(true)
  for (const invalid of [
    {...tx, prev_trans_lt: "1"},
    {...tx, end_status: "nonexist"},
    {...tx, in_msg: null},
    {...tx, in_msg: {...msg, source: horse}},
    {...tx, in_msg: {...msg, bounced: true}},
    {...tx, in_msg: {...msg, value: "0"}},
    {...tx, in_msg: {...msg, value: "-1"}},
  ]) {
    expect(wasFundedByMinter(invalid)).toBe(false)
  }
  expect(() => wasFundedByMinter({...tx, in_msg: {...msg, value: "1.5"}})).toThrow(SyntaxError)
})
