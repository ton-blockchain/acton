import {KeyRound, Shield} from "lucide-react"
import {TlbCellViewer} from "@acton/transaction-ui"
import {GramAmount, RawDataBlock, useToast} from "@acton/ui"
import {useCallback, useEffect, useMemo, useRef, useState} from "react"
import type {FC, ReactNode} from "react"
import type {
  ConnectionRequestEvent,
  RequestErrorEvent,
  SendTransactionRequestEvent,
  SignDataRequestEvent,
  TONConnectSession,
} from "@ton/walletkit"

import {fetchStudioWallets, type EnvironmentConfig, type StudioWallet} from "../../studioApi"
import styles from "./TonConnectRequestDialog.module.css"
import {ExplorerAddressChip} from "@acton/explorer-core/components/ExplorerAddressChip"
import {normalizeAddress, toRawAddress} from "@acton/explorer-core/components/utils"
import {useAddressFormat} from "@acton/explorer-core/hooks/useNetworkInfo"

import {addProjectWalletToKit, createWalletKit} from "./kit"
import {
  TonConnectRequestDialog,
  TonConnectWalletPlate,
  TonConnectWalletSelector,
  type TonConnectWalletOption,
} from "./TonConnectRequestDialog"
import type {ProjectWalletRecord, RuntimeWallet} from "./types"
import {isSupportedWalletVersion} from "./types"
import {useTonConnectPasteHandler} from "./useTonConnectPasteHandler"
import {
  WalletRuntimeContext,
  type WalletBalanceState,
  type WalletRuntimeContextValue,
} from "./useWalletRuntime"

type WalletBalanceResult =
  | {readonly id: string; readonly balance: string}
  | {readonly id: string; readonly error: string}

interface WalletRuntimeProviderProps {
  /** Pause network activity without remounting workspace pages or losing form drafts */
  readonly enabled: boolean
  readonly apiBaseUrl: string
  readonly environmentId: string
  readonly environmentKind: EnvironmentConfig["kind"]
  readonly localnetApiToken?: string
  readonly networkLabel: string
  readonly chainId: number
  readonly children: ReactNode
}

interface SignRequestPreviewProps {
  readonly preview: SignDataRequestEvent["preview"]["data"]
}

