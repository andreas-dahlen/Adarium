// Exit codes and the error type every helper command reports through.
// The codes are part of the helper's contract (references/helper.md#commands).

export const EXIT = Object.freeze({
  OK: 0, // done
  DIFF: 1, // a check found differences, or a failed outcome was recorded
  USAGE: 2, // usage error
  REFUSED: 3, // refused by the state machine, the run lock, or a fail-closed check
  CONFLICT: 4, // conflict that needs the user
})

export class DepstateError extends Error {
  constructor(exitCode, message, details = undefined) {
    super(message)
    this.exitCode = exitCode
    this.details = details
  }
}

export const usageError = (message, details) => new DepstateError(EXIT.USAGE, message, details)
export const refused = (message, details) => new DepstateError(EXIT.REFUSED, message, details)
export const conflict = (message, details) => new DepstateError(EXIT.CONFLICT, message, details)

// Test-only fault injection: DEPSTATE_FAULT=<point> makes the named point throw,
// so tests can leave run state exactly as an interruption there would.
export function faultPoint(point) {
  if (process.env.DEPSTATE_FAULT === point) {
    throw new Error(`injected fault at ${point} (DEPSTATE_FAULT)`)
  }
}
