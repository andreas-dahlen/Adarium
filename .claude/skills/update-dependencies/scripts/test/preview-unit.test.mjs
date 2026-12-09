// Stage 4 unit tests: spec validation, commands, outcome classification, the group chain.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { test } from 'node:test'
import { EXIT } from '../lib/errors.mjs'
import { deferGroup, invalidateAfter, invalidateAll, refreshChain, resolveBase } from '../lib/groups.mjs'
import { classifyPreview, commandsFor, parsePeerConflicts, previewEnv, runPreview, validateSpec } from '../lib/preview.mjs'

const projects = ['.', 'app', 'other']

test('spec validation: refresh exclusions, exact versions only, known projects', () => {
  assert.deepEqual(validateSpec({ kind: 'refresh' }, { projects }), { kind: 'refresh', exclude: [] })
  assert.deepEqual(validateSpec({ kind: 'refresh', exclude: ['react*', '@types/node', 'react*'] }, { projects }).exclude, ['@types/node', 'react*'])
  assert.equal(validateSpec({ kind: 'set', changes: [{ project: 'app', package: 'react', version: '18.3.1' }] }, { projects }).changes.length, 1)
  for (const [label, spec] of [
    ['a range', { kind: 'set', changes: [{ project: 'app', package: 'react', version: '^18.3.1' }] }],
    ['latest', { kind: 'set', changes: [{ project: 'app', package: 'react', version: 'latest' }] }],
    ['unknown project', { kind: 'set', changes: [{ project: 'nope', package: 'react', version: '18.3.1' }] }],
    ['a glob in set', { kind: 'set', changes: [{ project: 'app', package: 'react*', version: '18.3.1' }] }],
    ['no changes', { kind: 'set', changes: [] }],
    ['a bad exclusion', { kind: 'refresh', exclude: ['../x'] }],
    ['another kind', { kind: 'latest' }],
  ]) {
    assert.throws(() => validateSpec(spec, { projects }), err => err.exitCode === EXIT.USAGE, label)
  }
})

test('commands: refresh negates exclusions; set filters by project directory with exact versions', () => {
  assert.deepEqual(commandsFor({ kind: 'refresh', exclude: ['react-dom'] }), [['update', '-r', '--lockfile-only', '!react-dom']])
  assert.deepEqual(
    commandsFor({ kind: 'set', changes: [{ project: 'app', package: 'react', version: '18.3.1' }, { project: 'app', package: 'react-dom', version: '18.3.1' }, { project: 'other', package: 'ms', version: '2.1.3' }] }),
    [['--filter', './app', 'update', 'react@18.3.1', 'react-dom@18.3.1', '--lockfile-only'], ['--filter', './other', 'update', 'ms@2.1.3', '--lockfile-only']],
  )
})

test('preview environment: strict release age, set for every pnpm command in the copy', () => {
  assert.equal(previewEnv({ PATH: '/bin' }).PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT, 'true')
})

// Output captured from pnpm 12.26.0 on the peer-conflict fixture (`pnpm update -r --lockfile-only`).
const PEER_OUTPUT = `[ERR_PNPM_PEER_DEP_ISSUES] Unmet peer dependencies
app
  ✕ unmet peer react
    Installed: 18.2.0
    Wanted:
      ^18.3.1:
        react-dom@18.3.1
hint: To disable failing on peer dependency issues, add the following to pnpm-workspace.yaml in your project root:
  strictPeerDependencies: false
`

test('outcome classification: peer conflict, immature version, configuration write, unexpected files', () => {
  assert.deepEqual(parsePeerConflicts(PEER_OUTPUT), [{ project: 'app', peer: 'react', installed: '18.2.0', wantedBy: ['react-dom@18.3.1'] }])
  const allowed = new Set(['pnpm-lock.yaml', 'app/package.json'])
  const peer = classifyPreview({ exit: 1, output: PEER_OUTPUT, changed: ['pnpm-lock.yaml'], allowed })
  assert.equal(peer.state, 'peer-conflict')
  assert.deepEqual(peer.suggestExclude, ['react-dom'])
  const immature = classifyPreview({ exit: 1, output: 'Error: ERR_PNPM_NO_MATURE_MATCHING_VERSION\n  react-dom@18.3.1 ...', changed: [], allowed })
  assert.deepEqual(immature, { state: 'immature-version', packages: ['react-dom@18.3.1'] })
  assert.deepEqual(classifyPreview({ exit: 0, output: '', changed: ['pnpm-lock.yaml', 'pnpm-workspace.yaml'], allowed }), { state: 'configuration-write', files: ['pnpm-workspace.yaml'] })
  assert.equal(classifyPreview({ exit: 0, output: '', changed: ['package.json'], allowed }).state, 'configuration-write')
  assert.equal(classifyPreview({ exit: 0, output: '', changed: ['app/new.txt'], allowed }).state, 'other')
  assert.deepEqual(classifyPreview({ exit: 0, output: '', changed: ['pnpm-lock.yaml', 'app/package.json'], allowed }), { state: 'ok' })
})

test('a preview directory inside the workspace is refused before anything is written', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'depstate-guard-'))
  const attemptDir = path.join(root, 'previews', '1')
  assert.throws(
    () => runPreview({ attemptDir, workspaceRoot: root, group: 'G0', spec: { kind: 'refresh', exclude: [] }, base: { id: 'x' }, baseFiles: new Map(), projects }),
    err => err.exitCode === EXIT.REFUSED,
  )
  assert.ok(!fs.existsSync(attemptDir))
})

const attempt = (n, hash, baseHash = null) => ({ n, outcome: hash ? 'ok' : 'peer-conflict', previewHash: hash, basePreviewHash: baseHash })

