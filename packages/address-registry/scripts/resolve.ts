import type {AddressCandidate, AddressConflict} from "./merge.ts"
import type {AddressSourceId, SourceAddress} from "./sources/shared.ts"

const SOURCE_PRIORITY: readonly AddressSourceId[] = ["acton", "address-book", "ton-assets"]

const preferredCandidate = ({candidates}: AddressConflict): AddressCandidate | undefined => {
  for (const source of SOURCE_PRIORITY) {
    const matches = candidates.filter(candidate => candidate.source === source)
    if (matches.length > 0) {
      // Multiple names from the preferred source require an explicit choice.
      return matches.length === 1 ? matches[0] : undefined
    }
  }
  return undefined
}

export interface ConflictResolution {
  readonly address: string
  readonly source: AddressSourceId
  readonly name: string
}

export interface ConflictResolutionResult {
  readonly addresses: readonly SourceAddress[]
  readonly unresolved: readonly AddressConflict[]
}

export const resolveConflicts = (
  conflicts: readonly AddressConflict[],
  resolutions: readonly ConflictResolution[],
): ConflictResolutionResult => {
  const conflictsByAddress = new Map(conflicts.map(conflict => [conflict.address, conflict]))
  const resolutionsByAddress = new Map<string, ConflictResolution>()
  const seenResolutionAddresses = new Set<string>()
  const validationErrors: string[] = []

  for (const resolution of resolutions) {
    if (seenResolutionAddresses.has(resolution.address)) {
      validationErrors.push(`Duplicate conflict resolution for ${resolution.address}`)
      continue
    }
    seenResolutionAddresses.add(resolution.address)

    const conflict = conflictsByAddress.get(resolution.address)
    if (!conflict) {
      validationErrors.push(`Conflict resolution for ${resolution.address} is stale`)
      continue
    }

    const matchesCandidate = conflict.candidates.some(
      candidate => candidate.source === resolution.source && candidate.name === resolution.name,
    )
    if (!matchesCandidate) {
      validationErrors.push(
        `Conflict resolution for ${resolution.address} selects an unknown candidate: ${resolution.source} / ${resolution.name}`,
      )
      continue
    }

    resolutionsByAddress.set(resolution.address, resolution)
  }

  if (validationErrors.length > 0) {
    throw new Error(
      `Invalid conflict resolutions:\n${validationErrors.map(error => `- ${error}`).join("\n")}`,
    )
  }

  const addresses: SourceAddress[] = []
  const unresolved: AddressConflict[] = []

  for (const conflict of conflicts) {
    const resolution = resolutionsByAddress.get(conflict.address) ?? preferredCandidate(conflict)
    if (resolution) {
      addresses.push({address: conflict.address, name: resolution.name})
    } else {
      unresolved.push(conflict)
    }
  }

  return {addresses, unresolved}
}
