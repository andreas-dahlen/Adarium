// Stage 4 integration tests: previews, approvals, the chain and rebaselines on the named fixtures.
// pnpm resolves only in preview copies inside the state directory; each test checks that the
// fixture workspace itself is never written.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { test } from 'node:test'
import { cloneNamed, pnpmAvailable, runHelper, treeHash, write } from './fixtures.mjs'

const skip = pnpmAvailable() ? false : 'pnpm 12.26.0 is not available'

function setup(name) {
  const f = cloneNamed(name)
  const r = runHelper(['init', '--root', f.root, '--run-id', 'r1', '--json'], { state: f.state })
  assert.equal(r.status, 0, r.stderr)
  const h = (args, env) => runHelper([...args, '--run', 'r1', '--json'], { state: f.state, env })
  const spec = (label, value) => {
    const file = path.join(f.work, `${label}.json`)
    fs.writeFileSync(file, JSON.stringify(value))
    return file
  }
  const lockOf = (g, n) => fs.readFileSync(path.join(f.state, 'r1', 'previews', g, String(n), 'ws', 'pnpm-lock.yaml'), 'utf8')
  let planN = 0
  // Records the plan as shown to the user; returns its version.
  const plan = (text = 'the plan as shown') => {
    const file = path.join(f.work, `plan-${planN++}.md`)
    fs.writeFileSync(file, text)
    const r = h(['plan', 'record', '--file', file])
    assert.equal(r.status, 0, r.stderr)
    return String(r.json.version)
  }
  return { ...f, h, spec, lockOf, plan, before: treeHash(f.root) }
}

test('peer-conflict: G0 fails as a peer conflict, then succeeds with the suggested exclusion', { skip }, () => {
  const t = setup('peer-conflict')
  const first = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh' }), '--no-metadata'])
  assert.equal(first.status, 1, first.stderr)
  assert.equal(first.json.state, 'preview-failed')
  assert.equal(first.json.outcome.state, 'peer-conflict')
  assert.deepEqual(first.json.outcome.conflicts.map(c => [c.project, c.peer]), [['app', 'react']])
  assert.deepEqual(first.json.outcome.suggestExclude, ['react-dom'])
  assert.equal(first.json.previewHash, null)

  const second = t.h(['preview', 'G0', '--spec', t.spec('g0b', { kind: 'refresh', exclude: ['react-dom'] }), '--no-metadata'])
  assert.equal(second.status, 0, second.stderr)
  assert.equal(second.json.state, 'previewed')
  assert.equal(second.json.attempt, 2, 'the failed attempt is kept, not overwritten')
  assert.match(second.json.previewHash, /^[0-9a-f]{64}$/)
  assert.match(t.lockOf('G0', 2), /react-dom@18\.2\.0/, 'react-dom stays where it was')
  const diff = t.h(['diff', 'state:G0', '--no-metadata'])
  assert.ok(!diff.json.direct.some(d => d.name === 'react-dom'))
  assert.ok(fs.existsSync(path.join(t.state, 'r1', 'previews', 'G0', '1', 'pnpm.log')))
  assert.equal(treeHash(t.root), t.before, 'the workspace was never written')
})

test('excluded-name: an excluded name still reappears at a new version, and is flagged', { skip }, () => {
  const t = setup('excluded-name')
  const r = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh', exclude: ['ms'] }), '--no-metadata'])
  assert.equal(r.status, 0, r.stderr)
  const diff = JSON.parse(fs.readFileSync(path.join(r.json.dir, 'diff.json'), 'utf8'))
  assert.ok(diff.direct.some(d => d.project === 'app' && d.name === 'debug'), 'debug moved')
  assert.ok(!diff.direct.some(d => d.name === 'ms'), "other's direct ms didn't move")
  const ms = diff.transitive.find(x => x.name === 'ms')
  assert.ok(ms, 'ms appears among the transitive changes')
  assert.ok(ms.flags.includes('excluded-name-reappears'))
  assert.ok(ms.to.includes('2.1.2') && ms.to.some(v => v !== '2.1.2'))
  assert.equal(treeHash(t.root), t.before)
})

