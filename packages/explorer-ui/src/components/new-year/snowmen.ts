import styles from "./Snowfall.module.css"

/** Fractional positions keep each figure on its own ledge across screen sizes. */
interface Placement {
  row: number
  fraction: number
  freeY?: number
  sizes: number[]
}

interface Figure extends Placement {
  readonly element: HTMLSpanElement
  x: number
  y: number
}

interface Ledge {
  x: number
  y: number
  width: number
}

function loadSnowmen(key: string): Placement[] {
  try {
    const entries: Placement[] = JSON.parse(localStorage.getItem(key) ?? "[]")
    return entries.filter(
      item =>
        Number.isInteger(item.row) &&
        Number.isFinite(item.fraction) &&
        (item.freeY === undefined || Number.isFinite(item.freeY)) &&
        Array.isArray(item.sizes) &&
        item.sizes.length === 3 &&
        item.sizes.every(size => Number.isFinite(size) && size > 0),
    )
  } catch {
    return []
  }
}

/** Loose snow rolls along the ledge. Lifting or moving away leaves the figure in place. */
export function createSnowmen(layer: HTMLDivElement, page: string) {
  const key = `actonscan.snowmen.${page}`
  // The election chart scrolls horizontally and clips its contents. A completed figure can leave it.
  const main = page === "timeline" ? layer.closest("main") : null
  const stage = main ? (layer.cloneNode(false) as HTMLDivElement) : layer
  main?.append(stage)
  const figures: Figure[] = []
  let ledges: Ledge[] = []
  let rolling: Figure | undefined
  let drag: {figure: Figure; dx: number; dy: number; id: number} | undefined

  function save() {
    const completed = figures.filter(item => item.sizes.length === 3)
    try {
      localStorage.setItem(
        key,
        JSON.stringify(
          completed.map(({row, fraction, freeY, sizes}) => ({row, fraction, freeY, sizes})),
        ),
      )
    } catch {
      // Dragging and stacking work in memory when storage is unavailable.
    }
  }

  function place(figure: Figure) {
    figure.element.style.left = `${figure.x}px`
    figure.element.style.top = `${figure.y}px`
  }

  function shape({element, sizes}: Figure) {
    element.dataset.balls = String(sizes.length)
    sizes.forEach((size, index) => {
      const ball =
        (element.children[index] as HTMLElement | undefined) ?? document.createElement("span")
      ball.style.width = `${size}px`
      ball.style.height = `${size}px`
      if (index) ball.style.marginBottom = `${-size * 0.16}px`
      if (!ball.parentElement) element.append(ball)
    })
  }

  function make(placement: Placement) {
    const element = document.createElement("span")
    element.className = styles.ball
    const figure = {...placement, element, x: 0, y: 0}
    layer.append(element)
    figures.push(figure)
    shape(figure)
    return figure
  }

  function anchor(figure: Figure) {
    if (figure.freeY !== undefined) {
      if (figure.element.parentElement !== stage) stage.append(figure.element)
      figure.x = figure.fraction * stage.clientWidth
      figure.y = Math.min(figure.freeY, stage.clientHeight)
      place(figure)
      return
    }
    if (figure.element.parentElement !== layer) layer.append(figure.element)
    const ledge = ledges[figure.row] ?? ledges.at(-1)
    figure.element.hidden = !ledge
    if (!ledge) return
    figure.x = ledge.x + ledge.width * figure.fraction
    figure.y = ledge.y
    place(figure)
  }

  for (const placement of loadSnowmen(key)) make(placement)

  function roll(x: number, row: number, amount: number) {
    if (drag) return
    if (!rolling) {
      if (amount < 1) return
      rolling =
        figures.find(
          item =>
            item.row === row &&
            item.sizes.length === 1 &&
            Math.abs(x - item.x) < item.sizes[0] / 2 + 5,
        ) ?? make({row, fraction: 0, sizes: [0]})
    }
    // Add the swept cross-section to the ball's area. Longer runs keep growing the ball.
    rolling.sizes[0] = Math.sqrt(rolling.sizes[0] ** 2 + (4 * amount) / Math.PI)
    rolling.fraction = (x - ledges[row].x) / ledges[row].width
    shape(rolling)
    anchor(rolling)
  }

  function grab(event: PointerEvent) {
    const figure = figures.find(item => item.element === event.target)
    if (!figure || event.button !== 0 || drag) return
    const box = figure.element.getBoundingClientRect()
    const surface = figure.sizes.length === 3 ? stage : layer
    if (figure.element.parentElement !== surface) {
      const rect = surface.getBoundingClientRect()
      figure.x = box.left + box.width / 2 - rect.left
      figure.y = box.bottom - rect.top
      surface.append(figure.element)
      place(figure)
    }
    drag = {
      figure,
      id: event.pointerId,
      dx: box.left + box.width / 2 - event.clientX,
      dy: box.bottom - event.clientY,
    }
    rolling = undefined
    figure.element.setPointerCapture(event.pointerId)
    figure.element.dataset.dragging = "true"
    event.preventDefault()
  }

  function move(event: PointerEvent) {
    if (!drag || drag.id !== event.pointerId) return
    const {figure} = drag
    const rect = (figure.sizes.length === 3 ? stage : layer).getBoundingClientRect()
    figure.x = Math.max(15, Math.min(rect.width - 15, event.clientX - rect.left + drag.dx))
    figure.y = Math.max(34, Math.min(rect.height, event.clientY - rect.top + drag.dy))
    place(figure)
  }

  function remove(figure: Figure) {
    figures.splice(figures.indexOf(figure), 1)
    figure.element.remove()
  }

  function removeSnowman(event: MouseEvent) {
    const figure = figures.find(item => item.element === event.target)
    if (figure?.sizes.length !== 3) return
    remove(figure)
    save()
  }

  function release(event: PointerEvent) {
    if (!drag || drag.id !== event.pointerId) return
    const {figure} = drag
    drag = undefined
    delete figure.element.dataset.dragging

    const base = figures.find(
      item =>
        item !== figure &&
        item.sizes.length + figure.sizes.length <= 3 &&
        Math.abs(item.x - figure.x) < Math.max(16, item.element.offsetWidth / 2) &&
        item.y - figure.y >= -4 &&
        item.y - figure.y < item.element.offsetHeight + 18,
    )
    if (base && event.type === "pointerup") {
      base.sizes.push(...figure.sizes)
      shape(base)
      remove(figure)
      if (base.sizes.length === 3) save()
      return
    }

    // A finished snowman can live anywhere. Loose balls need a ledge to stand on.
    if (event.type === "pointerup" && figure.sizes.length === 3) {
      figure.freeY = figure.y
      figure.fraction = figure.x / stage.clientWidth
      save()
      return
    }

    if (event.type === "pointerup") {
      let distance = Number.POSITIVE_INFINITY
      ledges.forEach(({x, y, width}, index) => {
        const fraction = Math.max(0, Math.min(1, (figure.x - x) / width))
        const gap = Math.hypot(figure.y - y, figure.x - x - fraction * width)
        if (gap < distance) {
          distance = gap
          figure.row = index
          figure.fraction = fraction
        }
      })
    }
    anchor(figure)
  }

  const target = main ?? layer
  target.addEventListener("pointerdown", grab)
  target.addEventListener("pointermove", move)
  target.addEventListener("pointerup", release)
  target.addEventListener("pointercancel", release)
  target.addEventListener("dblclick", removeSnowman)

  return {
    roll,
    align(rows: Ledge[]) {
      ledges = rows
      for (const figure of figures) {
        if (figure !== drag?.figure) anchor(figure)
      }
    },
    stop() {
      rolling = undefined
    },
    dispose() {
      target.removeEventListener("pointerdown", grab)
      target.removeEventListener("pointermove", move)
      target.removeEventListener("pointerup", release)
      target.removeEventListener("pointercancel", release)
      target.removeEventListener("dblclick", removeSnowman)
      if (stage !== layer) stage.remove()
      layer.replaceChildren()
    },
  }
}
