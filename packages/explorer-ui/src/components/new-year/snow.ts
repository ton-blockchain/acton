import type {SnowArea} from "./Snowfall"
import {createSnowmen} from "./snowmen"

interface Flake {
  x: number
  y: number
  vy: number
  size: number
  load?: number
}

const step = 3

/** A marked layout can wrap a table or search field. Only a continuous visible edge supports snow. */
function ledgeBounds(element: Element) {
  const rect = element.getBoundingClientRect()
  if (!rect.width || !rect.height) return

  let surface = element
  while (surface instanceof HTMLElement) {
    const style = getComputedStyle(surface)
    // Pill-shaped timeline tracks use a large radius that CSS reduces to half their height.
    const limit = Math.min(rect.width, rect.height) / 2
    const left = Math.min(limit, Number.parseFloat(style.borderTopLeftRadius))
    const right = Math.min(limit, Number.parseFloat(style.borderTopRightRadius))
    if (left || right || style.borderTopWidth !== "0px") {
      return {left: rect.left + left, top: rect.top, width: rect.width - left - right}
    }

    // Responsive tables hide one of their two layouts. Compare layout offsets so a card's
    // entrance animation cannot move its supporting edge during measurement.
    const child = Array.from(surface.children).find(
      el => el instanceof HTMLElement && el.offsetWidth,
    )
    if (!(child instanceof HTMLElement) || child.offsetWidth !== surface.offsetWidth) return
    const local = child.offsetParent === surface
    if (child.offsetTop !== (local ? 0 : surface.offsetTop)) return
    if (child.offsetLeft !== (local ? 0 : surface.offsetLeft)) return
    surface = child
  }
}

/** Each sample stores the snow depth in CSS pixels, independently of the screen density. */
function createDrift(element: Element, bounds: DOMRect, depth: number, previous?: Drift) {
  const rect = ledgeBounds(element)
  if (!rect || rect.width < 2 * step) return
  const count = Math.floor(rect.width / step)
  const x = rect.left - bounds.left + (rect.width - count * step) / 2
  const y = rect.top - bounds.top
  if (previous && previous.heights.length === count) {
    previous.x = x
    previous.y = y
    return previous
  }
  // Interpolate unevenly spaced ridges at three scales, from broad banks to loose powder.
  const profile = new Array<number>(count).fill(0)
  for (const [span, weight] of [
    [26, 0.64],
    [8, 0.36],
    [3, 0.1],
  ]) {
    let from = Math.random()
    let start = 0
    while (start < count) {
      const length = Math.ceil(span * (0.4 + Math.random()))
      const to = Math.random()
      for (let i = 0; i < length && start + i < count; i += 1) {
        const t = i / length
        profile[start + i] += weight * (from + (to - from) * t * t * (3 - 2 * t))
      }
      start += length
      from = to
    }
  }
  for (let i = 0; i < count; i += 1) {
    const taper = Math.min(1, i / 4, (count - i - 1) / 4)
    profile[i] = taper * depth * Math.max(0, (profile[i] - 0.12) * 1.24)
  }
  return {x, y, width: count * step, first: 0, profile, heights: [...profile]}
}

interface Drift {
  x: number
  y: number
  width: number
  first: number
  profile: number[]
  heights: number[]
  strip?: CanvasRenderingContext2D
  dirty?: boolean
}

/** Rebalance swept and fallen snow above the original surface. Only the excess spills over the edge. */
function deposit({heights, profile, first}: Drift, incoming: number) {
  let amount = incoming
  for (let i = first; i < heights.length; i++) {
    const extra = Math.max(0, heights[i] - profile[i])
    amount += extra
    heights[i] -= extra
  }

  // A constant slope makes both dimensions grow with the square root of the cross-section.
  const slope = 0.46
  const available = heights.length - first
  const retained = Math.min(amount, (slope * step * available ** 2) / 2)
  const span = Math.min(available, Math.ceil(Math.sqrt((2 * retained) / (slope * step))))
  const weights = Array.from({length: span}, (_, i) => {
    const t = i / span
    const crest = 0.55 + 0.45 * Math.min(1, i / 2)
    return crest * (1 - t * t) ** 2 * (0.9 + profile[first + i] * 0.04)
  })
  const total = weights.reduce((sum, value) => sum + value, 0)
  for (let i = 0; i < span; i++) {
    heights[first + i] += (retained * weights[i]) / total
  }
  return amount - retained
}

