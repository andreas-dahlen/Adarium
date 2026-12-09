// Stage 6 integration tests: validation workspaces and verdicts on the `validation` and
// `build-approval` fixtures. Validation workspaces use the isolated test store; the fixture
// workspace itself must never be written.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { test } from 'node:test'
import { cloneNamed, pnpmAvailable, runHelper, treeHash, validationEnv, write } from './fixtures.mjs'

const skip = pnpmAvailable() ? false : 'pnpm 12.26.0 is not available'

function setup(name = 'validation') {
  const f = cloneNamed(name, `v-${name}`)
  const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state })
  assert.equal(r.status, 0, r.stderr)
  const h = (args, env = {}) => runHelper([...args, '--run', 'r1', '--json'], { state: f.state, env: { ...validationEnv(), ...env } })
  const spec = (label, value) => {
    const file = path.join(f.work, `${label}.json`)
    fs.writeFileSync(file, JSON.stringify(value))
    return file
  }
  const results = label => JSON.parse(fs.readFileSync(path.join(f.state, 'r1', 'validation', label, 'results.json'), 'utf8'))
  let planN = 0
  const plan = () => {
    const file = path.join(f.work, `plan-${planN++}.md`)
    fs.writeFileSync(file, `plan ${planN}`)
    const r = h(['plan', 'record', '--file', file])
    assert.equal(r.status, 0, r.stderr)
    return String(r.json.version)
  }
  // Previews g, records a new plan version showing every group, and approves them all under it.
  const approve = (g, specValue) => {
    const p = h(['preview', g, '--spec', spec(g, specValue), '--no-metadata'])
    assert.equal(p.status, 0, p.stderr)
    const v = plan()
    for (const grp of h(['status']).json.groups) {
      if (grp.state === 'previewed') assert.equal(h(['approve', grp.id, '--preview', grp.preview.hash, '--plan', v, '--quote', 'approved for the test']).status, 0)
    }
  }
  return { ...f, h, spec, results, approve, plan, before: treeHash(f.root) }
}

const outcomes = r => Object.fromEntries(r.matrix.map(c => [`${c.project}:${c.target}`, c.outcome]))

test('baseline validation: rehearsal, boundary and the expected matrix; nothing written in the workspace', { skip }, () => {
  const t = setup()
  const v = t.h(['validate', 'base', '--state', 'baseline'])
  assert.equal(v.status, 0, v.stderr)
  assert.equal(v.json.boundaryOk, true)
  assert.equal(v.json.boundary.nx, 'not applicable (no Nx in this workspace)')
  const r = t.results('base')
  assert.deepEqual(outcomes(r), {
    'app:test': 'pass', 'app:lint': 'fail', 'app:knip': 'fail', 'app:build': 'pass',
    'lib:type': 'pass', 'lib:test': 'pass', 'tools:test': 'no-coverage', 'tools:build': 'pass',
  })
  assert.equal(r.rehearsal.exit, 0)
  assert.equal(r.workspaceUntouched, true)
  assert.ok(r.boundary.noEscape.environment.includes('PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN'))
  assert.ok(r.limits.some(l => l.includes('.env')))
  assert.ok(fs.existsSync(path.join(t.state, 'r1', 'validation', 'base', 'logs', 'app.knip.log')))
  assert.ok(fs.existsSync(path.join(t.state, 'r1', 'validation', 'base', 'ws', 'app', 'dist', 'out.txt')), 'build wrote inside the validation workspace')
  assert.ok(!fs.existsSync(path.join(t.root, 'app', 'dist')), '...and not in the workspace')
  assert.equal(treeHash(t.root), t.before)
  assert.equal(t.h(['validate', 'base', '--state', 'baseline']).status, 3, 'a label is never reused')
})

test('a group with only unchanged known failures is validated, and they are listed as known failures', { skip }, () => {
  const t = setup()
  t.h(['validate', 'base', '--state', 'baseline'])
  t.approve('G0', { kind: 'refresh', exclude: ['debug'] })
  const v = t.h(['validate', 'g0', '--state', 'state:G0', '--against', 'base'])
  assert.equal(v.status, 0, v.stderr)
  assert.equal(v.json.groupState, 'validated')
  assert.equal(v.json.comparison.verdict, 'validated')
  assert.deepEqual(v.json.comparison.knownFailures, ['app:knip', 'app:lint'])
  assert.equal(v.json.comparison.summary['known-failure-unchanged'], 2)
  assert.ok(!('pass' in v.json.comparison.summary) || v.json.comparison.summary.pass === 5, 'known failures are not counted as passes')
  const s = t.h(['status'])
  assert.equal(s.json.groups[0].state, 'validated')
  const c = t.h(['compare', 'base', 'g0'])
  assert.equal(c.json.verdict, 'validated')
  assert.equal(treeHash(t.root), t.before)
})

test('a changed failure fails validation, with both signatures shown', { skip }, () => {
  const t = setup()
  t.h(['validate', 'base', '--state', 'baseline'])
  t.approve('G0', { kind: 'refresh' })
  const v = t.h(['validate', 'g0', '--state', 'state:G0', '--against', 'base'])
  assert.equal(v.status, 1)
  assert.equal(v.json.groupState, 'validation-failed')
  assert.deepEqual(v.json.comparison.against, ['app:knip'])
  const knip = t.results('g0').comparison.cells.find(c => c.target === 'app:knip')
  assert.equal(knip.verdict, 'changed-failure')
  assert.match(knip.baselineSignature.join('\n'), /debug 4\.3\.4/)
  assert.doesNotMatch(knip.nowSignature.join('\n'), /debug 4\.3\.4/)
  assert.equal(treeHash(t.root), t.before)
})

