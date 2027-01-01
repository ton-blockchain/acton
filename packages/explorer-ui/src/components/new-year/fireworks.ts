/** Launch from the crystal. Evaluate each spark by age so its arc and trail are independent of frame rate. */
export function launchFireworks(canvas: HTMLCanvasElement, source: DOMRect, dark: boolean) {
  const ctx = canvas.getContext("2d")
  if (!ctx) return

  const scale = Math.min(2, globalThis.devicePixelRatio)
  const width = canvas.clientWidth
  const height = canvas.clientHeight
  canvas.width = Math.round(width * scale)
  canvas.height = Math.round(height * scale)
  ctx.scale(scale, scale)
  ctx.lineCap = "round"
  ctx.globalCompositeOperation = dark ? "lighter" : "source-over"

  const x = source.left + source.width * 0.49
  const y = source.top + source.height * 0.61
  const range = Math.min(width * 0.32, source.width * 0.8)
  const radius = Math.min(range * 0.45, y * 0.32)
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches
  const gold = dark ? "#ffdf7b" : "#ea9212"
  const bursts = [
    {offset: -0.92, rise: 0.54, color: "#ff3e64"},
    {offset: 0.96, rise: 0.63, color: "#208cff"},
    {offset: -0.45, rise: 0.87, color: "#ff9825"},
    {offset: 0.44, rise: 0.86, color: "#ac63ff"},
  ].map(({offset, rise, color}, index) => ({
    dx: offset * range,
    dy: -Math.min(y - 90 - radius, source.height * 1.1) * rise,
    color,
    delay: index * 0.24,
    sparks: Array.from({length: 68}, (_, i) => {
      const angle = (Math.PI * 2 * (i + Math.random())) / 68
      const speed = radius * (0.12 + Math.random() * 0.95)
      return {
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        life: 0.72 + Math.random() * 0.83,
        tint: i % 4 === 0 ? gold : color,
      }
    }),
  }))

  const start = performance.now()
  let frame = 0
  const paint = (time: number) => {
    const elapsed = (time - start) / 1000
    ctx.clearRect(0, 0, width, height)
    for (const {dx, dy, delay, color, sparks} of bursts) {
      const age = reduced ? 0.46 : elapsed - delay - 0.56
      if (age < -0.56) continue

      ctx.save()
      ctx.translate(x, y)
      if (age < 0) {
        const progress = 1 + age / 0.56
        ctx.strokeStyle = color
        for (let i = 0; i < 20; i += 1) {
          const t = Math.max(0, progress - i * 0.013)
          ctx.globalAlpha = (1 - i / 20) ** 2
          ctx.lineWidth = 4 - i * 0.17
          ctx.beginPath()
          ctx.moveTo(dx * t, dy * t * (2 - t))
          ctx.lineTo(dx * t + 1, dy * t * (2 - t))
          ctx.stroke()
        }
      } else {
        ctx.translate(dx, dy)
        const spread = 1 - Math.exp(-3 * age)
        const tail = Math.max(0, age - 0.16)
        const trail = 1 - Math.exp(-3 * tail)
        for (const {vx, vy, life, tint} of sparks) {
          if (age > life) continue
          const fade = 1 - age / life
          const px = vx * spread
          const py = vy * spread + 44 * age * age
          ctx.strokeStyle = tint
          ctx.globalAlpha = Math.min(1, fade * 1.8) * (reduced ? Math.max(0, 1 - elapsed) : 1)
          ctx.lineWidth = 0.5 + 1.3 * fade
          ctx.beginPath()
          ctx.moveTo(vx * trail, vy * trail + 44 * tail * tail)
          ctx.lineTo(px, py)
          ctx.stroke()
          ctx.fillStyle = dark ? "#fff7c8" : tint
          ctx.fillRect(px - fade, py - fade, 3.2 * fade, 3.2 * fade)
        }
      }
      ctx.restore()
    }
    if (elapsed < (reduced ? 1 : 2.9)) frame = requestAnimationFrame(paint)
    else canvas.width = 0
  }
  frame = requestAnimationFrame(paint)
  return () => cancelAnimationFrame(frame)
}
