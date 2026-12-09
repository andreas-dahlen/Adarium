// Stage 6 unit tests: verdicts against the baseline, failure signatures.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { test } from 'node:test'
import { compareRuns, cellVerdict } from '../lib/verdict.mjs'
import { buildMatrix, dependencyOrder, failureSignature } from '../lib/vws.mjs'

const sig = hash => ({ hash, lines: [hash] })
const cell = (outcome, s) => ({ outcome, ...(s ? { signature: sig(s) } : {}) })

test('cell verdicts: a known failure is never a pass, and only unchanged when it fails the same way', () => {
  assert.equal(cellVerdict(cell('pass'), cell('pass')), 'pass')
  assert.equal(cellVerdict(cell('pass'), cell('fail', 'a')), 'regression')
  assert.equal(cellVerdict(cell('pass'), cell('no-coverage', 'n')), 'regression (tests stopped being discovered)')
  assert.equal(cellVerdict(cell('fail', 'a'), cell('fail', 'a')), 'known-failure-unchanged')
  assert.equal(cellVerdict(cell('fail', 'a'), cell('fail', 'b')), 'changed-failure')
  assert.equal(cellVerdict(cell('fail', 'a'), cell('pass')), 'fixed')
  assert.equal(cellVerdict(cell('no-coverage', 'n'), cell('no-coverage', 'n')), 'no-coverage')
  assert.equal(cellVerdict(cell('pass'), cell('invalid')), 'invalid')
  assert.equal(cellVerdict(cell('pass'), undefined), 'missing')
  assert.equal(cellVerdict(undefined, cell('fail', 'x')), 'new-target-failure')
})

const run = (label, matrix, extra = {}) => ({ label, boundaryOk: true, rehearsal: { exit: 0 }, generation: [], workspaceUntouched: true, matrix, ...extra })
const m = (target, outcome, s) => ({ project: 'p', target, ...cell(outcome, s) })

test('compare: unchanged known failures leave a group validated, but are listed, never counted as passes', () => {
  const base = run('base', [m('test', 'pass'), m('lint', 'fail', 'x'), m('knip', 'fail', 'y')])
  const c = compareRuns(base, run('g', [m('test', 'pass'), m('lint', 'fail', 'x'), m('knip', 'fail', 'y')]))
  assert.equal(c.verdict, 'validated')
  assert.deepEqual(c.knownFailures, ['p:knip', 'p:lint'])
  assert.deepEqual(c.summary, { 'known-failure-unchanged': 2, pass: 1 })
  assert.ok(c.cells.filter(x => x.verdict === 'known-failure-unchanged').every(x => x.now === 'fail'))
})

test('compare: changed failures, regressions, invalid cells and failed preconditions all count against', () => {
  const base = run('base', [m('test', 'pass'), m('lint', 'fail', 'x')])
  assert.deepEqual(compareRuns(base, run('g', [m('test', 'pass'), m('lint', 'fail', 'z')])).against, ['p:lint'])
  assert.equal(compareRuns(base, run('g', [m('test', 'fail', 'q'), m('lint', 'fail', 'x')])).verdict, 'validation-failed')
  assert.equal(compareRuns(base, run('g', [m('test', 'invalid'), m('lint', 'fail', 'x')])).verdict, 'validation-failed')
  for (const extra of [{ boundaryOk: false }, { rehearsal: { exit: 1, cause: 'build-approval' } }, { workspaceUntouched: false }, { generation: [{ id: 's', state: 'invalid' }] }]) {
    assert.equal(compareRuns(base, run('g', [m('test', 'pass'), m('lint', 'fail', 'x')], extra)).verdict, 'invalid', JSON.stringify(extra))
  }
})

test('the matrix runs in workspace-dependency order, so a dependency is built before its dependents', () => {
  const ws = fs.mkdtempSync(path.join(os.tmpdir(), 'depstate-order-'))
  const pkg = (rel, name, deps = {}, scripts = { build: 'x', test: 'x' }) => {
    fs.mkdirSync(path.join(ws, rel), { recursive: true })
    fs.writeFileSync(path.join(ws, rel, 'package.json'), JSON.stringify({ name, scripts, dependencies: deps }))
  }
  pkg('a-app', 'web', { dasx: 'workspace:*', lint: 'workspace:*' })
  pkg('dasx', 'dasx', { lint: 'workspace:^' })
  pkg('lint', 'lint')
  pkg('nameless', undefined)
  assert.deepEqual(dependencyOrder(ws, ['.', 'a-app', 'dasx', 'lint', 'nameless']).order, ['lint', 'dasx', 'a-app', 'nameless'])
  assert.deepEqual(buildMatrix(ws, ['.', 'a-app', 'dasx', 'lint', 'nameless']).map(i => `${i.project}:${i.target}`), ['lint:test', 'lint:build', 'dasx:test', 'dasx:build', 'web:test', 'web:build'])
})

