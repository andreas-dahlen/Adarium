/*
Where an element landed, in the coordinates of the surface something is drawn
in. Both drawings over the tree, the filesystem wires and the dependency
layer, are absolutely positioned SVGs without a `viewBox`, so one user unit
is one CSS pixel from the SVG's top-left corner: a box measured relative to
that corner is drawn exactly where it was measured.

DOMRects, not offsetLeft/Top: offsets are rounded to whole pixels, which
misplaces lines by a pixel or more, and measured slower.
*/

/** A rectangle in a drawing surface's coordinates: CSS pixels, y pointing
down. Not rounded; whoever routes from it rounds for itself. */
export interface Box {
  left: number
  right: number
  top: number
  bottom: number
}

/**
The element's border box relative to `origin`, the rectangle of the surface
the result is drawn in. Measure the origin once per pass and pass it to
every call, so that all of a drawing's boxes share it.
*/
export function measureBox(element: Element, origin: DOMRectReadOnly): Box {
  const rect = element.getBoundingClientRect()
  return {
    left: rect.left - origin.left,
    right: rect.right - origin.left,
    top: rect.top - origin.top,
    bottom: rect.bottom - origin.top,
  }
}
