import type { Box } from '@workspace/layout/measureBox.ts'

/*
Filesystem connector geometry. Pure: it takes the groups `measureGroups` in
FileTree.tsx measured, in the wires' coordinates (`measureBox`), and returns
SVG path data. It shares only the `Box` type with the dependency connector
routing in imports/routeDependencies.ts.
*/

export interface MeasuredGroup {
  /** The parent's box. */
  parent: Box
  /** Each child's <li>: its box on top, its subtree below. */
  children: Box[]
  /** The horizontal gap between siblings. */
  gap: number
  /** How deeply the group is nested: 0 for the root's children. */
  depth: number
}

/*
The connectors of one group, as SVG path commands:

             [parent]
                │                 stem: parent's bottom centre to the bar
     ┌──────┬───┴──┬──────┐       bar above each row, across its children
    [a]    [b]  │ [c]    [d]      drops: bar to each child's top centre
    ...    ...  │ ...    ...      trunk: on down past the row to the next bar
           ┌────┴─┐
          [e]    [f]

A row's children share a top edge (the group aligns them to the top), and a
row ends at its tallest subtree, so the bar of the next row sits in the
clear space between them whatever the boxes' heights.

The trunk passes a row through a gap between two children: the one nearest
where the trunk already is, so it runs as straight as the gaps allow. A row
holding a single subtree has no gap, so the trunk passes beside it; a run of
such rows shares one straight rail, just outside the widest of them, on the
left at even depths and the right at odd ones.
*/
export function routeConnectors(groups: MeasuredGroup[]): string {
  const parts: string[] = []
  const r = Math.round

  for (const { parent, children, gap, depth } of groups) {
    const rows = splitIntoRows(children)
    let x = (parent.left + parent.right) / 2
    let from = parent.bottom
    let above = parent.bottom
    let rail: number | undefined

    rows.forEach((row, index) => {
      const bar = (above + row.top) / 2
      const centres = row.members.map(child => (child.left + child.right) / 2)

      let next = x
      if (index < rows.length - 1) {
        const gaps = gapsBetween(row.members)
        if (gaps.length > 0) {
          rail = undefined
          next = nearest(gaps, x)
        } else {
          rail ??= railBeside(rows.slice(index, -1), gap, depth % 2 === 0)
          next = rail
        }
      }

      parts.push(`M${r(x)} ${r(from)}V${r(bar)}`)
      const left = Math.min(x, next, ...centres)
      const right = Math.max(x, next, ...centres)
      if (right - left >= 1) parts.push(`M${r(left)} ${r(bar)}H${r(right)}`)
      for (const c of centres) parts.push(`M${r(c)} ${r(bar)}V${r(row.top)}`)

      x = next
      from = bar
      above = row.bottom
    })
  }
  return parts.join('')
}

interface Row {
  top: number
  bottom: number
  members: Box[]
}

/** Groups children into the rows the browser wrapped them into. Children
come in document order, which is left to right, row by row. */
function splitIntoRows(children: Box[]): Row[] {
  const rows: Row[] = []
  for (const child of children) {
    const row = rows.at(-1)
    if (row && child.top < row.top + 1) {
      row.members.push(child)
      row.bottom = Math.max(row.bottom, child.bottom)
    } else {
      rows.push({ top: child.top, bottom: child.bottom, members: [child] })
    }
  }
  return rows
}

/** The middle of each gap between neighbouring children of a row. */
function gapsBetween(row: Box[]): number[] {
  const gaps: number[] = []
  for (let i = 1; i < row.length; i++) gaps.push((row[i - 1].right + row[i].left) / 2)
  return gaps
}

/** A rail past the consecutive single-subtree rows starting the given rows:
half a gap outside the widest of them. Nested groups alternate sides, so
the rails of neighbouring levels don't run side by side. */
function railBeside(rows: Row[], gap: number, isLeft: boolean): number {
  let left = Infinity
  let right = -Infinity
  for (const row of rows) {
    const [only, second] = row.members
    if (second) break
    left = Math.min(left, only.left)
    right = Math.max(right, only.right)
  }
  return isLeft ? left - gap / 2 : right + gap / 2
}

function nearest(candidates: number[], x: number): number {
  let best = candidates[0]
  for (const c of candidates) if (Math.abs(c - x) < Math.abs(best - x)) best = c
  return best
}
