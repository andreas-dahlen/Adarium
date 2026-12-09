// Read-only pnpm commands against a workspace, with their verified behaviour
// (references/pnpm-behaviour.md). In ~/dev these run with the workspace's own settings
// (SKILL.md#command-environment): the skill's PNPM_CONFIG_* settings are stripped, so the
// recorded install settings never change (Q25), and stdin is closed.

import fs from 'node:fs'
import path from 'node:path'
import { refused } from './errors.mjs'
import { run } from './util.mjs'

export const VERIFIED_PNPM_VERSION = '12.26.0'

// Settings the skill uses only in preview copies and validation workspaces.
const SKILL_ONLY_SETTINGS = [
  'PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT',
  'PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN',
  'npm_config_minimum_release_age_strict',
  'npm_config_verify_deps_before_run',
]

const SKILL_ONLY_LOWER = SKILL_ONLY_SETTINGS.map(s => s.toLowerCase())

export function workspaceEnv(base = process.env) {
  const env = { ...base }
  for (const key of Object.keys(env)) {
    if (SKILL_ONLY_LOWER.includes(key.toLowerCase())) delete env[key]
  }
  return env
}

export const pnpmBinary = () => process.env.DEPSTATE_PNPM || 'pnpm'

export function pnpm(root, args) {
  return run(pnpmBinary(), args, { cwd: root, env: workspaceEnv() })
}

// --- The pnpm pin, read from files before any pnpm command runs (Q6) ---

// Root package.json packageManager, e.g. "pnpm@12.26.0" (an optional "+sha..." is ignored).
export function readPackageManagerPin(root) {
  const manifest = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'))
  const pm = manifest.packageManager
  if (pm === undefined) return null
  const m = /^pnpm@([^+\s]+)(?:\+\S+)?$/.exec(pm)
  if (!m) throw refused(`root package.json packageManager is not a pnpm pin: ${JSON.stringify(pm)}`)
  return m[1]
}

// The lockfile's packageManagerDependencies.pnpm, read from its first YAML document.
// This is a narrow, fail-closed extractor for one fixed block, not a YAML parser: if the block
// isn't exactly where and how pnpm 12.26.0 writes it, the pin can't be confirmed and init refuses.
export function readLockfilePnpmPin(root) {
  const text = fs.readFileSync(path.join(root, 'pnpm-lock.yaml'), 'utf8')
  if (!text.startsWith('---\n')) return { found: false, why: 'lockfile has no leading document marker' }
  const end = text.indexOf('\n---\n', 4)
  if (end === -1) return { found: false, why: 'lockfile has only one document (no packageManagerDependencies)' }
  const first = text.slice(4, end + 1)
  const re = /^ {4}packageManagerDependencies:\n {6}pnpm:\n {8}specifier: (\S+)\n {8}version: (\S+)\n/gm
  const matches = [...first.matchAll(re)]
  if (matches.length !== 1) return { found: false, why: `expected one packageManagerDependencies.pnpm block, found ${matches.length}` }
  return { found: true, specifier: matches[0][1], version: matches[0][2] }
}

export function pnpmVersion(root) {
  const res = pnpm(root, ['--version'])
  if (res.status !== 0) throw refused(`pnpm --version failed: ${res.stderr.trim()}`)
  return res.stdout.trim()
}

// --- Sync check (Q5): its exit 1 has three causes, told apart only by the message ---

export function classifySyncOutput(status, output) {
  if (status === 0) return { state: 'in-sync' }
  if (output.includes('ERR_PNPM_NO_OFFLINE_META')) return { state: 'indeterminate', why: 'cold metadata cache (ERR_PNPM_NO_OFFLINE_META)' }
  if (output.includes('ERR_PNPM_OUTDATED_LOCKFILE')) {
    const local = [...output.matchAll(/local dependency "([^"]+)" at "([^"]+)" is outdated/g)].map(m => ({ name: m[1], path: m[2] }))
    if (local.length) return { state: 'file-target-drift', local }
    const mismatches = [...output.matchAll(/^\s*- (\S+) \(lockfile: ([^,]+), manifest: ([^)]+)\)/gm)].map(m => ({ name: m[1], lockfile: m[2], manifest: m[3] }))
    return { state: 'out-of-sync', mismatches }
  }
  return { state: 'failed', why: output.trim().split('\n').slice(-3).join(' | ') }
}

export function syncCheck(root) {
  let res = pnpm(root, ['install', '--frozen-lockfile', '--lockfile-only', '--offline'])
  let result = classifySyncOutput(res.status, `${res.stdout}\n${res.stderr}`)
  if (result.state === 'indeterminate') {
    // Without --offline the same check also writes nothing (Q5); it fetches the metadata it needs.
    res = pnpm(root, ['install', '--frozen-lockfile', '--lockfile-only'])
    result = { ...classifySyncOutput(res.status, `${res.stdout}\n${res.stderr}`), online: true }
  }
  return result
}

// --- Workspace listing and the lockfile's package graph ---

export function workspaceProjects(root) {
  const res = pnpm(root, ['ls', '-r', '--depth', '-1', '--json'])
  if (res.status !== 0) throw refused(`pnpm ls failed: ${res.stderr.trim()}`)
  return JSON.parse(res.stdout).map(p => ({ name: p.name, rel: path.relative(root, p.path) || '.' }))
}

// pnpm list from the lockfile alone (Q24). Exit code 0 expected; anything else refuses.
export function lockfileList(root) {
  const res = pnpm(root, ['list', '-r', '--lockfile-only', '--json', '--depth', 'Infinity'])
  if (res.status !== 0) throw refused(`pnpm list --lockfile-only failed (exit ${res.status}): ${res.stderr.trim()}`)
  const parsed = JSON.parse(res.stdout)
  if (!Array.isArray(parsed)) throw refused('pnpm list --json did not return an array')
  return parsed
}

export function captureOutput(root, args) {
  const res = pnpm(root, args)
  return { exit: res.status, output: `${res.stdout}${res.stderr}`.trim() }
}

// --- Registry metadata for exact versions (classification.md#inputs) ---

export function viewMetadata(root, name, version) {
  const res = pnpm(root, ['view', `${name}@${version}`, 'peerDependencies', 'peerDependenciesMeta', 'engines', 'deprecated', '--json'])
  if (res.status !== 0) throw refused(`pnpm view ${name}@${version} failed: ${res.stderr.trim()}`)
  const text = res.stdout.trim()
  return text === '' ? {} : JSON.parse(text)
}
