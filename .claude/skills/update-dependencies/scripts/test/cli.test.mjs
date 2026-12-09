// Integration tests: the helper as a subprocess against disposable fixture workspaces.
// Needs pnpm 12.26.0 (DEPSTATE_PNPM or `pnpm` on PATH) and, the first time, the network.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { test } from 'node:test'
import { cloneFixture, pnpmAvailable, runHelper, treeHash, updatedDependencyFiles, write } from './fixtures.mjs'

const skip = pnpmAvailable() ? false : 'pnpm 12.26.0 is not available'
const kinds = r => r.json.differences.map(d => `${d.kind} ${d.path}`).sort()

// A fixture with a completed init. Returns the fixture plus the run directory.
function initialised(label, prepare) {
  const f = cloneFixture(label)
  if (prepare) prepare(f.root)
  const before = treeHash(f.root)
  const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state })
  assert.equal(r.status, 0, r.stderr)
  assert.equal(treeHash(f.root), before, 'init wrote nothing in the workspace')
  return { ...f, runDir: path.join(f.state, 'r1'), init: r.json }
}

test('clean baseline capture: ready run, intact state, no differences, nothing written', { skip }, () => {
  const f = initialised('clean')
  const run = JSON.parse(fs.readFileSync(path.join(f.runDir, 'run.json'), 'utf8'))
  assert.equal(run.status, 'ready')
  assert.ok(!fs.existsSync(path.join(f.runDir, 'lock')), 'the lock is released')
  const record = JSON.parse(fs.readFileSync(path.join(f.runDir, 'baseline', 'record.json'), 'utf8'))
  assert.deepEqual(record.inventory.A, ['.', 'app', 'lib'])
  assert.deepEqual(record.inventory.outside, ['vendor/local-pkg'])
  assert.equal(record.dependencyFiles['vendor/local-pkg/package.json'].git, 'ignored')
  assert.equal(record.dependencyFiles['.npmrc'].type, 'absent')
  assert.equal(record.fileTargets[0].dir, 'vendor/local-pkg')
  assert.equal(record.sync.state, 'in-sync')
  assert.deepEqual(record.leftovers.orphanStoreDirs, [])
  for (const [rel, d] of Object.entries(record.dependencyFiles)) {
    if (d.type === 'file') assert.ok(fs.existsSync(path.join(f.runDir, 'baseline', 'files', rel)), `copy of ${rel}`)
  }
  const before = treeHash(f.root)
  assert.equal(runHelper(['status', '--run', 'r1', '--json'], { state: f.state }).json.integrity, 'ok')
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(c.status, 0)
  assert.deepEqual(c.json.differences, [])
  assert.equal(treeHash(f.root), before, 'status and check wrote nothing')
})

test('existing run state is never overwritten', { skip }, () => {
  const f = initialised('exists')
  const before = treeHash(f.state)
  const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state })
  assert.equal(r.status, 3)
  assert.match(r.json.error, /already exists/)
  assert.equal(treeHash(f.state), before)
})

test('pre-existing dirty files are recorded, and only their later changes are reported', { skip }, () => {
  const f = initialised('dirty', root => {
    fs.appendFileSync(path.join(root, 'README.md'), 'local edit\n')
    write(path.join(root, 'notes.txt'), 'untracked\n')
    const lib = JSON.parse(fs.readFileSync(path.join(root, 'lib', 'package.json'), 'utf8'))
    fs.writeFileSync(path.join(root, 'lib', 'package.json'), `${JSON.stringify({ ...lib, description: 'dirty' }, null, 2)}\n`)
  })
  const record = JSON.parse(fs.readFileSync(path.join(f.runDir, 'baseline', 'record.json'), 'utf8'))
  assert.deepEqual(Object.keys(record.dirty).sort(), ['README.md', 'lib/package.json', 'notes.txt'])
  assert.equal(record.dependencyFiles['lib/package.json'].git, 'tracked-modified')
  assert.equal(runHelper(['check', '--run', 'r1', '--json'], { state: f.state }).status, 0, 'still dirty, unchanged: no difference')
  fs.appendFileSync(path.join(f.root, 'README.md'), 'edited again\n')
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(c.status, 1)
  assert.deepEqual(kinds(c), ['pre-existing-dirty README.md'])
})

test('missing and changed files are detected', { skip }, () => {
  const f = initialised('changed')
  fs.appendFileSync(path.join(f.root, 'app', 'package.json'), ' ')
  fs.rmSync(path.join(f.root, 'lib', 'index.js'))
  fs.rmSync(path.join(f.root, 'pnpm-workspace.yaml'))
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(c.status, 1)
  assert.deepEqual(kinds(c), ['dependency-file app/package.json', 'dependency-file pnpm-workspace.yaml', 'new-change lib/index.js'])
})