test('a regression in a later group fails validation', { skip }, () => {
  const t = setup()
  t.h(['validate', 'base', '--state', 'baseline'])
  t.approve('G0', { kind: 'refresh', exclude: ['debug'] })
  t.approve('G1', { kind: 'set', changes: [{ project: 'lib', package: 'is-number', version: '6.0.0' }] })
  const v = t.h(['validate', 'g1', '--state', 'state:G1', '--against', 'base'])
  assert.equal(v.status, 1)
  assert.deepEqual(v.json.comparison.against, ['lib:test'])
  assert.equal(t.results('g1').comparison.cells.find(c => c.target === 'lib:test').verdict, 'regression')
})

test('a target that changes a protected input makes the run invalid', { skip }, () => {
  const t = setup()
  write(path.join(t.root, 'tools', 'MUTATE'), 'x')
  assert.equal(t.h(['validate', 'base', '--state', 'baseline']).status, 4, 'an unacknowledged change in the workspace blocks validation')
  assert.equal(t.h(['ack', 'tools/MUTATE', '--reason', 'test marker']).status, 0)
  const v = t.h(['validate', 'base', '--state', 'baseline'])
  assert.equal(v.status, 1)
  assert.equal(v.json.boundaryOk, false)
  assert.equal(outcomes(t.results('base'))['tools:build'], 'invalid')
})

test('guards: group state, missing baseline comparison, changed workspace', { skip }, () => {
  const t = setup()
  t.h(['validate', 'base', '--state', 'baseline'])
  const p = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh', exclude: ['debug'] }), '--no-metadata'])
  assert.equal(t.h(['validate', 'g0', '--state', 'state:G0', '--against', 'base']).status, 3, 'not approved yet')
  t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', t.plan(), '--quote', 'ok'])
  assert.equal(t.h(['validate', 'g0', '--state', 'state:G0']).status, 2, 'a group needs --against')
  t.h(['validate', 'g0x', '--state', 'state:G0', '--against', 'base'])
  assert.equal(t.h(['validate', 'g0y', '--state', 'state:G0', '--against', 'g0x']).status, 3, '--against must be a baseline run')
  fs.appendFileSync(path.join(t.root, 'app', 'test.js'), '\n')
  assert.equal(t.h(['validate', 'g0z', '--state', 'state:G0', '--against', 'base']).status, 4)
})

test('the boundary check catches extra store directories, escaping links and node_modules above the workspace', { skip }, () => {
  const t = setup()
  t.h(['validate', 'base', '--state', 'baseline'])
  assert.equal(t.h(['vws', 'verify', 'base']).status, 0)
  const ws = path.join(t.state, 'r1', 'validation', 'base', 'ws')
  fs.mkdirSync(path.join(ws, 'node_modules', '.pnpm', 'orphan@1.0.0'))
  fs.symlinkSync('/tmp', path.join(ws, 'app', 'node_modules', 'escape'))
  fs.mkdirSync(path.join(t.work, 'node_modules'))
  const v = t.h(['vws', 'verify', 'base'])
  assert.equal(v.status, 1)
  const problems = JSON.stringify(v.json.boundary)
  assert.match(problems, /store directories beyond the lockfile: orphan@1\.0\.0/)
  assert.match(problems, /symlink app\/node_modules\/escape resolves outside/)
  assert.match(problems, /node_modules above the workspace/)
})

test('a rehearsal that needs a build approval fails cleanly, approving nothing', { skip }, () => {
  const t = setup('build-approval')
  const v = t.h(['validate', 'base', '--state', 'baseline'])
  assert.equal(v.status, 1)
  assert.equal(v.json.rehearsal.cause, 'build-approval')
  const ws = path.join(t.state, 'r1', 'validation', 'base', 'ws')
  assert.equal(fs.readFileSync(path.join(ws, 'pnpm-workspace.yaml'), 'utf8'), fs.readFileSync(path.join(t.root, 'pnpm-workspace.yaml'), 'utf8'))
  assert.equal(treeHash(t.root), t.before)
})

test('generation steps: declared writes are accepted, any other write invalidates', { skip }, () => {
  const step = writes => JSON.stringify([{ id: 'gen', applies: ['app/build.js'], commands: [['node', ['-e', "require('fs').writeFileSync('app/gen.txt', 'x')"]]], writes }])
  const t = setup()
  const ok = t.h(['validate', 'base', '--state', 'baseline'], { DEPSTATE_TEST_GENERATION: step(['app/gen.txt']) })
  assert.equal(ok.status, 0, ok.stderr)
  assert.deepEqual(ok.json.generation.map(g => g.state), ['ok'])
  const bad = t.h(['validate', 'base2', '--state', 'baseline'], { DEPSTATE_TEST_GENERATION: step(['other/']) })
  assert.equal(bad.status, 1)
  assert.deepEqual(bad.json.generation.map(g => [g.state, g.outside]), [['invalid', ['app/gen.txt']]])
})

test('vws: run one target, and discard the copy while keeping its results', { skip }, () => {
  const t = setup()
  t.h(['validate', 'base', '--state', 'baseline'])
  const r = t.h(['vws', 'run', 'base', 'lib:test'])
  assert.equal(r.json.outcome, 'pass')
  const d = t.h(['vws', 'discard', 'base'])
  assert.equal(d.status, 0)
  assert.ok(!fs.existsSync(path.join(t.state, 'r1', 'validation', 'base', 'ws')))
  assert.ok(fs.existsSync(path.join(t.state, 'r1', 'validation', 'base', 'results.json')))
})
