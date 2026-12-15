# Agent workflow ideas

*Status: ideas, not approved. Nothing here is built, scheduled or required. Claude Code facts were last checked on 2026-12-14 against version 2.1.340.*

*Decided: [Agent Flow](https://github.com/josix/agent-flow) was reviewed and not adopted (see [Not adopted from Agent Flow](#not-adopted-from-agent-flow)). The reviewer subagent below is not being built now.*

This document keeps ideas for how subagents, skills and verification could fit into Claude Code work in this workspace, to pick up when there's a real reason to. The rules that apply today live elsewhere: Git in `~/.claude/rules/git.md` and [`.claude/rules/git.md`](.claude/rules/git.md), verification in the root [`CLAUDE.md`](CLAUDE.md#verifying-changes).

## Principles

- **A separate context must earn its place.** Subagents bring isolation, independent reasoning, parallelism and restricted tools, at the cost of tokens and coordination. Skills hold reusable procedures; the main session coordinates and stays responsible.
- **Delegate in proportion.** Small changes, planning and straightforward fixes stay in one session. Review is the phase most likely to gain from a separate context.
- **Verification is deterministic:** the project's own checks and their exit codes, not an agent's judgement.
- **We decide when agents act and what they may do.** No session-wide hooks, hidden background behaviour or logging of tool inputs. Restrictions go in an agent's tool list, not its prompt.
- **Small and separate.** Agent instructions stay around 1–2k tokens. Orchestration, agents and project instructions stay apart.

## Claude Code facts these ideas depend on

The [subagent documentation](https://code.claude.com/docs/en/sub-agents) is the authority; this section keeps only the facts that shape a proposal. Each is marked by source. **docs**: read verbatim on that page. **docs summary**: from the page's second half, which was only available as a summary, so confirm it before relying on it. **observed**: seen in this workspace.

- **Read-only has to come from the tool list.** Without a `tools` list, an agent inherits every tool (docs). Bash can't be limited to particular commands: `Bash(git push *)` in `disallowedTools` "still removes the whole tool" (docs). A subagent with Bash can change files through it (docs summary).
- **`permissionMode` doesn't hold here.** When the parent session is in auto, acceptEdits or bypassPermissions mode, the subagent runs in the parent's mode (docs summary). This workspace runs in auto mode (observed).
- **Starting context.** A subagent gets its own system prompt and the working directory (docs). It doesn't get the conversation (docs summary). It does get the `CLAUDE.md` files and rules, plus a project's `CLAUDE.md` once it works in that project (docs summary). Explore and Plan skip `CLAUDE.md` (docs), so they're a poor base for review.
- **The main agent sees only the `description`.** It uses the `description` to decide when to delegate (docs). The rest of the definition is the subagent's own system prompt (docs), so instructions there don't reach the main agent (inferred).
- **Only the result returns** to the main agent (docs summary). A fork inherits the parent's history (docs summary), so it isn't independent.
- **Cost.** Subagent requests count toward the same usage limits as the main session (docs). Claude Code tells Claude here not to spawn subagents unless the user asks (observed).
- **No worktree isolation.** `isolation: worktree` creates Git worktrees (docs).
- **Built-in review skills.** `/code-review` reviews the diff, or a given path, for correctness bugs, and from medium effort up also for broken `CLAUDE.md` rules. `/simplify` looks for reuse and complexity, but applies its fixes. Both are known only from their descriptions (observed); neither has been run.
- **Workflows.** In 2.1.333, a `Workflow` tool, gated behind a setting and not enabled here, loads `.claude/workflows/*.js`. Its `agent()` calls can require structured output, but there's no shell command. Not rechecked since.

## Candidate: on-demand reviewer subagent

*A candidate, not a decision.*

**Why.** An implementer reviewing its own work is anchored to its own reasoning. A subagent reads the change without that conversation. Its independence is limited, though: it's the same model, so blind spots overlap; the implementer writes the handoff, so its framing can leak in; and it knows less about the intent than the main session does.

**Shape.** One agent definition, read-only through its tool list (Read, Grep, Glob). It uses the session's model, since a weaker one would likely miss architectural problems. It has no hooks, memory or preloaded skills, and runs only when you ask, for medium or large changes.

**What it would check,** in order:

1. Does the change do what was asked?
2. Does it break a documented rule?
3. Did a contract or documented behaviour change without its document?
4. Is logic duplicated, or is state handled outside the component that owns it?
5. Is there complexity the task didn't need?
6. What side effects follow, for example on callers or shared paths?

It starts from the diff and reads further, into callers, owning components or relevant document sections, only when a possible finding depends on it.

**Evidence.** A *problem* needs one of: a rule it breaks, cited with where the rule lives; a concrete failure scenario; or an inconsistency it can show, such as code against a document or two copies that disagree. Claims about code cite `file:line`. Anything else is a *preference*: a few at most, or dropped.

**Not its job:** editing, running builds, tests or linters, Git, what formatters already handle, code the change didn't touch (unless the change makes it worse), redesigning the feature, or deciding what gets fixed.

**Handoff.** It receives:

- your request, word for word;
- an approved plan, if any, treated as a claim about intent;
- the affected projects;
- a scratchpad diff of only the files the task changed, plus new files to read in full;
- which of those files already had your edits before the task.

It doesn't receive the implementer's reasoning or its opinion of the work.

**Output.** Findings labelled *problem*, *risk* (a fact it couldn't confirm) or *preference*, each with location, evidence, consequence and a suggestion. Then what it checked and found clean, and any questions about intent. The report has to fit in its final message, because it can't write files. The main agent reports each finding as accepted or disputed, drops none silently, and decides what to act on.

**Relationship to `/code-review`.** `/code-review` covers correctness and broken `CLAUDE.md` rules, so it catches ownership, duplication or doc drift only where a `CLAUDE.md` states them as rules. Without a path, it also reviews unrelated uncommitted changes on `dev`.

**Cost.** An estimated 20–60k tokens per review of a depend change. This is not a measurement. It's based on the files a review would read: about 7 KB of instructions that always load, depend's 12 KB `CLAUDE.md`, and sections of its 42 KB and 61 KB architecture and design documents. Only the report enters the main context.

**Trial.** For the first few depend changes, also run `/code-review` on the same files. Drop the reviewer if it rarely finds anything `/code-review` misses.

**Open questions.**

- Where should the handoff instructions live? The main agent sees only the agent's `description`, so they go either into the description or into a small skill.
- Should the agent live in the workspace's `.claude/agents/` or in `~/.claude/agents/`?

## Later: implement–review–verify loop

These ideas only apply once agents implement and fix in rounds. Sources are in Agent Flow's `workflows/implement-review-verify.js` and `agents/`.

- **Findings across rounds.** Findings get an `id` and a status (`open`, `fixed`, `disputed`, `skipped`). A cited blocking finding blocks even if the verdict says "approved". A "needs changes" verdict with no cited finding becomes a finding of its own.
- **Bounded fix rounds.** All blocking findings go to the implementer at once. It reports each as `done` or `skipped: <reason>`, and anything unlisted counts as not done. Skipped items are carried over and reported. The default is 1 round and the maximum 2; after that, we decide.
- **Re-review covers only the fix,** plus the previous findings to confirm. This needs a baseline that doesn't write to Git: record `HEAD`, hash the tracked and untracked files, and copy the files that are already modified. That baseline would also separate your earlier edits from the reviewer's diff. Agent Flow's `git stash create` writes to `.git`.
- **Verification script.** It runs the affected projects' checks, reports a missing check as NOT CONFIGURED, and treats the project as the unit of verification (`CLAUDE_PROJECT_DIR` is the workspace root).
- **`ENVIRONMENT_BLOCKED`.** A failure caused only by the environment is reported with its exact error and isn't sent back to the implementer. Nobody "fixes" the environment: no `cargo clean`, no `pnpm install`, no lockfile changes.
- **Assumption escalation.** An agent that finds a planned assumption contradicted stops and returns the assumption, the contradiction (`file:line`), the options and a recommendation, for the main session to ask you.
- **End states.** A run ends as `complete`, `capped`, `escalation` or `blocked`, and names any reviewer that didn't run.
- **Dispatch.** We choose the phases and the round count. Your request is passed word for word to every phase. Only read-only work runs in parallel. A writer isn't retried until no partial edit is confirmed.
- **One definition.** Start with a skill; move to a workflow script only if that proves unreliable.
- **Review panel.** Several reviewers, one angle each, cross-voting on each other's blocking findings. A cheaper alternative is for the implementer to dispute findings with evidence, with disputes coming to you. Consider it only if a single reviewer proves too noisy.

## Guardrails if an agent gets Bash

**Confirmed (2026-12-14).** The root [`Justfile`](Justfile) has `push` (`git add --all`, commit, push), `rebase` (force-with-lease push), `sync-main` and `done`. A permission rule such as `Bash(git push *)` matches only the command Claude runs, not the Git commands inside `just push`. This applies to the main session today. A reviewer without Bash needs no guardrail.

**Untested proposal.** Enforce at the operating-system level: `sandbox.filesystem.denyWrite` on `.git`, `allowUnsandboxedCommands: false`, and deny rules for `just push|rebase|sync-main|done` as an early, readable refusal. Test it in a scratch clone first. The current sandbox settings only cover Nx sockets.

## Not adopted from Agent Flow

The ideas above that came from Agent Flow were taken from a review of v1.14.0 (commit `f8034d4`, 2026-11-19), and we decided not to adopt or fork it. The rest conflicts with the principles:

- session-wide hooks (prompt nudges, an edit guard, a Stop hook that runs tests, logging of every tool call);
- automatic `.gitignore` edits;
- SQLite logging of tool inputs;
- Codex co-review, which sends diffs to an external service;
- personas;
- unrelated integrations;
- preloaded skills of about 14k tokens per agent.