test('chain: G0 first on the baseline; later groups on the approved predecessor', () => {
  const run = { groups: [] }
  assert.equal(resolveBase(run, 'G0', undefined, 'refresh'), 'baseline')
  assert.throws(() => resolveBase(run, 'G0', 'G9', 'refresh'), err => err.exitCode === EXIT.REFUSED)
  run.groups.push({ id: 'G0', base: 'baseline', state: 'previewed', attempts: [attempt(1, 'h0')], current: 1, approval: null })
  assert.throws(() => resolveBase(run, 'G1', undefined, 'set'), /isn't|is 'previewed'/)
  run.groups[0].state = 'approved'
  assert.equal(resolveBase(run, 'G1', undefined, 'set'), 'G0')
  assert.throws(() => resolveBase(run, 'G1', undefined, 'refresh'), /first group/)
  assert.throws(() => resolveBase(run, 'G0', 'G1', 'refresh'), /can't change/)
})

test('defer: a deferred G0 leaves the chain; the next group builds on the baseline', () => {
  const run = { groups: [{ id: 'G0', base: 'baseline', state: 'previewed', attempts: [attempt(1, 'h0')], current: 1, approval: null }] }
  assert.throws(() => resolveBase(run, 'G1', undefined, 'set'), /is 'previewed'/)
  const g = deferGroup(run, 'G0', 'not worth it now', 't')
  assert.equal(g.state, 'deferred')
  assert.deepEqual(g.deferral, { quote: 'not worth it now', previewHash: 'h0', attempt: 1, at: 't' })
  assert.equal(resolveBase(run, 'G1', undefined, 'set'), 'baseline')
  assert.equal(resolveBase(run, 'G1', 'baseline', 'set'), 'baseline')
  assert.throws(() => resolveBase(run, 'G1', 'G0', 'set'), /every earlier group is deferred/)
  assert.throws(() => resolveBase(run, 'G0', undefined, 'refresh'), /deferred/, 'a deferred group is not previewed again')
  assert.throws(() => resolveBase(run, 'G2', undefined, 'refresh'), /first group/, 'no second refresh either')
})

test('defer: a later group builds on the last group that is not deferred', () => {
  const run = {
    groups: [
      { id: 'G0', base: 'baseline', state: 'approved', attempts: [attempt(1, 'h0')], current: 1, approval: { previewHash: 'h0' } },
      { id: 'G1', base: 'G0', state: 'previewed', attempts: [attempt(1, 'h1', 'h0')], current: 1, approval: null },
    ],
  }
  deferGroup(run, 'G1', 'later', 't')
  assert.equal(resolveBase(run, 'G2', undefined, 'set'), 'G0')
})

test('defer: refused when approved or beyond, or when a later group exists', () => {
  for (const state of ['approved', 'validated', 'complete', 'rolled-back', 'deferred']) {
    const run = { groups: [{ id: 'G0', base: 'baseline', state, attempts: [attempt(1, 'h0')], current: 1, approval: null }] }
    assert.throws(() => deferGroup(run, 'G0', 'q', 't'), err => err.exitCode === EXIT.REFUSED, state)
    assert.equal(run.groups[0].state, state, `${state} is unchanged`)
  }
  const run = {
    groups: [
      { id: 'G0', base: 'baseline', state: 'previewed', attempts: [attempt(1, 'h0')], current: 1, approval: null },
      { id: 'G1', base: 'G0', state: 'needs-replan', attempts: [], current: null, approval: null },
    ],
  }
  assert.throws(() => deferGroup(run, 'G0', 'q', 't'), /later groups \(G1\)/)
  assert.throws(() => deferGroup(run, 'G9', 'q', 't'), /no group G9/)
  assert.equal(deferGroup(run, 'G1', 'q', 't').deferral.previewHash, null, 'a group without a preview can be deferred')
})

test('defer: deferral survives invalidation (rebaseline, re-preview, rollback) and chain refresh', () => {
  const run = {
    groups: [
      { id: 'G0', base: 'baseline', state: 'deferred', attempts: [attempt(1, 'h0')], current: 1, approval: null, deferral: { quote: 'q' } },
      { id: 'G1', base: 'baseline', state: 'approved', attempts: [attempt(1, 'h1')], current: 1, approval: { previewHash: 'h1' } },
    ],
  }
  assert.equal(refreshChain(run), false)
  invalidateAll(run, 'rebaseline')
  assert.deepEqual(run.groups.map(g => g.state), ['deferred', 'needs-replan'])
  assert.equal(run.groups[0].deferral.quote, 'q')
})

test('chain: a changed base, or a base no longer approved, puts later groups in needs-replan', () => {
  const run = {
    groups: [
      { id: 'G0', base: 'baseline', state: 'approved', attempts: [attempt(1, 'h0')], current: 1, approval: { previewHash: 'h0' } },
      { id: 'G1', base: 'G0', state: 'approved', attempts: [attempt(1, 'h1', 'h0')], current: 1, approval: { previewHash: 'h1' } },
      { id: 'G2', base: 'G1', state: 'previewed', attempts: [attempt(1, 'h2', 'h1')], current: 1, approval: null },
    ],
  }
  assert.equal(refreshChain(run), false)
  run.groups[0].attempts.push(attempt(2, 'h0b'))
  run.groups[0].current = 2
  assert.equal(refreshChain(run), true)
  assert.deepEqual(run.groups.map(g => g.state), ['approved', 'needs-replan', 'needs-replan'])
  assert.equal(run.groups[1].approval, null)
  invalidateAfter(run, -1, 'rebaseline')
  assert.equal(run.groups[0].state, 'needs-replan')
})