/** Mount one local simulation. Positions belong to the scrolling parent, so snow travels with its ledges. */
export function startSnow(
  canvas: HTMLCanvasElement,
  area: SnowArea,
  dark: boolean,
  {figures: layer, banks}: {figures: HTMLDivElement | null; banks: HTMLDivElement | null},
) {
  const root = canvas.parentElement
  const drawingContext = canvas.getContext("2d")
  if (!root || !drawingContext) return
  const context = drawingContext
  const parent = root
  const figures =
    layer && createSnowmen(layer, area === "details" ? location.pathname.split("/")[1] : area)

  const reduced = matchMedia("(prefers-reduced-motion: reduce)")
  const marker = area === "timeline" ? root.querySelector("[data-timeline-now]") : null
  const ledgeSelector =
    area === "timeline"
      ? "[data-timeline-segment]"
      : "[data-snow-ledge], [data-snow-row] > *, [data-snow-next] + *"
  const depth = {home: 11, header: 5, timeline: 6, details: 10}[area]
  const stripHeight = Math.ceil(depth * 1.5)
  const flakes: Flake[] = []
  let drifts: Drift[] = []
  let width = 0
  let height = 0
  let visible = false
  let frame = 0
  let lastTime = 0
  let lastSweep = Number.NEGATIVE_INFINITY
  let sweep: {drift: Drift; x: number} | undefined

  function flake(y: number): Flake {
    const size = 0.8 + Math.random() * 2.1
    return {x: Math.random() * width, y, size, vy: 10 + size * 10}
  }

  function stopRolling() {
    figures?.stop()
    sweep = undefined
  }

  function brush(event: PointerEvent) {
    if (drifts.length === 0) return
    if (!event.isPrimary || (event.buttons !== 0 && event.pointerType !== "touch")) {
      stopRolling()
      return
    }
    const rect = parent.getBoundingClientRect()
    const x = event.clientX - rect.left
    const y = event.clientY - rect.top
    const drift = drifts.find(row => {
      const i = Math.floor((x - row.x) / step)
      if (i < row.first || i >= row.heights.length) return false
      return y < row.y && y >= row.y - Math.max(depth, row.heights[i]) - 3
    })

    if (!drift) {
      stopRolling()
      return
    }

    if (sweep?.drift !== drift) {
      stopRolling()
      sweep = {drift, x}
      return
    }
    if (Math.abs(sweep.x - x) < 6) return
    const start = Math.floor((Math.min(sweep.x, x) - drift.x) / step) - 2
    const end = Math.ceil((Math.max(sweep.x, x) - drift.x) / step) + 2
    let amount = 0
    for (let i = Math.max(drift.first, start); i <= Math.min(end, drift.heights.length - 1); i++) {
      amount += drift.heights[i]
      drift.heights[i] = 0
    }
    if (figures) {
      figures.roll(x, drifts.indexOf(drift), amount * step)
    } else {
      const direction = x > sweep.x ? 1 : -1
      for (let i = 1; i < 12; i++) {
        const index = direction > 0 ? end + i : start - i
        if (index < 0 || index >= drift.heights.length) break
        const moved = Math.min(amount, Math.max(0, depth - drift.heights[index]))
        drift.heights[index] += moved
        amount -= moved
      }
    }
    sweep.x = x
    drift.dirty = true
    lastSweep = performance.now()
    if (reduced.matches) draw(0, 0)
    schedule()
  }

  // Include the small gap between two rounded ends when choosing the next supporting phase.
  function supportBelow(x: number, y: number) {
    return drifts.find(row => row.y > y && row.x <= x + 24 && row.x + row.width > x + 5 + step)
  }

  function settle(drift: Drift, amount: number, now: number) {
    const spill = deposit(drift, amount)
    if (spill <= 0) return

    const below = supportBelow(now, drift.y)
    if (!below || reduced.matches) {
      const next = below ?? drifts.find(row => row.y === drift.y && row.x > drift.x)
      if (next) settle(next, spill, now)
      return
    }

    const pieces = Math.ceil(spill / 5)
    const load = spill / pieces
    for (let i = 0; i < pieces; i++) {
      flakes.push({
        x: drift.x + drift.width - Math.random() * 9,
        y: drift.y,
        size: Math.sqrt((load * step) / Math.PI),
        vy: 15 + Math.random() * 70,
        load,
      })
    }
  }

  function plough(x: number) {
    for (const drift of drifts) {
      const previous = drift.first
      drift.first = Math.max(0, Math.min(drift.heights.length, Math.ceil((x + 5 - drift.x) / step)))
      if (drift.first <= previous || (previous === 0 && drift.first === drift.heights.length))
        continue

      let displaced = 0
      for (let i = previous; i < drift.first; i++) {
        displaced += drift.heights[i]
        drift.heights[i] = 0
      }
      if (displaced) settle(drift, displaced, x)
    }
  }

  function drawDrift(drift: Drift, dt: number) {
    const {strip, first, heights, profile} = drift
    if (first >= heights.length || (strip && !drift.dirty)) return
    const surface = strip ?? context
    const x = strip ? 0 : drift.x
    const y = strip ? stripHeight : drift.y
    if (strip) strip.clearRect(0, 0, drift.width, stripHeight)
    drift.dirty = false

    let peak = 0
    surface.beginPath()
    surface.moveTo(x + first * step, y)
    for (let i = first; i < heights.length; i++) {
      const refill = profile[i] - heights[i]
      if (!marker || refill > 0) heights[i] += refill * dt * 0.16
      if (Math.abs(refill) > 0.02) drift.dirty = true
      peak = Math.max(peak, heights[i])
      surface.quadraticCurveTo(
        x + step * i,
        y - heights[i],
        x + step * (i + 0.5),
        y - (heights[i] + (heights[i + 1] ?? 0)) / 2,
      )
    }
    surface.lineTo(x + drift.width, y)
    surface.closePath()
    const gradient = surface.createLinearGradient(0, y - Math.max(4, peak * 0.8), 0, y)
    gradient.addColorStop(0, "#ffffff")
    gradient.addColorStop(0.58, "#eff7ff")
    gradient.addColorStop(1, dark ? "#a5c9ec" : "#d2e7ff")
    surface.fillStyle = gradient
    surface.fill()
    surface.strokeStyle = dark ? "#e3f1ff" : "#a1c5ef"
    surface.lineWidth = 0.7
    surface.stroke()
  }

  function draw(time: number, dt: number) {
    context.clearRect(0, 0, width, height)
    const now = marker
      ? marker.getBoundingClientRect().left - canvas.getBoundingClientRect().left
      : 0
    if (marker) plough(now)
    for (const drift of drifts) drawDrift(drift, dt)

    // Only falling particles need the conversion from page coordinates to the viewport.
    const offset = banks && drifts.length > 0 ? parent.getBoundingClientRect().top : 0
    for (let index = flakes.length - 1; index >= 0; index--) {
      const particle = flakes[index]
      const {load, size} = particle
      if (load !== undefined) {
        const below = supportBelow(now, particle.y)
        particle.vy += 580 * dt
        particle.y += particle.vy * dt
        particle.x = Math.max(particle.x, now + 5 + size * 2)
        const surface = below
          ? below.y - (below.heights[Math.floor((particle.x - below.x) / step)] ?? 0)
          : height
        if (!below || reduced.matches || particle.y + size >= surface) {
          if (below) settle(below, load, now)
          flakes.splice(index, 1)
          continue
        }
      } else {
        const oldY = particle.y
        particle.x += Math.sin(time / 1100 + index) * 9 * dt
        particle.y += particle.vy * dt
        let landed = false
        for (const drift of drifts) {
          const i = Math.round((particle.x - drift.x) / step)
          if (i < 0 || i >= drift.heights.length) continue
          const surface = drift.y + offset - drift.heights[i]
          if (oldY <= surface && particle.y >= surface) {
            drift.heights[i] = Math.min(depth, drift.heights[i] + size * 0.6)
            drift.dirty = true
            landed = true
            break
          }
        }
        if (landed || particle.y > height || particle.x < -5 || particle.x > width + 5) {
          flakes[index] = flake(landed && area === "details" ? Math.random() * height : -5)
          continue
        }
      }

      context.fillStyle = dark ? "#f3fbff" : "#79b2e9"
      context.globalAlpha = load !== undefined ? 0.9 : 0.17 + size * 0.14
      context.beginPath()
      context.arc(particle.x, particle.y, size, 0, 2 * Math.PI)
      context.fill()
    }
    context.globalAlpha = 1
  }

  function tick(time: number) {
    frame = 0
    const elapsed = time - lastTime
    if (elapsed >= 1000 / 32) {
      draw(time, Math.min(0.05, elapsed / 1000))
      lastTime = time
    }
    schedule()
  }

  function schedule() {
    if (area === "header" && performance.now() - lastSweep > 16_000) return
    if (visible && !reduced.matches && !frame) frame = requestAnimationFrame(tick)
  }

  // The browser scrolls these thin canvases with the cards even between animation frames.
  // Allocating just the visible strip above each ledge keeps long pages inexpensive.
  function positionBanks(host: HTMLDivElement, scale: number) {
    for (const [index, drift] of drifts.entries()) {
      const strip =
        (host.children[index] as HTMLCanvasElement | undefined) ?? document.createElement("canvas")
      if (!strip.parentElement) host.append(strip)
      strip.style.left = `${drift.x}px`
      strip.style.top = `${drift.y - stripHeight}px`
      strip.style.width = `${drift.width}px`
      strip.style.height = `${stripHeight}px`
      const pixelWidth = Math.round(drift.width * scale)
      const pixelHeight = Math.round(stripHeight * scale)
      if (drift.strip && strip.width === pixelWidth && strip.height === pixelHeight) continue
      strip.width = pixelWidth
      strip.height = pixelHeight
      drift.strip = strip.getContext("2d") ?? undefined
      drift.strip?.setTransform(strip.width / drift.width, 0, 0, strip.height / stripHeight, 0, 0)
      drift.dirty = true
    }
    while (host.childElementCount > drifts.length) host.lastElementChild?.remove()
  }

  function measure() {
    const bounds = canvas.getBoundingClientRect()
    width = bounds.width
    height = bounds.height
    const scale = Math.min(2, globalThis.devicePixelRatio)
    if (canvas.width !== Math.round(width * scale)) canvas.width = Math.round(width * scale)
    if (canvas.height !== Math.round(height * scale)) canvas.height = Math.round(height * scale)
    context.setTransform(scale, 0, 0, scale, 0, 0)
    const origin = parent.getBoundingClientRect()
    const next: Drift[] = []
    for (const element of parent.querySelectorAll(ledgeSelector)) {
      const drift = createDrift(element, origin, depth, drifts[next.length])
      if (drift) next.push(drift)
    }
    drifts = next
    if (banks) positionBanks(banks, scale)
    figures?.align(drifts)
    if (area !== "header" && !marker) {
      const count = Math.min(160, Math.ceil((width * height) / 8000))
      if (flakes.length > count) flakes.length = count
      while (flakes.length < count) flakes.push(flake(Math.random() * height))
    }
    draw(0, 0)
    schedule()
  }

  const resize = new ResizeObserver(measure)
  const observe = () => {
    resize.disconnect()
    resize.observe(canvas)
    resize.observe(parent)
    for (const ledge of parent.querySelectorAll(
      ledgeSelector + ", [data-snow-row], [data-snow-next]",
    )) {
      resize.observe(ledge)
    }
    measure()
  }
  // Follow panels replaced after loading, ignoring changes to their text and table rows.
  const markers = marker ? ledgeSelector : "[data-snow-row], [data-snow-ledge], [data-snow-next]"
  const replacements = new MutationObserver(records => {
    for (const {target, addedNodes, removedNodes} of records) {
      if (target instanceof Element && target.matches("[data-snow-row]")) {
        observe()
        return
      }
      for (const node of [...addedNodes, ...removedNodes]) {
        if (node instanceof HTMLElement && (node.matches(markers) || node.querySelector(markers))) {
          observe()
          return
        }
      }
    }
  })
  if (area === "details" || marker) replacements.observe(parent, {childList: true, subtree: true})
  observe()
  const visibility = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    schedule()
  })
  visibility.observe(canvas)
  reduced.addEventListener("change", measure)
  root.addEventListener("pointermove", brush, {passive: true})
  root.addEventListener("pointerleave", stopRolling)
  root.addEventListener("pointerdown", stopRolling)

  return () => {
    cancelAnimationFrame(frame)
    visibility.disconnect()
    replacements.disconnect()
    resize.disconnect()
    banks?.replaceChildren()
    reduced.removeEventListener("change", measure)
    root.removeEventListener("pointermove", brush)
    root.removeEventListener("pointerleave", stopRolling)
    root.removeEventListener("pointerdown", stopRolling)
    figures?.dispose()
  }
}
