/** One project (a directory with a `depend.json`) under the server's `--root`. */
export interface ProjectSummary {
  /** Path relative to `--root`, `/`-separated; `"."` for the root itself. */
  id: string
  /** For display: the project directory's name. Not unique; use `id` to identify. */
  name: string
  /** The `id` of the closest project containing this one; `null` at the top level. */
  parentId: string | null
}

export type ProjectList = {
  projects: ProjectSummary[]
}

/** The JSON body of every API error response. */
interface ApiError {
  error: string
}

/**
`GET /api/projects`: the projects the backend discovered under `--root`, as a
flat list where every parent comes before its children.

The path is absolute, so it reaches the server's `/api` from any client
route. Rejects with the server's `{"error": …}` message on a non-2xx status.
*/
export async function getProjects(): Promise<ProjectSummary[]> {
  const response = await fetch('/api/projects', {
    headers: { Accept: 'application/json' },
  })

  if (!response.ok) {
    throw new Error(await errorMessage(response))
  }
  console.log(response)
  const body = (await response.json()) as ProjectList
  console.log(body.projects)
  return body.projects
}

async function errorMessage(response: Response): Promise<string> {
  try {
    const body = (await response.json()) as ApiError
    return `GET /api/projects failed (${response.status}): ${body.error}`
  } catch {
    // Not JSON: e.g. the Vite dev server answering without an /api proxy.
    return `GET /api/projects failed (${response.status} ${response.statusText})`
  }
}
