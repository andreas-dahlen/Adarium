import { createStore } from 'solid-js'

/** Presentation state for one project. Never analysis or configuration data. */
export type ProjectWorkspaceState = {
  showDependencies: boolean
  /**
  The node ids of the folders the user has collapsed. Every folder is
  expanded until it is collapsed. A record, so that each folder's key is
  tracked on its own. An id that no longer names a folder is harmless: the
  tree ignores it, and reading never removes it.
  */
  collapsedFolders: Record<string, true>
  /**
  Which kinds of import, and of folder indicator, are shown. Independent of
  each other and of `showDependencies`, which hides the whole connector
  layer. Presentation only: they filter what is derived, never the analysis.
  - `showDisallowed`: `disallowed` imports, and `disallowed-import` records
    in folder indicators.
  - `showUnclassified`: `unclassified` imports, `undefined-*` records in
    folder indicators, and the count of files with no namespace.
  - `showAllowed`: `allowed` imports.
  */
  showDisallowed: boolean
  showUnclassified: boolean
  showAllowed: boolean
}

const DEFAULTS: Readonly<ProjectWorkspaceState> = {
  showDependencies: true,
  collapsedFolders: {},
  showDisallowed: true,
  showUnclassified: true,
  showAllowed: true,
}

/** A project's first entry. Built fresh, not copied from DEFAULTS, so that
no two projects share the nested `collapsedFolders` object. */
function freshWorkspace(): ProjectWorkspaceState {
  return {
    showDependencies: true,
    collapsedFolders: {},
    showDisallowed: true,
    showUnclassified: true,
    showAllowed: true,
  }
}

// Keyed by project id. A record, not a Map: a Solid store tracks each key of a
// plain object, but holds a Map as an opaque value whose entries aren't tracked.
const [workspaces, setWorkspaces] = createStore<Record<string, ProjectWorkspaceState>>({})

/**
A project's workspace state, or the defaults until something in it is changed.
Never writes, so it is safe to call from JSX and memos.
*/
export function projectWorkspace(projectId: string): Readonly<ProjectWorkspaceState> {
  return workspaces[projectId] ?? DEFAULTS
}

export function setShowDependencies(projectId: string, isShown: boolean) {
  setWorkspaces(w => {
    (w[projectId] ??= freshWorkspace()).showDependencies = isShown
  })
}

export function setFolderCollapsed(projectId: string, folderId: string, isCollapsed: boolean) {
  setWorkspaces(w => {
    const collapsed = (w[projectId] ??= freshWorkspace()).collapsedFolders
    if (isCollapsed) collapsed[folderId] = true
    else delete collapsed[folderId]
  })
}

export function setShowDisallowed(projectId: string, isShown: boolean) {
  setWorkspaces(w => {
    (w[projectId] ??= freshWorkspace()).showDisallowed = isShown
  })
}

export function setShowUnclassified(projectId: string, isShown: boolean) {
  setWorkspaces(w => {
    (w[projectId] ??= freshWorkspace()).showUnclassified = isShown
  })
}

export function setShowAllowed(projectId: string, isShown: boolean) {
  setWorkspaces(w => {
    (w[projectId] ??= freshWorkspace()).showAllowed = isShown
  })
}

/** Shows or hides all three kinds at once: an action on the three settings
above, not a setting of its own. */
export function setAllStatusesShown(projectId: string, isShown: boolean) {
  setWorkspaces(w => {
    const workspace = (w[projectId] ??= freshWorkspace())
    workspace.showDisallowed = isShown
    workspace.showUnclassified = isShown
    workspace.showAllowed = isShown
  })
}
