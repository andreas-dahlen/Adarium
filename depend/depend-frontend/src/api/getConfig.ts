/** A namespace and the glob patterns that place paths in it. */
export interface NamespacePattern {
  namespace: string
  patterns: string[]
}

/** The namespaces in `namespaces` may import from those in `allowImports`. */
export interface NamespaceRule {
  namespaces: string[]
  allowImports: string[]
}

/**
A project's `depend.json` as the backend parses it: collections keep the
file's order, absent ones are `[]`, unknown keys are dropped.
*/
export interface DependConfig {
  /** Absent means `'any'`. */
  specifierPolicy?: 'any' | 'explicit' | 'source'
  folders: NamespacePattern[]
  files: NamespacePattern[]
  rules: NamespaceRule[]
}

export interface ProjectConfig {
  projectId: string
  status: 'ok'
  config: DependConfig
}

/** The project's `depend.json` is missing or invalid. A state of the project, not a failed request. */
export interface ProjectFailure {
  projectId: string
  status: 'failed'
  error: string
}

export type ConfigResult = ProjectConfig | ProjectFailure

/** The JSON body of every API error response. */
interface ApiError {
  error: string
}

/**
`GET /api/config?project=<id>`: the `depend.json` of the project with this
id (an `id` from `getProjects`).

Resolves with `status: 'failed'` when the project's `depend.json` can't be
read or parsed. Rejects with the server's `{"error": …}` message on a non-2xx
status: an empty id (400), an unknown project (404) or a server failure (500).
*/
export async function getConfig(projectId: string): Promise<ConfigResult> {
  // Ids contain `/`, so they must be encoded.
  const response = await fetch(`/api/config?project=${encodeURIComponent(projectId)}`, {
    headers: { Accept: 'application/json' },
  })

  if (!response.ok) {
    throw new Error(await errorMessage(response))
  }

  return (await response.json()) as ConfigResult
}

async function errorMessage(response: Response): Promise<string> {
  try {
    const body = (await response.json()) as ApiError
    return `GET /api/config failed (${response.status}): ${body.error}`
  } catch {
    // Not JSON: e.g. the Vite dev server answering without an /api proxy.
    return `GET /api/config failed (${response.status} ${response.statusText})`
  }
}
