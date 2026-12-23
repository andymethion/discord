<!-- context7 -->

Use the `ctx7` CLI to fetch current documentation whenever the user asks about a library, framework, SDK, API, CLI tool, or cloud service — even well-known ones like React, Next.js, Prisma, Express, Tailwind, Django, or Spring Boot. This includes API syntax, configuration, version migration, porting code between libraries, platforms, or SQL dialects, library-specific debugging, setup instructions, and CLI tool usage. Use even when you think you know the answer — your training data may not reflect recent changes. Prefer this over web search for library docs.

Do not use for: refactoring, debugging, or reviewing code that does not depend on a library or platform API, or general programming concepts.

## Steps

1. Resolve library: `npx ctx7@latest library <name> "<what to look up>"` — use the official library name with proper punctuation (e.g., "Next.js" not "nextjs", "Customer.io" not "customerio", "Three.js" not "threejs")
2. Pick the best match (ID format: `/org/project`) by: exact name match, description relevance, code snippet count, source reputation (High/Medium preferred), and benchmark score (higher is better). If results don't look right, try alternate names or queries (e.g., "next.js" not "nextjs", or rephrase the question)
3. Fetch docs: `npx ctx7@latest docs <libraryId> "<what to look up>"` — run a separate `docs` command per distinct concept if the question spans multiple topics, unless it's about how they interact
4. Answer using the fetched documentation

You MUST call `library` first to get a valid ID unless the user provides one directly in `/org/project` format. Be specific about what to look up in the library's documentation — specific and detailed queries return better results than vague single words, but keep each query to a single concept unless the question is about how concepts interact; combined multi-topic queries dilute ranking and return shallow results for each topic. Do not run more than 3 commands per question. Do not include sensitive information (API keys, passwords, credentials) in queries.

For version-specific docs, use `/org/project/version` from the `library` output (e.g., `/vercel/next.js/v16.2.9`).

If a command fails with a quota error, inform the user and suggest `npx ctx7@latest login` or setting `CONTEXT7_API_KEY` env var for higher limits. Do not silently fall back to training data.

<!-- context7 -->

## Technical Stack

- Client: Rust + GPUI, a native desktop app for Linux, Windows, and macOS.
- Backend: Rust + Axum, the server part that answers the app and sends updates live.
- Hosting: Podman runs everything on one single server, with no cloud required.

## Data Storage

- Postgres keeps accounts, servers, channels, members, permissions, and file records.
- ScyllaDB keeps the messages themselves, grouped by channel in the order sent.
- Valkey keeps temporary info like who is online; Garage keeps the actual files.

## Task Workflow

- Keep the roadmap in ROADMAP.md as numbered tasks with lettered subtasks, two levels only.
- Give every task its own branch; push each subtask as one commit on that branch.
- Never create sub-subtasks; split an oversized subtask into siblings before starting work.

## Decision Points

- Ask the user whenever a roadmap task or subtask requires a decision from them.
- Present the options with trade-offs and a recommendation, then wait for their answer.
- Never improvise an unspecified choice; stop and ask before implementing anything unsure.

## Test Driven

- Write one failing test first, verify the expected failure, and only then write code.
- Implement the minimum production code needed to make the failing test pass quickly.
- Refactor only once tests are green, preserving behavior and keeping the suite passing.

## Clean Code

- Use clear, intention-revealing names and keep functions and modules small and focused.
- Remove duplication, dead code, and commented-out code while keeping complexity low.
- Write self-explanatory code that another developer can understand and safely modify.

## Solid Principles

- Give each module and function one responsibility and one reason to change over time.
- Favor extension without modification and substitutable implementations without breakage.
- Prefer small interfaces, depend on abstractions, and inject dependencies explicitly.

## Conventional Commits

- Format messages as `<type>[scope]: <description>` (feat, fix, docs, refactor, test, chore).
- Keep commit messages to a single title line with no body, and keep wording simple.
- Use the imperative mood and mark breaking changes with `!` after the type or scope.
