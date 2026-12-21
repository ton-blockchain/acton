import {describe, expect, test} from "bun:test"

import type {AddressConflict} from "../scripts/merge.ts"
import {resolveConflicts} from "../scripts/resolve.ts"

const RAW_ZERO = `0:${"0".repeat(64)}`
const RAW_ONE = `0:${"1".repeat(64)}`

const conflict: AddressConflict = {
  address: RAW_ZERO,
  candidates: [
    {source: "ton-assets", name: "Alpha"},
    {source: "address-book", name: "Beta"},
  ],
}

const withActon: AddressConflict = {
  address: RAW_ZERO,
  candidates: [...conflict.candidates, {source: "acton", name: "Gamma"}],
}

describe("resolveConflicts priority", () => {
  test("an explicit source and name take precedence over Acton", () => {
    expect(
      resolveConflicts([withActon], [{address: RAW_ZERO, source: "address-book", name: "Beta"}]),
    ).toEqual({
      addresses: [{address: RAW_ZERO, name: "Beta"}],
      unresolved: [],
    })
  })

  test("prefers Acton regardless of candidate order", () => {
    for (const candidates of [withActon.candidates, withActon.candidates.toReversed()]) {
      expect(resolveConflicts([{address: RAW_ZERO, candidates}], [])).toEqual({
        addresses: [{address: RAW_ZERO, name: "Gamma"}],
        unresolved: [],
      })
    }
  })

  test("keeps conflicting names from the preferred source for manual review", () => {
    const ambiguous: AddressConflict = {
      address: RAW_ZERO,
      candidates: [...withActon.candidates, {source: "acton", name: "Delta"}],
    }
    expect(resolveConflicts([ambiguous], [])).toEqual({
      addresses: [],
      unresolved: [ambiguous],
    })
  })

  test("prefers address-book over ton-assets when there is no manual rule or Acton name", () => {
    expect(resolveConflicts([conflict], [])).toEqual({
      addresses: [{address: RAW_ZERO, name: "Beta"}],
      unresolved: [],
    })
  })
})

describe("resolveConflicts validation", () => {
  test("rejects invalid resolutions", () => {
    expect(() =>
      resolveConflicts([conflict], [{address: RAW_ZERO, source: "address-book", name: "Unknown"}]),
    ).toThrow("selects an unknown candidate")

    expect(() =>
      resolveConflicts([], [{address: RAW_ZERO, source: "address-book", name: "Beta"}]),
    ).toThrow("is stale")

    expect(() =>
      resolveConflicts(
        [conflict],
        [
          {address: RAW_ZERO, source: "ton-assets", name: "Alpha"},
          {address: RAW_ZERO, source: "address-book", name: "Beta"},
        ],
      ),
    ).toThrow("Duplicate conflict resolution")
  })

  test("reports all invalid resolutions at once", () => {
    expect(() =>
      resolveConflicts(
        [conflict],
        [
          {address: RAW_ZERO, source: "address-book", name: "Unknown"},
          {address: RAW_ONE, source: "address-book", name: "Stale"},
          {address: RAW_ZERO, source: "ton-assets", name: "Alpha"},
        ],
      ),
    ).toThrow(
      [
        "Invalid conflict resolutions:",
        `- Conflict resolution for ${RAW_ZERO} selects an unknown candidate: address-book / Unknown`,
        `- Conflict resolution for ${RAW_ONE} is stale`,
        `- Duplicate conflict resolution for ${RAW_ZERO}`,
      ].join("\n"),
    )
  })
})
