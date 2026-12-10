import { createStore } from 'solid-js'

/** Presentation state for one project. Never analysis or configuration data. */
export type ProjectWorkspaceState = { showDependencies: boolean }

const DEFAULTS: Readonly<ProjectWorkspaceState> = { showDependencies: true }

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
    (w[projectId] ??= { ...DEFAULTS }).showDependencies = isShown
  })
}
