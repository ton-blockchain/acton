import {memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState} from "react"
import type {ComponentProps, CSSProperties, FC, JSX, ReactNode} from "react"
import {
  type ContractVerifiedSource,
  type ContractData,
  type LoadedTransactionActions,
  type ResolveVerifiedSourceByCodeHash,
  type TransactionBlockRef,
  TransactionDetails,
  type TransactionInfo,
  TransactionTree,
  ValueFlowTable,
  decodeTransactionMessageBody,
  decodeStorageShardAccount,
  type ValueFlowItem,
} from "@acton/transaction-ui"
import {DateTime, formatCountLabel, InlineAction, InlineButton, Tooltip, useToast} from "@acton/ui"
import {
  AlertCircle,
  ArrowLeft,
  Bug,
  CheckCircle2,
  CircleDotDashed,
  Database,
  FlaskConical,
  GitBranch,
  Info,
  ListChecks,
  Star,
  XCircle,
} from "lucide-react"
import {useNavigate, useParams, useSearchParams} from "react-router"

import type {TonClient} from "../api/client"
import {
  createPartialTraceState,
  loadPartialTraceBranches,
  partialTraceTransactionsMap,
  restorePartialTracePath,
  type PartialTraceState,
} from "../api/partialTrace"
import {
  buildPartialTraceRoot,
  buildTraceTransactionInfos,
  isTraceSuccessful,
  lookupTransactionTrace,
} from "../api/traceTransactions"
import type {V3Action, V3Metadata, V3Trace} from "../api/types"
import {ActionHistoryTable} from "../components/AccountDetails"
import {ExplorerAddressChip} from "../components/ExplorerAddressChip"
import {ExplorerBreadcrumbs} from "../components/ExplorerBreadcrumbs"
import {TraceStateChangesPanel} from "../components/TraceStateChangesPanel"
import {TraceOverviewTable, type TraceOverviewData} from "../components/TraceOverviewTable"
import {hashToHex, normalizeAddress, parseAddress} from "../components/utils"
import {useAddressBook} from "../hooks/useAddressBook"
import {useAvailableFlowMetrics} from "../hooks/useAvailableFlowMetrics"
import {useExplorerRoutePaths} from "../hooks/useExplorerRoutePaths"
import {useFavoriteTransactions} from "../hooks/useFavoriteTransactions"
import {useAddressFormat, useNetworkInfo} from "../hooks/useNetworkInfo"
import {openExplorerPath, type ExplorerNavigationClickEvent} from "../hooks/useOpenExplorerPath"
import {useMetadataRegistry} from "../metadata/MetadataRegistryProvider"
import type {ExplorerMetadataRegistry} from "../metadata/types"
import type {RetraceResultAndCode, RetraceTraceResult} from "../retrace/txTrace/lib/types"
import TransactionRetracePanel from "../retrace/txTrace/ui/TransactionRetracePanel"
import {
  createEmulateNavigationState,
  EMULATE_HANDOFF_QUERY_PARAM,
  saveEmulateNavigationPayload,
} from "./emulateNavigation"
import {enrichTraceTransactions} from "./transactionTraceEnrichment"

import styles from "./TransactionPage.module.css"

interface TransactionPageProps {
  readonly client: TonClient
  readonly openRetraceOnLoad?: boolean
}

export type TransactionTraceTabType =
  | "transactions"
  | "value-flow"
  | "action-overview"
  | "state-changes"
  | "details"

export const parseTransactionTraceTabType = (
  tab: string | null,
  supportsActions: boolean,
): TransactionTraceTabType => {
  if (tab === "details" || tab === "overview") {
    return "details"
  }
  if (tab === "state-changes" || tab === "transactions") {
    return tab
  }
  if (supportsActions && (tab === null || tab === "" || tab === "action-overview")) {
    return "action-overview"
  }
  return "value-flow"
}

const MAX_TRACE_TREE_FLOW_WIDTH = 1800
const WIDE_TRACE_TREE_TRANSACTION_THRESHOLD = 7
const ACTION_TREE_HIGHLIGHT_TRANSACTION_THRESHOLD = 50
const ACTION_ABI_ENRICHMENT_TRANSACTION_LIMIT = 50
const TRACE_TABLE_PREVIEW_LIMIT = 10
const EMPTY_BACKEND_CONTRACTS = [] as const
const EMPTY_TRACE_ACTIONS: readonly V3Action[] = []
const EMPTY_TRACE_ACTION_METADATA: V3Metadata = {}
const DEFAULT_TRACE_STATUS_LABELS = {
  success: "Confirmed transaction",
  error: "Failed transaction",
} as const
const MemoizedActionHistoryTable = memo(ActionHistoryTable)

const RetainedTabPanel: FC<{
  readonly active: boolean
  readonly children: ReactNode
}> = ({active, children}) => {
  const [hasBeenActive, setHasBeenActive] = useState(active)

  useEffect(() => {
    if (active) {
      setHasBeenActive(true)
    }
  }, [active])

  if (!active && !hasBeenActive) {
    return null
  }

  return <div hidden={!active}>{children}</div>
}

const normalizeTransactionReference = (reference: string): string => {
  return hashToHex(reference) ?? reference.trim().toLowerCase()
}

export const transactionHashHex = (tx: TransactionInfo): string =>
  tx.transaction.hash().toString("hex")

export const traceOverviewDataFromTrace = (trace: V3Trace): TraceOverviewData => ({
  traceId: trace.trace_id,
  externalHash: trace.external_hash ?? undefined,
  masterchainSeqnoStart: trace.mc_seqno_start,
  masterchainSeqnoEnd: trace.mc_seqno_end,
  startLt: trace.start_lt,
  endLt: trace.end_lt,
  startUtime: trace.start_utime,
  endUtime: trace.end_utime,
  isIncomplete: trace.is_incomplete,
  transactionCount: trace.trace_info.transactions,
  messageCount: trace.trace_info.messages,
  pendingMessageCount: trace.trace_info.pending_messages,
  traceState: trace.trace_info.trace_state,
})

const blockPath = (blockRef: TransactionBlockRef): string =>
  `/block/${blockRef.workchain}/${encodeURIComponent(blockRef.shard)}/${blockRef.seqno}`

export const transactionExecutionCodeHash = (tx: TransactionInfo): string | undefined =>
  tx.codeHashBefore ??
  tx.transaction.inMessage?.init?.code?.hash().toString("hex") ??
  tx.codeHashAfter

const transactionReferenceKeys = (
  tx: TransactionInfo,
  transactionHash = transactionHashHex(tx),
): readonly string[] => {
  return [
    ...new Set(
      [tx.id, transactionHash, tx.lt, tx.transaction.lt.toString()].map(
        normalizeTransactionReference,
      ),
    ),
  ]
}

interface TraceTransactionNodeProps {
  readonly tx: TransactionInfo
  readonly contracts: Map<string, ContractData>
  readonly compilerAbisByCodeHash: ReadonlyMap<string, ContractData["abi"]>
  readonly verifiedSourcesByCodeHash: ReadonlyMap<string, ContractVerifiedSource>
  readonly visibleTransactionIds?: ReadonlySet<string>
  readonly isIntermediateSibling?: boolean
  readonly onCellInspect?: (boc: string) => void
  readonly onContractClick: (address: string) => void
  readonly onDomainClick?: (domain: string, event?: ExplorerNavigationClickEvent) => void
  readonly getBlockPath: (blockRef: TransactionBlockRef) => string | undefined
  readonly onBlockClick: (
    blockRef: TransactionBlockRef,
    event: ExplorerNavigationClickEvent,
  ) => void
  readonly loadActions?: (tx: TransactionInfo) => Promise<LoadedTransactionActions>
  readonly resolveVerifiedSourceByCodeHash?: ResolveVerifiedSourceByCodeHash
}

const mapTraceTransactions = (
  transactions: readonly TransactionInfo[],
  updateTransaction: (tx: TransactionInfo) => TransactionInfo,
): TransactionInfo[] => {
  const clonedByOriginal = new Map<TransactionInfo, TransactionInfo>()

  for (const tx of transactions) {
    clonedByOriginal.set(tx, updateTransaction(tx))
  }

  for (const tx of transactions) {
    const clonedTx = clonedByOriginal.get(tx)
    if (!clonedTx) {
      continue
    }

    clonedTx.parent = tx.parent ? clonedByOriginal.get(tx.parent) : undefined
    clonedTx.children = tx.children
      .map(child => clonedByOriginal.get(child))
      .filter((child): child is TransactionInfo => child !== undefined)
  }

  return transactions
    .map(tx => clonedByOriginal.get(tx))
    .filter((tx): tx is TransactionInfo => tx !== undefined)
}

const withLoadedTransactionActions = (
  transactions: readonly TransactionInfo[],
  targetHash: string,
  loadedActions: LoadedTransactionActions,
): TransactionInfo[] => {
  const normalizedTargetHash = targetHash.toLowerCase()

  return mapTraceTransactions(transactions, tx => {
    const txHash = tx.transaction.hash().toString("hex").toLowerCase()
    if (txHash !== normalizedTargetHash) {
      return {...tx}
    }

    return {
      ...tx,
      actions: loadedActions.actions,
      outActions: loadedActions.outActions,
      executorActions: loadedActions.executorActions ?? tx.executorActions,
    }
  })
}