test('failure signatures ignore paths, timings and colours, but not versions', () => {
  const a = failureSignature('\x1b[31mError: Cannot find module x\x1b[0m in /tmp/ws1/app (12ms)\n✓ fine line\n', '/tmp/ws1')
  const b = failureSignature('Error: Cannot find module x in /tmp/ws2/app (340ms)\n', '/tmp/ws2')
  assert.equal(a.hash, b.hash)
  assert.deepEqual(a.lines, ['Error: Cannot find module x in <WS>/app'])
  const v1 = failureSignature('Unused dependency check failed for debug 4.3.4', '/w')
  const v2 = failureSignature('Unused dependency check failed for debug 4.4.3', '/w')
  assert.notEqual(v1.hash, v2.hash)
})

test('installed-link comparison: leftovers tolerated and listed; missing, changed, unexpected and escaping links detected', async () => {
  const { compareInstalledLinks } = await import('../lib/lifecycle.mjs')
  const link = (p, target) => ({ path: p, kind: 'link', target })
  const root = '/w'
  const expected = { entries: [link('app/node_modules/debug', '../../node_modules/.pnpm/debug@4.4.3/node_modules/debug'), link('app/node_modules/lib', '../../lib')], hoisted: [] }
  const baselineInstalled = {
    entries: [link('web/node_modules/@adarium/lint', '../../../../../config/lint'), { path: 'lint/node_modules/eslint', kind: 'dir' }],
    hoisted: [link('node_modules/.pnpm/node_modules/@types/debug', '../../@types+debug@4.1.13/node_modules/@types/debug')],
  }
  const clean = {
    entries: [...expected.entries, ...baselineInstalled.entries],
    hoisted: [...baselineInstalled.hoisted],
  }
  const ok = compareInstalledLinks({ root, now: clean, expected, baselineInstalled })
  assert.equal(ok.ok, true)
  assert.deepEqual(ok.tolerated.map(t => [t.path, Boolean(t.escapesWorkspace)]), [['web/node_modules/@adarium/lint', true], ['node_modules/.pnpm/node_modules/@types/debug', false]])

  const bad = compareInstalledLinks({
    root,
    now: {
      entries: [
        link('app/node_modules/debug', '../../node_modules/.pnpm/debug@4.3.1/node_modules/debug'), // changed
        // app/node_modules/lib missing
        link('app/node_modules/extra', '../../node_modules/.pnpm/x@1.0.0/node_modules/x'), // unexpected
        link('app/node_modules/out', '../../../../etc'), // escaping
        link('web/node_modules/@adarium/lint', '../../../../../config/lint'),
      ],
      hoisted: [],
    },
    expected, baselineInstalled,
  })
  assert.equal(bad.ok, false)
  assert.deepEqual(bad.problems.map(p => [p.kind, p.path]).sort(), [
    ['changed', 'app/node_modules/debug'], ['escaping', 'app/node_modules/out'], ['missing', 'app/node_modules/lib'], ['unexpected', 'app/node_modules/extra'],
  ])
})

test('failure signatures: frames inside node_modules and versioned store paths are not part of a failure', () => {
  const ws = '/w'
  // Captured shape from the stage 7a preflight (rolldown 1.3.4 -> 1.4.0, the same vitest config error).
  const before = `failed to load config from /w/cascade-compiler/vitest.config.ts
Error: Build failed with 1 error:
[UNRESOLVED_IMPORT] Could not resolve '../../vitest.coverage-exclude.ts' in vitest.config.ts
    at aggregateBindingErrorsIntoJsError (file:///w/node_modules/.pnpm/rolldown@1.3.4/node_modules/rolldown/dist/shared/error-z4CTM_u3.mjs:110:18)
    at unwrapBindingResult (file:///w/node_modules/.pnpm/rolldown@1.3.4/node_modules/rolldown/dist/shared/error-z4CTM_u3.mjs:78:128)`
  const after = before.replaceAll('rolldown@1.3.4', 'rolldown@1.4.0').replaceAll('error-z4CTM_u3', 'error-DOmpHbYe')
  assert.equal(failureSignature(before, ws).hash, failureSignature(after, ws).hash)
  const oxlint = v => ` FAIL test/x.test.ts\nAssertionError: Should have 1 error but had 0\n ❯ assertErrorCountIsCorrect ../node_modules/.pnpm/oxlint@${v}_oxlint-tsgolint@7.0.2009/node_modules/oxlint/dist/plugins-dev.js:479:54`
  assert.equal(failureSignature(oxlint('1.97.0'), ws).hash, failureSignature(oxlint('1.98.0'), ws).hash)
  const msg = v => `Error: Cannot find module 'x' imported from /w/node_modules/.pnpm/vite@${v}_@types+node@26.6.11/node_modules/vite/dist/a.js`
  assert.equal(failureSignature(msg('8.4.1'), ws).hash, failureSignature(msg('8.4.2'), ws).hash, 'store versions in messages are normalised')
  assert.notEqual(failureSignature('Error: one', ws).hash, failureSignature('Error: two', ws).hash)
})
