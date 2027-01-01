import {useEffect, useRef, useState} from "react"
import {useTheme} from "@acton/ui"

import scene from "../../assets/new-year.webp"
import {launchFireworks} from "./fireworks"
import styles from "./NewYear.module.css"

const disabled = import.meta.env.VITE_EXPLORER_NEW_YEAR === "off"

function isInSeason() {
  const now = new Date()
  return (
    (now.getMonth() === 11 && now.getDate() >= 15) || (now.getMonth() === 0 && now.getDate() <= 7)
  )
}

/** Follow the visitor's local calendar, including tabs left open over midnight. */
export function useNewYear() {
  const [inSeason, setInSeason] = useState(() => !disabled && isInSeason())

  useEffect(() => {
    if (disabled) return

    let timer: ReturnType<typeof setTimeout>
    const refresh = () => {
      setInSeason(isInSeason())
      const midnight = new Date()
      midnight.setHours(24, 0, 0, 0)
      globalThis.clearTimeout(timer)
      timer = globalThis.setTimeout(refresh, midnight.getTime() - Date.now())
    }
    refresh()
    document.addEventListener("visibilitychange", refresh)
    return () => {
      globalThis.clearTimeout(timer)
      document.removeEventListener("visibilitychange", refresh)
    }
  }, [])

  return inSeason
}

/** The illustration doubles as a keyboard and touch trigger for a short, silent celebration. */
export function NewYearScene() {
  const {theme} = useTheme()
  const canvas = useRef<HTMLCanvasElement>(null)
  const stop = useRef<(() => void) | undefined>(undefined)
  useEffect(() => () => stop.current?.(), [])
  return (
    <button
      type="button"
      className={styles.scene}
      aria-label="Launch New Year fireworks"
      onClick={event => {
        if (!canvas.current) return
        stop.current?.()
        stop.current = launchFireworks(
          canvas.current,
          event.currentTarget.getBoundingClientRect(),
          theme === "dark",
        )
      }}
    >
      <img src={scene} width={1080} height={386} alt="" draggable={false} />
      <span className={styles.glint} />
      <span className={styles.star} />
      <canvas width={0} height={0} ref={canvas} className={styles.fireworks} inert />
    </button>
  )
}