const withRetracedStorage = (
  transactions: readonly TransactionInfo[],
  targetHash: string,
  retraceResult: RetraceResultAndCode,
): TransactionInfo[] => {
  const normalizedTargetHash = targetHash.toLowerCase()

  return mapTraceTransactions(transactions, tx => {
    const txHash = tx.transaction.hash().toString("hex").toLowerCase()
    if (txHash !== normalizedTargetHash) {
      return {...tx}
    }

    const abi = tx.contractAbi
    const shardAccountBefore =
      tx.shardAccountBefore || retraceResult.result.account.shardAccountBefore
    const shardAccountAfter = tx.shardAccountAfter || retraceResult.result.account.shardAccountAfter

    return {
      ...tx,
      shardAccountBefore,
      shardAccountAfter,
      parsedStorageBefore:
        tx.parsedStorageBefore ??
        decodeStorageShardAccount(retraceResult.result.account.shardAccountBefore, abi),
      parsedStorageAfter:
        tx.parsedStorageAfter ??
        decodeStorageShardAccount(retraceResult.result.account.shardAccountAfter, abi),
    }
  })
}

const withRetracedTraceStorage = (
  transactions: readonly TransactionInfo[],
  retracedTransactions: RetraceTraceResult["result"]["transactions"],
): TransactionInfo[] => {
  return mapTraceTransactions(transactions, tx => {
    const retracedTx = retracedTransactions[transactionHashHex(tx).toLowerCase()]
    if (!retracedTx) {
      return {...tx}
    }

    const parsedStorageBefore = decodeStorageShardAccount(
      retracedTx.account.shardAccountBefore,
      tx.contractAbi,
    )
    const parsedStorageAfter = decodeStorageShardAccount(
      retracedTx.account.shardAccountAfter,
      tx.contractAbi,
    )

    return {
      ...tx,
      vmLogDiff: retracedTx.emulatedTx.vmLogs,
      executorLogs: retracedTx.emulatedTx.executorLogs,
      actions: retracedTx.emulatedTx.c5,
      outActions: retracedTx.emulatedTx.actions,
      shardAccountBefore: retracedTx.account.shardAccountBefore,
      shardAccountAfter: retracedTx.account.shardAccountAfter,
      accountBalanceBefore: retracedTx.money.balanceBefore,
      accountBalanceAfter: retracedTx.money.balanceAfter,
      parsedStorageBefore: parsedStorageBefore ?? tx.parsedStorageBefore,
      parsedStorageAfter: parsedStorageAfter ?? tx.parsedStorageAfter,
    }
  })
}

async function loadVerifiedSourceByCodeHash(
  metadataRegistry: ExplorerMetadataRegistry,
  codeHash: string,
): Promise<ContractVerifiedSource | undefined> {
  try {
    const source = await metadataRegistry.getSource({codeHash})
    return source.verified && source.bundle ? source : undefined
  } catch (error) {
    console.debug(`Failed to fetch verified source for ${codeHash}`, error)
    return undefined
  }
}

