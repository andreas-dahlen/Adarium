---
paths:
  - "**/package.json"
  - "**/pnpm-lock.yaml"
  - "**/*.js"
  - "**/*.jsx"
  - "**/*.ts"
  - "**/*.tsx"
---

# JavaScript / TypeScript Projects

## Package Manager

- Use pnpm for package management and running project scripts.
- Do not use npm or npx as alternatives to pnpm.
- npm is fine inside existing build scripts and tooling implementations. Preserve their established commands unless the task explicitly requires changing them.