export const WalletRuntimeProvider: FC<WalletRuntimeProviderProps> = ({
  enabled,
  apiBaseUrl,
  environmentId,
  environmentKind,
  localnetApiToken,
  networkLabel,
  chainId,
  children,
}) => {
  const {showToast} = useToast()
  const addressFormat = useAddressFormat()
  const [projectWallets, setProjectWallets] = useState<StudioWallet[]>([])
  const [walletKit, setWalletKit] = useState<ReturnType<typeof createWalletKit>>()
  const [runtimeWallets, setRuntimeWallets] = useState<RuntimeWallet[]>([])
  const [sessions, setSessions] = useState<TONConnectSession[]>([])
  const [isLoadingWallets, setIsLoadingWallets] = useState(true)
  const [isInitializing, setIsInitializing] = useState(true)
  const [isSyncingWallets, setIsSyncingWallets] = useState(false)
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [isRefreshingBalances, setIsRefreshingBalances] = useState(false)
  const balanceRequestVersion = useRef(0)
  const [walletBalances, setWalletBalances] = useState<Record<string, WalletBalanceState>>({})
  const [copiedAddress, setCopiedAddress] = useState<string>()
  const [tonConnectUrl, setTonConnectUrl] = useState("")
  const handledConnectLink = useRef<string | undefined>(undefined)
  const [selectedConnectWalletId, setSelectedConnectWalletId] = useState<string>()
  const [pendingConnectRequest, setPendingConnectRequest] = useState<ConnectionRequestEvent>()
  const [pendingTransactionRequest, setPendingTransactionRequest] =
    useState<SendTransactionRequestEvent>()
  const [pendingSignDataRequest, setPendingSignDataRequest] = useState<SignDataRequestEvent>()

  const supportedWallets = useMemo(
    () =>
      projectWallets.filter((wallet): wallet is ProjectWalletRecord =>
        isSupportedWalletVersion(wallet.version),
      ),
    [projectWallets],
  )
  const unsupportedWallets = useMemo(
    () => projectWallets.filter(wallet => !isSupportedWalletVersion(wallet.version)),
    [projectWallets],
  )
  const selectedConnectWallet =
    runtimeWallets.find(wallet => wallet.id === selectedConnectWalletId) ?? runtimeWallets[0]
  const resolveRequestWallet = (walletId?: string, sessionId?: string) => {
    const sessionWalletId = sessions.find(session => session.sessionId === sessionId)?.walletId
    return (
      runtimeWallets.find(wallet => wallet.id === (walletId ?? sessionWalletId)) ??
      runtimeWallets[0]
    )
  }
  const transactionWallet = pendingTransactionRequest
    ? resolveRequestWallet(pendingTransactionRequest.walletId, pendingTransactionRequest.sessionId)
    : undefined
  const signDataWallet = pendingSignDataRequest
    ? resolveRequestWallet(pendingSignDataRequest.walletId, pendingSignDataRequest.sessionId)
    : undefined
  const toWalletOption = (wallet: RuntimeWallet): TonConnectWalletOption => {
    const normalizedAddress = normalizeAddress(wallet.record.address, addressFormat)
    const balance = walletBalances[wallet.id]
    const balanceLabel =
      balance?.value === undefined ? (
        balance?.isLoading ? (
          "Loading balance"
        ) : (
          "Balance unavailable"
        )
      ) : (
        <GramAmount tabIndex={-1} value={balance.value} />
      )

    return {
      id: wallet.id,
      name: wallet.record.name,
      address: normalizedAddress,
      network: networkLabel,
      balance: balanceLabel,
    }
  }
  const connectWalletOptions = runtimeWallets.map(toWalletOption)

  const showErrorToast = useCallback(
    (title: string, error: unknown, fallback: string) => {
      showToast({
        variant: "error",
        title,
        description: getErrorMessage(error, fallback),
      })
    },
    [showToast],
  )

  const showStaleRequestToast = useCallback(
    (title: string) => {
      showToast({
        variant: "error",
        title,
        description: "TON Connect session is no longer active. Closed the request locally.",
      })
    },
    [showToast],
  )

  const refreshSessions = useCallback(
    async (kit = walletKit) => {
      if (!kit) {
        return
      }

      setSessions(await kit.listSessions())
    },
    [walletKit],
  )

  const refreshWalletBalances = useCallback(
    async (wallets: readonly RuntimeWallet[] = runtimeWallets) => {
      const requestVersion = ++balanceRequestVersion.current
      if (!enabled) {
        setIsRefreshingBalances(false)
        return
      }

      if (wallets.length === 0) {
        setWalletBalances({})
        setIsRefreshingBalances(false)
        return
      }

      setIsRefreshingBalances(true)
      setWalletBalances(current => {
        const nextBalances: Record<string, WalletBalanceState> = {}
        for (const runtimeWallet of wallets) {
          const previous = current[runtimeWallet.id]
          nextBalances[runtimeWallet.id] = {
            value: previous?.value,
            isLoading: true,
            error: previous?.error,
          }
        }
        return nextBalances
      })

      const results: WalletBalanceResult[] = await Promise.all(
        wallets.map(async runtimeWallet => {
          try {
            return {
              id: runtimeWallet.id,
              balance: await runtimeWallet.wallet.getBalance(),
            }
          } catch (error) {
            return {
              id: runtimeWallet.id,
              error: getErrorMessage(error, "Failed to refresh wallet balance."),
            }
          }
        }),
      )

      // Stopping the network or starting another refresh invalidates this
      // response, including expected failures from the closed wallet runtime.
      if (requestVersion !== balanceRequestVersion.current) return

      setWalletBalances(current => {
        const nextBalances: Record<string, WalletBalanceState> = {}
        for (const result of results) {
          const previous = current[result.id]
          nextBalances[result.id] =
            "balance" in result
              ? {
                  value: result.balance,
                  isLoading: false,
                }
              : {
                  value: previous?.value,
                  isLoading: false,
                  error: result.error,
                }
        }
        return nextBalances
      })

      const failedResults = results.filter(
        (result): result is {readonly id: string; readonly error: string} => "error" in result,
      )
      if (failedResults.length > 0) {
        showToast({
          variant: "error",
          title: "Balance refresh failed",
          description:
            failedResults.length === 1
              ? failedResults[0].error
              : `Failed to refresh ${failedResults.length} wallet balances.`,
        })
      }

      setIsRefreshingBalances(false)
    },
    [enabled, runtimeWallets, showToast],
  )

  useEffect(() => {
    void refreshWalletBalances(runtimeWallets)
    return () => {
      balanceRequestVersion.current += 1
    }
  }, [refreshWalletBalances, runtimeWallets])

  useEffect(() => {
    if (!enabled) {
      setIsLoadingWallets(false)
      return
    }

    const controller = new AbortController()

    void (async () => {
      setIsLoadingWallets(true)
      try {
        const wallets = await fetchStudioWallets(environmentId, controller.signal)
        if (!controller.signal.aborted) {
          setProjectWallets(wallets)
        }
      } catch (error) {
        if (!controller.signal.aborted) {
          showErrorToast("Failed to load wallets", error, "Failed to load project wallets.")
          setProjectWallets([])
        }
      } finally {
        if (!controller.signal.aborted) {
          setIsLoadingWallets(false)
        }
      }
    })()

    return () => {
      controller.abort()
    }
  }, [enabled, environmentId, showErrorToast])

  useEffect(() => {
    if (!enabled) {
      setWalletKit(undefined)
      setRuntimeWallets([])
      setSessions([])
      setPendingConnectRequest(undefined)
      setPendingTransactionRequest(undefined)
      setPendingSignDataRequest(undefined)
      setIsInitializing(false)
      return
    }

    let cancelled = false
    setIsInitializing(true)
    const nextWalletKit = createWalletKit(apiBaseUrl, environmentId, chainId, localnetApiToken)

    const handleRequestError = (event: RequestErrorEvent) => {
      if (cancelled) return

      const fallback = "WalletKit request failed."
      showToast({
        variant: "error",
        title: "Wallet request failed",
        description: event.error?.message || fallback,
      })
    }

    const initialize = async () => {
      try {
        await nextWalletKit.ensureInitialized()

        if (cancelled) {
          await nextWalletKit.close()
          return
        }

        // Closing the old runtime can still deliver queued events. They must
        // not repopulate dialogs or report outages while the network restarts.
        nextWalletKit.onConnectRequest(event => {
          if (!cancelled) setPendingConnectRequest(event)
        })
        nextWalletKit.onTransactionRequest(event => {
          if (!cancelled) setPendingTransactionRequest(event)
        })
        nextWalletKit.onSignDataRequest(event => {
          if (!cancelled) setPendingSignDataRequest(event)
        })
        nextWalletKit.onDisconnect(() => {
          if (cancelled) return

          showToast({
            variant: "info",
            title: "Session disconnected",
          })
          void nextWalletKit
            .listSessions()
            .then(sessions => {
              if (!cancelled) setSessions(sessions)
            })
            .catch(error => {
              if (!cancelled) {
                showErrorToast("Session refresh failed", error, "Failed to load wallet sessions")
              }
            })
        })
        nextWalletKit.onRequestError(handleRequestError)

        const sessions = await nextWalletKit.listSessions()

        if (!cancelled) {
          setWalletKit(nextWalletKit)
          setSessions(sessions)
        }
      } catch (error) {
        if (!cancelled) {
          showErrorToast("Wallet runtime failed", error, "Failed to initialize wallet runtime.")
        }
      } finally {
        if (!cancelled) {
          setIsInitializing(false)
        }
      }
    }

    void initialize()

    return () => {
      cancelled = true
      void nextWalletKit.close()
    }
  }, [enabled, apiBaseUrl, chainId, environmentId, localnetApiToken, showErrorToast, showToast])

  useEffect(() => {
    if (!enabled || !walletKit) {
      setIsSyncingWallets(false)
      return
    }

    let cancelled = false

    const syncWallets = async () => {
      setIsSyncingWallets(true)

      try {
        const nextRuntimeWallets: RuntimeWallet[] = []
        for (const walletRecord of supportedWallets) {
          const wallet = await addProjectWalletToKit(walletKit, walletRecord, {
            environmentId,
            chainId,
            useLocalnetAdapters: environmentKind === "actonSimulatedLocalnet",
          })

          if (cancelled) return

          if (wallet) {
            nextRuntimeWallets.push({
              id: wallet.getWalletId(),
              record: walletRecord,
              wallet,
            })
          }
        }

        const sessions = await walletKit.listSessions()
        if (cancelled) return

        setRuntimeWallets(nextRuntimeWallets)
        setSessions(sessions)
      } catch (error) {
        if (!cancelled) {
          showErrorToast(
            "Wallet sync failed",
            error,
            "Failed to load project wallets into WalletKit.",
          )
        }
      } finally {
        if (!cancelled) {
          setIsSyncingWallets(false)
        }
      }
    }

    void syncWallets()

    return () => {
      cancelled = true
    }
  }, [
    enabled,
    chainId,
    environmentId,
    environmentKind,
    showErrorToast,
    supportedWallets,
    walletKit,
  ])

  useEffect(() => {
    if (!pendingConnectRequest) {
      setSelectedConnectWalletId(undefined)
      return
    }

    setSelectedConnectWalletId(previous =>
      previous && runtimeWallets.some(wallet => wallet.id === previous)
        ? previous
        : runtimeWallets[0]?.id,
    )
  }, [pendingConnectRequest, runtimeWallets])

  useEffect(() => {
    if (!copiedAddress) {
      return
    }

    const timeoutId = globalThis.setTimeout(() => setCopiedAddress(undefined), 2000)
    return () => globalThis.clearTimeout(timeoutId)
  }, [copiedAddress])

  const handleConnectUrl = useCallback(
    async (url: string) => {
      if (!walletKit) {
        showToast({
          variant: "error",
          title: "Wallet runtime unavailable",
          description: "Wallet runtime is still initializing.",
        })
        return
      }
      if (runtimeWallets.length === 0) {
        showToast({
          variant: "error",
          title: "No wallets available",
          description: "No project wallets are available for TON Connect.",
        })
        return
      }

      setIsSubmitting(true)
      try {
        await walletKit.handleTonConnectUrl(url.trim())
        setTonConnectUrl("")
      } catch (error) {
        showErrorToast("TON Connect failed", error, "Failed to process TON Connect URL.")
      } finally {
        setIsSubmitting(false)
      }
    },
    [runtimeWallets.length, showErrorToast, showToast, walletKit],
  )

  useTonConnectPasteHandler(handleConnectUrl)

  // A dApp can open this environment directly. Wait until its project wallets are
  // ready, then consume the link once; approvals remain explicit in the dialog.
  useEffect(() => {
    const url = new URL(window.location.href)
    if (!walletKit || runtimeWallets.length === 0 || isInitializing || isSyncingWallets) return
    if (!url.searchParams.has("v") || !url.searchParams.has("id") || !url.searchParams.has("r")) return
    if (handledConnectLink.current === url.href) return
    handledConnectLink.current = url.href
    void handleConnectUrl(url.href)
    for (const key of ["v", "id", "r", "ret"]) url.searchParams.delete(key)
    window.history.replaceState(window.history.state, "", url)
  }, [walletKit, runtimeWallets.length, isInitializing, isSyncingWallets, handleConnectUrl])

  const handleApproveConnect = useCallback(async () => {
    if (!walletKit || !pendingConnectRequest || !selectedConnectWallet) {
      return
    }

    setIsSubmitting(true)
    try {
      await walletKit.approveConnectRequest({
        ...pendingConnectRequest,
        walletAddress: selectedConnectWallet.record.address,
        walletId: selectedConnectWallet.id,
      })
      setPendingConnectRequest(undefined)
      showToast({
        variant: "success",
        title: "Connected",
        description: `Connected ${getDappName(pendingConnectRequest.preview.dAppInfo?.name)} to ${selectedConnectWallet.record.name}.`,
      })
      await refreshSessions()
    } catch (error) {
      if (isStaleTonConnectRequest(error)) {
        setPendingConnectRequest(undefined)
        showStaleRequestToast("Connection request expired")
        await refreshSessions()
      } else {
        showErrorToast("Connection failed", error, "Failed to approve connection request.")
      }
    } finally {
      setIsSubmitting(false)
    }
  }, [
    pendingConnectRequest,
    refreshSessions,
    selectedConnectWallet,
    showErrorToast,
    showStaleRequestToast,
    showToast,
    walletKit,
  ])

  const handleRejectConnect = useCallback(async () => {
    if (!walletKit || !pendingConnectRequest) {
      return
    }

    setIsSubmitting(true)
    try {
      await walletKit.rejectConnectRequest(pendingConnectRequest, "User rejected the connection")
      setPendingConnectRequest(undefined)
      showToast({
        variant: "info",
        title: "Connection rejected",
      })
    } catch (error) {
      if (isStaleTonConnectRequest(error)) {
        setPendingConnectRequest(undefined)
        showStaleRequestToast("Connection request expired")
        await refreshSessions()
      } else {
        showErrorToast("Reject failed", error, "Failed to reject connection request.")
      }
    } finally {
      setIsSubmitting(false)
    }
  }, [
    pendingConnectRequest,
    refreshSessions,
    showErrorToast,
    showStaleRequestToast,
    showToast,
    walletKit,
  ])

  const handleApproveTransaction = useCallback(async () => {
    if (!walletKit || !pendingTransactionRequest) {
      return
    }

    setIsSubmitting(true)
    try {
      await walletKit.approveTransactionRequest(pendingTransactionRequest)
      setPendingTransactionRequest(undefined)
      showToast({
        variant: "success",
        title: "Transaction approved",
      })
      await refreshWalletBalances()
    } catch (error) {
      if (isStaleTonConnectRequest(error)) {
        setPendingTransactionRequest(undefined)
        showStaleRequestToast("Transaction request expired")
        await refreshSessions()
      } else {
        showErrorToast("Approval failed", error, "Failed to approve transaction request.")
      }
    } finally {
      setIsSubmitting(false)
    }
  }, [
    pendingTransactionRequest,
    refreshSessions,
    refreshWalletBalances,
    showErrorToast,
    showStaleRequestToast,
    showToast,
    walletKit,
  ])

  const handleRejectTransaction = useCallback(async () => {
    if (!walletKit || !pendingTransactionRequest) {
      return
    }

    setIsSubmitting(true)
    try {
      await walletKit.rejectTransactionRequest(
        pendingTransactionRequest,
        "User rejected the transaction",
      )
      setPendingTransactionRequest(undefined)
      showToast({
        variant: "info",
        title: "Transaction rejected",
      })
    } catch (error) {
      if (isStaleTonConnectRequest(error)) {
        setPendingTransactionRequest(undefined)
        showStaleRequestToast("Transaction request expired")
        await refreshSessions()
      } else {
        showErrorToast("Reject failed", error, "Failed to reject transaction request.")
      }
    } finally {
      setIsSubmitting(false)
    }
  }, [
    pendingTransactionRequest,
    refreshSessions,
    showErrorToast,
    showStaleRequestToast,
    showToast,
    walletKit,
  ])

  const handleApproveSignData = useCallback(async () => {
    if (!walletKit || !pendingSignDataRequest) {
      return
    }

    setIsSubmitting(true)
    try {
      await walletKit.approveSignDataRequest(pendingSignDataRequest)
      setPendingSignDataRequest(undefined)
      showToast({
        variant: "success",
        title: "Sign request approved",
      })
    } catch (error) {
      if (isStaleTonConnectRequest(error)) {
        setPendingSignDataRequest(undefined)
        showStaleRequestToast("Sign request expired")
        await refreshSessions()
      } else {
        showErrorToast("Sign failed", error, "Failed to approve sign request.")
      }
    } finally {
      setIsSubmitting(false)
    }
  }, [
    pendingSignDataRequest,
    refreshSessions,
    showErrorToast,
    showStaleRequestToast,
    showToast,
    walletKit,
  ])

  const handleRejectSignData = useCallback(async () => {
    if (!walletKit || !pendingSignDataRequest) {
      return
    }

    setIsSubmitting(true)
    try {
      await walletKit.rejectSignDataRequest(
        pendingSignDataRequest,
        "User rejected the sign request",
      )
      setPendingSignDataRequest(undefined)
      showToast({
        variant: "info",
        title: "Sign request rejected",
      })
    } catch (error) {
      if (isStaleTonConnectRequest(error)) {
        setPendingSignDataRequest(undefined)
        showStaleRequestToast("Sign request expired")
        await refreshSessions()
      } else {
        showErrorToast("Reject failed", error, "Failed to reject sign request.")
      }
    } finally {
      setIsSubmitting(false)
    }
  }, [
    pendingSignDataRequest,
    refreshSessions,
    showErrorToast,
    showStaleRequestToast,
    showToast,
    walletKit,
  ])

  const handleDisconnectSession = useCallback(
    async (sessionId: string) => {
      if (!walletKit) {
        return
      }

      setIsSubmitting(true)
      try {
        await walletKit.disconnect(sessionId)
        await refreshSessions()
        showToast({
          variant: "info",
          title: "Session disconnected",
        })
      } catch (error) {
        showErrorToast("Disconnect failed", error, "Failed to disconnect session.")
      } finally {
        setIsSubmitting(false)
      }
    },
    [refreshSessions, showErrorToast, showToast, walletKit],
  )

  const handleCopyAddress = useCallback(
    async (address: string) => {
      try {
        await navigator.clipboard.writeText(address)
        setCopiedAddress(address)
      } catch (error) {
        showErrorToast("Copy failed", error, "Failed to copy address.")
      }
    },
    [showErrorToast],
  )

  const pendingRequestCount =
    Number(Boolean(pendingConnectRequest)) +
    Number(Boolean(pendingTransactionRequest)) +
    Number(Boolean(pendingSignDataRequest))

  const value = useMemo<WalletRuntimeContextValue>(
    () => ({
      projectWallets,
      runtimeWallets,
      unsupportedWallets,
      sessions,
      walletBalances,
      copiedAddress,
      tonConnectUrl,
      isLoadingWallets,
      isInitializing,
      isSyncingWallets,
      isSubmitting,
      isRefreshingBalances,
      pendingRequestCount,
      setTonConnectUrl,
      handleConnectUrl,
      refreshWalletBalances,
      handleDisconnectSession,
      handleCopyAddress,
    }),
    [
      copiedAddress,
      handleConnectUrl,
      handleCopyAddress,
      handleDisconnectSession,
      isInitializing,
      isLoadingWallets,
      isRefreshingBalances,
      isSubmitting,
      isSyncingWallets,
      pendingRequestCount,
      projectWallets,
      refreshWalletBalances,
      runtimeWallets,
      sessions,
      tonConnectUrl,
      unsupportedWallets,
      walletBalances,
    ],
  )

  return (
    <WalletRuntimeContext.Provider value={value}>
      {children}
      {pendingConnectRequest && (
        <TonConnectRequestDialog
          open
          kind="connect"
          titlePrefix="Connect to"
          dappInfo={pendingConnectRequest.preview.dAppInfo}
          domain={pendingConnectRequest.domain}
          description={`${pendingConnectRequest.preview.dAppInfo?.name?.trim() || "This dApp"} is requesting access to your wallet address:`}
          wallet={
            <TonConnectWalletSelector
              options={connectWalletOptions}
              selectedId={selectedConnectWallet?.id}
              onSelect={setSelectedConnectWalletId}
            />
          }
          disclaimer="Only connect to apps you trust · Connecting shares your wallet address and allows the app to request transactions"
          approveLabel="Connect wallet"
          approveDisabled={!selectedConnectWallet}
          busy={isSubmitting}
          onApprove={() => void handleApproveConnect()}
          onReject={() => void handleRejectConnect()}
        >
          <section className={styles.detailsSection} aria-labelledby="connect-permissions-title">
            <div className={styles.sectionHeading}>
              <h3 id="connect-permissions-title">Permissions</h3>
              <span>{pendingConnectRequest.preview.permissions.length} requested</span>
            </div>
            <div className={styles.permissionsList}>
              {pendingConnectRequest.preview.permissions.map((permission, index) => (
                <div
                  key={`${permission.name ?? "permission"}-${index}`}
                  className={styles.permissionItem}
                >
                  <Shield size={15} />
                  <div>
                    <div className={styles.permissionTitle}>
                      {permission.title ?? permission.name ?? "Permission"}
                    </div>
                    <div className={styles.permissionDescription}>
                      {permission.description ?? "Requested by the app during connection"}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </section>
        </TonConnectRequestDialog>
      )}

      {pendingTransactionRequest && (
        <TonConnectRequestDialog
          open
          kind="transaction"
          titlePrefix="Confirm transaction for"
          dappInfo={pendingTransactionRequest.dAppInfo}
          domain={pendingTransactionRequest.domain}
          description="A dApp wants to send a transaction from your wallet:"
          wallet={
            transactionWallet ? (
              <TonConnectWalletPlate wallet={toWalletOption(transactionWallet)} />
            ) : undefined
          }
          disclaimer="Only approve transactions whose recipients and amounts you recognize"
          approveLabel="Approve and sign"
          busy={isSubmitting}
          onApprove={() => void handleApproveTransaction()}
          onReject={() => void handleRejectTransaction()}
        >
          <div className={styles.requestSummary}>
            <MetaRow label="Messages">
              {String(pendingTransactionRequest.request.messages.length)}
            </MetaRow>
            <MetaRow label="Network">{networkLabel}</MetaRow>
            <MetaRow label="Amount">
              <GramAmount
                value={pendingTransactionRequest.request.messages.reduce(
                  (sum, message) => sum + BigInt(message.amount),
                  0n,
                )}
              />
            </MetaRow>
          </div>

          <div className={styles.requestMessages}>
            {pendingTransactionRequest.request.messages.map((message, index) => (
              <div key={`${message.address}-${index}`} className={styles.messageItem}>
                <span className={styles.messageIndex}>#{index + 1}</span>
                <div>
                  <ExplorerAddressChip
                    address={toRawAddress(message.address)}
                    className={styles.messageAddress}
                    resolveName={false}
                    variant="plain"
                  />
                  <div className={styles.messageValue}>
                    <GramAmount value={message.amount} />
                  </div>
                </div>
              </div>
            ))}
          </div>
        </TonConnectRequestDialog>
      )}

      {pendingSignDataRequest && (
        <TonConnectRequestDialog
          open
          kind="sign"
          titlePrefix="Sign data for"
          dappInfo={pendingSignDataRequest.preview.dAppInfo}
          domain={pendingSignDataRequest.domain}
          description="A dApp wants you to sign data with your wallet:"
          wallet={
            signDataWallet ? (
              <TonConnectWalletPlate wallet={toWalletOption(signDataWallet)} />
            ) : undefined
          }
          disclaimer="Signing may prove identity or authorize an action · Only sign data you understand"
          approveLabel="Sign data"
          className={
            pendingSignDataRequest.preview.data.type === "cell" ? styles.cellDialog : undefined
          }
          busy={isSubmitting}
          onApprove={() => void handleApproveSignData()}
          onReject={() => void handleRejectSignData()}
        >
          <div className={styles.signRequestPreview}>
            <SignRequestPreview preview={pendingSignDataRequest.preview.data} />
          </div>
        </TonConnectRequestDialog>
      )}
    </WalletRuntimeContext.Provider>
  )
}

interface MetaRowProps {
  readonly label: string
  readonly children: ReactNode
}

const MetaRow: FC<MetaRowProps> = ({label, children}) => (
  <div className={styles.metaRow}>
    <span className={styles.metaLabel}>{label}</span>
    <span className={styles.metaValue}>{children}</span>
  </div>
)

const SignRequestPreview: FC<SignRequestPreviewProps> = ({preview}) => {
  if (preview.type === "cell") {
    return <TlbCellViewer boc={preview.value.content} schema={preview.value.schema} />
  }

  const isText = preview.type === "text"
  const content = preview.value.content

  return (
    <div className={styles.signValuePreview}>
      <div className={styles.signValueSummary}>
        <KeyRound size={16} aria-hidden="true" />
        <div className={styles.signValueTitle}>
          <span className={styles.signValueType}>{isText ? "Text" : "Binary"}</span>
          <span className={styles.signValueMetadata}>
            · {content.length} {isText ? "characters" : "base64 characters"}
          </span>
        </div>
      </div>

      <RawDataBlock
        title={isText ? "Message" : "Payload"}
        value={content}
        copyLabel={isText ? "text payload" : "binary payload"}
        customContent={isText ? <div className={styles.signTextContent}>{content}</div> : undefined}
      />
    </div>
  )
}

function getDappName(name: string | undefined): string {
  return name && name.trim().length > 0 ? name : "Unknown dApp"
}

function getErrorMessage(error: unknown, fallback: string): string {
  return error instanceof Error && error.message.length > 0 ? error.message : fallback
}

function isStaleTonConnectRequest(error: unknown): boolean {
  return /session not found/i.test(getErrorMessage(error, ""))
}