export const TransactionPage: FC<TransactionPageProps> = ({client, openRetraceOnLoad = false}) => {
  const {hash: routeHash = ""} = useParams<{hash: string}>()
  const hash = hashToHex(routeHash) ?? routeHash
  const navigate = useNavigate()
  const routes = useExplorerRoutePaths()
  const [searchParams, setSearchParams] = useSearchParams()
  const [loading, setLoading] = useState(true)
  const [traces, setTraces] = useState<TransactionInfo[]>([])
  const [contracts, setContracts] = useState<Map<string, ContractData>>(new Map())
  const [compilerAbisByCodeHash, setCompilerAbisByCodeHash] = useState<
    Map<string, ContractData["abi"]>
  >(new Map())
  const [verifiedSourcesByCodeHash, setVerifiedSourcesByCodeHash] = useState<
    Map<string, ContractVerifiedSource>
  >(new Map())
  const [error, setError] = useState<string | undefined>()
  const {fetchName, updateAddressBook} = useAddressBook()
  const {network} = useNetworkInfo()
  const {showToast} = useToast()
  const {isFavorite, toggleFavorite} = useFavoriteTransactions()
  const metadataRegistry = useMetadataRegistry()
  const resolveVerifiedSourceByCodeHash = useCallback(
    (codeHash: string) => loadVerifiedSourceByCodeHash(metadataRegistry, codeHash),
    [metadataRegistry],
  )
  const addressFormat = useAddressFormat()
  const [traceLookupHash, setTraceLookupHash] = useState(hash)
  const supportsTraceActions = client.usesToncenterApiEndpoint() && network.supportsActions
  const [activeTab, setActiveTab] = useState<TransactionTraceTabType>(() =>
    parseTransactionTraceTabType(searchParams.get("tab"), supportsTraceActions),
  )
  const [expandedRetraceHash, setExpandedRetraceHash] = useState<string | undefined>()
  const [retraceAttempt, setRetraceAttempt] = useState(0)
  const [valueFlow, setValueFlow] = useState<ValueFlowItem[]>([])
  const [traceActions, setTraceActions] = useState<readonly V3Action[]>([])
  const [traceActionMetadata, setTraceActionMetadata] = useState<V3Metadata>({})
  const [loadedTrace, setLoadedTrace] = useState<{
    readonly overview: TraceOverviewData
    readonly transactionHash: string
  }>()
  const traceOverview = loadedTrace?.overview
  const resolvedTransactionHash = loadedTrace?.transactionHash
  const [traceWarning, setTraceWarning] = useState<string | undefined>()
  const [originatingTransaction, setOriginatingTransaction] = useState<
    TransactionInfo | undefined
  >()
  const [omittedTransactionCount, setOmittedTransactionCount] = useState<number | undefined>()
  const [partialTraceState, setPartialTraceState] = useState<PartialTraceState | undefined>()
  const [traceGapLoading, setTraceGapLoading] = useState(false)
  const [traceGapError, setTraceGapError] = useState<string | undefined>()
  const [hoveredAction, setHoveredAction] = useState<V3Action | undefined>()
  const [stateChangesStatus, setStateChangesStatus] = useState<{
    readonly traceHash?: string
    readonly isLoading: boolean
    readonly error?: string
  }>({isLoading: false})
  const fetchNameRef = useRef(fetchName)
  const addressFormatRef = useRef(addressFormat)
  const navigationRef = useRef({
    hash,
    openRetraceOnLoad,
    search: searchParams.toString(),
    routes,
    navigate,
  })
  const loadedActionsByHashRef = useRef(new Map<string, LoadedTransactionActions>())
  const stateChangesRequestedHashRef = useRef<string | undefined>(undefined)
  const traceLookupHashRef = useRef(traceLookupHash)
  const selectedTraceTransaction = useMemo(() => {
    const requestedHash = hash.toLowerCase()
    return traces.find(tx => transactionHashHex(tx).toLowerCase() === requestedHash)
  }, [hash, traces])
  const favorite = isFavorite(hash)
  const currentStateChangesStatus =
    stateChangesStatus.traceHash === resolvedTransactionHash ? stateChangesStatus : undefined

  // react-doctor-disable-next-line react-doctor/no-ref-current-in-render -- keeps async trace loading on the latest address-book lookup without restarting it
  fetchNameRef.current = fetchName
  // react-doctor-disable-next-line react-doctor/no-ref-current-in-render -- keeps async trace loading on the latest address format without restarting it
  addressFormatRef.current = addressFormat
  // react-doctor-disable-next-line react-doctor/no-ref-current-in-render -- keeps async trace loading scoped to the latest trace lookup
  traceLookupHashRef.current = traceLookupHash

  useLayoutEffect(() => {
    navigationRef.current = {
      hash,
      openRetraceOnLoad,
      search: searchParams.toString(),
      routes,
      navigate,
    }
  }, [hash, navigate, openRetraceOnLoad, routes, searchParams])

  const handleContractClick = useCallback(
    (address: string, event?: ExplorerNavigationClickEvent) => {
      const {navigate: currentNavigate, routes: currentRoutes} = navigationRef.current
      openExplorerPath(currentNavigate, currentRoutes.addressPath(address), event)
    },
    [],
  )
  const handleDomainClick = useCallback(
    (domain: string, event?: ExplorerNavigationClickEvent) => {
      void client
        .resolveDnsWalletAddress(domain)
        .then(walletAddress => {
          const address = walletAddress ? parseAddress(walletAddress) : undefined
          if (!address) {
            showToast({
              title: "TON DNS name not found",
              description: `No wallet address is configured for ${domain}`,
              variant: "error",
            })
            return
          }

          const {navigate: currentNavigate, routes: currentRoutes} = navigationRef.current
          const path = currentRoutes.addressPath(address.toString(addressFormat))
          openExplorerPath(currentNavigate, path, event)
        })
        .catch(() => {
          showToast({
            title: "TON DNS lookup failed",
            description: `Could not resolve ${domain} on ${network.label}`,
            variant: "error",
          })
        })
    },
    [addressFormat, client, network.label, showToast],
  )
  const handleBlockClick = useCallback(
    (blockRef: TransactionBlockRef, event?: ExplorerNavigationClickEvent) => {
      openExplorerPath(navigationRef.current.navigate, blockPath(blockRef), event)
    },
    [],
  )

  const handleActiveTabChange = useCallback(
    (tab: TransactionTraceTabType) => {
      setActiveTab(tab)
      setHoveredAction(undefined)
      setSearchParams(
        currentSearchParams => {
          const nextSearchParams = new URLSearchParams(currentSearchParams)
          nextSearchParams.set("tab", tab)
          return nextSearchParams
        },
        {replace: true},
      )
    },
    [setSearchParams],
  )

  const handleRetrace = useCallback((txHash: string) => {
    setExpandedRetraceHash(txHash)
    setRetraceAttempt(currentAttempt => currentAttempt + 1)
  }, [])

  const handleEmulate = useCallback(
    (tx: TransactionInfo, messageName: string | undefined) => {
      const message = tx.transaction.inMessage
      if (!message) {
        return
      }

      const sourceAbi =
        message.info.type === "internal"
          ? contracts.get(message.info.src.toString())?.abi
          : undefined
      const state = createEmulateNavigationState(
        message,
        {destination: tx.contractAbi, source: sourceAbi},
        traceOverview?.masterchainSeqnoStart,
        messageName,
      )
      const payloadId = saveEmulateNavigationPayload(state.emulatePayload)
      if (!payloadId) {
        const {navigate: currentNavigate, routes: currentRoutes} = navigationRef.current
        void currentNavigate(currentRoutes.emulatePath, {state})
        return
      }

      const {routes: currentRoutes, search} = navigationRef.current
      const emulateUrl = new URL(currentRoutes.emulatePath, globalThis.location.origin)
      emulateUrl.searchParams.set(EMULATE_HANDOFF_QUERY_PARAM, payloadId)
      const networkParam = new URLSearchParams(search).get("network")
      if (networkParam) {
        emulateUrl.searchParams.set("network", networkParam)
      }
      globalThis.open(emulateUrl.toString(), "_blank", "noopener,noreferrer")
    },
    [contracts, traceOverview?.masterchainSeqnoStart],
  )

  const handleCellInspect = useCallback((cell: string) => {
    const {routes: currentRoutes, search} = navigationRef.current
    const currentSearchParams = new URLSearchParams(search)
    const cellUrl = new URL(currentRoutes.cellPath, globalThis.location.origin)
    cellUrl.searchParams.set("cell", cell)
    const networkParam = currentSearchParams.get("network")
    if (networkParam) {
      cellUrl.searchParams.set("network", networkParam)
    }

    globalThis.open(cellUrl.toString(), "_blank", "noopener,noreferrer")
  }, [])

  const handleCloseRetrace = useCallback(
    (txHash: string) => {
      setExpandedRetraceHash(undefined)
      if (openRetraceOnLoad) {
        const {navigate: currentNavigate, routes: currentRoutes} = navigationRef.current
        void currentNavigate(currentRoutes.transactionPath(txHash), {replace: true})
      }
    },
    [openRetraceOnLoad],
  )

  const handleTransactionSelect = useCallback((tx: TransactionInfo, replace = false) => {
    const txHash = transactionHashHex(tx)
    const {
      hash: currentHash,
      openRetraceOnLoad: retrace,
      navigate: currentNavigate,
      routes: currentRoutes,
      search,
    } = navigationRef.current
    if (txHash.toLowerCase() === currentHash.toLowerCase()) {
      return
    }

    const path = retrace
      ? currentRoutes.transactionTracePath(txHash)
      : currentRoutes.transactionPath(txHash)
    void currentNavigate(search ? `${path}?${search}` : path, {replace})
  }, [])

  const handleToggleFavorite = useCallback(() => {
    if (!selectedTraceTransaction) {
      return
    }

    toggleFavorite({
      hash: transactionHashHex(selectedTraceTransaction),
      account: selectedTraceTransaction.address?.toString(),
      lt: selectedTraceTransaction.lt,
      timestamp: selectedTraceTransaction.transaction.now,
    })
  }, [selectedTraceTransaction, toggleFavorite])

  const loadTransactionActions = useCallback(
    async (tx: TransactionInfo): Promise<LoadedTransactionActions> => {
      const txHash = tx.transaction.hash().toString("hex").toLowerCase()
      const cachedActions = loadedActionsByHashRef.current.get(txHash)
      if (cachedActions) {
        return cachedActions
      }

      const {traceTx} = await import("../retrace/txTrace/lib/traceTx")
      const retraceResult = await traceTx(txHash, network, metadataRegistry, {
        codeHash: transactionExecutionCodeHash(tx),
      })
      const loadedActions: LoadedTransactionActions = {
        actions: retraceResult.result.emulatedTx.c5,
        outActions: retraceResult.result.emulatedTx.actions,
        executorActions: tx.executorActions,
      }

      loadedActionsByHashRef.current.set(txHash, loadedActions)
      setTraces(currentTraces =>
        withRetracedStorage(
          withLoadedTransactionActions(currentTraces, txHash, loadedActions),
          txHash,
          retraceResult,
        ),
      )

      return loadedActions
    },
    [metadataRegistry, network],
  )

  const handleRetraceResult = useCallback((txHash: string, result: RetraceResultAndCode) => {
    setTraces(currentTraces => withRetracedStorage(currentTraces, txHash, result))
  }, [])

  useEffect(() => {
    setActiveTab(parseTransactionTraceTabType(searchParams.get("tab"), supportsTraceActions))
  }, [searchParams, supportsTraceActions])

  useEffect(() => {
    if (!hash || traceLookupHash.toLowerCase() === hash.toLowerCase() || selectedTraceTransaction) {
      return
    }

    setTraceLookupHash(hash)
  }, [hash, selectedTraceTransaction, traceLookupHash])

  useEffect(() => {
    setExpandedRetraceHash(undefined)
    setRetraceAttempt(0)
    setHoveredAction(undefined)
    stateChangesRequestedHashRef.current = undefined
    loadedActionsByHashRef.current.clear()
  }, [traceLookupHash])

  useEffect(() => {
    if (!openRetraceOnLoad || !selectedTraceTransaction) {
      return
    }

    setExpandedRetraceHash(transactionHashHex(selectedTraceTransaction))
  }, [openRetraceOnLoad, selectedTraceTransaction])

  useEffect(() => {
    if (!traceLookupHash) return

    let isActive = true

    const fetchTrace = async () => {
      setLoading(true)
      setError(undefined)
      setVerifiedSourcesByCodeHash(new Map())
      setTraceActions([])
      setTraceActionMetadata({})
      setLoadedTrace(undefined)
      setTraceWarning(undefined)
      setOriginatingTransaction(undefined)
      setOmittedTransactionCount(undefined)
      setPartialTraceState(undefined)
      setTraceGapLoading(false)
      setTraceGapError(undefined)
      setHoveredAction(undefined)
      try {
        const {data, transactionHash} = await lookupTransactionTrace(
          client,
          traceLookupHash,
          supportsTraceActions,
        )
        if (!isActive) return
        updateAddressBook(data.address_book)

        if (data.traces && data.traces.length > 0) {
          const trace = data.traces[0]
          let transactionsMap = trace.transactions
          let nextOriginatingTransaction: TransactionInfo | undefined
          let nextOmittedTransactionCount: number | undefined
          let nextPartialTraceState: PartialTraceState | undefined
          let preferredAddressOrder: string[] | undefined
          if (!transactionsMap || Object.keys(transactionsMap).length === 0) {
            const transactionData = await client.getTransactionByHash(transactionHash)
            if (!isActive) return

            const transaction = transactionData.transactions[0]
            if (!transaction) {
              throw new Error(trace.warning ?? "Transaction data is unavailable.")
            }

            transactionsMap = {[transaction.hash]: transaction}
            updateAddressBook(transactionData.address_book)
            setTraceWarning(
              trace.warning
                ? `Full trace is unavailable: ${trace.warning}. Showing the requested transaction only.`
                : "Full trace data is unavailable. Showing the requested transaction only.",
            )

            if (trace.external_hash && transactionHash === traceLookupHash) {
              try {
                const originData = await client.getTransactionsByMessageHash(
                  trace.external_hash,
                  "in",
                )
                if (!isActive) return

                const originTransaction = originData.transactions[0]
                if (
                  originTransaction &&
                  originTransaction.hash.toLowerCase() !== transaction.hash.toLowerCase()
                ) {
                  nextOriginatingTransaction = buildTraceTransactionInfos({
                    [originTransaction.hash]: originTransaction,
                  })[0]
                  nextOmittedTransactionCount = Math.max(0, trace.trace_info.transactions - 2)
                  preferredAddressOrder = [
                    originTransaction.account,
                    ...(transaction.in_msg?.source ? [transaction.in_msg.source] : []),
                  ]
                  nextPartialTraceState = createPartialTraceState({
                    traceId: trace.trace_id,
                    totalTransactionCount: trace.trace_info.transactions,
                    origin: originTransaction,
                    selected: transaction,
                  })
                  updateAddressBook(originData.address_book)
                }
              } catch {
                // Keep the requested transaction available when a compatible API does not
                // expose transaction lookup by message hash.
              }
            }
          }
          const processed = buildTraceTransactionInfos(transactionsMap, trace.trace)
          const actions = trace.actions ?? []
          const enrichment = await enrichTraceTransactions({
            client,
            metadataRegistry,
            transactions: processed,
            transactionsMap,
            fetchName: fetchNameRef.current,
            addressFormat: addressFormatRef.current,
            preferredAddressOrder,
            actions,
            actionMetadata: data.metadata,
            shouldContinue: () => isActive,
          })
          if (!enrichment) {
            return
          }
          if (isActive) {
            setTraces(enrichment.transactions)
            setContracts(enrichment.contracts)
            setCompilerAbisByCodeHash(enrichment.compilerAbisByCodeHash)
            setVerifiedSourcesByCodeHash(enrichment.verifiedSourcesByCodeHash)
            setValueFlow(enrichment.valueFlow)
            setTraceActions(actions)
            setTraceActionMetadata(data.metadata)
            setLoadedTrace({overview: traceOverviewDataFromTrace(trace), transactionHash})
            setOriginatingTransaction(nextOriginatingTransaction)
            setOmittedTransactionCount(nextOmittedTransactionCount)
            setPartialTraceState(nextPartialTraceState)

            // Select the root from the loaded trace without fetching it again or adding a history entry.
            if (
              transactionHash !== traceLookupHash &&
              navigationRef.current.hash === traceLookupHash
            ) {
              const root = enrichment.transactions.find(
                tx => transactionHashHex(tx) === transactionHash,
              )
              if (root) handleTransactionSelect(root, true)
            }
          }
        } else if (isActive) setError("Transaction not found or has no trace yet.")
      } catch (error) {
        console.error("Failed to fetch trace:", error)
        if (!isActive) return
        setError(error instanceof Error ? error.message : "Failed to load transaction trace")
      } finally {
        if (isActive) setLoading(false)
      }
    }

    void fetchTrace()
    return () => {
      isActive = false
    }
  }, [
    client,
    handleTransactionSelect,
    metadataRegistry,
    supportsTraceActions,
    traceLookupHash,
    updateAddressBook,
  ])

  const applyPartialTraceState = useCallback(
    async (nextState: PartialTraceState, requestedTraceHash: string): Promise<boolean> => {
      const transactionsMap = partialTraceTransactionsMap(nextState)
      const traceRoot = buildPartialTraceRoot(transactionsMap, nextState.parentByChildKey)
      const processed = buildTraceTransactionInfos(transactionsMap, traceRoot)
      const enrichment = await enrichTraceTransactions({
        client,
        metadataRegistry,
        transactions: processed,
        transactionsMap,
        fetchName: fetchNameRef.current,
        addressFormat: addressFormatRef.current,
        preferredAddressOrder: [...contracts.keys()],
        actions: traceActions,
        actionMetadata: traceActionMetadata,
        shouldContinue: () => traceLookupHashRef.current === requestedTraceHash,
      })
      if (!enrichment || traceLookupHashRef.current !== requestedTraceHash) {
        return false
      }

      const originTransaction = nextState.transactionsByKey.get(nextState.originKey)
      const nextOriginatingTransaction =
        !nextState.pathComplete && originTransaction
          ? buildTraceTransactionInfos({
              [originTransaction.hash]: originTransaction,
            })[0]
          : undefined
      const displayedTransactionCount =
        nextState.visibleKeys.size + (nextOriginatingTransaction ? 1 : 0)

      setTraces(enrichment.transactions)
      setContracts(enrichment.contracts)
      setCompilerAbisByCodeHash(enrichment.compilerAbisByCodeHash)
      setVerifiedSourcesByCodeHash(enrichment.verifiedSourcesByCodeHash)
      setValueFlow(enrichment.valueFlow)
      setOriginatingTransaction(nextOriginatingTransaction)
      setOmittedTransactionCount(
        Math.max(0, nextState.totalTransactionCount - displayedTransactionCount),
      )
      setPartialTraceState(nextState)
      setTraceWarning(currentWarning =>
        currentWarning?.replace(
          /Showing the requested transaction only\.?/,
          "Showing a partially reconstructed trace.",
        ),
      )
      return true
    },
    [client, contracts, metadataRegistry, traceActionMetadata, traceActions],
  )

  const handleTraceGapLoad = useCallback(async () => {
    if (!partialTraceState || traceGapLoading) {
      return
    }

    const requestedTraceHash = traceLookupHashRef.current
    setTraceGapLoading(true)
    setTraceGapError(undefined)

    try {
      const shouldContinue = () => traceLookupHashRef.current === requestedTraceHash
      const lookup = (messageHash: string, direction: "in" | "out") =>
        client.getTransactionsByMessageHash(messageHash, direction)
      const result = partialTraceState.pathComplete
        ? await loadPartialTraceBranches(partialTraceState, lookup, shouldContinue)
        : await restorePartialTracePath(partialTraceState, lookup, shouldContinue)
      if (!shouldContinue()) {
        return
      }

      result.addressBooks.forEach(updateAddressBook)
      const applied = await applyPartialTraceState(result.state, requestedTraceHash)
      if (applied && result.failedRequests > 0) {
        setTraceGapError(
          `${formatCountLabel(result.failedRequests, {singular: "transaction"})} could not be loaded. You can retry.`,
        )
      }
    } catch (loadError) {
      console.error("Failed to load partial trace:", loadError)
      if (traceLookupHashRef.current === requestedTraceHash) {
        setTraceGapError(
          loadError instanceof Error ? loadError.message : "Failed to load part of the trace.",
        )
      }
    } finally {
      if (traceLookupHashRef.current === requestedTraceHash) {
        setTraceGapLoading(false)
      }
    }
  }, [applyPartialTraceState, client, partialTraceState, traceGapLoading, updateAddressBook])

  useEffect(() => {
    const requestedHash = resolvedTransactionHash
    if (
      !requestedHash ||
      activeTab !== "state-changes" ||
      traces.length === 0 ||
      stateChangesRequestedHashRef.current === requestedHash
    ) {
      return
    }

    let isActive = true
    let completed = false
    stateChangesRequestedHashRef.current = requestedHash
    setStateChangesStatus({traceHash: requestedHash, isLoading: true})

    const loadTraceStateChanges = async () => {
      try {
        const {traceTransactionTree} = await import("../retrace/txTrace/lib/traceTx")
        const replayedTrace = await traceTransactionTree(requestedHash, network)
        if (!isActive) return

        if (!replayedTrace.result.stateUpdateHashOk) {
          const divergentTransactions = Object.values(replayedTrace.result.transactions).filter(
            result => !result.stateUpdateHashOk,
          ).length
          throw new Error(
            `State changes could not be verified for ${formatCountLabel(divergentTransactions, {singular: "transaction"})}`,
          )
        }

        setTraces(currentTraces =>
          withRetracedTraceStorage(currentTraces, replayedTrace.result.transactions),
        )
        setStateChangesStatus({traceHash: requestedHash, isLoading: false})
        completed = true
      } catch (error) {
        console.error("Failed to retrace transaction tree:", error)
        if (!isActive) return

        setStateChangesStatus({
          traceHash: requestedHash,
          isLoading: false,
          error: error instanceof Error ? error.message : "Failed to load decoded state changes",
        })
      }
    }

    void loadTraceStateChanges()
    return () => {
      isActive = false
      if (!completed && stateChangesRequestedHashRef.current === requestedHash) {
        stateChangesRequestedHashRef.current = undefined
      }
    }
  }, [activeTab, network, resolvedTransactionHash, traces.length])

  const renderSelectedTransactionMessageRouteAction = useCallback(
    (tx: TransactionInfo, messageName: string | undefined): JSX.Element => {
      const txHash = transactionHashHex(tx)
      const isRetraceOpen = expandedRetraceHash === txHash

      return (
        <span className={styles.messageRouteActions}>
          <Tooltip
            content={isRetraceOpen ? "Close transaction debugger" : "Open transaction debugger"}
          >
            <button
              type="button"
              className={`${styles.retraceInlineButton} ${isRetraceOpen ? styles.retraceInlineButtonActive : ""}`}
              onClick={() => handleRetrace(txHash)}
              aria-expanded={isRetraceOpen}
            >
              <Bug size={14} />
              Debug
            </button>
          </Tooltip>
          {tx.transaction.inMessage ? (
            <Tooltip content="Open and edit this message in Emulate">
              <button
                type="button"
                className={styles.retraceInlineButton}
                onClick={() => handleEmulate(tx, messageName)}
              >
                <FlaskConical size={14} />
                Edit &amp; emulate
              </button>
            </Tooltip>
          ) : null}
        </span>
      )
    },
    [expandedRetraceHash, handleEmulate, handleRetrace],
  )

  const renderSelectedTransactionExtra = useCallback(
    (tx: TransactionInfo): JSX.Element | null => {
      const txHash = transactionHashHex(tx)
      if (expandedRetraceHash !== txHash) {
        return null
      }

      return (
        <div className={styles.selectedRetraceSection}>
          <TransactionRetracePanel
            key={`${txHash}:${retraceAttempt}`}
            metadataRegistry={metadataRegistry}
            txHash={txHash}
            codeHash={transactionExecutionCodeHash(tx)}
            contractAbi={tx.contractAbi}
            contracts={contracts}
            onClose={() => handleCloseRetrace(txHash)}
            onContractClick={handleContractClick}
            onResult={handleRetraceResult}
          />
        </div>
      )
    },
    [
      contracts,
      expandedRetraceHash,
      handleCloseRetrace,
      handleContractClick,
      handleRetraceResult,
      metadataRegistry,
      retraceAttempt,
    ],
  )

  if (loading) {
    return (
      <TransactionTraceSkeleton activeTab={activeTab} showActionOverview={supportsTraceActions} />
    )
  }

  if (error) {
    return (
      <div className={styles.centered}>
        <AlertCircle className={styles.errorIcon} />
        <p className={styles.errorText}>{error}</p>
        <button type="button" onClick={() => void navigate(-1)} className={styles.backButton}>
          <ArrowLeft size={16} /> Go back
        </button>
      </div>
    )
  }

  const traceAddress = traces[0]?.address?.toString() ?? ""
  const traceAddressDisplay = normalizeAddress(traceAddress, addressFormat)

  return (
    <TransactionTraceView
      client={client}
      traceKey={traceOverview?.traceId ?? traceLookupHash}
      hash={hash}
      traces={traces}
      contracts={contracts}
      compilerAbisByCodeHash={compilerAbisByCodeHash}
      verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
      valueFlow={valueFlow}
      activeTab={activeTab}
      supportsTraceActions={supportsTraceActions}
      traceActions={traceActions}
      traceActionMetadata={traceActionMetadata}
      traceOverview={traceOverview}
      traceWarning={traceWarning}
      originatingTransaction={originatingTransaction}
      omittedTransactionCount={omittedTransactionCount}
      traceGapActionLabel={partialTraceState?.pathComplete ? "Load 10 more" : "Restore path"}
      traceGapLoading={traceGapLoading}
      traceGapError={traceGapError}
      hoveredAction={hoveredAction}
      breadcrumbs={[
        {
          label: traceAddressDisplay,
          path: routes.addressPath(traceAddressDisplay),
          isAddress: true,
        },
        {
          label: hash,
          isHash: true,
          copy: {
            value: hash,
            label: "Copy transaction hash",
            copiedLabel: "Transaction hash copied",
          },
        },
      ]}
      isFavorite={favorite}
      stateChangesLoading={currentStateChangesStatus?.isLoading ?? false}
      stateChangesError={currentStateChangesStatus?.error}
      onTabChange={handleActiveTabChange}
      onActionHoverChange={setHoveredAction}
      onCellInspect={handleCellInspect}
      onContractClick={handleContractClick}
      onDomainClick={handleDomainClick}
      onTransactionSelect={handleTransactionSelect}
      onTraceGapLoad={partialTraceState ? handleTraceGapLoad : undefined}
      onBlockClick={handleBlockClick}
      onToggleFavorite={selectedTraceTransaction ? handleToggleFavorite : undefined}
      loadActions={loadTransactionActions}
      resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
      renderSelectedTransactionExtra={renderSelectedTransactionExtra}
      renderSelectedTransactionMessageRouteAction={renderSelectedTransactionMessageRouteAction}
    />
  )
}

