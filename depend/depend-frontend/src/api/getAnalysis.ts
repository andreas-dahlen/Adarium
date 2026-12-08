import type { AnalysisResult } from '../types/api/generated/AnalysisResult.ts'
import type { ApiError } from '../types/api/generated/ApiError.ts'

/**
`GET /api/analysis?project=<id>`: the analysis of the project with this id
(an `id` from `getProjects`): its file tree, import edges and diagnostics.

Resolves with `status: 'failed'` when the project's `depend.json` is invalid
or the analysis fails. Rejects with the server's `{"error": …}` message on a
non-2xx status: an empty id (400), an unknown project (404) or a server
failure (500).
*/
export async function getAnalysis(projectId: string): Promise<AnalysisResult> {
  // Ids contain `/`, so they must be encoded.
  const response = await fetch(`/api/analysis?project=${encodeURIComponent(projectId)}`, {
    headers: { Accept: 'application/json' },
  })

  if (!response.ok) {
    throw new Error(await errorMessage(response))
  }

  return (await response.json()) as AnalysisResult
}

async function errorMessage(response: Response): Promise<string> {
  try {
    const body = (await response.json()) as ApiError
    return `GET /api/analysis failed (${response.status}): ${body.error}`
  } catch {
    // Not JSON: e.g. the Vite dev server answering without an /api proxy.
    return `GET /api/analysis failed (${response.status} ${response.statusText})`
  }
}
