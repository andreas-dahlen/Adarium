# Before and after

Examples of the writing conventions in [`.claude/docs/project-documentation.md`](../../../docs/project-documentation.md). They are real passages from one project's documentation (`depend`), each followed by a rewrite: they show a principle on real text, and they don't describe how that project's documentation looks today. Constructed examples of choosing a home and of keeping a decision are in that document; one of completing a ticket is in [completing-a-ticket.md](completing-a-ticket.md).

## Explaining instead of tabulating
From `docs/design.md`, *Principles*:

> | Principle | Behaviour |
> |---|---|
> | Namespace | Can contain multiple patterns |
> | Pattern ownership | Last matching declaration wins |
> | Folder patterns | Independent collection |
> | File patterns | Independent collection |
> | File vs folder | Independent resolution; memberships are combined |
> | Specificity | No automatic specificity ranking |
> | Source without a namespace | Disallowed |
> | Dependency without a namespace | Disallowed |

Each row is correct, but a reader who doesn't already know the model can't see how the rows relate or why they exist:

> `depend.json` sorts source files into namespaces, then says which namespaces may import which. Two ideas shape the rest of this document.
>
> A file is classified in two independent ways: by the folder it's in (`folders`) and by its own path (`files`). Each is resolved on its own and the memberships are combined, so a test file inside `src/ui/` can belong to a folder namespace `ui` and a file namespace `tests` at the same time.
>
> When several declarations in the same collection match a path, the last one wins. There is deliberately no "most specific pattern" ranking: declaration order is the only tie-breaker, so the outcome can be predicted by reading `depend.json` from top to bottom.
>
> Every file and every import target must end up in a namespace. An unclassified file isn't quietly allowed; it's reported, so gaps in the configuration show up as violations instead of holes.

## Headings that carry meaning
From `docs/config-server-api.md`:

> ## 4. Endpoint details
> ### 4.1 `GET /api/projects`
> ### 4.2 `GET /api/analysis?project=<id>`
> #### Three separate relationships
>
> …an unknown one gets the JSON `404` of §1.

The numbers say where a section is, not what it's for, and "§1" sends the reader away without saying why:

> ## The endpoints
> ### `GET /api/projects`: which projects exist
> ### `GET /api/analysis`: one project as a tree, its imports and its diagnostics
> #### Tree, imports and diagnostics are three separate relationships
>
> …an unknown one gets the JSON `404` described in *Errors*.

## Pointing to a rule instead of restating it
From `CLAUDE.md`, *Routing*:

> `/api`, `/api/` and `/api/…` belong to `api_router` and never fall through to the frontend (`create_router.rs`). `frontend_routes::is_client_route` decides which missing paths get `index.html`; see its tests. The rules are specified in `docs/config-server-api.md` §6.

The first sentence restates the API contract, so the two can drift apart. An architecture document should say where the rule lives in the code, and why that matters, and link to the rule:

> `create_router.rs` splits requests between the API and the frontend, and `frontend_routes::is_client_route` decides which missing paths fall back to `index.html`. Its tests are the executable form of the routing rules in `config-server-api.md`, *Routes outside `/api`*; change the two together.

## Giving a subject one owner
The opening of the former `docs/config-server-guide.md`:

> This guide covers what lives in `src/config_server/` (the server host) and `src/api/` (the `/api` endpoints it serves), how the pieces fit together, why each one exists, and how to add an API endpoint.
>
> The contract details (exit codes, the stdout line, routing rules) are in `CLAUDE.md` under *`depend config-server`*. The original step-by-step plan and its history are in `docs/implementation/config-server.md`. This guide doesn't replace either one. It's the map you read first.

Three documents each owned part of the config server, and this one defined itself by what it didn't replace. A durable home states what it owns and where the rest lives:

> ## How the config server is built
> `depend config-server` serves the built frontend and the JSON API from one local process. This section explains how the code is arranged to do that and why. What the server promises its clients — routes, status codes, the readiness line — is specified in `config-server-api.md` and in `design.md`, *Commands › config-server*, and isn't repeated here.

## Working material that outlived its work
The header of the former `docs/implementation/config-server.md`, after the work was finished:

> Status: **implemented.** All five phases (Steps 1.1–5.3) are complete. The plan below is kept as it was approved; where the implementation differs from it, see §7. The server has two entry points, `config-server` and `config`; see §9.
>
> > **Later move:** the API files this plan creates under `src/config_server/` … now live in a top-level `src/api/` … The paths below are kept as they were when the plan was written; see `docs/config-server-guide.md` §2 for the current layout.

Each note added to keep the plan accurate made it harder to read, and pointed to another document that would also go stale. A plan should say what it is from the start:

> # Plan: serve the frontend from `depend config-server`
> *Working document · 2026-12-01 · proposed*
>
> `depend-frontend` needs its own dev server today. This plan adds an HTTP server to `depend` that serves the built frontend and reserves `/api` for later endpoints, so one binary delivers both. Once it's implemented, the behaviour will be specified in `design.md` and `config-server-api.md`, and this plan can go.

When the work is done, propose its removal instead of adding banners:

> The config server is implemented. Its behaviour is in `design.md`, *Commands › config-server*, and `config-server-api.md`; the module layout, including the two places the implementation departed from the plan, is in `architecture.md`. Nothing else in the plan is still needed. Shall I remove `docs/implementation/config-server.md`?

A ticket's exploration document and specs go in the same way once its work is built and documented ([`roadmaps.md`, *Completing a ticket*](../../../docs/roadmaps.md#completing-a-ticket)). They need no proposal of their own, but they stay while an unfinished ticket relies on something in them.