export interface TransactionTraceViewProps {
  readonly client?: TonClient
  readonly traceKey: string
  readonly hash: string
  readonly traces: readonly TransactionInfo[]
  readonly contracts: Map<string, ContractData>
  readonly compilerAbisByCodeHash: ReadonlyMap<string, ContractData["abi"]>
  readonly verifiedSourcesByCodeHash: ReadonlyMap<string, ContractVerifiedSource>
  readonly valueFlow: readonly ValueFlowItem[]
  readonly activeTab: TransactionTraceTabType
  readonly supportsTraceActions?: boolean
  readonly traceActions?: readonly V3Action[]
  readonly traceActionMetadata?: V3Metadata
  readonly traceOverview?: TraceOverviewData
  readonly traceWarning?: string
  readonly originatingTransaction?: TransactionInfo
  readonly omittedTransactionCount?: number
  readonly traceGapActionLabel?: string
  readonly traceGapLoading?: boolean
  readonly traceGapError?: string
  readonly statusLabels?: {
    readonly success: string
    readonly error: string
  }
  readonly hoveredAction?: V3Action
  readonly breadcrumbs?: ComponentProps<typeof ExplorerBreadcrumbs>["items"]
  readonly isFavorite?: boolean
  readonly stateChangesLoading?: boolean
  readonly stateChangesError?: string
  readonly onTabChange: (tab: TransactionTraceTabType) => void
  readonly onActionHoverChange?: (action: V3Action | undefined) => void
  readonly onCellInspect?: (boc: string) => void
  readonly onContractClick: (address: string, event?: ExplorerNavigationClickEvent) => void
  readonly onDomainClick?: (domain: string, event?: ExplorerNavigationClickEvent) => void
  readonly onTransactionSelect?: (tx: TransactionInfo) => void
  readonly onTraceGapLoad?: () => void
  readonly onBlockClick: (
    blockRef: TransactionBlockRef,
    event?: ExplorerNavigationClickEvent,
  ) => void
  readonly onToggleFavorite?: () => void
  readonly getBlockPath?: (blockRef: TransactionBlockRef) => string | undefined
  readonly loadActions?: (tx: TransactionInfo) => Promise<LoadedTransactionActions>
  readonly resolveVerifiedSourceByCodeHash?: ResolveVerifiedSourceByCodeHash
  readonly renderSelectedTransactionExtra?: (tx: TransactionInfo) => JSX.Element | null
  readonly renderSelectedTransactionMessageRouteAction?: (
    tx: TransactionInfo,
    messageName: string | undefined,
  ) => JSX.Element
}

