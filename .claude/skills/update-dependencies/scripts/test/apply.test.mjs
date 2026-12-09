// Stage 5 integration tests: apply and restore on a disposable, installed fixture workspace,
// including partial failures and interruptions. The fixture stands in for ~/dev.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { test } from 'node:test'
import { PNPM, cloneNamed, pnpmAvailable, runHelper, sh, validationEnv, write } from './fixtures.mjs'

const skip = pnpmAvailable() ? false : 'pnpm 12.26.0 is not available'
const DEPENDENCY_FILES = ['app/package.json', 'lib/package.json', 'pnpm-lock.yaml']
const sha = file => createHash('sha256').update(fs.readFileSync(file)).digest('hex')

// A hash of everything except node_modules and the dependency files: what an apply or restore
// must never touch (.git included).
function outsideHash(root) {
  const h = createHash('sha256')
  const walk = rel => {
    for (const e of fs.readdirSync(path.join(root, rel), { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      const r = rel ? `${rel}/${e.name}` : e.name
      if (e.name === 'node_modules' || DEPENDENCY_FILES.includes(r)) continue
      if (e.isSymbolicLink()) h.update(`L ${r} ${fs.readlinkSync(path.join(root, r))}\n`)
      else if (e.isDirectory()) walk(r)
      else h.update(`F ${r} ${sha(path.join(root, r))}\n`)
    }
  }
  walk('')
  return h.digest('hex')
}

// An installed fixture with pre-existing changes, a baseline validation, and G0 approved
// (and validated unless validate is false).
function ready({ validate = true } = {}) {
  const f = cloneNamed('apply', 'apply')
  sh(PNPM, ['install', '--frozen-lockfile'], { cwd: f.root })
  fs.appendFileSync(path.join(f.root, 'notes.md'), 'my uncommitted edit\n')
  const lib = JSON.parse(fs.readFileSync(path.join(f.root, 'lib', 'package.json'), 'utf8'))
  fs.writeFileSync(path.join(f.root, 'lib', 'package.json'), `${JSON.stringify({ ...lib, description: 'my uncommitted change' }, null, 2)}\n`)
  assert.equal(runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state }).status, 0)
  const h = (args, env = {}) => runHelper([...args, '--run', 'r1', '--json'], { state: f.state, env: { ...validationEnv(), ...env } })
  const specFile = path.join(f.work, 'g0.json')
  fs.writeFileSync(specFile, JSON.stringify({ kind: 'refresh' }))
  const planFile = path.join(f.work, 'plan.md')
  fs.writeFileSync(planFile, 'G0: routine refresh')
  assert.equal(h(['validate', 'base', '--state', 'baseline']).status, 0)
  const p = h(['preview', 'G0', '--spec', specFile, '--no-metadata'])
  assert.equal(p.status, 0, p.stderr)
  const v = String(h(['plan', 'record', '--file', planFile]).json.version)
  assert.equal(h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', v, '--quote', 'apply G0']).status, 0)
  if (validate) assert.equal(h(['validate', 'g0', '--state', 'state:G0', '--against', 'base']).status, 0)
  const baselineFiles = Object.fromEntries(DEPENDENCY_FILES.map(r => [r, sha(path.join(f.root, r))]))
  const previewFiles = Object.fromEntries(DEPENDENCY_FILES.map(r => [r, sha(path.join(p.json.dir, 'ws', r))]))
  const files = () => Object.fromEntries(DEPENDENCY_FILES.map(r => [r, sha(path.join(f.root, r))]))
  const debugLink = () => fs.readlinkSync(path.join(f.root, 'app', 'node_modules', 'debug'))
  const opOf = () => h(['status']).json.operations.at(-1)
  return { ...f, h, p, baselineFiles, previewFiles, files, debugLink, opOf, notes: sha(path.join(f.root, 'notes.md')), outside: outsideHash(f.root), debugBefore: fs.readlinkSync(path.join(f.root, 'app', 'node_modules', 'debug')) }
}

const restore = (t, to = 'baseline') => {
  const plan = t.h(['restore-plan', '--to', to])
  assert.equal(plan.status, 0, JSON.stringify(plan.json))
  const r = t.h(['restore', '--to', to, '--token', plan.json.token])
  assert.equal(r.status, 0, JSON.stringify(r.json))
  return r
}

test('apply: the approved files and nothing else; postcheck; the owned state checks clean', { skip }, () => {
  const t = ready()
  const a = t.h(['apply', 'G0'])
  assert.equal(a.status, 0, JSON.stringify(a.json))
  assert.equal(a.json.state, 'complete')
  assert.ok(a.json.postcheck.checks.every(c => c.ok))
  assert.deepEqual(t.files(), t.previewFiles, 'the dependency files are byte-identical to the approved preview')
  assert.match(t.debugLink(), /debug@4\.4\.3/)
  assert.equal(outsideHash(t.root), t.outside, 'nothing outside the dependency files and node_modules changed (.git included)')
  assert.equal(sha(path.join(t.root, 'notes.md')), t.notes, 'the pre-existing edit is untouched')
  assert.equal(JSON.parse(fs.readFileSync(path.join(t.root, 'lib', 'package.json'), 'utf8')).description, 'my uncommitted change', 'the pre-existing change in a dependency file is kept')
  const check = t.h(['check'])
  assert.equal(check.json.against, 'state:G0')
  assert.deepEqual(check.json.differences, [])
  const s = t.h(['status']).json
  assert.equal(s.groups[0].state, 'complete')
  assert.equal(s.operations.at(-1).status, 'complete')
  assert.equal(t.h(['apply', 'G0']).status, 3, 'a complete group is not applied again')
})

test('defer: G0 deferred, G1 previewed on the baseline, validated, applied and restored; G0 never lands', { skip }, () => {
  const f = cloneNamed('apply', 'apply-defer')
  sh(PNPM, ['install', '--frozen-lockfile'], { cwd: f.root })
  assert.equal(runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state }).status, 0)
  const h = (args, env = {}) => runHelper([...args, '--run', 'r1', '--json'], { state: f.state, env: { ...validationEnv(), ...env } })
  const spec = (name, body) => { const p = path.join(f.work, `${name}.json`); fs.writeFileSync(p, JSON.stringify(body)); return p }
  const files = () => Object.fromEntries(DEPENDENCY_FILES.map(r => [r, sha(path.join(f.root, r))]))
  const baseline = files()
  const debugBefore = fs.readlinkSync(path.join(f.root, 'app', 'node_modules', 'debug'))
  const outside = outsideHash(f.root)

  const g0 = h(['preview', 'G0', '--spec', spec('g0', { kind: 'refresh' }), '--no-metadata'])
  assert.equal(g0.status, 0, g0.stderr)
  assert.ok(g0.json.summary.direct > 0, 'the refresh would move something (debug)')
  const g1spec = spec('g1', { kind: 'set', changes: [{ project: 'lib', package: 'ms', version: '2.1.3' }] })
  assert.equal(h(['preview', 'G1', '--spec', g1spec, '--no-metadata']).status, 3, 'G1 is blocked while G0 is only previewed')

  assert.equal(h(['defer', 'G0']).status, 2, 'a deferral needs the user\'s words')
  const d = h(['defer', 'G0', '--quote', 'not worth the validation overhead'])
  assert.equal(d.status, 0, d.stderr)
  assert.equal(d.json.state, 'deferred')
  assert.equal(d.json.deferral.previewHash, g0.json.previewHash)
  assert.equal(h(['defer', 'G0', '--quote', 'again']).status, 3, 'already deferred')
  assert.equal(h(['preview', 'G0', '--spec', spec('g0', { kind: 'refresh' }), '--no-metadata']).status, 3, 'a deferred group is not previewed again')
  const planFile = path.join(f.work, 'plan.md')
  fs.writeFileSync(planFile, 'G0 deferred; G1: ms 2.1.3 in lib')

  const g1 = h(['preview', 'G1', '--spec', g1spec, '--no-metadata'])
  assert.equal(g1.status, 0, g1.stderr)
  const s1 = h(['status']).json
  assert.deepEqual(s1.groups.map(g => [g.id, g.base, g.state]), [['G0', 'baseline', 'deferred'], ['G1', 'baseline', 'previewed']])
  assert.equal(h(['approve', 'G0', '--preview', g0.json.previewHash, '--plan', '1', '--quote', 'x']).status, 3, 'a deferred group is not approved')
  const v = String(h(['plan', 'record', '--file', planFile]).json.version)
  assert.equal(h(['approve', 'G1', '--preview', g1.json.previewHash, '--plan', v, '--quote', 'apply G1']).status, 0)
  assert.equal(h(['validate', 'base', '--state', 'baseline']).status, 0)
  assert.equal(h(['validate', 'g1', '--state', 'state:G1', '--against', 'base']).status, 0)

  const a = h(['apply', 'G1'])
  assert.equal(a.status, 0, JSON.stringify(a.json))
  assert.equal(a.json.state, 'complete')
  const previewFiles = Object.fromEntries(DEPENDENCY_FILES.map(r => [r, sha(path.join(g1.json.dir, 'ws', r))]))
  assert.deepEqual(files(), previewFiles, 'the dependency files are byte-identical to the G1 preview')
  assert.equal(fs.readlinkSync(path.join(f.root, 'app', 'node_modules', 'debug')), debugBefore, 'G0\'s refresh of debug did not land')
  assert.equal(outsideHash(f.root), outside)
  assert.equal(h(['status']).json.groups[0].state, 'deferred')

  const r = restore({ h }, 'checkpoint:G1')
  assert.equal(r.status, 0)
  assert.deepEqual(files(), baseline, 'restoring G1\'s checkpoint returns the baseline exactly')
  assert.deepEqual(h(['status']).json.groups.map(g => g.state), ['deferred', 'rolled-back'])
})

