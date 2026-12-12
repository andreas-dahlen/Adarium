import type { DependencyConnector } from './dependencyConnectors.ts'
import type { Box } from '@workspace/layout/measureBox.ts'

/*
Dependency connector geometry. Pure: it takes boxes already measured, in the
layer's coordinates (`measureBox`), and returns SVG path data. It shares only
the `Box` type with the filesystem connector routing in filesystem/routeConnectors.ts.

A connector is a quadratic curve between the two boxes. It bows to the left
of its direction of travel, so A → B and B → A bow to opposite sides and
stay apart. Each end leaves its box along the line from the box's centre to
the curve's control point. That is the curve's own direction there, so the
curve never cuts across a corner of its box and the arrowhead points at the
target's centre.

              control
         .--'''   '''--.
  [source]             ▸[target]       A → B: bows to its left

  [source]◂            [target]        B → A: bows the other way
         '--...   ...--'

A self-import is a small loop over the box's top-right corner.

There is no obstacle avoidance: curves may cross boxes and each other.
*/

interface Point {
  x: number
  y: number
}

export interface ConnectorGeometry {
  /** SVG path data, from the source's border to the target's. */
  d: string
  /** Where a count label sits: on the curve, halfway along. */
  label: Point
}

/** How far the curve's middle strays from the straight line, as a share of
the distance between the boxes' centres, and at most (px). */
const BOW_RATIO = 0.15
const MAX_BOW = 40

/** The self-loop's reach beyond the corner (px), and how far in from the
corner its ends sit. */
const LOOP_REACH = 26
const LOOP_INSET = 14

/**
Each connector's geometry, by key. A connector whose source or target has no
box (it isn't rendered) is left out.
*/
export function routeDependencies(
  connectors: readonly DependencyConnector[],
  boxes: ReadonlyMap<string, Box>,
): Map<string, ConnectorGeometry> {
  const routed = new Map<string, ConnectorGeometry>()
  for (const connector of connectors) {
    const source = boxes.get(connector.sourceId)
    const target = boxes.get(connector.targetId)
    if (!source || !target) continue
    const geometry = connector.sourceId === connector.targetId
      ? selfLoop(source)
      : curveBetween(source, target)
    if (geometry) routed.set(connector.key, geometry)
  }
  return routed
}

function curveBetween(source: Box, target: Box): ConnectorGeometry | undefined {
  const from = centre(source)
  const to = centre(target)
  const dx = to.x - from.x
  const dy = to.y - from.y
  const length = Math.hypot(dx, dy)
  // Distinct boxes never share a centre; guard against a degenerate layout.
  if (length < 1) return undefined

  // A quadratic curve's middle lies halfway to its control point, so the
  // control point sits twice the bow out. With y pointing down, (dy, -dx)
  // is to the left of the direction of travel.
  const offset = 2 * Math.min(length * BOW_RATIO, MAX_BOW)
  const control = {
    x: (from.x + to.x) / 2 + (dy / length) * offset,
    y: (from.y + to.y) / 2 - (dx / length) * offset,
  }

  const start = borderToward(source, from, control)
  const end = borderToward(target, to, control)
  return {
    d: `M${p(start)}Q${p(control)} ${p(end)}`,
    label: {
      x: 0.25 * start.x + 0.5 * control.x + 0.25 * end.x,
      y: 0.25 * start.y + 0.5 * control.y + 0.25 * end.y,
    },
  }
}

/** Out of the top edge near the right corner, round, and back into the
right edge near the top: the arrowhead points left, into the box. */
function selfLoop(box: Box): ConnectorGeometry {
  const start = { x: box.right - LOOP_INSET, y: box.top }
  const end = { x: box.right, y: box.top + LOOP_INSET }
  const out = { x: start.x, y: box.top - LOOP_REACH }
  const back = { x: box.right + LOOP_REACH, y: end.y }
  return {
    d: `M${p(start)}C${p(out)} ${p(back)} ${p(end)}`,
    label: { x: box.right + LOOP_REACH / 2, y: box.top - LOOP_REACH / 2 },
  }
}

function centre(box: Box): Point {
  return { x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2 }
}

/** Where the ray from the box's centre toward `point` leaves the box. */
function borderToward(box: Box, from: Point, point: Point): Point {
  const dx = point.x - from.x
  const dy = point.y - from.y
  const toSide = dx === 0 ? Infinity : (box.right - box.left) / 2 / Math.abs(dx)
  const toEdge = dy === 0 ? Infinity : (box.bottom - box.top) / 2 / Math.abs(dy)
  const scale = Math.min(toSide, toEdge)
  if (!Number.isFinite(scale)) return from
  return { x: from.x + dx * scale, y: from.y + dy * scale }
}

/** A point for path data, to a tenth of a pixel. */
function p({ x, y }: Point): string {
  return `${Math.round(x * 10) / 10} ${Math.round(y * 10) / 10}`
}