type TransactionTraceSessionProps = Omit<TransactionTraceViewProps, "traceKey">

export function TransactionTraceView({
  traceKey,
  ...sessionProps
}: TransactionTraceViewProps): JSX.Element {
  return <TransactionTraceSession key={traceKey} {...sessionProps} />
}

function TransactionTraceSession({
  client,
  hash,
  traces,
  contracts,
  compilerAbisByCodeHash,
  verifiedSourcesByCodeHash,
  valueFlow,
  activeTab,
  supportsTraceActions = false,
  traceActions = EMPTY_TRACE_ACTIONS,
  traceActionMetadata = EMPTY_TRACE_ACTION_METADATA,
  traceOverview,
  traceWarning,
  originatingTransaction,
  omittedTransactionCount,
  traceGapActionLabel,
  traceGapLoading = false,
  traceGapError,
  statusLabels = DEFAULT_TRACE_STATUS_LABELS,
  hoveredAction,
  breadcrumbs,
  isFavorite = false,
  stateChangesLoading = false,
  stateChangesError,
  onTabChange,
  onActionHoverChange,
  onCellInspect,
  onContractClick,
  onDomainClick,
  onTransactionSelect,
  onTraceGapLoad,
  onBlockClick,
  onToggleFavorite,
  getBlockPath = blockPath,
  loadActions,
  resolveVerifiedSourceByCodeHash,
  renderSelectedTransactionExtra,
  renderSelectedTransactionMessageRouteAction,
}: TransactionTraceSessionProps): JSX.Element {
  const [hoveredShardTransactionIds, setHoveredShardTransactionIds] = useState<
    ReadonlySet<string> | undefined
  >()
  const {flowMetrics: treeFlowMetrics, rootRef: treeSectionRef} =
    useAvailableFlowMetrics<HTMLDivElement>(MAX_TRACE_TREE_FLOW_WIDTH)
  const rootTraceTransactions = useMemo(
    () => [...traces].filter(tx => !tx.parent).sort(compareTransactionInfoByLt),
    [traces],
  )
  const traceTransactionsByReference = useMemo(() => {
    const index = new Map<
      string,
      Array<{readonly transaction: TransactionInfo; readonly hash: string}>
    >()
    for (const transaction of traces) {
      const transactionHash = transactionHashHex(transaction).toLowerCase()
      const entry = {transaction, hash: transactionHash}
      for (const reference of transactionReferenceKeys(transaction, transactionHash)) {
        const entries = index.get(reference)
        if (entries) {
          entries.push(entry)
        } else {
          index.set(reference, [entry])
        }
      }
    }
    return index
  }, [traces])
  const traceTransactionByHash = useMemo(() => {
    const index = new Map<string, TransactionInfo>()
    for (const transaction of traces) {
      index.set(transactionHashHex(transaction).toLowerCase(), transaction)
    }
    return index
  }, [traces])
  const firstTrace = rootTraceTransactions[0] ?? traces[0]
  const traceSucceeded = isTraceSuccessful(traces, traceActions)
  const traceAddress = firstTrace?.address?.toString() ?? ""
  const selectedTraceTransaction = traceTransactionByHash.get(hash.toLowerCase())
  const selectedTransactionId = selectedTraceTransaction?.id
  const actionTreeHighlightEnabled = traces.length < ACTION_TREE_HIGHLIGHT_TRANSACTION_THRESHOLD
  const resolveDecodedMessageNames = useMemo(() => {
    const decodedNameByTransactionId = new Map<string, string | undefined>()

    return (actions: readonly V3Action[]): ReadonlyMap<string, string> => {
      const names = new Map<string, string>()
      const visitedTransactionIds = new Set<string>()
      for (const action of actions) {
        for (const reference of action.transactions) {
          const entries = traceTransactionsByReference.get(normalizeTransactionReference(reference))
          for (const entry of entries ?? []) {
            const tx = entry.transaction
            if (visitedTransactionIds.has(tx.id)) {
              continue
            }
            visitedTransactionIds.add(tx.id)

            if (!decodedNameByTransactionId.has(tx.id)) {
              const parsedBody = decodeTransactionMessageBody(
                tx,
                contracts,
                EMPTY_BACKEND_CONTRACTS,
                compilerAbisByCodeHash,
              )
              decodedNameByTransactionId.set(
                tx.id,
                parsedBody?.opcode === undefined ? parsedBody?.name : undefined,
              )
            }

            const decodedName = decodedNameByTransactionId.get(tx.id)
            if (decodedName) {
              names.set(entry.hash, decodedName)
            }
          }
        }
      }
      return names
    }
  }, [compilerAbisByCodeHash, contracts, traceTransactionsByReference])
  const actionHighlightedTransactionIds = useMemo(() => {
    if (!actionTreeHighlightEnabled || !hoveredAction) {
      return undefined
    }

    const highlightedIds = new Set<string>()
    for (const reference of hoveredAction.transactions) {
      const entries = traceTransactionsByReference.get(normalizeTransactionReference(reference))
      for (const entry of entries ?? []) {
        highlightedIds.add(entry.transaction.id)
      }
    }

    return highlightedIds.size > 0 ? highlightedIds : undefined
  }, [actionTreeHighlightEnabled, hoveredAction, traceTransactionsByReference])
  const highlightedTransactionIds = useMemo(() => {
    if (!actionHighlightedTransactionIds) {
      return hoveredShardTransactionIds
    }
    if (!hoveredShardTransactionIds) {
      return actionHighlightedTransactionIds
    }
    return new Set([...actionHighlightedTransactionIds, ...hoveredShardTransactionIds])
  }, [actionHighlightedTransactionIds, hoveredShardTransactionIds])

  useEffect(() => {
    if (activeTab !== "details") {
      setHoveredShardTransactionIds(undefined)
    }
  }, [activeTab])
  const isWideTraceTree = traces.length > WIDE_TRACE_TREE_TRANSACTION_THRESHOLD
  const treeSectionStyle = useMemo<CSSProperties | undefined>(() => {
    if (!isWideTraceTree) {
      return undefined
    }

    return {
      "--trace-tree-flow-width": treeFlowMetrics.width > 0 ? `${treeFlowMetrics.width}px` : "100%",
      "--trace-tree-flow-offset": `${treeFlowMetrics.offset}px`,
    } as CSSProperties
  }, [isWideTraceTree, treeFlowMetrics])
  const renderTraceAddressChip = useCallback(
    (address: string, options: {readonly shorten: boolean}): JSX.Element => (
      <ExplorerAddressChip
        address={address}
        onAddressClick={onContractClick}
        resolveName={false}
        shorten={options.shorten}
      />
    ),
    [onContractClick],
  )
  const showActionOverview = supportsTraceActions && client !== undefined

  return (
    <div className={styles.container}>
      <div className={styles.content}>
        {traces.length > 0 && firstTrace && (
          <>
            {breadcrumbs && <ExplorerBreadcrumbs items={breadcrumbs} />}
            {traceWarning && (
              <div className={styles.traceWarning} role="status">
                <AlertCircle size={18} aria-hidden="true" />
                <span>{traceWarning}</span>
              </div>
            )}
            <div className={styles.preTreeContent} data-snow-row="">
              <div className={styles.overviewCard}>
                <div className={styles.overviewHeader}>
                  <div
                    className={`${styles.status} ${traceSucceeded ? styles.statusSuccess : styles.statusError}`}
                  >
                    {traceSucceeded ? (
                      <>
                        <CheckCircle2 size={18} /> {statusLabels.success}
                      </>
                    ) : (
                      <>
                        <XCircle size={18} /> {statusLabels.error}
                      </>
                    )}
                  </div>
                  <div className={styles.overviewMeta}>
                    <DateTime
                      className={styles.value}
                      display="date-time-seconds"
                      unit="seconds"
                      value={firstTrace.transaction.now}
                    />
                    {onToggleFavorite && (
                      <InlineAction
                        className={`${styles.favoriteAction} ${isFavorite ? styles.favoriteActionActive : ""}`}
                        label={isFavorite ? "Remove from favorites" : "Add to favorites"}
                        icon={
                          <Star className={isFavorite ? styles.favoriteIconActive : undefined} />
                        }
                        aria-pressed={isFavorite}
                        onClick={onToggleFavorite}
                      />
                    )}
                  </div>
                </div>
              </div>

              <div
                className={`${styles.tabsContainer} ${activeTab === "transactions" ? styles.tabsContainerDetached : ""}`}
              >
                <TraceTabs
                  activeTab={activeTab}
                  showActionOverview={showActionOverview}
                  onTabChange={onTabChange}
                />

                <div className={styles.tabContent}>
                  {activeTab === "value-flow" && (
                    <ValueFlowTable
                      items={valueFlow}
                      contracts={contracts}
                      onContractClick={onContractClick}
                      className={styles.valueFlowPanel}
                      previewLimit={TRACE_TABLE_PREVIEW_LIMIT}
                    />
                  )}

                  {showActionOverview && (
                    <RetainedTabPanel active={activeTab === "action-overview"}>
                      <MemoizedActionHistoryTable
                        actions={traceActions}
                        actionMetadata={traceActionMetadata}
                        resolveDecodedMessageNames={
                          traces.length < ACTION_ABI_ENRICHMENT_TRANSACTION_LIMIT
                            ? resolveDecodedMessageNames
                            : undefined
                        }
                        resolveMessageNames={
                          traces.length < ACTION_ABI_ENRICHMENT_TRANSACTION_LIMIT
                        }
                        ownerAddress={traceAddress}
                        client={client}
                        emptyState="No actions found"
                        showTimeColumn={false}
                        interactiveRows={false}
                        mobileCards
                        className={styles.valueFlowPanel}
                        previewLimit={TRACE_TABLE_PREVIEW_LIMIT}
                        onAddressClick={onContractClick}
                        onActionHoverChange={
                          actionTreeHighlightEnabled ? onActionHoverChange : undefined
                        }
                      />
                    </RetainedTabPanel>
                  )}

                  {activeTab === "state-changes" && (
                    <TraceStateChangesPanel
                      transactions={traces}
                      contracts={contracts}
                      verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
                      resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
                      isLoading={stateChangesLoading}
                      error={stateChangesError}
                      onCellInspect={onCellInspect}
                      onContractClick={onContractClick}
                    />
                  )}

                  {activeTab === "transactions" && (
                    <TraceTransactionList
                      transactions={rootTraceTransactions}
                      transactionCount={traces.length}
                      previewLimit={TRACE_TABLE_PREVIEW_LIMIT}
                      contracts={contracts}
                      compilerAbisByCodeHash={compilerAbisByCodeHash}
                      verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
                      onCellInspect={onCellInspect}
                      onContractClick={onContractClick}
                      onDomainClick={onDomainClick}
                      getBlockPath={getBlockPath}
                      onBlockClick={onBlockClick}
                      loadActions={loadActions}
                      resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
                    />
                  )}

                  {activeTab === "details" && traceOverview && (
                    <TraceOverviewTable
                      data={traceOverview}
                      transactions={traces}
                      currentTransaction={selectedTraceTransaction}
                      actionCount={supportsTraceActions ? traceActions.length : undefined}
                      onBlockClick={onBlockClick}
                      onShardHoverChange={transactionIds =>
                        setHoveredShardTransactionIds(
                          transactionIds ? new Set(transactionIds) : undefined,
                        )
                      }
                    />
                  )}
                </div>
              </div>
            </div>

            <div
              ref={treeSectionRef}
              className={`${styles.treeSection} ${isWideTraceTree ? styles.treeSectionWide : ""}`}
              style={treeSectionStyle}
            >
              <TransactionTree
                transactions={traces}
                contracts={contracts}
                compilerAbisByCodeHash={compilerAbisByCodeHash}
                verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
                allContracts={EMPTY_BACKEND_CONTRACTS}
                selectedTransactionId={selectedTransactionId}
                highlightedTransactionIds={highlightedTransactionIds}
                originatingTransaction={originatingTransaction}
                omittedTransactionCount={omittedTransactionCount}
                traceGapActionLabel={traceGapActionLabel}
                traceGapLoading={traceGapLoading}
                traceGapError={traceGapError}
                onCellInspect={onCellInspect}
                onContractClick={onContractClick}
                onDomainClick={onDomainClick}
                onTransactionSelect={onTransactionSelect}
                onTraceGapLoad={onTraceGapLoad}
                renderAddressChip={renderTraceAddressChip}
                renderSelectedTransactionExtra={renderSelectedTransactionExtra}
                renderSelectedTransactionMessageRouteAction={
                  renderSelectedTransactionMessageRouteAction
                }
                getBlockPath={getBlockPath}
                onBlockClick={onBlockClick}
                loadActions={loadActions}
                resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
              />
            </div>
          </>
        )}
      </div>
    </div>
  )
}