test('restore after a complete apply returns the baseline exactly, pre-existing changes included', { skip }, () => {
  const t = ready()
  t.h(['apply', 'G0'])
  const plan = t.h(['restore-plan', '--to', 'baseline'])
  assert.deepEqual(plan.json.undo, ['G0'])
  assert.deepEqual(plan.json.actions.map(a => [a.rel, a.action]).sort(), DEPENDENCY_FILES.map(r => [r, 'restore']).sort())
  assert.equal(t.h(['restore', '--to', 'baseline', '--token', 'wrong']).status, 4, 'a wrong token is refused')
  const r = t.h(['restore', '--to', 'baseline', '--token', plan.json.token])
  assert.equal(r.status, 0, JSON.stringify(r.json))
  assert.deepEqual(t.files(), t.baselineFiles)
  assert.equal(t.debugLink(), t.debugBefore)
  assert.equal(outsideHash(t.root), t.outside)
  assert.ok(r.json.newOrphans.some(d => d.startsWith('debug@4.4.3')), 'the replaced version stays as an orphan')
  const s = t.h(['status']).json
  assert.equal(s.groups[0].state, 'rolled-back')
  const check = t.h(['check'])
  assert.equal(check.json.against, 'baseline')
  assert.deepEqual(check.json.differences, [], 'orphans the run created are not differences')
  assert.equal(t.h(['restore-plan', '--to', 'baseline']).status, 3, 'nothing left to undo')
})

