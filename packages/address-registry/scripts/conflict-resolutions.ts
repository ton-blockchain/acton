import type {ConflictResolution} from "./resolve.ts"

export const CONFLICT_RESOLUTIONS = [
  {
    address: "-1:3333333333333333333333333333333333333333333333333333333333333333",
    source: "acton",
    name: "Elector Contract",
  },
  {
    address: "-1:5555555555555555555555555555555555555555555555555555555555555555",
    source: "acton",
    name: "Config Contract",
  },
  {
    address: "0:0000000000000000000000000000000000000000000000000000000000000000",
    source: "acton",
    name: "Zero Address",
  },
  {
    address: "0:b113a994b5024a16719f69139328eb759596c38a25f59028b146fecdc3621dfe",
    source: "acton",
    name: "Tether USD (USDT)",
  },
  {
    address: "-1:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    source: "acton",
    name: "Blackhole Address",
  },
  {
    address: "-1:34517c7bdf5187c55af4f8b61fdc321588c7ab768dee24b006df29106458d7cf",
    source: "acton",
    name: "Log tests Contract",
  },
] as const satisfies readonly ConflictResolution[]
