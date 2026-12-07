# Agent orchestration: ideas to reuse

*Status: exploratory notes. Nothing here is an implementation requirement; revisit only if real use shows a need for agents.*

Reference notes for building our own lightweight multi-agent setup in Claude Code. They come from reviewing [Agent Flow](https://github.com/josix/agent-flow) v1.14.0 (commit `f8034d4`, 2026-11-19). File paths below refer to that repo.

We decided not to adopt or fork Agent Flow. This document records which of its ideas are worth carrying over, how each should change to fit our constraints, and what to leave behind.

## Our constraints (the filter for everything below)

- No Git changes unless explicitly instructed: no commits, pushes, branches, resets or stashes, directly or indirectly.
- No session-wide hooks or hidden background behaviour.
- No automatic telemetry or logging of tool inputs and file contents.
- Verification is project-specific (Nx targets), never guessed from generic tables.
- Orchestration, agents and project instructions stay separate.
- Small and composable. We decide when agents act and what they may do.

---

## Ideas to reuse

### 1. Typed findings, where severity wins over the verdict

Reviewers return structured findings, not prose. A cited blocking finding blocks even if the reviewer's verdict line says "approved", so a reviewer can't talk itself out of its own evidence. A "needs changes" verdict with no cited finding (for example, the change doesn't match the intent) becomes a finding of its own, so it can't pass silently.

Source: `workflows/implement-review-verify.js` (`FINDING`, `LAWLIET_SCHEMA`, lines ~436–442).

**Our version:** add an `id`, a concrete failure scenario and a status lifecycle from the start.

```json
{
  "id": "F3",
  "severity": "blocking | advisory",
  "file": "depend/src/main.rs",
  "line": 42,
  "claim": "what is wrong",
  "evidence": "code or tool output that shows it",
  "failure_scenario": "inputs/state → wrong result",
  "status": "open | fixed | disputed | skipped"
}
```

### 2. Batched, bounded fix rounds

- Every blocking finding goes to the implementer in **one** dispatch, never one finding per round.
- The implementer reports each item as `done` or `skipped: <reason>`. Anything it doesn't list counts as not done.
- Skipped items accumulate across rounds and are reported as incomplete. They are never quietly dropped.
- The cap is a fixed number. When it's reached, stop and report the open findings; don't keep looping.

Source: `workflows/implement-review-verify.js` (main loop and `notDone` tracking), `agents/Loid.md` ("Finish every item").

**Our version:** default cap of 1 fix round, maximum 2. Drop Agent Flow's "one extra round if ERRORs went down" rule. After the cap, we decide whether to continue.

### 3. Re-review covers only the fix

After a fix round, the reviewer sees only what changed since the round started, plus a list of the previous findings to confirm as resolved. This is cheaper and keeps the reviewer focused.

Source: `reviewScope()` in the workflow script.

**Our version:** **don't** copy how the baseline is taken (`git stash create`, which writes to `.git`). And **don't** copy its first-round scope ("branch diff + working tree"), which pulls in all of `dev` and our uncommitted work. Use a baseline that doesn't depend on Git (see section 9).

### 4. Evidence contract

- No result counts as passing without command output behind it.
- If a check couldn't run, the agent writes `VERIFICATION NOT RUN: <reason>` instead of implying success.
- Every claim about code cites `file:line` or quotes code that was actually read.

Source: `agents/Loid.md`, `agents/Alphonse.md`, `docs/concepts/subagents-lie.md`.

**Our version:** most of this becomes unnecessary for verification, because verification is a script that returns exit codes (section 10). Keep the rule for explorer, planner and reviewer output.

### 5. `ENVIRONMENT_BLOCKED` as a separate verdict

A failure caused only by the environment (toolchain version, missing external dependency), and not by the change, is reported with its exact error message. It isn't sent back to the implementer, which can't fix your machine.

Source: `agents/Alphonse.md` ("Contract note"), `skills/verification-gates/references/failure-handling.md`.

**Our version:** keep it. In addition, the verifier and the implementer **never** try to fix the environment: no `cargo clean`, no `pnpm install`, no lockfile changes. Agent Flow's failure-handling reference suggests both.

### 6. Assumption escalation

When a subagent finds that an assumption the plan relies on is contradicted, it stops and returns a structured block. Subagents can't ask the user, so the orchestrator does.

```
<escalation type="assumption-contradicted">
assumption: <quoted from the intent>
contradiction: <what was found, with file:line>
options:
  A) <proceed under revised assumption X>
  B) <proceed under revised assumption Y>
  C) <user clarifies>
recommended: <A|B>
</escalation>
```

The normal case is silent: a trivial mismatch, such as a different file path, is just fixed and mentioned in the report.

Source: `agents/Loid.md` ("Assumption Escalation Protocol").

### 7. Explicit end states

A run ends in exactly one named state, and the report starts with it:

| State | Meaning |
|---|---|
| `complete` | All gates passed (possibly with environment caveats) |
| `capped` | Round cap reached; open findings listed |
| `escalation` | Needs a decision from us |
| `blocked` | The implementer couldn't proceed; failing command and output included |

Alongside it, `review_degraded` lists every reviewer that was supposed to run but didn't, so a `complete` result never overstates how much review happened.

Source: header comment of the workflow script, `commands/orchestrate.md` (Phase 6).

### 8. Practical lessons

- **Intent stays verbatim.** Record the goal, constraints and assumptions once, and pass the same text unchanged to every phase. Paraphrasing makes the goal drift.
- **Long reports go to a file.** A subagent whose report exceeds ~3,000 characters writes it to the run directory and returns a summary plus the path. Long final messages get truncated when relayed back.
- **Parallel only for read-only work.** Reviewers can run in parallel; anything that writes files runs one at a time.
- **Don't retry writers blindly.** Reviewers can be retried after a transport error. The implementer can't be retried until we've confirmed no partial edit landed.

Source: `commands/orchestrate.md` ("Dispatch Protocol", "Dispatch Recovery", "Critical Rules").

### 9. Optional, later: a review panel with cross-examination

Several reviewers, each focused on one angle (correctness, security, maintainability, tests), report in parallel. Each blocking finding is then voted on only by reviewers who **didn't** raise it, and is adopted by majority.

Source: `adjudicate()` and `crossExamine()` in the workflow script; `skills/verification-gates/references/review-panel.md`.

**Our version:** not in the first version; it's the most expensive part. Start with one reviewer. A cheaper alternative to voting: the implementer must confirm or dispute each finding with evidence, and disputes come to us. Add the panel later through the same findings schema if a single reviewer proves too noisy.

---

## Ideas to change substantially

| Agent Flow | Our version |
|---|---|
| The orchestrator picks the execution profile and never asks | We choose with flags (`--explore`, `--plan`, `--rounds N`) |
| Reviewer runs lint and type checks as well as reviewing | Lint, type checks and tests all run in one verification script; the reviewer only judges, with **no Bash** |
| Bash restrictions on "read-only" agents stated in prompts | Restrictions set in the agent's tool list |
| Instructions guessed per language (`cargo build --release`, `nx run-many`, `npm test`) | Nx targets (`type`, `lint`, `test`) for the affected projects only; a missing target is reported as NOT CONFIGURED |
| Bash scripts maintaining a YAML state file | A small run directory with JSON files written by scripts |
| Orchestration defined twice (command + workflow script) | One definition: a skill first, a workflow script later only if needed |

## Leave behind

- **All session-wide hooks:** prompt nudges, the Write/Edit guard, the Stop hook that runs tests, and logging of every tool call.
- **Automatic `.gitignore` edits** (`ensure-gitignore.sh`, triggered from an MCP server launcher).
- **SQLite logging** of tool inputs and outputs.
- **Personas and character names**, Speedwagon and `/explain`.
- **Integrations:** graphify, agentsview and personal-KB tools and preambles.
- **Codex co-review** (it sends diffs to an external service), its agreement truth table and its "divergence" cap.
- **Large preloaded skills.** Agent Flow's reviewer starts with about 14k tokens of instructions; keep each of our agents to about 1–2k.

---

## What we learned about our environment and Claude Code

**Indirect Git changes.** The root `Justfile` has `push` (`git add --all` + commit + push), `rebase` (force-with-lease push), `sync-main` and `done`. A permission rule like `Bash(git push:*)` only sees the top-level command, so it doesn't catch `just push`. Enforcement must be at the OS level:
- `sandbox.filesystem.denyWrite` on `.git`;
- `allowUnsandboxedCommands: false`;
- deny rules (including `just push|rebase|sync-main|done`) as an early, readable refusal.

Test this in a scratch clone before relying on it.

**Workflows.** Claude Code 2.1.333 includes a `Workflow` tool that loads `.claude/workflows/*.js`. It's gated behind a "Dynamic workflows" setting or org policy and isn't enabled by default here.
- The API offers `agent(prompt, {schema, agentType, model, effort, isolation})`, `parallel`, `pipeline`, `phase`, `log` and `args`.
- With a `schema`, the agent must return validated structured output.
- **There is no shell command in the API.** Running a script means starting an agent to run it.
- **Never use `isolation: 'worktree'`**: it creates git worktrees.

**Subagents.**
- Subagents can't start other subagents, so orchestration lives in the main session or a workflow.
- Each subagent starts with an empty context. Pass it explicit file lists rather than asking it to rediscover them.

**Monorepo scope.** `CLAUDE_PROJECT_DIR` is the workspace root, but the right unit for verification is the Nx project.

---

## Shape of our own setup (sketch)

```
Guardrails       settings.json: sandbox denyWrite .git, deny rules; no hooks
Verification     Nx targets per project; optional <project>/.claude/verify.json
Scripts          run-baseline · run-changes · run-verify   (JSON out, never write .git)
Agents           explorer · planner · implementer · reviewer   (tool-restricted)
Skills           /verify · /review · /implement   (user-invoked only)
Later, optional  .claude/workflows/implement-review.js   (same contracts)
```

**Run baseline without Git writes:**
- At the start of a run, record `HEAD`, a hash manifest of tracked and untracked files, and copies of files that are already modified.
- "What this run changed" = files whose hash differs from the manifest. Diff them against the saved copies, or against `HEAD` for files that were clean.

**Build order:**
1. Guardrails.
2. `/verify`.
3. `/review` (useful on its own, writes no code).
4. `/implement` with one fix round.
5. Explorer and planner.
6. A workflow version, only if the instruction-driven loop proves unreliable.

Expect about 4–7 focused days in total.

## Subagents vs. skills

Subagents are not inherently better than a single Claude session. Their main advantages are **context isolation, independent reasoning, parallelism and specialized tool access**. They also introduce overhead: more tokens, repeated context, coordination and additional complexity.

Skills and subagents solve different problems:

- **Skills** provide reusable knowledge, procedures and workflows.
- **Subagents** provide independent workers with their own context, instructions and tool permissions.
- **The main session** coordinates the work and retains overall responsibility.

### When to use subagents

Subagents are particularly valuable for:

1. **Independent investigation:** Explore different parts of a codebase simultaneously.
2. **Independent review:** Review implementation without inheriting the implementer's reasoning or assumptions.
3. **Specialized responsibilities:** Give agents focused instructions and appropriately restricted tools.
4. **Parallel work:** Perform genuinely independent tasks simultaneously.

### When not to use them

Sequential work that benefits from shared context often works better in the main session. Planning, implementation and straightforward fixes don't automatically benefit from delegation.

Verification should primarily be deterministic scripts, not another agent interpreting whether tests passed.

### Initial approach

Don't create an agent for every workflow phase.

| Phase | Preferred approach |
|---|---|
| Explore | Main session; delegate when useful |
| Plan | Main session |
| Implement | Main session or implementer agent |
| Review | Independent reviewer subagent |
| Verify | Deterministic scripts |
| Fix | Main session or implementer agent |
| Report | Main session |

Delegation should be proportional to task complexity:

- Small changes: one Claude session.
- Medium changes: selectively delegate investigation or review.
- Large changes: parallel exploration, potentially separate planning and independent review.

**Guiding principle:** Use separate contexts when separation provides a tangible benefit. Skills provide reusable procedures; subagents provide independent execution. Every agent must earn its place.