test('apply refuses: not validated, a stale approval, a changed workspace; nothing is written', { skip }, () => {
  const t = ready({ validate: false })
  assert.equal(t.h(['apply', 'G0']).status, 3, 'approved but not validated')
  assert.equal(t.h(['validate', 'g0', '--state', 'state:G0', '--against', 'base']).status, 0)
  const planFile = path.join(t.work, 'plan2.md')
  fs.writeFileSync(planFile, 'a new plan version')
  t.h(['plan', 'record', '--file', planFile])
  assert.equal(t.h(['apply', 'G0']).status, 3, 'the approval was bound to the superseded plan')
  const v = String(t.h(['status']).json.plans.at(-1).version)
  t.h(['approve', 'G0', '--preview', t.p.json.previewHash, '--plan', v, '--quote', 'again'])
  t.h(['validate', 'g0b', '--state', 'state:G0', '--against', 'base'])
  fs.appendFileSync(path.join(t.root, 'notes.md'), 'edited again\n')
  const r = t.h(['apply', 'G0'])
  assert.equal(r.status, 4, 'an unexpected change in the workspace stops the apply')
  assert.match(r.json.error, /notes\.md/)
  assert.deepEqual(t.files(), t.baselineFiles, 'nothing was written')
  assert.ok(!fs.existsSync(path.join(t.state, 'r1', 'journal')), 'no operation was started')
})

