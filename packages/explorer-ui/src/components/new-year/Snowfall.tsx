import {useTheme} from "@acton/ui"
import {useLayoutEffect, useRef} from "react"

import {startSnow} from "./snow"
import styles from "./Snowfall.module.css"

export type SnowArea = "home" | "timeline" | "header" | "details"

/** Keep decorative snow in its own stacking context, below menus and search results. */
export function Snowfall({area}: {readonly area: SnowArea}) {
  const ref = useRef<HTMLCanvasElement>(null)
  const figures = useRef<HTMLDivElement>(null)
  const banks = useRef<HTMLDivElement>(null)
  const {theme} = useTheme()

  useLayoutEffect(() => {
    if (!ref.current) return
    return startSnow(ref.current, area, theme === "dark", {
      figures: figures.current,
      banks: banks.current,
    })
  }, [area, theme])

  return (
    <>
      <canvas ref={ref} inert className={`${styles.snow} ${styles[area]}`} />
      {area === "details" && <div ref={banks} inert className={styles.banks} data-snow-banks="" />}
      {area !== "header" && <div ref={figures} className={styles.figures} aria-hidden="true" />}
    </>
  )
}
