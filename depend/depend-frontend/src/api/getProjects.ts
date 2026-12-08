import type { ApiError } from '../types/api/generated/ApiError.ts'
import type { ProjectList } from '../types/api/generated/ProjectList.ts'
import type { ProjectSummary } from '../types/api/generated/ProjectSummary.ts'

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
  const body = (await response.json()) as ProjectList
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