test('an interrupted apply blocks other commands and resumes; a file changed meanwhile stops the resume', { skip }, () => {
  const t = ready()
  const a = t.h(['apply', 'G0'], { DEPSTATE_FAULT: 'apply:after-entry-0' })
  assert.equal(a.status, 3)
  const op = t.opOf()
  assert.deepEqual([op.status, t.h(['status']).json.groups[0].state], ['applying', 'applying'])
  const written = Object.entries(t.files()).filter(([r, s]) => s === t.previewFiles[r]).map(([r]) => r)
  assert.equal(written.length, 1, 'exactly one file was written before the interruption')
  assert.equal(t.h(['apply', 'G0']).status, 3, 'a new apply is refused')
  assert.equal(t.h(['validate', 'x', '--state', 'baseline']).status, 3, 'other commands are refused')
  const pending = DEPENDENCY_FILES.find(r => !written.includes(r))
  const original = fs.readFileSync(path.join(t.root, pending))
  fs.appendFileSync(path.join(t.root, pending), ' ')
  assert.equal(t.h(['apply', 'G0', '--resume', op.opId]).status, 4, 'a file changed after the interruption is never rewritten blindly')
  fs.writeFileSync(path.join(t.root, pending), original)
  const r = t.h(['apply', 'G0', '--resume', op.opId])
  assert.equal(r.status, 0, JSON.stringify(r.json))
  assert.deepEqual(t.files(), t.previewFiles)
  assert.equal(t.h(['status']).json.groups[0].state, 'complete')
})

test('an interruption after a rename but before the journal update resumes without rewriting', { skip }, () => {
  const t = ready()
  assert.equal(t.h(['apply', 'G0'], { DEPSTATE_FAULT: 'apply:after-rename-1' }).status, 3)
  const r = t.h(['apply', 'G0', '--resume', t.opOf().opId])
  assert.equal(r.status, 0, JSON.stringify(r.json))
  assert.deepEqual(t.files(), t.previewFiles)
})

test('an interrupted apply can be restored instead of resumed', { skip }, () => {
  const t = ready()
  t.h(['apply', 'G0'], { DEPSTATE_FAULT: 'apply:after-entry-0' })
  const plan = t.h(['restore-plan', '--to', 'baseline'])
  assert.equal(plan.status, 0, JSON.stringify(plan.json))
  assert.equal(plan.json.actions.length, 1, 'only the one written file needs restoring')
  restore(t)
  assert.deepEqual(t.files(), t.baselineFiles)
  assert.equal(t.debugLink(), t.debugBefore)
  assert.equal(t.h(['status']).json.groups[0].state, 'rolled-back')
})