interface TraceTabsProps {
  readonly activeTab: TransactionTraceTabType
  readonly disabled?: boolean
  readonly showActionOverview?: boolean
  readonly onTabChange?: (tab: TransactionTraceTabType) => void
}

function TraceTabs({
  activeTab,
  disabled = false,
  showActionOverview = false,
  onTabChange,
}: TraceTabsProps): JSX.Element {
  const activeTabRef = useRef<HTMLButtonElement>(null)

  useLayoutEffect(() => {
    if (disabled) return
    activeTabRef.current?.scrollIntoView({block: "nearest", inline: "nearest"})
  }, [activeTab, disabled])

  return (
    <div className={styles.tabs} aria-hidden={disabled ? "true" : undefined}>
      {showActionOverview && (
        <button
          type="button"
          ref={activeTab === "action-overview" ? activeTabRef : undefined}
          className={`${styles.tab} ${activeTab === "action-overview" ? styles.tabActive : ""}`}
          onClick={() => onTabChange?.("action-overview")}
          disabled={disabled}
          tabIndex={disabled ? -1 : undefined}
        >
          <ListChecks size={16} /> Action overview
        </button>
      )}
      <button
        type="button"
        ref={activeTab === "value-flow" ? activeTabRef : undefined}
        className={`${styles.tab} ${activeTab === "value-flow" ? styles.tabActive : ""}`}
        onClick={() => onTabChange?.("value-flow")}
        disabled={disabled}
        tabIndex={disabled ? -1 : undefined}
      >
        <CircleDotDashed size={16} /> Value flow
      </button>
      <button
        type="button"
        ref={activeTab === "transactions" ? activeTabRef : undefined}
        className={`${styles.tab} ${activeTab === "transactions" ? styles.tabActive : ""}`}
        onClick={() => onTabChange?.("transactions")}
        disabled={disabled}
        tabIndex={disabled ? -1 : undefined}
      >
        <GitBranch size={16} /> Transactions
      </button>
      <button
        type="button"
        ref={activeTab === "state-changes" ? activeTabRef : undefined}
        className={`${styles.tab} ${activeTab === "state-changes" ? styles.tabActive : ""}`}
        onClick={() => onTabChange?.("state-changes")}
        disabled={disabled}
        tabIndex={disabled ? -1 : undefined}
      >
        <Database size={16} /> State changes
      </button>
      <button
        type="button"
        ref={activeTab === "details" ? activeTabRef : undefined}
        className={`${styles.tab} ${activeTab === "details" ? styles.tabActive : ""}`}
        onClick={() => onTabChange?.("details")}
        disabled={disabled}
        tabIndex={disabled ? -1 : undefined}
      >
        <Info size={16} /> Details
      </button>
    </div>
  )
}

