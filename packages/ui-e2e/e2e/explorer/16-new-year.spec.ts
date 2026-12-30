import process from "node:process"
import {expect, type Locator, test} from "@playwright/test"

test.skip(
  process.env.VITE_EXPLORER_NEW_YEAR === "off" || process.env.CHECK_UI_SNAPSHOTS === "1",
  "Seasonal decorations disabled",
)
test.use({reducedMotion: "reduce"})

async function bounds(locator: Locator) {
  await expect(locator).toBeVisible()
  const box = await locator.boundingBox()
  if (!box) {
    throw new Error("Expected a visible snow surface")
  }
  return box
}

test("rolls separate snowballs and remembers a manually stacked snowman off the ledge", async ({
  page,
}) => {
  await page.clock.setFixedTime(new Date("2026-12-30T12:00:00Z"))
  await page.goto("/")
  await expect(page.getByRole("combobox", {name: "Explorer search"}).last()).toBeFocused()
  await page.evaluate(() => document.fonts.ready)
  const {x, y} = await bounds(page.locator("main [data-snow-ledge]").first())

  for (const [start, end] of [
    [190, 40],
    [240, 315],
    [420, 475],
  ]) {
    await page.mouse.move(x + start, y - 6)
    await page.mouse.move(x + end, y - 6, {steps: 20})
    await page.mouse.move(x + end, y - 45)
  }
  await expect(page.locator('[data-balls="1"]')).toHaveCount(3)

  const figures = page.locator("[data-balls]")
  for (const count of [2, 3]) {
    const base = await bounds(figures.first())
    const next = await bounds(figures.nth(1))
    await page.mouse.move(next.x + next.width / 2, next.y + next.height / 2)
    await page.mouse.down()
    await page.mouse.move(base.x + base.width / 2, base.y - next.height / 2, {steps: 12})
    await page.mouse.up()
    await expect(figures.first()).toHaveAttribute("data-balls", String(count))
  }

  await expect(figures).toHaveCount(1)
  await figures.hover()
  await page.mouse.down()
  await page.mouse.move(1180, 280, {steps: 12})
  await page.mouse.up()
  const placed = await bounds(figures)
  expect(placed.x + placed.width / 2).toBeCloseTo(1180, 0)
  expect(placed.y + placed.height / 2).toBeCloseTo(280, 0)

  await page.reload()
  await expect(figures).toHaveAttribute("data-balls", "3")
  expect(await bounds(figures)).toEqual(placed)

  await figures.dblclick()
  await expect(figures).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole("button", {name: "Launch New Year fireworks"})).toBeVisible()
  await expect(figures).toHaveCount(0)
})

test("snow stays on each panel between scroll events and the next animation frame", async ({
  page,
}) => {
  await page.clock.setFixedTime(new Date("2026-12-30T12:00:00Z"))
  await page.setViewportSize({width: 1136, height: 340})
  await page.goto("/address-converter")
  const banks = page.locator("main [data-snow-banks] canvas")
  await expect(banks).toHaveCount(2)

  // Read geometry synchronously so a scroll listener cannot correct a lagging layer first.
  const positions = await banks.evaluateAll(strips => {
    const panels = document.querySelectorAll("main [data-snow-row] > *")
    return [0, 76, 20, 0].map(top => {
      window.scrollTo({top, behavior: "instant"})
      const gaps = strips.map(
        (strip, index) =>
          strip.getBoundingClientRect().bottom - panels[index].getBoundingClientRect().top,
      )
      return [window.scrollY, ...gaps]
    })
  })

  expect(positions).toEqual([
    [0, 0, 0],
    [76, 0, 0],
    [20, 0, 0],
    [0, 0, 0],
  ])
})

test("removes decorations after January 7 without interrupting search", async ({page}) => {
  await page.clock.install({time: new Date("2027-01-07T23:58:00Z")})
  await page.clock.pauseAt(new Date("2027-01-07T23:59:59Z"))
  await page.goto("/")
  const scene = page.getByRole("button", {name: "Launch New Year fireworks"})
  const search = page.getByRole("combobox", {name: "Explorer search"}).last()
  await expect(scene).toBeVisible()
  await expect(search).toBeFocused()

  await page.clock.fastForward(1500)
  await expect(scene).toHaveCount(0)
  await expect(page.locator("main canvas")).toHaveCount(0)
  await expect(search).toBeFocused()
})
