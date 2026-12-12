import type { ShownStatuses } from '@workspace/dependencyStatus.ts'

/*
Switch settings for the tests of the visibility filters, shared by the
connector and the folder-indicator tests.
*/

/** Every status shown: the switches' defaults. */
export const ALL: ShownStatuses = { allowed: true, unclassified: true, disallowed: true }

/** Every status shown but the given ones. */
export const without = (...hidden: Array<keyof ShownStatuses>): ShownStatuses =>
  ({ ...ALL, ...Object.fromEntries(hidden.map(status => [status, false])) })
