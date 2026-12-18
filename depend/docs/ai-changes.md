# Claude Code workflow exploration

## Purpose

Explore and gradually improve the way I work with Claude Code.

The goal is not to copy somebody else's workflow or maximise automation. It is to find a workflow that produces reliable engineering results while using context, tokens, time and human attention effectively.

We should investigate and adopt one improvement at a time. These are exploration topics, not approved implementation decisions.

## What does “optimal” mean?

There is no single best context size, agent setup or workflow for every task. The useful balance depends on the work.

A good workflow should aim to:

- Give Claude enough relevant context to understand the task, architecture and constraints.
- Avoid filling context with information that is irrelevant, repetitive or no longer useful.
- Preserve important decisions and reasoning when moving between conversations or agents.
- Give implementation work clear, verifiable goals and useful feedback.
- Use sub-agents and automation only when their benefits outweigh coordination, token and context costs.
- Keep the human involved in decisions that need ownership or judgment, without requiring constant supervision of routine implementation.
- Make it easy to understand what changed, why it changed, and how the result was verified.

We should evaluate ideas against these goals rather than assume that bigger context, more agents or more automation is inherently better.

## Exploration areas

### 1. Grill workflow / skill

**Priority: High**

Explore a reusable workflow that challenges and clarifies a task before planning or implementation.

The existing Claude Reviewer / Auditor instructions already provide much of this thinking: challenge assumptions, identify uncertainties, distinguish facts from proposals, and help make decisions. However, Claude does not consistently turn that behavior into an explicit, visible questioning process.

Questions to explore:

- What should a grill session produce: a set of questions, a refined brief, decisions, or some combination?
- Should Claude first identify all important questions, then let me work through them one at a time?
- Could the skill present a grouped overview of questions without forcing a long one-question-at-a-time interview?
- Which questions should Claude investigate itself rather than ask me?
- How should it record answers and unresolved decisions?
- When is a grill session useful, and when is it unnecessary?

A possible interaction is for Claude to identify the important questions up front, explain why they matter, and then work through them conversationally. The exact interaction should be explored rather than assumed.

### 2. Implementation workflow / skill

**Priority: High**

Explore a repeatable implementation workflow that can initially be used manually and potentially automated later.

Questions to explore:

- What information must be established before implementation starts?
- How should an implementation task be checked for scope, dependencies and acceptance criteria?
- When should Claude write or update tests before implementation?
- How should it use failing tests and other feedback to guide implementation?
- What verification should be expected before reporting completion?
- How should implementation reports distinguish completed work, partial work, assumptions and remaining risks?
- How should the workflow handle tasks that need further investigation or a human decision?

TDD is worth exploring as an AI feedback mechanism, not as a rule that every kind of task must follow. Test-first implementation may be especially useful when behavior can be expressed clearly and verified automatically.

The workflow should be usable by a human-supervised Claude session first. Agent automation can be considered later.

### 3. Context and token usage

**Priority: High**

Investigate how Claude Code uses context and how to keep the useful information without unnecessary context bloat.

Topics:

- Context-window usage and visibility.
- Whether a context tracker, status-line enhancement or other add-on would help.
- How context size affects reasoning quality in practice.
- When to continue a conversation, compact it, or start a fresh one.
- How to carry forward decisions and essential project knowledge without carrying the entire conversation.
- Whether skills and project documentation reduce repeated instructions or instead add too much background.

The goal is not simply to minimise token usage. Too little context can cause missed requirements, incorrect assumptions or repeated investigation. The goal is to retain the context that materially improves the result.

### 4. GitHub and task management

**Priority: Medium–High**

Explore whether the current custom ticket and roadmap system should be replaced, supplemented or reorganised around GitHub Issues.

Potential benefits to investigate:

- Easier navigation for both me and AI agents.
- Direct relationships between issues, branches, pull requests and commits.
- Better history and traceability of implementation decisions.
- Native GitHub search, labels, milestones, dependencies and project views.
- More direct GitHub integration for Claude Code.

Questions:

- Which responsibilities does the current ticket system serve well?
- Which information belongs in design documents, feature specifications, issues or GitHub discussions?
- Can GitHub Issues represent the required dependencies and workflow states clearly?
- What would be lost by moving away from the current system?
- Would a gradual migration be safer than replacing everything?

Do not assume GitHub Issues must replace every existing document or roadmap.

### 5. PRD-oriented planning

**Priority: Medium–High**

Explore PRDs (Product Requirements Documents) as a way to describe a feature's intended outcome separately from its implementation tasks.

Potential structure:

- Problem and motivation.
- Desired outcome and user-facing behavior.
- Requirements and acceptance criteria.
- Design and architectural decisions.
- Testing expectations.
- Constraints and out-of-scope work.
- Open questions and unresolved decisions.
- Implementation breakdown and dependencies, potentially represented as separate issues.

Questions:

- Would feature-specific PRDs be clearer than the current large roadmap?
- How should PRDs relate to authoritative design and architecture documentation?
- Which decisions belong in a PRD, and which belong in permanent project documentation?
- How do we prevent PRDs from becoming another layer of duplicated or stale documentation?
- Should PRDs be created for every feature, or only work above a certain size?

The aim is to separate the destination from the work breakdown without creating unnecessary documentation overhead.

### 6. Sub-agents and autonomous implementation

**Priority: Low / later**

Explore sub-agents only after the core workflows and task boundaries are clearer.

Potential uses:

- Independent investigation or review in a separate context.
- Delegating bounded implementation tasks.
- Reducing the amount of implementation detail retained in the main conversation.
- Working through a prepared backlog while I am away.
- Running multiple independent tasks where coordination costs are low.

Questions:

- When does a sub-agent improve results compared with one agent in one context?
- What context must be provided explicitly?
- How do we prevent agents from missing architectural decisions or duplicating work?
- How much extra token usage and coordination does delegation introduce?
- Which tasks are genuinely independent and safe to run concurrently?
- What review and integration process is needed?

Sub-agents are not automatically more efficient. Their value should be demonstrated for particular task types before building an elaborate system around them.

## Possible later consideration: vertical slices

Explore whether implementation work should be broken into small vertical slices that deliver testable, integrated behavior, rather than completing one technical layer at a time.

This may help make tasks independently verifiable and suitable for delegation. It should be considered alongside the PRD and issue breakdown work, not adopted as a blanket rule without examining the architecture and task.

## Suggested exploration order

This is a suggested order for investigating the ideas, not a committed implementation roadmap:

1. Grill workflow / skill.
2. Implementation workflow / skill, including appropriate use of test-first development.
3. Context and token usage.
4. PRD-oriented planning and how it relates to the current documentation.
5. GitHub Issues and the future of the ticket system.
6. Sub-agents and autonomous implementation.

The order can change as we learn more. In particular, PRD and GitHub exploration may inform each other.

## How to approach the exploration

- Work on one area at a time.
- First understand the current workflow and the problem an idea is meant to solve.
- Investigate available Claude Code capabilities and practical constraints before proposing tooling.
- Prefer small experiments over designing a complete new system in advance.
- Record findings, trade-offs and decisions separately.
- Do not turn an interesting idea into an implementation commitment automatically.
- Avoid introducing skills, agents, scripts or integrations without a demonstrated benefit.
- Revisit the overall workflow after trying individual improvements.

The desired result is a workflow that is reliable, understandable and efficient for both human and AI—not the most elaborate workflow possible.

## Investigate a common vocabulary.

## investigate local information and history about a file/module/function.