test('auto-installed-peer: only a newly required, undeclared peer is flagged (registry metadata)', { skip }, () => {
  const t = setup('auto-installed-peer')
  // The refresh moves react-dom within range; react was already required, undeclared and
  // auto-installed at baseline, so that's not flagged as new.
  const r = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh' })])
  assert.equal(r.status, 0, r.stderr)
  const diff = JSON.parse(fs.readFileSync(path.join(r.json.dir, 'diff.json'), 'utf8'))
  const rd = diff.direct.find(d => d.name === 'react-dom')
  assert.ok(rd, 'react-dom moved within range')
  assert.ok(rd.flags.includes('peer-range-change'))
  assert.ok(!rd.flags.some(f => f.startsWith('auto-installed-peer')), JSON.stringify(rd))

  // styled-components 5 newly requires react-is, which app doesn't declare: flagged; react isn't.
  const t2 = setup('auto-installed-peer')
  const s = t2.h(['preview', 'G0', '--spec', t2.spec('sc', { kind: 'set', changes: [{ project: 'app', package: 'styled-components', version: '5.3.11' }] })])
  assert.equal(s.status, 0, s.stderr)
  const sd = JSON.parse(fs.readFileSync(path.join(s.json.dir, 'diff.json'), 'utf8'))
  const sc = sd.direct.find(d => d.name === 'styled-components')
  assert.deepEqual(sc.flags.filter(f => f.startsWith('auto-installed-peer')), ['auto-installed-peer: react-is'], JSON.stringify(sc))
  assert.equal(treeHash(t.root), t.before)
  assert.equal(treeHash(t2.root), t2.before)
})

test('an exact version younger than a day fails cleanly in strict mode and writes no configuration', { skip }, () => {
  const t = setup('auto-installed-peer')
  // react-dom 18.3.1 was published 2024-04-26T16:42Z; two hours later it was immature.
  const r = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'set', changes: [{ project: 'app', package: 'react-dom', version: '18.3.1' }] }), '--no-metadata'], { PNPM_CONFIG_REFERENCE_TIME: '2024-04-26T18:42:00Z' })
  assert.equal(r.status, 1, r.stderr)
  assert.equal(r.json.outcome.state, 'immature-version')
  const ws = path.join(r.json.dir, 'ws')
  assert.ok(!fs.readFileSync(path.join(ws, 'pnpm-workspace.yaml'), 'utf8').includes('minimumReleaseAgeExclude'))
  assert.equal(treeHash(t.root), t.before)
})

