// Installing in the workspace, the post-install checks, and capturing a failed install
// (references/validation.md#post-install-checks, references/rollback.md#partial-failure).
// pnpm runs in the workspace with its own settings (SKILL.md#command-environment): frozen
// installs and read-only commands only.

import fs from 'node:fs'
import path from 'node:path'
import { pnpmSkillLinkNames, snapshotInstalled } from './installed.mjs'
import { captureOutput, pnpm, syncCheck } from './pnpm.mjs'
import { atomicWriteJson, sha256 } from './util.mjs'
import { isInside } from './paths.mjs'
import { currentHash } from './journal.mjs'

export function frozenInstall(root) {
  const res = pnpm(root, ['install', '--frozen-lockfile'])
  const output = `${res.stdout}${res.stderr}`
  let cause = null
  if (res.status !== 0) {
    if (output.includes('ERR_PNPM_IGNORED_BUILDS')) cause = 'build-approval'
    else if (output.includes('ERR_PNPM_OUTDATED_LOCKFILE')) cause = 'lockfile-not-frozen'
    else if (/ERR_PNPM_(FETCH|META_FETCH|NO_OFFLINE)/.test(output)) cause = 'network-or-store'
    else cause = res.signal ? `killed (${res.signal})` : 'other'
  }
  return { status: res.status, cause, output }
}

// Records what a failed or interrupted install left behind, before anything else runs.
export function capturePartial({ root, runDir, group, opId, cause, output, projects, expectedFiles }) {
  const dir = path.join(runDir, 'partial', group, opId)
  fs.mkdirSync(dir, { recursive: true })
  if (output !== undefined) fs.writeFileSync(path.join(dir, 'pnpm.log'), output)
  const files = {}
  for (const rel of expectedFiles.keys()) files[rel] = currentHash(root, rel)
  const state = {
    group, opId, cause, at: new Date().toISOString(),
    files,
    filesMatchTarget: [...expectedFiles].every(([rel, sha]) => files[rel] === sha),
    installed: snapshotInstalled(root, projects.filter(p => p !== '.')),
    permissions: captureOutput(root, ['permissions', 'list']),
  }
  atomicWriteJson(path.join(dir, 'state.json'), state)
  return { dir: path.relative(runDir, dir), filesMatchTarget: state.filesMatchTarget }
}

const awaiting = text => {
  const lines = text.split('\n')
  const i = lines.findIndex(l => /^Awaiting approval:/.test(l.trim()))
  if (i === -1) return []
  const out = []
  for (const l of lines.slice(i + 1)) {
    if (/^\S/.test(l)) break
    if (l.trim()) out.push(l.trim())
  }
  return out
}

const minVersion = range => {
  const m = /(\d+)\.(\d+)\.(\d+)/.exec(String(range ?? ''))
  return m ? m.slice(1).map(Number) : null
}
const greater = (a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]

// KC-004: extensions whose @types/vscode minimum exceeds engines.vscode.
export function vscodeTypeViolations(manifests) {
  const out = []
  for (const [rel, m] of manifests) {
    const engines = minVersion(m.engines?.vscode)
    const types = minVersion(m.devDependencies?.['@types/vscode'] ?? m.dependencies?.['@types/vscode'])
    if (engines && types && greater(types, engines) > 0) out.push(rel)
  }
  return out.sort()
}

const linkMap = entries => new Map(entries.filter(e => e.kind === 'link').map(e => [e.path, e.target]))

