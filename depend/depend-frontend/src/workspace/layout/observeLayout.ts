import { createEffect, onSettled } from 'solid-js'

/*
When to draw something positioned from the tree's layout: the filesystem
connectors and the dependency layer each call this with their own `draw`.

The element's size changes whenever the layout can have changed: the page
resizes, a group wraps differently, nodes are added or removed. A
ResizeObserver catches those, and its callback runs after layout and before
paint, so measuring there costs no extra layout and the drawing never lags a
frame. A change to `inputs` that leaves the size alone (a renamed file, say)
is caught by an effect, which waits a frame so Solid has updated the DOM.
Once the element is in the page, one draw is scheduled explicitly, so a
drawing that mounts later (a layer being shown again) doesn't depend on the
observer's first report.

What `draw` writes must not change the element's size (an absolutely
positioned SVG doesn't), or drawing would trigger the observer again.

Call it while a component is being created; it returns the element's ref.
*/
export function observeLayout<T extends Element>(
  inputs: () => unknown,
  draw: (element: T) => void,
): (element: T) => void {
  let element: T | undefined
  let frame = 0

  const drawNow = () => {
    cancelAnimationFrame(frame)
    frame = 0
    if (element) draw(element)
  }
  const schedule = () => {
    if (!frame) frame = requestAnimationFrame(drawNow)
  }

  createEffect(inputs, () => schedule(), { defer: true })

  onSettled(() => {
    if (!element) return
    const observer = new ResizeObserver(drawNow)
    observer.observe(element)
    schedule()
    return () => {
      observer.disconnect()
      cancelAnimationFrame(frame)
      frame = 0
    }
  })

  return target => {
    element = target
  }
}
