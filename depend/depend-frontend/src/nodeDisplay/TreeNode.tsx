import { createEffect, createMemo, For, onSettled, Show } from 'solid-js'
import type { JSX } from '@solidjs/web'
import type { TreeNode } from '../types/api/generated/TreeNode.ts'
import css from './TreeNode.module.css'
import type { Analysis } from '../types/api/generated/Analysis.ts'

/*
Prototype of a responsive top-down tree ("model C").

- Layout is CSS only: every sibling group is a wrapping flex row, so the
  browser decides, group by group, how many children fit side by side.
- Connectors are drawn afterwards: `measureGroups` reads where the boxes
  landed, `routeConnectors` turns that into one SVG path, and `connectTree`
  decides when to do it.
- The nested <ul>/<li> stays the semantic tree; the SVG is decoration.
*/

type ChildrenOf = Map<string | null, TreeNode[]>

/** A project's nodes drawn as a tree, starting from its root. */
export function FileTree(props: { analysis: Analysis }) {
  const childrenOf = createMemo(() => groupByParent(props.analysis.nodes))

  return (
    <div class={css.tree} ref={connectTree(() => props.analysis.nodes)}>
      <svg class={css.wires} aria-hidden="true">
        <path class={css.wire} />
      </svg>
      <ul class={css.level}>
        <For each={childrenOf().get(null) ?? []}>
          {(node) => <NodeTree node={node} childrenOf={childrenOf()} />}
        </For>
      </ul>
    </div>
  )
}

/** One node's box, with its children in a wrapping group below it. */
function NodeTree(props: { node: TreeNode; childrenOf: ChildrenOf }) {

  console.log(props.node)
  const children = () => props.childrenOf.get(props.node.id) ?? []

  return (
    <li class={css.node}>
      <span
        class={[css.box, { [css.root]: props.node.parentId === null }]}
        data-kind={props.node.kind}
      >
        {breakable(props.node.name)}
      </span>
      <Show when={children().length > 0}>
        <ul class={css.group}>
          <For each={children()}>
            {(child) => <NodeTree node={child} childrenOf={props.childrenOf} />}
          </For>
        </ul>
      </Show>
    </li>
  )
}

/** A name with <wbr> where a long one may wrap: between camelCase words and
before `.`, `-` and `_`. Unlike inserted characters, these don't change the
text a user copies. */
function breakable(name: string): JSX.Element {
  const [first, ...rest] = name.split(/(?<=[a-z0-9])(?=[A-Z])|(?=[._-])/)
  return rest.reduce<JSX.Element>((text, part) => <>{text}<wbr />{part}</>, first)
}

/**
Each node's children, built once per nodes list so rendering a node doesn't
scan the whole list. Files come first, then folders and projects, each in
the API's order: small boxes fill the first rows, where the trunk can pass
between them, and the wide subtrees come last, where nothing has to get
past them.
*/
function groupByParent(nodes: TreeNode[]): ChildrenOf {
  const childrenOf: ChildrenOf = new Map()
  for (const node of nodes) {
    const siblings = childrenOf.get(node.parentId)
    if (siblings) siblings.push(node)
    else childrenOf.set(node.parentId, [node])
  }
  const rank = (node: TreeNode) => (node.kind === 'file' ? 0 : 1)
  for (const siblings of childrenOf.values()) siblings.sort((a, b) => rank(a) - rank(b))
  return childrenOf
}

/*
When to draw. The tree's own size changes whenever the layout can have
changed: the page resizes, a group wraps differently, nodes are added or
removed. A ResizeObserver on the tree catches those, and its callback runs
after layout and before paint, so measuring there costs no extra layout and
the connectors never lag a frame. A change to the nodes that leaves the
tree's size alone (a renamed file, say) is caught by an effect, which waits
a frame so Solid has updated the DOM.

The SVG is absolutely positioned and never changes the tree's size, so
drawing can't trigger the observer again.
*/
function connectTree(nodes: () => TreeNode[]): (tree: HTMLElement) => void {
  let tree: HTMLElement | undefined
  let frame = 0
  let drawn = ''

  const draw = () => {
    cancelAnimationFrame(frame)
    frame = 0
    if (!tree) return
    const path = tree.querySelector(`.${css.wire}`)
    if (!path) return

    const d = routeConnectors(measureGroups(tree))
    if (d === drawn) return
    path.setAttribute('d', d)
    drawn = d
  }

  createEffect(nodes, () => {
    if (!frame) frame = requestAnimationFrame(draw)
  }, { defer: true })

  onSettled(() => {
    if (!tree) return
    const observer = new ResizeObserver(draw)
    observer.observe(tree)
    return () => {
      observer.disconnect()
      cancelAnimationFrame(frame)
    }
  })

  return element => {
    tree = element
  }
}

interface Box {
  left: number
  right: number
  top: number
  bottom: number
}

interface MeasuredGroup {
  /** The parent's box. */
  parent: Box
  /** Each child's <li>: its box on top, its subtree below. */
  children: Box[]
  /** The horizontal gap between siblings. */
  gap: number
  /** How deeply the group is nested: 0 for the root's children. */
  depth: number
}

/**
Reads every group's geometry in one pass, relative to the tree, so the
browser lays out at most once; nothing is written until routing is done.
(DOMRects, not offsetLeft/Top: offsets are rounded to whole pixels, which
misplaces lines by a pixel or more, and measured slower.)
*/
function measureGroups(tree: HTMLElement): MeasuredGroup[] {
  const origin = tree.getBoundingClientRect()
  const relative = (element: Element): Box => {
    const rect = element.getBoundingClientRect()
    return {
      left: rect.left - origin.left,
      right: rect.right - origin.left,
      top: rect.top - origin.top,
      bottom: rect.bottom - origin.top,
    }
  }

  const groups = tree.querySelectorAll(`.${css.group}`)
  // Every group has the same column gap; read the computed value ("24px") once.
  const gap = groups.length > 0
    ? Number(getComputedStyle(groups[0]).columnGap.replace('px', '')) || 0
    : 0

  // Groups come in document order, so a group's parent group (the <ul>
  // around its <li>) has its depth already.
  const depths = new Map<Element | null, number>()
  const measured: MeasuredGroup[] = []
  for (const group of groups) {
    const parentBox = group.previousElementSibling
    if (!parentBox) continue
    const depth = (depths.get(group.parentElement?.parentElement ?? null) ?? -1) + 1
    depths.set(group, depth)
    measured.push({
      parent: relative(parentBox),
      children: Array.from(group.children, relative),
      gap,
      depth,
    })
  }
  return measured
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
function routeConnectors(groups: MeasuredGroup[]): string {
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