test('approval binds to the exact preview; a new preview voids it', { skip }, () => {
  const t = setup('peer-conflict')
  const g0 = t.spec('g0', { kind: 'refresh', exclude: ['react-dom'] })
  const p = t.h(['preview', 'G0', '--spec', g0, '--no-metadata'])
  const v = t.plan()
  assert.equal(t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', v]).status, 2, 'the user words are required')
  assert.equal(t.h(['approve', 'G0', '--preview', '0'.repeat(64), '--plan', v, '--quote', 'yes']).status, 4, 'a different hash is refused')
  const ok = t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', v, '--quote', 'Approve G0 as shown'])
  assert.equal(ok.status, 0, ok.stderr)
  const status = t.h(['status'])
  assert.equal(status.json.groups[0].state, 'approved')
  assert.equal(status.json.groups[0].approval.quote, 'Approve G0 as shown')
  const again = t.h(['preview', 'G0', '--spec', g0, '--no-metadata'])
  assert.equal(again.json.previewHash, p.json.previewHash, 'identical inputs give the identical hash')
  const after = t.h(['status'])
  assert.equal(after.json.groups[0].state, 'previewed')
  assert.equal(after.json.groups[0].approval, null, 'the re-preview voided the approval')
})

test('chain: G1 builds on approved G0; re-previewing G0 puts G1 in needs-replan', { skip }, () => {
  const t = setup('peer-conflict')
  const g1 = t.spec('g1', { kind: 'set', changes: [{ project: 'app', package: 'react', version: '18.3.1' }, { project: 'app', package: 'react-dom', version: '18.3.1' }] })
  const p0 = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh', exclude: ['react-dom'] }), '--no-metadata'])
  assert.equal(t.h(['preview', 'G1', '--spec', g1, '--no-metadata']).status, 3, 'G0 must be approved first')
  assert.equal(t.h(['approve', 'G0', '--preview', p0.json.previewHash, '--plan', t.plan(), '--quote', 'ok']).status, 0)
  assert.equal(t.h(['preview', 'G2', '--spec', t.spec('r', { kind: 'refresh' }), '--no-metadata']).status, 3, 'a second refresh is refused')
  const p1 = t.h(['preview', 'G1', '--spec', g1, '--no-metadata'])
  assert.equal(p1.status, 0, p1.stderr)
  assert.match(t.lockOf('G1', 1), /react-dom@18\.3\.1/)
  const d = t.h(['diff', 'state:G1', '--against', 'state:G0', '--no-metadata'])
  assert.deepEqual(d.json.direct.map(x => x.name).sort(), ['react', 'react-dom'])
  // The plan now shows both groups: a new version, approved as a whole (it voided G0's v1 approval).
  const v2 = t.plan('G0 and G1')
  assert.equal(t.h(['status']).json.groups[0].state, 'previewed')
  assert.equal(t.h(['approve', 'G1', '--preview', p1.json.previewHash, '--plan', v2, '--quote', 'ok']).status, 3, 'its base must be approved first')
  assert.equal(t.h(['approve', 'G0', '--preview', p0.json.previewHash, '--plan', v2, '--quote', 'ok']).status, 0)
  assert.equal(t.h(['approve', 'G1', '--preview', p1.json.previewHash, '--plan', v2, '--quote', 'ok']).status, 0)
  t.h(['preview', 'G0', '--spec', t.spec('g0c', { kind: 'refresh', exclude: ['react-dom', 'ms'] }), '--no-metadata'])
  const s = t.h(['status'])
  assert.deepEqual(s.json.groups.map(g => g.state), ['previewed', 'needs-replan'])
  assert.equal(s.json.groups[1].approval, null)
  assert.equal(t.h(['approve', 'G1', '--preview', p1.json.previewHash, '--plan', t.plan(), '--quote', 'ok']).status, 3)
  assert.equal(treeHash(t.root), t.before)
})

test('a changed workspace blocks previews until the change is adopted with --rebaseline', { skip }, () => {
  const t = setup('excluded-name')
  const g0 = t.spec('g0', { kind: 'refresh' })
  const p = t.h(['preview', 'G0', '--spec', g0, '--no-metadata'])
  assert.equal(p.status, 0, p.stderr)
  const file = path.join(t.root, 'app', 'package.json')
  const manifest = JSON.parse(fs.readFileSync(file, 'utf8'))
  write(file, `${JSON.stringify({ ...manifest, description: 'edited' }, null, 2)}\n`)
  assert.equal(t.h(['preview', 'G0', '--spec', g0, '--no-metadata']).status, 4)
  assert.equal(t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', t.plan(), '--quote', 'ok']).status, 4)
  assert.equal(t.h(['ack', 'README.md', '--rebaseline', '--reason', 'x']).status, 3, 'only dependency files')
  assert.equal(t.h(['ack', 'other/package.json', '--rebaseline', '--reason', 'x']).status, 3, 'nothing to adopt')
  const rb = t.h(['ack', 'app/package.json', '--rebaseline', '--reason', 'my edit'])
  assert.equal(rb.status, 0, rb.stderr)
  assert.equal(t.h(['status']).json.groups[0].state, 'needs-replan')
  assert.equal(t.h(['check']).status, 0, 'the adopted content is now the baseline')
  const again = t.h(['preview', 'G0', '--spec', g0, '--no-metadata'])
  assert.equal(again.status, 0, again.stderr)
  assert.notEqual(again.json.previewHash, p.json.previewHash)
  const base = JSON.parse(fs.readFileSync(path.join(again.json.dir, 'ws', 'app', 'package.json'), 'utf8'))
  assert.equal(base.description, 'edited', 'the preview starts from the adopted content')
})

test('a preview changed after the fact is refused', { skip }, () => {
  const t = setup('excluded-name')
  const p = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh' }), '--no-metadata'])
  fs.appendFileSync(path.join(p.json.dir, 'ws', 'pnpm-lock.yaml'), '\n')
  const a = t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', t.plan(), '--quote', 'ok'])
  assert.equal(a.status, 3)
  assert.match(a.json.error, /changed after the preview/)
})

test('plans: immutable numbered versions; approvals bind to the current one; a new version voids older approvals', { skip }, () => {
  const t = setup('excluded-name')
  const p = t.h(['preview', 'G0', '--spec', t.spec('g0', { kind: 'refresh' }), '--no-metadata'])
  assert.equal(t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', '1', '--quote', 'ok']).status, 3, 'no plan recorded yet')
  const v1 = t.plan('plan one')
  const v2 = t.plan('plan two')
  assert.deepEqual([v1, v2], ['1', '2'])
  const planDir = path.join(t.state, 'r1', 'plans')
  assert.equal(fs.readFileSync(path.join(planDir, 'v1.md'), 'utf8'), 'plan one', 'v1 is kept, not overwritten')
  assert.throws(() => fs.writeFileSync(path.join(planDir, 'v1.md'), 'x'), /EACCES/, 'snapshots are read-only')
  assert.equal(t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', v1, '--quote', 'ok']).status, 3, 'a superseded plan is refused')
  assert.equal(t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', v2, '--quote', 'ok']).status, 0)
  assert.equal(t.h(['status']).json.groups[0].approval.planVersion, 2)
  const v3 = t.plan('plan three')
  const s = t.h(['status']).json
  assert.equal(s.groups[0].state, 'previewed', 'the v2 approval is void under v3')
  assert.equal(s.plans.length, 3)
  assert.deepEqual(s.plans[2].groups, [{ id: 'G0', state: 'previewed', previewHash: p.json.previewHash }])
  fs.chmodSync(path.join(planDir, `v${v3}.md`), 0o644)
  fs.appendFileSync(path.join(planDir, `v${v3}.md`), 'tampered')
  assert.equal(t.h(['approve', 'G0', '--preview', p.json.previewHash, '--plan', v3, '--quote', 'ok']).status, 3, 'a damaged plan is refused')
})
