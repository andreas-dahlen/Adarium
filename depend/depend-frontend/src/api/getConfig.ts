import type { ConfigResult } from '../types/api/generated/ConfigResult.ts'
import type { ApiError } from '../types/api/generated/ApiError.ts'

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
