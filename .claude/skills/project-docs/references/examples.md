# Before and after

Examples of the skill's principles. The first five are real passages from one project's documentation (`depend`), each followed by a rewrite: they show a principle on real text, and they don't describe how that project's documentation looks today. The last three are constructed, for a fictional project whose id prefix is `ab`.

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

One case differs on purpose. A completed implementation spec that its parent's remaining work still needs stays, with a single fixed **Completed** line at its top, and isn't updated to follow the code. It goes with its parent, or sooner if nothing needs it ([*Lifecycle*](implementation-specs.md#lifecycle)). What the example warns against is keeping a finished document alive with notes.

## Choosing a home
Each piece of information goes where the question it answers is asked (see [*Choosing a home*](../SKILL.md#choosing-a-home)):

| Information | Home | Why |
|---|---|---|
| Retries against the payment provider stop after three attempts, because it starts rate-limiting after that | The authoritative document that describes retries, beside the retry behaviour | A decision and its reason that a maintainer needs. It isn't needed on most tasks, so it doesn't belong in `CLAUDE.md`, and the ticket that introduced it will leave the roadmap |
| Nothing on the language server's path may write to stdout, because stdout is its protocol channel | A one-line reminder in `CLAUDE.md`, linking to the explanation in the architecture document | An ordinary change can break it without any test noticing, so every session needs the reminder. The explanation still has one home |
| The export endpoint answers `202` with a job id, and the client polls for the file | The API contract | A promise to clients |
| The project could support single sign-on one day | The ideas document | Nobody has committed to it |
| Profiling shows that parsing is quadratic on deeply nested input | The working document that investigates it; the fix becomes a roadmap ticket | Under investigation. If a lasting limit remains after the fix, it ends up as a sentence in the architecture document |
| An internal helper was renamed | Nowhere | It is clear from the code, and Git records the change |
| Ticket `ab-3h8n` is finished | Nowhere | The ticket leaves the roadmap. Whatever lasting knowledge it produced goes to its home |

## Completing a ticket
Two steps of one feature, before either is done. `2.b` needs `2.a`'s implementation, and only the decision of `ab-4q9d`, a decision ticket about page layout:

> | Label | Step | Id | Status | Depends on |
> |---|---|---|---|---|
> | 2.a | CSV export | ab-7m2x-a | Ready | none |
> | 2.b | PDF export | ab-7m2x-b | Blocked | ab-7m2x-a, ab-4q9d (decision) |

The agreed behaviour of `2.a` was recorded as a Planned note when it was decided:

> **Planned** (`ab-7m2x-a`): a report can be exported as CSV.

CSV export is implemented, so `2.a` moves to Needs docs. Its implementation exists, so `2.b`'s dependency on it is resolved and removed. `2.b` still waits for `ab-4q9d`'s decision, so it stays Blocked:

> | Label | Step | Id | Status | Depends on |
> |---|---|---|---|---|
> | 2.a | CSV export | ab-7m2x-a | Needs docs | none |
> | 2.b | PDF export | ab-7m2x-b | Blocked | ab-4q9d (decision) |

The outcome of `2.a` deserves documenting: other people will build on the format. The Planned note becomes current text, with the id beside it so a search for `ab-7m2x-a` leads here:

> **CSV export** (`ab-7m2x-a`). A report can be exported as CSV. Columns follow the order on screen, values are unformatted, and dates use ISO 8601, so spreadsheets can sort them.

The ticket leaves the roadmap, and its spec is deleted: no other step needs it.

Not every ticket leaves something to document. When "Upgrade the test runner (`ab-3h8n`)" is done and the commands to run the tests haven't changed, the ticket is simply removed and its id taken out of every *Depends on*. Adding a sentence to record that the upgrade happened would only give the id somewhere to point.

## Keeping a decision, not a graveyard
The ideas document has an entry:

> | Caching analysis results on disk | Repeated runs could skip files that haven't changed. |

An investigation finds that a cached result would depend on every file it read and on the configuration, and that a missed change would produce stale diagnostics without any warning. The project decides against it. Without the reasoning, someone would propose the same idea again, so it goes to the authoritative document that describes analysis. It gets an id, because a performance ticket in the roadmap, `ab-5t2w`, refers to the decision:

> **Results aren't cached between runs** (`ab-9c2r`). A cached result depends on every file it read and on the configuration, and a missed change would produce stale diagnostics silently. A full run is fast enough that the risk isn't worth taking. Revisit this if runs become slow.

The entry leaves the ideas document, and the working document is proposed for removal once nothing else in it is needed. An idea dropped only because nobody wants it any more is simply removed: nothing about it is worth keeping.