interface TransactionTraceSkeletonProps {
  readonly activeTab: TransactionTraceTabType
  readonly showActionOverview?: boolean
}

function TransactionTraceSkeleton({
  activeTab,
  showActionOverview = false,
}: TransactionTraceSkeletonProps): JSX.Element {
  return (
    <div className={styles.container} aria-label="Loading transaction trace">
      <div className={styles.content}>
        <ExplorerBreadcrumbs
          items={[
            {label: "", loading: true, skeletonWidth: "7rem"},
            {label: "", loading: true, skeletonWidth: "10rem"},
          ]}
        />

        <div className={styles.preTreeContent} data-snow-row="">
          <div className={styles.overviewCard}>
            <div className={styles.overviewHeader}>
              <div className={styles.skeletonStatus}>
                <span className={`${styles.skeleton} ${styles.skeletonStatusIcon}`} />
                <span className={`${styles.skeleton} ${styles.skeletonStatusText}`} />
              </div>
              <span className={`${styles.skeleton} ${styles.skeletonTime}`} />
            </div>
          </div>

          <div
            className={`${styles.tabsContainer} ${activeTab === "transactions" ? styles.tabsContainerDetached : ""}`}
          >
            <TraceTabs activeTab={activeTab} showActionOverview={showActionOverview} disabled />

            <div className={styles.tabContent}>
              {activeTab === "transactions" ? (
                <TraceDetailsSkeleton />
              ) : activeTab === "state-changes" ? (
                <StateChangesSkeleton />
              ) : activeTab === "action-overview" ? (
                <ActionHistorySkeleton />
              ) : activeTab === "details" ? (
                <TraceOverviewSkeleton />
              ) : (
                <ValueFlowSkeleton />
              )}
            </div>
          </div>
        </div>

        <div className={styles.treeSection}>
          <TraceTreeSkeleton />
        </div>
      </div>
    </div>
  )
}

function TraceOverviewSkeleton(): JSX.Element {
  return (
    <div className={styles.skeletonOverviewTable} aria-hidden="true">
      {[0, 1, 2, 3, 4, 5].map(index => (
        <div key={`trace-overview-skeleton-${index}`} className={styles.skeletonOverviewRow}>
          <span className={styles.skeletonOverviewTitle}>
            <span className={`${styles.skeleton} ${styles.skeletonOverviewLabel}`} />
          </span>
          <span className={styles.skeletonOverviewContent}>
            {[0, 1, 2].map(itemIndex => (
              <span
                key={`trace-overview-skeleton-${index}-${itemIndex}`}
                className={`${styles.skeleton} ${styles.skeletonOverviewValue}`}
              />
            ))}
          </span>
        </div>
      ))}
    </div>
  )
}

function ActionHistorySkeleton(): JSX.Element {
  return (
    <div className={styles.skeletonEventCard} aria-hidden="true">
      <div className={styles.skeletonEventHeader}>
        <span>Action</span>
        <span>Address</span>
        <span />
        <span>Value</span>
      </div>
      {[0, 1, 2].map(index => (
        <div key={`action-overview-skeleton-${index}`} className={styles.skeletonEventRow}>
          <div className={styles.skeletonEventAction}>
            <span className={`${styles.skeleton} ${styles.skeletonEventIcon}`} />
            <span className={`${styles.skeleton} ${styles.skeletonEventActionText}`} />
          </div>
          <div className={styles.skeletonEventAddress}>
            <span className={`${styles.skeleton} ${styles.skeletonEventDirection}`} />
            <span className={`${styles.skeleton} ${styles.skeletonEventAddressText}`} />
          </div>
          <div className={styles.skeletonEventTechnical}>
            {index === 1 && <span className={`${styles.skeleton} ${styles.skeletonEventOpcode}`} />}
          </div>
          <div className={styles.skeletonEventValue}>
            <span className={`${styles.skeleton} ${styles.skeletonEventValueText}`} />
          </div>
        </div>
      ))}
    </div>
  )
}

function ValueFlowSkeleton(): JSX.Element {
  return (
    <div className={styles.skeletonFlowCard} aria-hidden="true">
      <div className={styles.skeletonFlowHeader}>
        <span>Account</span>
        <span>Balance change</span>
        <span>Network fee</span>
      </div>
      {[0, 1].map(index => (
        <div key={`flow-skeleton-${index}`} className={styles.skeletonFlowRow}>
          <div className={styles.skeletonFlowAccount}>
            <span className={`${styles.skeleton} ${styles.skeletonFlowAvatar}`} />
            <span className={styles.skeletonFlowAccountText}>
              <span className={`${styles.skeleton} ${styles.skeletonFlowAccountName}`} />
              <span className={`${styles.skeleton} ${styles.skeletonFlowAccountAddress}`} />
            </span>
          </div>
          <div className={styles.skeletonFlowMetric}>
            <span className={`${styles.skeleton} ${styles.skeletonFlowAmount}`} />
          </div>
          <div className={styles.skeletonFlowMetric}>
            <span className={`${styles.skeleton} ${styles.skeletonFlowFee}`} />
          </div>
        </div>
      ))}
      <div className={styles.skeletonFlowFooter}>
        <span className={`${styles.skeleton} ${styles.skeletonFlowTotal}`} />
      </div>
    </div>
  )
}

function TraceDetailsSkeleton(): JSX.Element {
  return (
    <div className={styles.detailsList} aria-hidden="true">
      {[0, 1].map(index => (
        <div key={`trace-details-skeleton-${index}`} className={styles.skeletonDetailCard}>
          {[0, 1, 2, 3].map(rowIndex => (
            <div
              key={`trace-details-skeleton-${index}-${rowIndex}`}
              className={styles.skeletonDetailRow}
            >
              <span className={`${styles.skeleton} ${styles.skeletonDetailLabel}`} />
              <span className={`${styles.skeleton} ${styles.skeletonDetailValue}`} />
            </div>
          ))}
        </div>
      ))}
    </div>
  )
}