test('file: targets: a missing or drifted target refuses init; a later change is detected', { skip }, () => {
  const missing = cloneFixture('target-missing')
  fs.rmSync(path.join(missing.root, 'vendor'), { recursive: true })
  const r1 = runHelper(['init', '--root', missing.root, '--run-id', 'r1', '--json'], { state: missing.state })
  assert.equal(r1.status, 4, r1.stderr)
  assert.ok(!fs.existsSync(path.join(missing.state, 'r1')), 'a refused init creates no run')

  const drifted = cloneFixture('target-drift')
  write(path.join(drifted.root, 'vendor', 'local-pkg', 'package.json'), JSON.stringify({ name: 'local-pkg', version: '0.1.0', dependencies: { ms: '^2.1.1' } }))
  const r2 = runHelper(['init', '--root', drifted.root, '--run-id', 'r1', '--json'], { state: drifted.state })
  assert.equal(r2.status, 4)
  assert.equal(r2.json.details.state, 'file-target-drift')

  const f = initialised('target-change')
  write(path.join(f.root, 'vendor', 'local-pkg', 'package.json'), JSON.stringify({ name: 'local-pkg', version: '0.2.0', main: 'index.js', dependencies: { ms: '^2.1.1' } }))
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.deepEqual(kinds(c), ['dependency-file vendor/local-pkg/package.json', 'file-target vendor/local-pkg/package.json'])
})

test('changed installed links are detected', { skip }, () => {
  const f = initialised('links')
  const link = path.join(f.root, 'app', 'node_modules', 'debug')
  const target = fs.readlinkSync(link)
  fs.rmSync(link)
  fs.symlinkSync(target.replace(/debug@[^/]+/, 'ms@2.1.2').replace(/node_modules\/debug$/, 'node_modules/ms'), link)
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(c.status, 1)
  assert.deepEqual(kinds(c), ['installed app/node_modules/debug'])
})

test('leftovers are recorded at baseline: real directories, dangling links, orphans, nested stores', { skip }, () => {
  const f = initialised('leftovers', root => {
    write(path.join(root, 'app', 'node_modules', 'phantom', 'package.json'), '{"name":"phantom","version":"1.0.0"}')
    fs.mkdirSync(path.join(root, 'node_modules', '.pnpm', 'orphan@1.0.0', 'node_modules', 'orphan'), { recursive: true })
    fs.symlinkSync('../ghost@1.0.0/node_modules/ghost', path.join(root, 'node_modules', '.pnpm', 'node_modules', 'ghost'))
    fs.mkdirSync(path.join(root, 'lib', 'node_modules', '.pnpm', 'old@1.0.0'), { recursive: true })
  })
  const l = JSON.parse(fs.readFileSync(path.join(f.runDir, 'baseline', 'record.json'), 'utf8')).leftovers
  assert.deepEqual(l.realEntries, ['app/node_modules/phantom'])
  assert.deepEqual(l.danglingLinks, ['node_modules/.pnpm/node_modules/ghost'])
  assert.deepEqual(l.orphanStoreDirs, ['orphan@1.0.0'])
  assert.deepEqual(l.nestedStores, [{ path: 'lib/node_modules/.pnpm', entries: 1 }])
  assert.deepEqual(l.missingStoreDirs, [])
  assert.equal(runHelper(['check', '--run', 'r1', '--json'], { state: f.state }).status, 0, 'recorded leftovers are not differences')
  fs.rmSync(path.join(f.root, 'node_modules', '.pnpm', 'orphan@1.0.0'), { recursive: true })
  assert.deepEqual(kinds(runHelper(['check', '--run', 'r1', '--json'], { state: f.state })), ['installed node_modules/.pnpm/orphan@1.0.0'])
})

test('a malformed or unexpected .modules.yaml fails closed: no run, nothing written', { skip }, () => {
  for (const [label, text] of [['not-json', '{"layoutVersion": 5,'], ['other-pnpm', null]]) {
    const f = cloneFixture(`modules-${label}`)
    const file = path.join(f.root, 'node_modules', '.modules.yaml')
    const data = JSON.parse(fs.readFileSync(file, 'utf8'))
    fs.writeFileSync(file, text ?? JSON.stringify({ ...data, packageManager: 'pnpm@99.0.0' }))
    const before = treeHash(f.root)
    const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state })
    assert.equal(r.status, 3, label)
    assert.match(r.json.error, /unrecognised .*\.modules\.yaml/)
    assert.ok(!fs.existsSync(path.join(f.state, 'r1')), label)
    assert.equal(treeHash(f.root), before, label)
  }
})

test('an interrupted init leaves an incomplete run that nothing else will use', { skip }, () => {
  for (const point of ['init:after-copies', 'init:after-record']) {
    const f = cloneFixture('interrupted')
    const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state, env: { DEPSTATE_FAULT: point } })
    assert.equal(r.status, 3, point)
    const s = runHelper(['status', '--run', 'r1', '--json'], { state: f.state })
    assert.equal(s.status, 1, point)
    assert.equal(s.json.status, 'initialising')
    for (const cmd of [['check'], ['diff', 'workspace', '--no-metadata'], ['ack', 'README.md', '--reason', 'x']]) {
      const c = runHelper([...cmd, '--run', 'r1', '--json'], { state: f.state })
      assert.equal(c.status, 3, `${point} ${cmd[0]}`)
      assert.match(c.json.error, /didn't complete/)
    }
  }
})