test('a failed install is captured as partial; retry after the cause is resolved, or restore', { skip }, () => {
  // A pnpm that fails the frozen install the way an unapproved build script does (Q9), and
  // passes every other command to the real binary.
  const real = fs.realpathSync(PNPM.startsWith('/') ? PNPM : sh('sh', ['-c', `command -v ${PNPM}`]).stdout.trim())
  for (const recovery of ['retry', 'restore']) {
    const t = ready()
    const wrapper = path.join(t.work, 'fake-pnpm')
    write(wrapper, `#!/bin/sh\nfor a in "$@"; do [ "$a" = "--lockfile-only" ] && exec "${real}" "$@"; done\nif [ "$1" = "install" ] && [ "$2" = "--frozen-lockfile" ]; then echo " ERR_PNPM_IGNORED_BUILDS  Ignored build scripts: fake-package"; exit 1; fi\nexec "${real}" "$@"\n`)
    fs.chmodSync(wrapper, 0o755)
    const ws = fs.readFileSync(path.join(t.root, 'pnpm-workspace.yaml'))
    const a = t.h(['apply', 'G0'], { DEPSTATE_PNPM: wrapper })
    assert.equal(a.status, 1, JSON.stringify(a.json))
    assert.deepEqual([a.json.state, a.json.cause, a.json.filesMatchTarget], ['partial', 'build-approval', true])
    assert.ok(fs.existsSync(path.join(t.state, 'r1', a.json.capture, 'state.json')), 'the state was captured')
    assert.deepEqual(fs.readFileSync(path.join(t.root, 'pnpm-workspace.yaml')), ws, 'no permission was changed')
    assert.equal(t.h(['preview', 'G1', '--spec', path.join(t.work, 'g0.json')]).status, 3, 'other work waits for recovery')
    if (recovery === 'retry') {
      const r = t.h(['apply', 'G0', '--retry-install'])
      assert.equal(r.status, 0, JSON.stringify(r.json))
      assert.equal(t.h(['status']).json.groups[0].state, 'complete')
      assert.match(t.debugLink(), /debug@4\.4\.3/)
    } else {
      restore(t)
      assert.deepEqual(t.files(), t.baselineFiles)
      assert.equal(t.debugLink(), t.debugBefore)
    }
  }
})

test('an interruption during the install: capture-partial, then retry', { skip }, () => {
  const t = ready()
  assert.equal(t.h(['apply', 'G0'], { DEPSTATE_FAULT: 'apply:before-install' }).status, 3)
  assert.equal(t.h(['capture-partial', 'G0']).status, 0)
  assert.equal(t.h(['status']).json.groups[0].state, 'partial')
  assert.equal(t.h(['apply', 'G0', '--retry-install']).status, 0)
  assert.equal(t.h(['status']).json.groups[0].state, 'complete')
})

test('an interrupted restore resumes from its journal', { skip }, () => {
  const t = ready()
  t.h(['apply', 'G0'])
  const plan = t.h(['restore-plan', '--to', 'baseline'])
  assert.equal(t.h(['restore', '--to', 'baseline', '--token', plan.json.token], { DEPSTATE_FAULT: 'restore:after-entry-0' }).status, 3)
  const op = t.opOf()
  assert.deepEqual([op.kind, op.status], ['restore', 'restoring'])
  assert.equal(t.h(['restore-plan', '--to', 'baseline']).status, 3, 'a new plan waits for the unfinished restore')
  const r = t.h(['restore', '--resume', op.opId])
  assert.equal(r.status, 0, JSON.stringify(r.json))
  assert.deepEqual(t.files(), t.baselineFiles)
  assert.equal(t.h(['status']).json.groups[0].state, 'rolled-back')
})

test('a failed postcheck stops the run and leaves restore as the way back', { skip }, () => {
  const t = ready()
  // The clean rehearsal now has a link ~/dev won't get: the installed-links check must fail.
  fs.symlinkSync('../../lib', path.join(t.state, 'r1', 'validation', 'g0', 'ws', 'app', 'node_modules', 'extra'))
  const a = t.h(['apply', 'G0'])
  assert.equal(a.status, 1)
  assert.equal(a.json.state, 'postcheck-failed')
  assert.deepEqual(a.json.postcheck.checks.filter(c => !c.ok).map(c => c.name), ['installed-links'])
  assert.equal(t.h(['validate', 'x', '--state', 'baseline']).status, 3)
  restore(t)
  assert.deepEqual(t.files(), t.baselineFiles)
})

test('a restore plan refuses a file changed after the apply', { skip }, () => {
  const t = ready()
  t.h(['apply', 'G0'])
  fs.appendFileSync(path.join(t.root, 'app', 'package.json'), ' ')
  const plan = t.h(['restore-plan', '--to', 'baseline'])
  assert.equal(plan.status, 4)
  assert.equal(plan.json.token, null)
  assert.deepEqual(plan.json.actions.filter(a => a.action === 'refuse').map(a => a.rel), ['app/package.json'])
})
