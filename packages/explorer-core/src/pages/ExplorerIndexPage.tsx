import {Binary, Droplets, Play} from "lucide-react"
import {Link} from "react-router"
import type {FC, ReactNode} from "react"

import type {TonClient} from "../api/client"
import {ExplorerSearch} from "../components/ExplorerSearch"
import {useExplorerRoutePaths} from "../hooks/useExplorerRoutePaths"

import styles from "./ExplorerIndexPage.module.css"

interface ExplorerIndexPageProps {
  readonly backdrop?: ReactNode
  readonly client: TonClient
  readonly faucetPath?: string
  readonly fillAvailableHeight?: boolean
  readonly illustration?: ReactNode
}

export const ExplorerIndexPage: FC<ExplorerIndexPageProps> = ({
  backdrop,
  client,
  faucetPath,
  fillAvailableHeight = false,
  illustration,
}) => {
  const routes = useExplorerRoutePaths()
  const pageClassName = fillAvailableHeight
    ? `${styles.inputPage} ${styles.inputPageFillAvailableHeight}`
    : styles.inputPage

  return (
    <div className={pageClassName}>
      {backdrop}
      <div className={styles.centeredInputContainer} data-illustrated={Boolean(illustration)}>
        <header className={styles.logoSection}>
          {illustration}
          <h1 className={styles.logoTitle}>
            <span>Explore</span>
            <span className={styles.logoTitleAccent}>any address</span>
          </h1>
        </header>

        <div className={styles.searchArea} data-snow-ledge="">
          <ExplorerSearch autoFocus client={client} />
        </div>

        <nav
          className={
            faucetPath ? `${styles.toolCards} ${styles.toolCardsWithFaucet}` : styles.toolCards
          }
          aria-label="Developer tools"
        >
          <Link className={styles.toolCard} to={routes.emulatePath} data-snow-ledge="">
            <span className={`${styles.toolCardIcon} ${styles.emulateIcon}`}>
              <Play aria-hidden="true" />
            </span>
            <span className={styles.toolCardBadge}>Emulator</span>
            <span className={styles.toolCardTitle}>Emulate</span>
            <span className={styles.toolCardDescription}>
              Build and emulate TON messages, inspect the resulting transaction tree, and trace
              execution.
            </span>
          </Link>

          <Link className={styles.toolCard} to={routes.cellPath} data-snow-ledge="">
            <span className={`${styles.toolCardIcon} ${styles.cellInspectorIcon}`}>
              <Binary aria-hidden="true" />
            </span>
            <span className={styles.toolCardBadge}>Inspect</span>
            <span className={styles.toolCardTitle}>Cell inspector</span>
            <span className={styles.toolCardDescription}>
              Decode Cell and BoC data, inspect bits and references, and parse values with ABI or
              custom TL-B schemas.
            </span>
          </Link>

          {faucetPath && (
            <Link className={styles.toolCard} to={faucetPath} data-snow-ledge="">
              <span className={`${styles.toolCardIcon} ${styles.faucetIcon}`}>
                <Droplets aria-hidden="true" />
              </span>
              <span className={styles.toolCardBadge}>Testnet</span>
              <span className={styles.toolCardTitle}>Testnet faucet</span>
              <span className={styles.toolCardDescription}>
                Request Testnet GRAM for development, testing, contract deployment, and experiments
                on TON.
              </span>
            </Link>
          )}
        </nav>
      </div>

      <footer className={styles.footer}>
        <span className={styles.footerCredit}>
          <span className={styles.footerBrand}>actonscan</span>
          <span className={styles.footerBy}>by</span>
          <a
            className={styles.footerCreditLink}
            href="https://t.me/toncore"
            target="_blank"
            rel="noreferrer"
          >
            TON Core
          </a>
        </span>
        <a href="https://ton-blockchain.github.io/acton/docs/welcome">Documentation</a>
        <a href="https://github.com/ton-blockchain/acton">GitHub</a>
      </footer>
    </div>
  )
}