test('a stale lock and damaged run state are refused', { skip }, () => {
  const f = initialised('damaged')
  fs.writeFileSync(path.join(f.runDir, 'lock'), JSON.stringify({ pid: 2147483646, command: 'init', startedAt: 'then' }))
  const locked = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(locked.status, 3)
  assert.match(locked.json.error, /stale lock/)
  fs.rmSync(path.join(f.runDir, 'lock'))

  fs.appendFileSync(path.join(f.runDir, 'baseline', 'record.json'), ' ')
  const tampered = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(tampered.status, 3)
  assert.match(tampered.json.error, /record\.json: content doesn't match/)

  const g = initialised('damaged-copy')
  fs.appendFileSync(path.join(g.runDir, 'baseline', 'files', 'pnpm-lock.yaml'), '#')
  const copy = runHelper(['check', '--run', 'r1', '--json'], { state: g.state })
  assert.equal(copy.status, 3)
  assert.match(copy.json.error, /baseline copies are damaged/)
})

test('a pnpm pin that disagrees with the lockfile refuses before any pnpm command', { skip }, () => {
  const f = cloneFixture('pin')
  const pkg = path.join(f.root, 'package.json')
  fs.writeFileSync(pkg, `${JSON.stringify({ private: true, packageManager: 'pnpm@12.25.0' }, null, 2)}\n`)
  const before = treeHash(f.root)
  const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state })
  assert.equal(r.status, 3)
  assert.match(r.json.error, /pins pnpm 12\.25\.0 but the lockfile records 12\.26\.0/)
  assert.equal(treeHash(f.root), before, 'the lockfile was not rewritten')
})

test('ack: outside changes can be acknowledged; dependency files cannot', { skip }, () => {
  const f = initialised('ack')
  write(path.join(f.root, 'docs', 'note.md'), 'mine\n')
  assert.equal(runHelper(['check', '--run', 'r1', '--json'], { state: f.state }).status, 1)
  assert.equal(runHelper(['ack', 'docs', '--reason', 'my notes', '--run', 'r1', '--json'], { state: f.state }).status, 0)
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(c.status, 0)
  assert.deepEqual(c.json.acknowledged.map(a => a.path), ['docs/note.md'])
  assert.equal(runHelper(['ack', 'app/package.json', '--reason', 'x', '--run', 'r1', '--json'], { state: f.state }).status, 3)
  assert.equal(runHelper(['ack', 'docs', '--rebaseline', '--reason', 'x', '--run', 'r1', '--json'], { state: f.state }).status, 3)
  assert.equal(runHelper(['ack', '../outside', '--reason', 'x', '--run', 'r1', '--json'], { state: f.state }).status, 2)
})

test('diff: direct and transitive changes between the baseline and the workspace', { skip }, () => {
  const f = initialised('diff')
  const updated = updatedDependencyFiles()
  for (const rel of ['pnpm-lock.yaml', 'app/package.json', 'lib/package.json']) {
    fs.copyFileSync(path.join(updated, rel), path.join(f.root, rel))
  }
  const before = treeHash(f.root)
  const d = runHelper(['diff', 'workspace', '--no-metadata', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(d.status, 0, d.stderr)
  assert.equal(treeHash(f.root), before, 'diff wrote nothing')
  const debug = d.json.direct.find(x => x.name === 'debug')
  assert.equal(debug.project, 'app')
  assert.equal(debug.from.version, '4.3.4')
  assert.notEqual(debug.to.version, '4.3.4')
  assert.equal(debug.from.specifier, '^4.3.1')
  assert.deepEqual(debug.unevaluated, ['peer-range-change', 'engines-changed', 'deprecated', 'auto-installed-peer'])
  const ms = d.json.transitive.find(x => x.name === 'ms')
  assert.deepEqual(ms.from, ['2.1.2'])
  assert.ok(ms.to.length >= 1 && !ms.to.includes('2.1.2'))
  assert.ok(!d.json.direct.some(x => x.name === 'lib' || x.name === 'local-pkg'), 'workspace and file: links are unchanged')
  const c = runHelper(['check', '--run', 'r1', '--json'], { state: f.state })
  assert.ok(kinds(c).includes('dependency-file pnpm-lock.yaml'))
})

test('commands from later stages refuse and name their stage', { skip }, () => {
  const f = initialised('later')
  for (const [cmd, stage] of [['migration-plan', 9]]) {
    const r = runHelper([cmd, '--run', 'r1', '--json'], { state: f.state })
    assert.equal(r.status, 3, cmd)
    assert.match(r.json.error, new RegExp(`stage ${stage}`))
  }
  const c = runHelper(['check', '--against', 'checkpoint:g1', '--run', 'r1', '--json'], { state: f.state })
  assert.equal(c.status, 2, 'checkpoints exist now; this run has no group g1')
})