// Compares the workspace's installed links with a clean install of the same state (pure: works on
// snapshots). Every link of the clean install must be present with the same target. A link the
// workspace has beyond them is tolerated only if the baseline recorded it, identically (a known
// leftover). A link resolving outside the workspace is a problem unless it's such a leftover; a
// tolerated one is still listed, never silent.
export function compareInstalledLinks({ root, now, expected, baselineInstalled }) {
  const problems = []
  const tolerated = []
  const escapes = (p, t) => !isInside(path.resolve(root, path.dirname(p), t), root)
  for (const area of ['entries', 'hoisted']) {
    const want = linkMap(expected[area])
    const have = linkMap(now[area])
    const atBaseline = linkMap(baselineInstalled?.[area] ?? [])
    for (const [p, t] of want) {
      if (!have.has(p)) problems.push({ kind: 'missing', area, path: p, expected: t })
      else if (have.get(p) !== t) problems.push({ kind: 'changed', area, path: p, target: have.get(p), expected: t })
    }
    for (const [p, t] of have) {
      if (want.has(p)) continue
      const out = escapes(p, t)
      if (atBaseline.get(p) === t) tolerated.push({ area, path: p, target: t, reason: 'leftover recorded at baseline', ...(out ? { escapesWorkspace: true } : {}) })
      else problems.push({ kind: out ? 'escaping' : 'unexpected', area, path: p, target: t })
    }
  }
  return { ok: problems.length === 0, problems, tolerated }
}

// expectedInstalled: a snapshot of a clean install of the same state (the validation workspace's,
// or a recorded one). Its links must all be present with the same targets; links the workspace has
// beyond them must be leftovers recorded at baseline.
export function postInstallChecks({ root, projects, targetFiles, baseline, expectedInstalled, previousManifests }) {
  const checks = []
  const add = (name, ok, detail) => checks.push({ name, ok, ...(detail ? { detail } : {}) })

  const wrong = [...targetFiles].filter(([rel, sha]) => currentHash(root, rel) !== sha).map(([rel]) => rel)
  add('files', wrong.length === 0, wrong.length ? `not as approved: ${wrong.join(', ')}` : null)

  const sync = syncCheck(root)
  add('sync', sync.state === 'in-sync', sync.state === 'in-sync' ? null : sync)

  const names = pnpmSkillLinkNames(root)
  const baseNames = (baseline.installed?.skillLinks ?? []).map(e => e.path.split('/').pop()).sort()
  const broken = names.filter(n => !fs.existsSync(path.join(root, '.claude', 'skills', n)))
  const sameNames = JSON.stringify([...names].sort()) === JSON.stringify(baseNames)
  add('skill-links', broken.length === 0 && sameNames, broken.length || !sameNames ? { broken, names, baselineNames: baseNames } : null)

  const peers = captureOutput(root, ['peers', 'check', '--lockfile-only'])
  const peersOk = baseline.peers.exit === 0 ? peers.exit === 0 : peers.exit === baseline.peers.exit && peers.output === baseline.peers.output
  add('peers', peersOk, peersOk ? null : peers.output.split('\n').slice(0, 8).join('\n'))

  const perms = captureOutput(root, ['permissions', 'list'])
  const newlyAwaiting = awaiting(perms.output).filter(l => !awaiting(baseline.permissions.output).includes(l))
  add('build-permissions', newlyAwaiting.length === 0, newlyAwaiting.length ? `newly awaiting approval: ${newlyAwaiting.join('; ')}` : null)

  if (expectedInstalled) {
    const now = snapshotInstalled(root, projects.filter(p => p !== '.'))
    const links = compareInstalledLinks({ root, now, expected: expectedInstalled, baselineInstalled: baseline.installed })
    add('installed-links', links.ok, links.ok ? { tolerated: links.tolerated.length } : { problems: links.problems.slice(0, 10), tolerated: links.tolerated.length })
  } else {
    add('installed-links', false, 'no clean snapshot of this state to compare with')
  }

  if (previousManifests) {
    const read = rel => JSON.parse(fs.readFileSync(path.join(root, rel === '.' ? 'package.json' : `${rel}/package.json`), 'utf8'))
    const after = vscodeTypeViolations(new Map(projects.map(rel => [rel, read(rel)])))
    const before = vscodeTypeViolations(previousManifests)
    const added = after.filter(r => !before.includes(r))
    add('vscode-types-vs-engines', added.length === 0, added.length ? `new @types/vscode > engines.vscode in ${added.join(', ')}` : before.length ? `unchanged baseline condition in ${before.join(', ')}` : null)
  }

  return { ok: checks.every(c => c.ok), checks }
}

export const shaMap = files => new Map([...files].map(([rel, content]) => [rel, content === null ? null : sha256(content)]))