function StateChangesSkeleton(): JSX.Element {
  return (
    <div className={styles.skeletonStateChanges} aria-hidden="true">
      {[0, 1].map(index => (
        <div key={`state-changes-skeleton-${index}`} className={styles.skeletonStateCard}>
          <div className={styles.skeletonStateHeader}>
            <span className={`${styles.skeleton} ${styles.skeletonStateAddress}`} />
          </div>
          <div className={styles.skeletonStateGrid}>
            {[0, 1, 2, 3].map(cellIndex => (
              <span
                key={`state-changes-skeleton-${index}-${cellIndex}`}
                className={`${styles.skeleton} ${styles.skeletonStateCell}`}
              />
            ))}
          </div>
          <span className={`${styles.skeleton} ${styles.skeletonStateStorage}`} />
        </div>
      ))}
    </div>
  )
}

function TraceTreeSkeleton(): JSX.Element {
  return (
    <div className={styles.skeletonTree} aria-hidden="true">
      <div className={`${styles.skeletonTreeNode} ${styles.skeletonTreeNodeRoot}`}>
        <span className={`${styles.skeleton} ${styles.skeletonTreeDot}`} />
        <span className={`${styles.skeleton} ${styles.skeletonTreeLabel}`} />
      </div>
      <div className={styles.skeletonTreeBranch}>
        <div className={styles.skeletonTreeRail} />
        {[0, 1].map(index => (
          <div key={`trace-tree-skeleton-${index}`} className={styles.skeletonTreeNode}>
            <span className={`${styles.skeleton} ${styles.skeletonTreeDot}`} />
            <span className={`${styles.skeleton} ${styles.skeletonTreeLabel}`} />
          </div>
        ))}
      </div>
    </div>
  )
}

type TraceTransactionListProps = Omit<
  TraceTransactionNodeProps,
  "isIntermediateSibling" | "tx" | "visibleTransactionIds"
> & {
  readonly transactions: readonly TransactionInfo[]
  readonly transactionCount: number
  readonly previewLimit: number
}

const TraceTransactionList: FC<TraceTransactionListProps> = ({
  transactions,
  transactionCount,
  previewLimit,
  contracts,
  compilerAbisByCodeHash,
  verifiedSourcesByCodeHash,
  onCellInspect,
  onContractClick,
  onDomainClick,
  getBlockPath,
  onBlockClick,
  loadActions,
  resolveVerifiedSourceByCodeHash,
}) => {
  const normalizedPreviewLimit = Math.max(1, Math.floor(previewLimit))
  const [visibleCount, setVisibleCount] = useState(normalizedPreviewLimit)
  const hasMore = transactionCount > visibleCount
  const visibleTransactionIds = useMemo(
    () => (hasMore ? collectVisibleTraceTransactionIds(transactions, visibleCount) : undefined),
    [hasMore, transactions, visibleCount],
  )

  return (
    <>
      <div className={styles.detailsList}>
        {transactions
          .filter(tx => visibleTransactionIds?.has(tx.id) ?? true)
          .map(tx => (
            <TraceTransactionNode
              key={tx.id}
              tx={tx}
              contracts={contracts}
              compilerAbisByCodeHash={compilerAbisByCodeHash}
              verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
              visibleTransactionIds={visibleTransactionIds}
              onCellInspect={onCellInspect}
              onContractClick={onContractClick}
              onDomainClick={onDomainClick}
              getBlockPath={getBlockPath}
              onBlockClick={onBlockClick}
              loadActions={loadActions}
              resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
            />
          ))}
      </div>
      {hasMore ? (
        <div className={styles.transactionPreviewToggle}>
          <InlineButton
            variant="utility"
            className={styles.transactionPreviewToggleButton}
            aria-label={`Show ${Math.min(normalizedPreviewLimit, transactionCount - visibleCount)} more transactions`}
            onClick={() =>
              setVisibleCount(currentCount =>
                Math.min(transactionCount, currentCount + normalizedPreviewLimit),
              )
            }
          >
            Show more
          </InlineButton>
        </div>
      ) : null}
    </>
  )
}

const TraceTransactionNode: FC<TraceTransactionNodeProps> = ({
  tx,
  contracts,
  compilerAbisByCodeHash,
  verifiedSourcesByCodeHash,
  visibleTransactionIds,
  isIntermediateSibling = false,
  onCellInspect,
  onContractClick,
  onDomainClick,
  getBlockPath,
  onBlockClick,
  loadActions,
  resolveVerifiedSourceByCodeHash,
}) => {
  const cardRef = useRef<HTMLDivElement>(null)
  const childrenRef = useRef<HTMLDivElement>(null)
  const [connectorHeight, setConnectorHeight] = useState(24)
  const children = useMemo(
    () =>
      [...tx.children]
        .sort(compareTransactionInfoByLt)
        .filter(child => visibleTransactionIds?.has(child.id) ?? true),
    [tx.children, visibleTransactionIds],
  )

  useLayoutEffect(() => {
    if (children.length === 0) {
      return
    }

    let animationFrame = 0

    const updateConnectorHeight = () => {
      cancelAnimationFrame(animationFrame)
      animationFrame = requestAnimationFrame(() => {
        const card = cardRef.current
        const childrenContainer = childrenRef.current
        const lastChildCard = childrenContainer?.querySelector<HTMLElement>(
          `:scope > .${styles.traceNode}:last-child > .${styles.traceTransaction}`,
        )

        if (!card || !lastChildCard) {
          return
        }

        const cardRect = card.getBoundingClientRect()
        const lastChildRect = lastChildCard.getBoundingClientRect()
        const nextConnectorHeight = Math.max(
          24,
          Math.round(lastChildRect.top + 12 - cardRect.bottom),
        )

        setConnectorHeight(currentHeight =>
          currentHeight === nextConnectorHeight ? currentHeight : nextConnectorHeight,
        )
      })
    }

    updateConnectorHeight()

    const resizeObserver =
      typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(updateConnectorHeight)
    if (resizeObserver) {
      if (cardRef.current) {
        resizeObserver.observe(cardRef.current)
      }
      if (childrenRef.current) {
        resizeObserver.observe(childrenRef.current)
      }
    }

    window.addEventListener("resize", updateConnectorHeight)

    return () => {
      cancelAnimationFrame(animationFrame)
      resizeObserver?.disconnect()
      window.removeEventListener("resize", updateConnectorHeight)
    }
  }, [children.length])

  return (
    <div className={styles.traceNode}>
      <div ref={cardRef} className={styles.traceTransaction}>
        {isIntermediateSibling && <div className={styles.traceSiblingCurve} aria-hidden="true" />}
        <div className={styles.detailCard}>
          <TransactionDetails
            tx={tx}
            contracts={contracts}
            compilerAbisByCodeHash={compilerAbisByCodeHash}
            verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
            allContracts={EMPTY_BACKEND_CONTRACTS}
            onCellInspect={onCellInspect}
            onContractClick={onContractClick}
            onDomainClick={onDomainClick}
            getBlockPath={getBlockPath}
            onBlockClick={onBlockClick}
            loadActions={loadActions}
            resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
          />
        </div>
        {children.length > 0 && (
          <div
            className={styles.traceConnectorAnchor}
            style={
              {
                "--trace-connector-height": `${connectorHeight}px`,
              } as CSSProperties
            }
            aria-hidden="true"
          >
            <div className={styles.traceConnectorRail} />
            <div className={styles.traceTerminalCurve} />
          </div>
        )}
      </div>
      {children.length > 0 && (
        <div ref={childrenRef} className={styles.traceChildren}>
          {children.map((child, index) => (
            <TraceTransactionNode
              key={child.id}
              tx={child}
              contracts={contracts}
              compilerAbisByCodeHash={compilerAbisByCodeHash}
              verifiedSourcesByCodeHash={verifiedSourcesByCodeHash}
              visibleTransactionIds={visibleTransactionIds}
              isIntermediateSibling={index < children.length - 1}
              onCellInspect={onCellInspect}
              onContractClick={onContractClick}
              onDomainClick={onDomainClick}
              getBlockPath={getBlockPath}
              onBlockClick={onBlockClick}
              loadActions={loadActions}
              resolveVerifiedSourceByCodeHash={resolveVerifiedSourceByCodeHash}
            />
          ))}
        </div>
      )}
    </div>
  )
}

function collectVisibleTraceTransactionIds(
  transactions: readonly TransactionInfo[],
  limit: number,
): ReadonlySet<string> {
  const visibleIds = new Set<string>()

  const visit = (tx: TransactionInfo): void => {
    if (visibleIds.size >= limit) {
      return
    }

    visibleIds.add(tx.id)
    for (const child of [...tx.children].sort(compareTransactionInfoByLt)) {
      visit(child)
      if (visibleIds.size >= limit) {
        break
      }
    }
  }

  for (const tx of transactions) {
    visit(tx)
    if (visibleIds.size >= limit) {
      break
    }
  }

  return visibleIds
}

function compareTransactionInfoByLt(left: TransactionInfo, right: TransactionInfo): number {
  const leftLt = parseBigInt(left.lt)
  const rightLt = parseBigInt(right.lt)
  if (leftLt === rightLt) {
    return 0
  }
  return leftLt < rightLt ? -1 : 1
}

function parseBigInt(value: string | undefined): bigint {
  try {
    return value === undefined ? 0n : BigInt(value)
  } catch {
    return 0n
  }
}
