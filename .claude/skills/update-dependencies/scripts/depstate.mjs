#!/usr/bin/env node
// depstate: the update-dependencies skill's state helper (references/helper.md).
// Stage 3 implements the read/record commands: init, status, check, ack, diff.
// It resolves nothing and never writes inside the workspace; run state lives outside it.

import fs from 'node:fs'
import path from 'node:path'
import { captureBaseline, compareWithBaseline } from './lib/baseline.mjs'
import { DepstateError, EXIT, conflict, faultPoint, refused, usageError } from './lib/errors.mjs'
import { classifyLeftovers, expectedStoreDirs } from './lib/installed.mjs'
import { buildInventory } from './lib/inventory.mjs'
import { addFlags, formatDiff, indexState, semanticDiff } from './lib/listdiff.mjs'
import { readModulesYaml } from './lib/modules-yaml.mjs'
import { checkRunId, newRunId, resolveStateRoot, resolveWorkspaceRoot, safeRelative } from './lib/paths.mjs'
import {
  VERIFIED_PNPM_VERSION, captureOutput, lockfileList, pnpmBinary, pnpmVersion, readLockfilePnpmPin,
  readPackageManagerPin, syncCheck, viewMetadata, workspaceProjects,
} from './lib/pnpm.mjs'
import {
  SCHEMA, acquireLock, copyIntegrity, createRunDir, listRuns, loadReadyRun, lockHolder, readRunJson,
  recordIntegrity, runPaths, writeRunJson,
} from './lib/state.mjs'
import { atomicWrite, atomicWriteJson, canonicalJson, describePath, readJson, sameDescription, sha256, sha256File, sortStrings } from './lib/util.mjs'
import { baselineFiles, effectiveBaseline, rebaseIntegrity, rebasedDir } from './lib/effective.mjs'
import { APPROVED_OR_BEYOND, currentAttempt, deferGroup, findGroup, invalidateAfter, invalidateAll, refreshChain, resolveBase } from './lib/groups.mjs'
import { checkPlanBinding, latestPlan, planIntegrity, voidStaleApprovals, writePlanSnapshot } from './lib/plans.mjs'
import { manifestsIn, previewHashOf, runPreview, validateSpec } from './lib/preview.mjs'
import { dependencyFieldsOf } from './lib/baseline.mjs'
import { gitStatus } from './lib/git.mjs'
import { buildMatrix, checkPnpmInEnv, createWorkspace, ensurePrivateBin, protectedInputs, reducedEnv, rehearse, runGeneration, runTarget, verifyBoundary, vwsPaths, writeResults } from './lib/vws.mjs'
import { compareRuns } from './lib/verdict.mjs'
import { currentHash, newOpId, readJournalFile, runEntries, saveJournal, startJournal, verifyForResume } from './lib/journal.mjs'
import { capturePartial, frozenInstall, postInstallChecks, shaMap } from './lib/lifecycle.mjs'
import { snapshotInstalled } from './lib/installed.mjs'

const LATER = { 'migration-plan': 9 }

// A ready run plus its effective baseline (record with rebaseline overlays), integrity-checked.
function loadRun(runDir) {
  const loaded = loadReadyRun(runDir)
  const problems = rebaseIntegrity(runDir, loaded.run)
  if (problems.length) throw refused(`run ${loaded.run.runId}: rebaselined files are damaged: ${problems.join('; ')}`)
  const eff = effectiveBaseline(runDir, loaded.run, loaded.record)
  return { ...loaded, eff: eff.record, effListFile: eff.listFile }
}

// The workspace's dependency files must still be what the (effective) baseline recorded:
// otherwise a preview or an approval would be of a state that no longer exists.
function requireBaseUnchanged(run, eff, runDir, record) {
  // The workspace must hold exactly the state the run owns (the baseline, or the last complete group).
  const owned = ownedState(runDir, run, record)
  const differences = liveDifferences(run, eff, owned).filter(d => d.kind === 'dependency-file' || d.kind === 'file-target')
  if (differences.length) {
    throw conflict(`~/dev's dependency files differ from ${owned.label}: ${differences.map(d => d.path).join(', ')}. Restore them, or adopt them with \`ack <path> --rebaseline\``, differences)
  }
}

function saveRun(runDir, mutate) {
  const fresh = readRunJson(runDir)
  mutate(fresh)
  refreshChain(fresh)
  writeRunJson(runDir, fresh)
  return fresh
}

function parseArgs(argv) {
  const [command, ...rest] = argv
  const opts = { positional: [] }
  const takesValue = new Set(['--run', '--root', '--run-id', '--against', '--reason', '--spec', '--base', '--preview', '--quote', '--state', '--plan', '--file', '--to', '--token', '--resume'])
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i]
    if (takesValue.has(a)) {
      if (i + 1 >= rest.length) throw usageError(`${a} needs a value`)
      opts[a.slice(2)] = rest[++i]
    } else if (a === '--json' || a === '--no-metadata' || a === '--rebaseline' || a === '--retry-install') {
      opts[a.slice(2)] = true
    } else if (a.startsWith('--')) {
      throw usageError(`unknown option ${a}`)
    } else {
      opts.positional.push(a)
    }
  }
  return { command, opts }
}

const manifestPath = rel => (rel === '.' ? 'package.json' : `${rel}/package.json`)

// Q6: with a pin that disagrees with the lockfile, the first pnpm command of any kind rewrites
// pnpm-lock.yaml. So the pins are compared by reading the files, before pnpm runs at all.
function checkPinsBeforePnpm(root) {
  const pin = readPackageManagerPin(root)
  const lock = readLockfilePnpmPin(root)
  if (pin === null && !lock.found) return { packageManager: null, lockfile: null }
  if (pin === null) throw refused('the lockfile records a pnpm version but the root package.json has no packageManager pin; refusing to run pnpm (it could rewrite the lockfile, pnpm-behaviour.md Q6)')
  if (!lock.found) throw refused(`can't confirm the lockfile's pnpm pin (${lock.why}); refusing to run pnpm (it could rewrite the lockfile, pnpm-behaviour.md Q6)`)
  if (lock.version !== pin || lock.specifier !== pin) {
    throw refused(`root packageManager pins pnpm ${pin} but the lockfile records ${lock.specifier}/${lock.version}; refusing to run pnpm (the first pnpm command would rewrite the lockfile, pnpm-behaviour.md Q6)`)
  }
  return { packageManager: pin, lockfile: lock.version }
}

function checkPnpmVersion(root, pins) {
  const version = pnpmVersion(root)
  if (version !== VERIFIED_PNPM_VERSION) {
    throw refused(`pnpm ${version} is running; the helper's behaviour is verified for ${VERIFIED_PNPM_VERSION} only (pnpm-behaviour.md). Re-verify before using it`)
  }
  if (pins.packageManager && pins.packageManager !== version) throw refused(`pnpm ${version} is running but the workspace pins ${pins.packageManager}`)
  return version
}

function runDirFor(opts, root) {
  if (!opts.run) throw usageError('--run <id> is required')
  return path.join(resolveStateRoot(root), checkRunId(opts.run))
}

// ---------------------------------------------------------------- init

function cmdInit(opts) {
  const root = resolveWorkspaceRoot(opts.root)
  const stateRoot = resolveStateRoot(root)
  const runId = checkRunId(opts['run-id'] ?? newRunId())
  if (fs.existsSync(path.join(stateRoot, runId))) throw refused(`run ${runId} already exists; existing run state is never overwritten`)

  // Read-only checks first: a refusal here leaves nothing behind.
  const pins = checkPinsBeforePnpm(root)
  const version = checkPnpmVersion(root, pins)
  // pnpm reads .modules.yaml itself; checking its format first gives a precise refusal.
  const modulesFile = path.join(root, 'node_modules', '.modules.yaml')
  const modules = fs.existsSync(path.join(root, 'node_modules')) ? readModulesYaml(modulesFile) : null
  const projects = workspaceProjects(root)
  const inventory = buildInventory(root, projects)
  if (inventory.onlyA.length || inventory.onlyB.length) {
    throw conflict('the manifest inventory disagrees with pnpm', { pnpmOnly: inventory.onlyA, patternsOnly: inventory.onlyB })
  }
  const sync = syncCheck(root)
  if (sync.state === 'out-of-sync' || sync.state === 'file-target-drift') throw conflict(`the lockfile isn't in sync with the manifests (${sync.state})`, sync)
  if (sync.state !== 'in-sync') throw refused(`the sync check couldn't decide (${sync.state}: ${sync.why})`, sync)
  const list = lockfileList(root)
  const projectRels = inventory.A
  const { record: captured, copies } = captureBaseline(root, { inventory, projectRels })

  const leftovers = captured.installed.present ? classifyLeftovers(captured.installed, expectedStoreDirs(list, root), modules.skipped) : null
  const peers = captureOutput(root, ['peers', 'check', '--lockfile-only'])
  const permissions = captureOutput(root, ['permissions', 'list'])

  const record = {
    schema: SCHEMA,
    runId,
    createdAt: new Date().toISOString(),
    root,
    pnpm: { binary: pnpmBinary(), version, verifiedVersion: VERIFIED_PNPM_VERSION },
    pins,
    inventory: { patterns: inventory.patterns, A: inventory.A, B: inventory.B, outside: inventory.outside },
    sync,
    peers,
    permissions,
    modules: modules ? { skippedCount: modules.skipped.length } : null,
    leftovers,
    ...captured,
  }

  // Now write, in an order an interruption can be detected from.
  const runDir = createRunDir(stateRoot, runId)
  const p = runPaths(runDir)
  const release = acquireLock(runDir, 'init')
  try {
    writeRunJson(runDir, { schema: SCHEMA, runId, root, status: 'initialising', createdAt: record.createdAt })
    for (const [rel, content] of copies) {
      const dest = path.join(p.files, rel)
      fs.mkdirSync(path.dirname(dest), { recursive: true })
      atomicWrite(dest, content)
    }
    faultPoint('init:after-copies')
    atomicWriteJson(p.list, list)
    atomicWriteJson(p.record, record)
    faultPoint('init:after-record')

    // The workspace must not have changed while the baseline was captured.
    const moved = Object.entries(record.dependencyFiles).filter(([rel, d]) => !sameDescription(d, describePath(path.join(root, rel)))).map(([rel]) => rel)
    if (moved.length) throw conflict(`files changed while the baseline was being captured: ${moved.join(', ')}. This run stays incomplete; start a new one`)

    writeRunJson(runDir, {
      schema: SCHEMA, runId, root, status: 'ready', createdAt: record.createdAt,
      baseline: { recordSha256: sha256File(p.record), listSha256: sha256File(p.list) },
      acks: [], groups: [], operations: [], rebaselines: [],
    })
  } finally {
    release()
  }
  return { result: { runId, runDir, status: 'ready', summary: summariseRecord(record) }, exit: EXIT.OK }
}

function summariseRecord(r) {
  const count = o => Object.keys(o || {}).length
  return {
    root: r.root,
    pnpm: r.pnpm.version,
    projects: r.inventory.A.length,
    dependencyFiles: count(r.dependencyFiles),
    preExistingDirty: count(r.dirty),
    fileTargets: r.fileTargets.map(t => `${t.manifest}: ${t.dependency} -> ${t.dir}`),
    watched: count(r.watched),
    outsideWorkspace: r.inventory.outside,
    installed: r.installed.present
      ? {
          storeDirs: r.installed.storeDirs.length,
          leftovers: {
            realEntriesInNodeModules: r.leftovers.realEntries.length,
            danglingLinks: r.leftovers.danglingLinks.length,
            orphanStoreDirs: r.leftovers.orphanStoreDirs.length,
            nestedStores: r.leftovers.nestedStores.map(n => `${n.path} (${n.entries})`),
            missingStoreDirs: r.leftovers.missingStoreDirs.length,
            skippedOptional: r.leftovers.skippedOptional,
          },
        }
      : 'node_modules absent',
    peers: r.peers.exit === 0 ? 'no issues' : `exit ${r.peers.exit}`,
  }
}

// ---------------------------------------------------------------- status

function cmdStatus(opts) {
  const root = opts.root ? resolveWorkspaceRoot(opts.root) : undefined
  if (!opts.run) {
    const stateRoot = resolveStateRoot(root)
    return { result: { stateRoot, runs: listRuns(stateRoot) }, exit: EXIT.OK }
  }
  const runDir = runDirFor(opts, root)
  if (!fs.existsSync(runDir)) throw usageError(`no run ${opts.run}`)
  const holder = lockHolder(runDir)
  let run
  try {
    run = readRunJson(runDir)
  } catch (err) {
    return { result: { runId: opts.run, status: 'unreadable', problem: err.message, lock: holder }, exit: EXIT.DIFF }
  }
  const result = { runId: run.runId, status: run.status, createdAt: run.createdAt, root: run.root, lock: holder }
  if (run.status !== 'ready') {
    result.problem = 'initialisation did not complete; this run cannot be used'
    return { result, exit: EXIT.DIFF }
  }
  const integrity = recordIntegrity(runDir, run)
  if (integrity.length === 0) {
    const record = readJson(runPaths(runDir).record)
    integrity.push(...copyIntegrity(runDir, record), ...rebaseIntegrity(runDir, run), ...planIntegrity(runDir, run))
    result.baseline = summariseRecord(record)
  }
  result.integrity = integrity.length ? integrity : 'ok'
  result.acks = run.acks
  refreshChain(run) // reported, not written: status changes nothing
  result.groups = run.groups.map(g => {
    const a = currentAttempt(g)
    return {
      id: g.id, kind: g.kind, base: g.base, state: g.state,
      ...(g.replanReason ? { replanReason: g.replanReason } : {}),
      preview: a ? { attempt: a.n, outcome: a.outcome, hash: a.previewHash } : null,
      approval: g.approval,
      ...(g.deferral ? { deferral: g.deferral } : {}),
    }
  })
  result.rebaselines = (run.rebaselines ?? []).map(r => ({ overlay: r.k, path: r.path, reason: r.reason, at: r.at }))
  result.plans = (run.plans ?? []).map(p => ({ version: p.version, file: p.file, at: p.at, groups: p.groups }))
  result.operations = run.operations ?? []
  return { result, exit: integrity.length || holder ? EXIT.DIFF : EXIT.OK }
}

// ---------------------------------------------------------------- check

function cmdCheck(opts) {
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { run, record, eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  // The recorded root itself must still exist; anything missing inside it is a difference to report.
  const root = eff.root
  if (!fs.existsSync(root) || fs.realpathSync(root) !== root) throw refused(`the run's workspace root ${root} no longer exists as recorded`)
  // Default: the state the run owns now (after the last complete group, or the baseline).
  const owned = ownedState(runDir, fresh, record)
  const against = opts.against ?? owned.label
  let expected = null
  if (against === 'baseline') expected = null
  else if (against === owned.label) expected = owned.expected
  else {
    const m = /^(state|checkpoint):(.+)$/.exec(against)
    const g = m && findGroup(fresh, m[2])
    if (!g) throw usageError(`--against baseline | state:<group> | checkpoint:<group>`)
    if (m[1] === 'state') {
      if (g.state !== 'complete') throw refused(`group ${g.id} is '${g.state}'; only a complete group's state has a recorded installed snapshot`)
      expected = { files: shaMap(groupResultFiles(runDir, g)), installed: g.apply.installed }
    } else {
      if (!g.apply?.checkpoint) throw refused(`group ${g.id} has no checkpoint`)
      const cp = readCheckpoint(runDir, g.apply.checkpoint)
      expected = { files: shaMap(cp.files), installed: cp.installed }
    }
  }
  const { differences, acknowledged } = compareWithBaseline(root, eff, { acks: run.acks, projectRels: eff.inventory.A, expected, ignoreStoreDirs: fresh.knownOrphans ?? [] })
  return { result: { runId: run.runId, against, differences, acknowledged }, exit: differences.length ? EXIT.DIFF : EXIT.OK }
}

// ---------------------------------------------------------------- ack

function cmdAck(opts) {
  const [target] = opts.positional
  if (!target) throw usageError('ack <path> --reason <text> [--rebaseline]')
  if (!opts.reason) throw usageError('ack needs --reason <text>')
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { run, eff } = loadRun(runDir)
  const rel = safeRelative(eff.root, target)
  refuseIfIncomplete(readRunJson(runDir), 'ack')
  if (opts.rebaseline) {
    if (readRunJson(runDir).groups.some(g => APPLIED.has(g.state))) throw refused('a rebaseline can only happen while no group is applied; restore first')
    return rebaseline(runDir, eff, rel, opts.reason)
  }
  const containsDependency = Object.keys(eff.dependencyFiles).some(d => d === rel || d.startsWith(`${rel}/`))
  if (containsDependency) throw refused(`${rel} is or contains a dependency file; adopt a dependency file's new content with --rebaseline instead`)
  const release = acquireLock(runDir, 'ack')
  try {
    saveRun(runDir, r => {
      r.acks = [...(r.acks ?? []), { path: rel, reason: opts.reason, at: new Date().toISOString() }]
    })
    return { result: { runId: run.runId, acknowledged: rel }, exit: EXIT.OK }
  } finally {
    release()
  }
}

// Adopts the current content of one dependency file into the effective baseline, as a new
// numbered overlay. Every group's preview was built on the old content, so all become needs-replan.
function rebaseline(runDir, eff, rel, reason) {
  if (!(rel in eff.dependencyFiles)) throw refused(`${rel} isn't a dependency file; --rebaseline adopts only dependency files (use ack without it for other paths)`)
  const root = eff.root
  const before = describePath(path.join(root, rel))
  if (sameDescription(eff.dependencyFiles[rel], before)) throw refused(`${rel} already matches the baseline; nothing to adopt`)
  const isManifest = rel === 'pnpm-lock.yaml' || eff.inventory.A.some(p => manifestPath(p) === rel)
  let list = null
  if (isManifest || rel === 'pnpm-workspace.yaml') {
    // The adopted state must itself be consistent before anything is built on it.
    checkPnpmVersion(root, checkPinsBeforePnpm(root))
    const sync = syncCheck(root)
    if (sync.state !== 'in-sync') throw conflict(`after this change the lockfile isn't in sync with the manifests (${sync.state}); adopt a consistent state`, sync)
    list = lockfileList(root)
  }
  const release = acquireLock(runDir, 'ack --rebaseline')
  try {
    const fresh = readRunJson(runDir)
    const k = (fresh.rebaselines ?? []).length + 1
    fs.mkdirSync(path.dirname(rebasedDir(runDir, k)), { recursive: true })
    fs.mkdirSync(rebasedDir(runDir, k)) // exclusive: a numbered overlay is never overwritten
    const entry = { k, path: rel, reason, at: new Date().toISOString(), desc: before }
    if (before.type === 'file') {
      const content = fs.readFileSync(path.join(root, rel))
      if (sha256(content) !== before.sha256) throw conflict(`${rel} changed while it was being adopted`)
      const dest = path.join(rebasedDir(runDir, k), rel)
      fs.mkdirSync(path.dirname(dest), { recursive: true })
      atomicWrite(dest, content)
      if (eff.fileTargets.some(t => t.packageJson === rel)) entry.dependencyFields = dependencyFieldsOf(JSON.parse(content.toString('utf8')))
    }
    entry.gitXy = gitStatus(root).entries.find(e => e.path === rel)?.xy ?? null
    if (list) {
      atomicWriteJson(path.join(rebasedDir(runDir, k), 'list.json'), list)
      entry.listSha256 = sha256File(path.join(rebasedDir(runDir, k), 'list.json'))
    }
    fresh.rebaselines = [...(fresh.rebaselines ?? []), entry]
    invalidateAll(fresh, `${rel} was rebaselined`)
    writeRunJson(runDir, fresh)
    return { result: { runId: fresh.runId, rebaselined: rel, overlay: k, groupsNeedingReplan: fresh.groups.map(g => g.id) }, exit: EXIT.OK }
  } finally {
    release()
  }
}

// ---------------------------------------------------------------- preview

function attemptDirOf(runDir, groupId, n) {
  return path.join(runDir, 'previews', groupId, String(n))
}

// A successful attempt's result files, each verified against the preview record, and the
// record's own hash recomputed.
function attemptFiles(runDir, groupId, attempt) {
  const dir = attemptDirOf(runDir, groupId, attempt.n)
  const rec = readJson(path.join(dir, 'preview.json'))
  if (rec.outcome?.state !== 'ok' || rec.previewHash !== attempt.previewHash) throw refused(`preview ${groupId}/${attempt.n} doesn't match run.json`)
  if (previewHashOf({ baseId: rec.base.id, spec: rec.spec, files: rec.files }) !== rec.previewHash) throw refused(`preview ${groupId}/${attempt.n}: its record doesn't match its hash`)
  const files = new Map()
  for (const [rel, hash] of Object.entries(rec.files)) {
    const content = fs.readFileSync(path.join(dir, 'ws', rel))
    if (sha256(content) !== hash) throw refused(`preview ${groupId}/${attempt.n}: ${rel} was changed after the preview`)
    files.set(rel, content)
  }
  return { files, record: rec, dir }
}

function nextAttempt(runDir, groupId) {
  const dir = path.join(runDir, 'previews', groupId)
  if (!fs.existsSync(dir)) return 1
  const ns = fs.readdirSync(dir).map(Number).filter(Number.isInteger)
  return (ns.length ? Math.max(...ns) : 0) + 1
}

function cmdPreview(opts) {
  const [groupId] = opts.positional
  if (!groupId || !opts.spec) throw usageError('preview <group> --spec <file> [--base <baseline|group>] [--no-metadata]')
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { record, eff } = loadRun(runDir)
  let specJson
  try {
    specJson = JSON.parse(fs.readFileSync(opts.spec, 'utf8'))
  } catch (err) {
    throw usageError(`can't read spec ${opts.spec}: ${err.message}`)
  }
  const spec = validateSpec(specJson, { projects: eff.inventory.A })
  const fresh = readRunJson(runDir)
  refreshChain(fresh)
  refuseIfIncomplete(fresh, 'preview')
  const existing = findGroup(fresh, groupId)
  if (existing && (APPLIED.has(existing.state) || existing.state === 'rolled-back')) throw refused(`group ${groupId} is '${existing.state}'; an applied or rolled-back group isn't previewed again (start a new group)`)
  requireBaseUnchanged(fresh, eff, runDir, record)
  const baseName = resolveBase(fresh, groupId, opts.base, spec.kind)
  const release = acquireLock(runDir, `preview ${groupId}`)
  try {
    let baseFiles
    let base
    if (baseName === 'baseline') {
      baseFiles = baselineFiles(runDir, fresh, record)
      base = { kind: 'baseline', id: `baseline:${fresh.baseline.recordSha256}:${(fresh.rebaselines ?? []).length}` }
    } else {
      const bg = findGroup(fresh, baseName)
      const ba = currentAttempt(bg)
      baseFiles = attemptFiles(runDir, bg.id, ba).files
      base = { kind: 'group', group: bg.id, id: ba.previewHash }
    }
    const n = nextAttempt(runDir, groupId)
    fs.mkdirSync(path.join(runDir, 'previews', groupId), { recursive: true })
    const rec = runPreview({
      attemptDir: attemptDirOf(runDir, groupId, n), workspaceRoot: eff.root, group: groupId, spec, base, baseFiles,
      projects: eff.inventory.A, metadata: !opts['no-metadata'],
    })
    const ok = rec.outcome.state === 'ok'
    const after = saveRun(runDir, r => {
      let g = findGroup(r, groupId)
      if (!g) {
        g = { id: groupId, kind: spec.kind === 'refresh' ? 'refresh' : 'set', base: baseName, state: 'planned', attempts: [], current: null, approval: null }
        r.groups.push(g)
      }
      g.attempts.push({ n, outcome: rec.outcome.state, previewHash: rec.previewHash ?? null, basePreviewHash: base.kind === 'group' ? base.id : null, spec, at: rec.createdAt })
      g.current = n
      g.state = ok ? 'previewed' : 'preview-failed'
      g.approval = null
      delete g.replanReason
      invalidateAfter(r, r.groups.indexOf(g), `${groupId} was previewed again`)
    })
    const group = findGroup(after, groupId)
    return {
      result: { group: groupId, attempt: n, state: group.state, outcome: rec.outcome, previewHash: rec.previewHash ?? null, summary: rec.summary ?? null, dir: attemptDirOf(runDir, groupId, n) },
      exit: ok ? EXIT.OK : EXIT.DIFF,
    }
  } finally {
    release()
  }
}

// ---------------------------------------------------------------- approve

function cmdApprove(opts) {
  const [groupId] = opts.positional
  if (!groupId || !opts.preview || !opts.plan || !opts.quote) throw usageError("approve <group> --preview <hash> --plan <version> --quote <the user's words>")
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { record, eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  if (refreshChain(fresh)) writeRunJson(runDir, fresh)
  refuseIfIncomplete(fresh, 'approve')
  requireBaseUnchanged(fresh, eff, runDir, record)
  const g = findGroup(fresh, groupId)
  if (!g) throw refused(`no group ${groupId}`)
  if (g.state !== 'previewed') throw refused(`group ${groupId} is '${g.state}'; only a 'previewed' group can be approved${g.replanReason ? ` (${g.replanReason})` : ''}`)
  const attempt = currentAttempt(g)
  if (attempt.previewHash !== opts.preview) throw conflict(`group ${groupId}'s current preview is ${attempt.previewHash}, not ${opts.preview}: the approval must name the exact preview shown`)
  attemptFiles(runDir, groupId, attempt)
  const plan = checkPlanBinding(runDir, fresh, groupId, opts.preview, opts.plan)
  if (g.base !== 'baseline' && !APPROVED_OR_BEYOND.has(findGroup(fresh, g.base)?.state)) throw refused(`group ${groupId} builds on ${g.base}, whose approval doesn't stand ('${findGroup(fresh, g.base)?.state}')`)
  const release = acquireLock(runDir, `approve ${groupId}`)
  try {
    saveRun(runDir, r => {
      const rg = findGroup(r, groupId)
      if (rg.state !== 'previewed' || currentAttempt(rg).previewHash !== opts.preview) throw conflict(`group ${groupId} changed while being approved`)
      rg.approval = { previewHash: opts.preview, planVersion: plan.version, quote: opts.quote, at: new Date().toISOString() }
      rg.state = 'approved'
    })
    return { result: { group: groupId, state: 'approved', previewHash: opts.preview, planVersion: plan.version }, exit: EXIT.OK }
  } finally {
    release()
  }
}

// ---------------------------------------------------------------- defer

// Records the user's decision to leave a group out of this run. The group keeps its previews; it
// can't be previewed, approved or applied again here, and later groups build past it.
function cmdDefer(opts) {
  const [groupId] = opts.positional
  if (!groupId || !opts.quote) throw usageError("defer <group> --quote <the user's words>")
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  loadRun(runDir)
  const fresh = readRunJson(runDir)
  if (refreshChain(fresh)) writeRunJson(runDir, fresh)
  refuseIfIncomplete(fresh, 'defer')
  const release = acquireLock(runDir, `defer ${groupId}`)
  try {
    const after = saveRun(runDir, r => { deferGroup(r, groupId, opts.quote, new Date().toISOString()) })
    const g = findGroup(after, groupId)
    return { result: { group: groupId, state: g.state, deferral: g.deferral }, exit: EXIT.OK }
  } finally {
    release()
  }
}

// ---------------------------------------------------------------- plans

function cmdPlan(opts) {
  const [sub] = opts.positional
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  loadRun(runDir)
  if (sub === 'list') {
    const run = readRunJson(runDir)
    return { result: { plans: run.plans ?? [], integrity: planIntegrity(runDir, run) }, exit: EXIT.OK }
  }
  if (sub !== 'record' || !opts.file) throw usageError('plan record --file <plan.md> | plan list')
  let text
  try {
    text = fs.readFileSync(opts.file, 'utf8')
  } catch (err) {
    throw usageError(`can't read ${opts.file}: ${err.message}`)
  }
  refuseIfIncomplete(readRunJson(runDir), 'plan record')
  const release = acquireLock(runDir, 'plan record')
  try {
    let entry
    let voided
    saveRun(runDir, r => {
      voided = voidStaleApprovals(r, (r.plans?.length ?? 0) + 1) // the snapshot records the states that hold under it
      entry = writePlanSnapshot(runDir, r, text)
      r.plans = [...(r.plans ?? []), entry]
    })
    return { result: { version: entry.version, file: entry.file, sha256: entry.sha256, groups: entry.groups, voidedApprovals: voided }, exit: EXIT.OK }
  } finally {
    release()
  }
}

// ---------------------------------------------------------------- diff

function loadState(name, ctx) {
  if (name === 'baseline') {
    const files = baselineFiles(ctx.runDir, ctx.run, ctx.record)
    const manifests = new Map(ctx.eff.inventory.A.map(rel => [rel, JSON.parse(files.get(manifestPath(rel)).toString('utf8'))]))
    return { list: readJson(ctx.effListFile), manifests, root: ctx.eff.root }
  }
  if (name === 'workspace') {
    const root = ctx.eff.root
    checkPnpmVersion(root, checkPinsBeforePnpm(root))
    const projects = workspaceProjects(root).map(p => p.rel)
    const manifests = new Map(projects.map(rel => [rel, JSON.parse(fs.readFileSync(path.join(root, manifestPath(rel)), 'utf8'))]))
    return { list: lockfileList(root), manifests, root }
  }
  const m = /^state:(.+)$/.exec(name)
  if (m) {
    const g = findGroup(ctx.run, m[1])
    if (!g) throw usageError(`no group ${m[1]}`)
    const attempt = currentAttempt(g)
    if (!attempt?.previewHash) throw refused(`group ${m[1]} has no successful preview`)
    const { dir } = attemptFiles(ctx.runDir, g.id, attempt)
    const ws = path.join(dir, 'ws')
    return { list: readJson(path.join(dir, 'list.json')), manifests: manifestsIn(ws, ctx.eff.inventory.A), root: ws }
  }
  throw usageError(`unknown state ${name}; use baseline, workspace or state:<group>`)
}

function cmdDiff(opts) {
  const [stateName] = opts.positional
  if (!stateName) throw usageError('diff <state> [--against <state>]')
  const againstName = opts.against ?? 'baseline'
  if (againstName === stateName) throw usageError('diff needs two different states')
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const loaded = loadRun(runDir)
  const ctx = { ...loaded, runDir }
  const before = indexState(loadState(againstName, ctx))
  const after = indexState(loadState(stateName, ctx))
  const diff = semanticDiff(before, after)
  const cache = new Map()
  const getMeta = opts['no-metadata']
    ? () => null
    : (name, version) => {
        const key = `${name}@${version}`
        if (!cache.has(key)) {
          try {
            cache.set(key, viewMetadata(loaded.eff.root, name, version))
          } catch {
            cache.set(key, null)
          }
        }
        return cache.get(key)
      }
  addFlags(diff, before, after, getMeta)
  return { result: { from: againstName, to: stateName, ...diff }, text: formatDiff(diff), exit: EXIT.OK }
}

// ---------------------------------------------------------------- validation (stage 6)

const LIMITS = [
  'Environment files (.env*) are never copied: environment-dependent build output is unverified.',
  'Known baseline failures are not evidence; one counts only as unchanged when it fails the same way.',
]

// The dependency files of a state, and an identifier for it.
function stateFilesFor(runDir, run, record, stateName, { forGroup }) {
  if (stateName === 'baseline') {
    return { files: baselineFiles(runDir, run, record), stateId: `baseline:${run.baseline.recordSha256}:${(run.rebaselines ?? []).length}`, group: null }
  }
  const m = /^state:(.+)$/.exec(stateName ?? '')
  if (!m) throw usageError('--state must be baseline or state:<group>')
  const g = findGroup(run, m[1])
  if (!g) throw usageError(`no group ${m[1]}`)
  if (forGroup && !['approved', 'validated', 'validation-failed', 'rehearsal-failed'].includes(g.state)) {
    throw refused(`group ${g.id} is '${g.state}'; only an approved group is validated${g.replanReason ? ` (${g.replanReason})` : ''}`)
  }
  const attempt = currentAttempt(g)
  if (!attempt?.previewHash) throw refused(`group ${g.id} has no successful preview`)
  return { files: attemptFiles(runDir, g.id, attempt).files, stateId: attempt.previewHash, group: g }
}

function validationContext(runDir, label) {
  const p = vwsPaths(runDir, label)
  if (!fs.existsSync(p.manifest)) throw usageError(`no validation workspace ${label}`)
  const meta = readJson(p.manifest)
  const { bin, node } = ensurePrivateBin(runDir)
  const env = reducedEnv(p.ws, bin)
  return { p, meta, env, node, nxMode: meta.nxMode }
}

function runValidation({ runDir, run, record, eff, label, stateName, againstLabel }) {
  const differences = liveDifferences(run, eff, ownedState(runDir, run, record))
  if (differences.length) {
    throw conflict(`~/dev differs from the state the run owns (${differences.map(d => d.path).slice(0, 5).join(', ')}); validation copies its source, so resolve or acknowledge the differences first`, differences)
  }
  const { files, stateId, group } = stateFilesFor(runDir, run, record, stateName, { forGroup: stateName !== 'baseline' })
  let baselineResults = null
  if (againstLabel) {
    const bp = vwsPaths(runDir, againstLabel)
    if (!fs.existsSync(bp.results)) throw usageError(`no results for validation ${againstLabel}`)
    baselineResults = readJson(bp.results)
    const expectedBase = `baseline:${run.baseline.recordSha256}:${(run.rebaselines ?? []).length}`
    if (baselineResults.state !== 'baseline' || baselineResults.stateId !== expectedBase) throw refused(`${againstLabel} isn't a validation of the current baseline`)
  } else if (group) {
    throw usageError('validating a group needs --against <baseline-label>, a validation of the baseline')
  }
  const projects = eff.inventory.A
  const { bin, node } = ensurePrivateBin(runDir)
  const ws = createWorkspace({ runDir, label, root: eff.root, files, fileTargets: eff.fileTargets })
  const nxMode = ['nx', 'nx.json', '.nx/nxw.js'].every(f => fs.existsSync(path.join(ws.ws, f)))
  atomicWriteJson(ws.manifest, { label, state: stateName, stateId, createdAt: new Date().toISOString(), nxMode, copied: ws.copied, sourceFiles: ws.sourceCount })
  fs.mkdirSync(ws.logs)
  const env = reducedEnv(ws.ws, bin)
  checkPnpmInEnv(ws.ws, env)
  const results = { label, state: stateName, stateId, createdAt: new Date().toISOString(), nxMode, limits: LIMITS }

  const rehearsal = rehearse(ws.ws, env)
  fs.writeFileSync(path.join(ws.logs, 'rehearsal.log'), rehearsal.output)
  results.rehearsal = { exit: rehearsal.exit, cause: rehearsal.cause, durationMs: rehearsal.durationMs }
  if (rehearsal.exit === 0) {
    const inputs = () => protectedInputs(ws.ws, projects, eff.fileTargets)
    results.generation = runGeneration(ws.ws, env, ws.logs, inputs)
    if (results.generation.every(g => g.state === 'ok')) {
      results.boundary = verifyBoundary({ ws: ws.ws, env, files, projects, nodeReal: node, nxMode })
      results.matrix = buildMatrix(ws.ws, projects).map(item => runTarget({ ws: ws.ws, env, logs: ws.logs, item, nxMode, inputs }))
    }
  }
  const afterDiffs = liveDifferences(run, eff, ownedState(runDir, run, record))
  results.workspaceUntouched = afterDiffs.length === 0
  if (!results.workspaceUntouched) results.workspaceChanges = afterDiffs
  results.boundaryOk = Boolean(results.boundary && Object.values(results.boundary).every(c => c.ok)) && results.workspaceUntouched && !(results.matrix ?? []).some(c => c.outcome === 'invalid')
  results.matrix ??= []
  if (baselineResults) results.comparison = { against: againstLabel, ...compareRuns(baselineResults, results) }
  writeResults(ws.results, results)
  return { results, group }
}

function cmdValidate(opts) {
  const [label] = opts.positional
  if (!label || !opts.state) throw usageError('validate <label> --state <baseline|state:<group>> [--against <baseline-label>]')
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { record, eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  if (refreshChain(fresh)) writeRunJson(runDir, fresh)
  refuseIfIncomplete(fresh, 'validate')
  const release = acquireLock(runDir, `validate ${label}`)
  try {
    const { results, group } = runValidation({ runDir, run: fresh, record, eff, label, stateName: opts.state, againstLabel: opts.against })
    let groupState = null
    if (group) {
      groupState = results.rehearsal.exit !== 0 ? 'rehearsal-failed' : results.comparison.verdict === 'validated' ? 'validated' : 'validation-failed'
      saveRun(runDir, r => {
        const g = findGroup(r, group.id)
        if (currentAttempt(g).previewHash !== results.stateId) throw conflict(`group ${group.id} changed during validation`)
        g.state = groupState
        g.validation = { label, against: opts.against, verdict: results.comparison.verdict, at: new Date().toISOString() }
      })
    } else {
      saveRun(runDir, r => {
        r.validations = [...(r.validations ?? []), { label, state: opts.state, boundaryOk: results.boundaryOk, at: results.createdAt }]
      })
    }
    const ok = group ? groupState === 'validated' : results.rehearsal.exit === 0 && results.boundaryOk
    return { result: summariseValidation(results, groupState), exit: ok ? EXIT.OK : EXIT.DIFF }
  } finally {
    release()
  }
}

function summariseValidation(results, groupState) {
  const counts = {}
  for (const c of results.matrix) counts[c.outcome] = (counts[c.outcome] ?? 0) + 1
  return {
    label: results.label,
    state: results.state,
    rehearsal: results.rehearsal,
    generation: results.generation ?? [],
    boundaryOk: results.boundaryOk,
    boundary: results.boundary ? Object.fromEntries(Object.entries(results.boundary).map(([k, v]) => [k, v.applicable === false ? 'not applicable (no Nx in this workspace)' : v.ok ? 'ok' : v.problems])) : null,
    workspaceUntouched: results.workspaceUntouched,
    matrix: counts,
    ...(results.comparison ? { comparison: { verdict: results.comparison.verdict, problems: results.comparison.problems, summary: results.comparison.summary, against: results.comparison.against, knownFailures: results.comparison.knownFailures } } : {}),
    ...(groupState ? { groupState } : {}),
    limits: results.limits,
  }
}

function cmdCompare(opts) {
  const [baseLabel, label] = opts.positional
  if (!baseLabel || !label) throw usageError('compare <baseline-label> <label>')
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  loadRun(runDir)
  const read = l => {
    const f = vwsPaths(runDir, l).results
    if (!fs.existsSync(f)) throw usageError(`no results for validation ${l}`)
    return readJson(f)
  }
  const c = compareRuns(read(baseLabel), read(label))
  return { result: c, exit: c.verdict === 'validated' ? EXIT.OK : EXIT.DIFF }
}

function cmdVws(opts) {
  const [sub, label, target] = opts.positional
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { run, record, eff } = loadRun(runDir)
  if (sub === 'create') {
    if (!label || !opts.state) throw usageError('vws create <label> --state <baseline|state:<group>>')
    refuseIfIncomplete(readRunJson(runDir), 'vws create')
    const differences = liveDifferences(run, eff, ownedState(runDir, run, record))
    if (differences.length) throw conflict('~/dev differs from the state the run owns; resolve or acknowledge the differences first', differences)
    const { files, stateId } = stateFilesFor(runDir, run, record, opts.state, { forGroup: false })
    const release = acquireLock(runDir, `vws create ${label}`)
    try {
      const { bin } = ensurePrivateBin(runDir)
      const ws = createWorkspace({ runDir, label, root: eff.root, files, fileTargets: eff.fileTargets })
      const nxMode = ['nx', 'nx.json', '.nx/nxw.js'].every(f => fs.existsSync(path.join(ws.ws, f)))
      atomicWriteJson(ws.manifest, { label, state: opts.state, stateId, createdAt: new Date().toISOString(), nxMode, copied: ws.copied, sourceFiles: ws.sourceCount })
      fs.mkdirSync(ws.logs)
      const env = reducedEnv(ws.ws, bin)
      checkPnpmInEnv(ws.ws, env)
      const rehearsal = rehearse(ws.ws, env)
      fs.writeFileSync(path.join(ws.logs, 'rehearsal.log'), rehearsal.output)
      const generation = rehearsal.exit === 0 ? runGeneration(ws.ws, env, ws.logs, () => protectedInputs(ws.ws, eff.inventory.A, eff.fileTargets)) : []
      return { result: { label, ws: ws.ws, rehearsal: { exit: rehearsal.exit, cause: rehearsal.cause }, generation }, exit: rehearsal.exit === 0 && generation.every(g => g.state === 'ok') ? EXIT.OK : EXIT.DIFF }
    } finally {
      release()
    }
  }
  if (sub === 'verify') {
    const ctx = validationContext(runDir, label)
    const { files } = stateFilesFor(runDir, run, record, ctx.meta.state, { forGroup: false })
    const boundary = verifyBoundary({ ws: ctx.p.ws, env: ctx.env, files, projects: eff.inventory.A, nodeReal: ctx.node, nxMode: ctx.nxMode })
    const ok = Object.values(boundary).every(c => c.ok)
    return { result: { label, boundary }, exit: ok ? EXIT.OK : EXIT.DIFF }
  }
  if (sub === 'run') {
    const ctx = validationContext(runDir, label)
    const m = /^([^:]+):(.+)$/.exec(target ?? '')
    if (!m) throw usageError('vws run <label> <project>:<target>')
    const item = buildMatrix(ctx.p.ws, eff.inventory.A).find(i => i.project === m[1] && i.target === m[2])
    if (!item) throw usageError(`${target} isn't in the validation matrix`)
    const r = runTarget({ ws: ctx.p.ws, env: ctx.env, logs: ctx.p.logs, item, nxMode: ctx.nxMode, inputs: () => protectedInputs(ctx.p.ws, eff.inventory.A, eff.fileTargets) })
    return { result: r, exit: r.outcome === 'pass' ? EXIT.OK : EXIT.DIFF }
  }
  if (sub === 'discard') {
    const p = vwsPaths(runDir, label ?? '')
    if (!fs.existsSync(p.ws)) throw usageError(`no workspace for ${label}`)
    const release = acquireLock(runDir, `vws discard ${label}`)
    try {
      fs.rmSync(p.ws, { recursive: true }) // only the workspace copy; results and logs stay
      return { result: { label, discarded: p.ws, kept: ['results.json', 'logs/', 'vws.json'].filter(f => fs.existsSync(path.join(p.dir, f))) }, exit: EXIT.OK }
    } finally {
      release()
    }
  }
  throw usageError('vws <create|verify|run|discard> <label> ...')
}

// ---------------------------------------------------------------- apply and restore (stage 5)

const UNFINISHED_OPS = new Set(['applying', 'restoring', 'files-restored'])
const INCOMPLETE_GROUP = new Set(['checkpointed', 'applying', 'partial', 'postcheck-failed', 'rolling-back'])
const APPLIED = new Set(['applying', 'partial', 'applied', 'postcheck-failed', 'complete', 'rolling-back'])

// While an apply or restore is unfinished, or a group is part-way applied, only recovery commands run.
function refuseIfIncomplete(run, command) {
  const op = (run.operations ?? []).find(o => UNFINISHED_OPS.has(o.status))
  if (op) throw refused(`operation ${op.opId} (${op.kind} ${op.group ?? op.to ?? ''}) is unfinished; only status, check, diff, apply --resume, capture-partial, restore-plan and restore are allowed (${command} refused)`)
  const g = run.groups.find(x => INCOMPLETE_GROUP.has(x.state))
  if (g) throw refused(`group ${g.id} is '${g.state}'; recover it first (apply --retry-install, or restore-plan/restore) (${command} refused)`)
}

const attemptByHash = (g, hash) => g.attempts.find(a => a.previewHash === hash)

function groupResultFiles(runDir, g) {
  const hash = g.apply?.previewHash ?? currentAttempt(g)?.previewHash
  return attemptFiles(runDir, g.id, attemptByHash(g, hash)).files
}

// The dependency state the run owns now: after the last complete group, or the baseline.
function ownedState(runDir, run, record) {
  const last = run.groups.filter(g => g.state === 'complete').at(-1)
  if (!last) return { label: 'baseline', files: baselineFiles(runDir, run, record), expected: null }
  const files = groupResultFiles(runDir, last)
  return { label: `state:${last.id}`, files, expected: { files: shaMap(files), installed: last.apply.installed } }
}

function liveDifferences(run, eff, owned) {
  return compareWithBaseline(eff.root, eff, { acks: run.acks, projectRels: eff.inventory.A, expected: owned.expected, ignoreStoreDirs: run.knownOrphans ?? [] }).differences
}

const manifestsFrom = (files, projects) => new Map(projects.map(rel => [rel, JSON.parse(files.get(manifestPath(rel)).toString('utf8'))]))

function writeCheckpoint(runDir, opId, group, files, root, projects) {
  const dir = path.join(runDir, 'checkpoints', opId)
  fs.mkdirSync(path.dirname(dir), { recursive: true })
  fs.mkdirSync(dir) // exclusive
  for (const [rel, content] of files) {
    const dest = path.join(dir, 'files', rel)
    fs.mkdirSync(path.dirname(dest), { recursive: true })
    atomicWrite(dest, content)
  }
  atomicWriteJson(path.join(dir, 'checkpoint.json'), {
    group, opId, at: new Date().toISOString(),
    files: Object.fromEntries([...shaMap(files)]),
    installed: snapshotInstalled(root, projects.filter(p => p !== '.')),
  })
}

function readCheckpoint(runDir, opId) {
  const dir = path.join(runDir, 'checkpoints', opId)
  const meta = readJson(path.join(dir, 'checkpoint.json'))
  const files = new Map()
  for (const [rel, sha] of Object.entries(meta.files)) {
    const content = fs.readFileSync(path.join(dir, 'files', rel))
    if (sha256(content) !== sha) throw refused(`checkpoint ${opId}: ${rel} doesn't match its recorded hash`)
    files.set(rel, content)
  }
  return { files, installed: meta.installed }
}

function validationSnapshot(runDir, g, projects) {
  const p = vwsPaths(runDir, g.validation.label)
  if (!fs.existsSync(p.ws)) return null
  return snapshotInstalled(p.ws, projects.filter(x => x !== '.'))
}

// Install, then capture or check. Called with the run lock held, after every journal entry is done.
function finishApply({ runDir, eff, op, g, targetFiles, baseFiles }) {
  const root = eff.root
  const projects = eff.inventory.A
  op.stage = 'installing'
  saveJournal(runDir, op)
  faultPoint('apply:before-install')
  const install = frozenInstall(root)
  if (install.status !== 0) {
    const cap = capturePartial({ root, runDir, group: g.id, opId: op.opId, cause: install.cause, output: install.output, projects, expectedFiles: shaMap(targetFiles) })
    op.stage = 'partial'
    saveJournal(runDir, op)
    saveRun(runDir, r => {
      const rg = findGroup(r, g.id)
      rg.state = 'partial'
      rg.apply.partial = { cause: install.cause, capture: cap.dir }
      r.operations.find(o => o.opId === op.opId).status = 'partial'
    })
    return { result: { group: g.id, state: 'partial', cause: install.cause, capture: cap.dir, filesMatchTarget: cap.filesMatchTarget, next: 'restore (restore-plan, restore), or act yourself and then apply --retry-install' }, exit: EXIT.DIFF }
  }
  op.stage = 'installed'
  saveJournal(runDir, op)
  saveRun(runDir, r => {
    findGroup(r, g.id).state = 'applied'
  })
  const checks = postInstallChecks({
    root, projects, targetFiles: shaMap(targetFiles), baseline: eff,
    expectedInstalled: validationSnapshot(runDir, g, projects),
    previousManifests: manifestsFrom(baseFiles, projects),
  })
  const installed = snapshotInstalled(root, projects.filter(p => p !== '.'))
  op.stage = 'done'
  saveJournal(runDir, op)
  saveRun(runDir, r => {
    const rg = findGroup(r, g.id)
    rg.state = checks.ok ? 'complete' : 'postcheck-failed'
    rg.apply.postcheck = checks
    if (checks.ok) rg.apply.installed = installed
    rg.apply.completedAt = new Date().toISOString()
    r.operations.find(o => o.opId === op.opId).status = 'complete'
  })
  return { result: { group: g.id, state: checks.ok ? 'complete' : 'postcheck-failed', postcheck: checks }, exit: checks.ok ? EXIT.OK : EXIT.DIFF }
}

function cmdApply(opts) {
  const [groupId] = opts.positional
  if (!groupId) throw usageError('apply <group> [--resume <op-id> | --retry-install]')
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { record, eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  if (refreshChain(fresh)) writeRunJson(runDir, fresh)
  const g = findGroup(fresh, groupId)
  if (!g) throw usageError(`no group ${groupId}`)
  const root = eff.root
  if (opts.resume || opts['retry-install']) return recoverApply({ runDir, fresh, record, eff, g, opts })

  refuseIfIncomplete(fresh, 'apply')
  const attempt = currentAttempt(g)
  if (g.state !== 'validated') throw refused(`group ${groupId} is '${g.state}'; only a validated group is applied${g.replanReason ? ` (${g.replanReason})` : ''}`)
  const plan = latestPlan(fresh)
  if (!g.approval || g.approval.previewHash !== attempt.previewHash || g.approval.planVersion !== plan?.version) throw refused(`group ${groupId}'s approval is stale: it must name the current preview and plan v${plan?.version}`)
  const results = fs.existsSync(vwsPaths(runDir, g.validation?.label ?? '_').results) ? readJson(vwsPaths(runDir, g.validation.label).results) : null
  if (!results || results.stateId !== attempt.previewHash || results.comparison?.verdict !== 'validated') throw refused(`group ${groupId} has no validation of its current preview`)
  if (!fs.existsSync(vwsPaths(runDir, g.validation.label).ws)) throw refused(`validation workspace ${g.validation.label} was discarded; the postcheck compares with it, so validate again`)
  const index = fresh.groups.indexOf(g)
  const before = fresh.groups.slice(0, index).filter(x => x.state !== 'complete' && x.state !== 'deferred')
  if (before.length) throw refused(`groups apply in plan order; ${before.map(x => `${x.id} is '${x.state}'`).join(', ')}`)

  const owned = ownedState(runDir, fresh, record)
  if (owned.label !== (g.base === 'baseline' ? 'baseline' : `state:${g.base}`)) throw refused(`group ${groupId} builds on ${g.base}, but the workspace holds ${owned.label}`)
  const diffs = liveDifferences(fresh, eff, owned)
  if (diffs.length) throw conflict(`~/dev doesn't match ${owned.label}: ${diffs.slice(0, 5).map(d => `${d.kind} ${d.path}`).join(', ')}. Nothing was written`, diffs)

  const target = attemptFiles(runDir, g.id, attempt).files
  const baseFiles = owned.files
  for (const rel of new Set([...target.keys(), ...baseFiles.keys()])) {
    if (!(rel in eff.dependencyFiles)) throw refused(`${rel} isn't in the recorded dependency set; the helper writes nowhere else`)
  }
  for (const rel of ['pnpm-workspace.yaml', 'package.json', '.npmrc']) {
    const a = baseFiles.get(rel)
    const b = target.get(rel)
    if ((a ? sha256(a) : null) !== (b ? sha256(b) : null)) throw refused(`the preview changes ${rel}, a configuration file; dependency groups never do`)
  }
  const entries = sortStrings(new Set([...target.keys(), ...baseFiles.keys()]))
    .map(rel => ({ rel, from: baseFiles.has(rel) ? sha256(baseFiles.get(rel)) : null, to: target.has(rel) ? sha256(target.get(rel)) : null, done: false }))
    .filter(e => e.from !== e.to)

  const release = acquireLock(runDir, `apply ${groupId}`)
  try {
    const opId = newOpId('apply')
    writeCheckpoint(runDir, opId, g.id, baseFiles, root, eff.inventory.A)
    const op = { opId, kind: 'apply', group: g.id, previewHash: attempt.previewHash, planVersion: plan.version, stage: 'writing', entries, createdAt: new Date().toISOString() }
    startJournal(runDir, op)
    saveRun(runDir, r => {
      r.operations = [...(r.operations ?? []), { opId, kind: 'apply', group: g.id, status: 'applying', at: op.createdAt }]
      const rg = findGroup(r, g.id)
      rg.state = 'applying'
      rg.apply = { opId, previewHash: attempt.previewHash, planVersion: plan.version, checkpoint: opId, at: op.createdAt }
    })
    faultPoint('apply:after-checkpoint')
    runEntries(root, runDir, op, rel => target.get(rel))
    return finishApply({ runDir, eff, op, g, targetFiles: target, baseFiles })
  } finally {
    release()
  }
}

function recoverApply({ runDir, fresh, eff, g, opts }) {
  const root = eff.root
  const opRec = (fresh.operations ?? []).find(o => o.kind === 'apply' && o.group === g.id && o.opId === (opts.resume ?? g.apply?.opId))
  if (!opRec) throw usageError(`no apply operation ${opts.resume ?? ''} for group ${g.id}`)
  const op = readJournalFile(runDir, opRec.opId)
  const target = attemptFiles(runDir, g.id, attemptByHash(g, op.previewHash)).files
  const { files: baseFiles } = readCheckpoint(runDir, opRec.opId)
  const release = acquireLock(runDir, `apply ${g.id} ${opts.resume ? '--resume' : '--retry-install'}`)
  try {
    if (opts.resume) {
      if (opRec.status !== 'applying') throw refused(`operation ${opRec.opId} is '${opRec.status}', not interrupted`)
      verifyForResume(root, op)
      saveJournal(runDir, op)
      if (op.stage === 'writing') runEntries(root, runDir, op, rel => target.get(rel))
      return finishApply({ runDir, eff, op, g, targetFiles: target, baseFiles })
    }
    if (g.state !== 'partial') throw refused(`group ${g.id} is '${g.state}'; --retry-install is for a 'partial' group`)
    const off = op.entries.filter(e => currentHash(root, e.rel) !== e.to).map(e => e.rel)
    const config = ['pnpm-workspace.yaml', 'package.json', '.npmrc'].filter(rel => (rel in eff.dependencyFiles) && currentHash(root, rel) !== (baseFiles.has(rel) ? sha256(baseFiles.get(rel)) : null))
    if (off.length || config.length) throw conflict(`files changed since the failed install (${[...off, ...config].join(', ')}); restore instead, or adopt the change with ack --rebaseline after restoring`)
    saveRun(runDir, r => {
      r.operations.find(o => o.opId === opRec.opId).status = 'applying'
    })
    return finishApply({ runDir, eff, op, g, targetFiles: target, baseFiles })
  } finally {
    release()
  }
}

// After an interruption during the install (the process ended before it could capture).
function cmdCapturePartial(opts) {
  const [groupId] = opts.positional
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  const g = findGroup(fresh, groupId ?? '')
  if (!g || g.state !== 'applying') throw refused(`capture-partial is for a group left in 'applying'`)
  const op = readJournalFile(runDir, g.apply.opId)
  if (op.stage !== 'installing') throw refused(`the apply was interrupted while writing files (stage '${op.stage}'); use apply --resume or restore`)
  const target = attemptFiles(runDir, g.id, attemptByHash(g, op.previewHash)).files
  const release = acquireLock(runDir, `capture-partial ${g.id}`)
  try {
    const cap = capturePartial({ root: eff.root, runDir, group: g.id, opId: op.opId, cause: 'interrupted during install', projects: eff.inventory.A, expectedFiles: shaMap(target) })
    op.stage = 'partial'
    saveJournal(runDir, op)
    saveRun(runDir, r => {
      const rg = findGroup(r, g.id)
      rg.state = 'partial'
      rg.apply.partial = { cause: 'interrupted during install', capture: cap.dir }
      r.operations.find(o => o.opId === op.opId).status = 'partial'
    })
    return { result: { group: g.id, state: 'partial', capture: cap.dir }, exit: EXIT.OK }
  } finally {
    release()
  }
}

// The restore plan: per dependency file, restore, delete, none or refuse; and a token over the
// whole plan and the current state.
function computeRestorePlan(runDir, fresh, record, eff, to) {
  if ((fresh.operations ?? []).some(o => o.kind === 'restore' && UNFINISHED_OPS.has(o.status))) throw refused('a restore is unfinished; use restore --resume')
  const appliedGroups = fresh.groups.filter(g => APPLIED.has(g.state))
  let target
  let targetInstalled
  let undo
  if (to === 'baseline') {
    target = baselineFiles(runDir, fresh, record)
    targetInstalled = eff.installed
    undo = appliedGroups
  } else {
    const m = /^checkpoint:(.+)$/.exec(to ?? '')
    if (!m) throw usageError('--to baseline | checkpoint:<group>')
    const g = findGroup(fresh, m[1])
    if (!g?.apply?.checkpoint || !APPLIED.has(g.state)) throw refused(`group ${m[1]} has no applied checkpoint`)
    ;({ files: target, installed: targetInstalled } = readCheckpoint(runDir, g.apply.checkpoint))
    undo = appliedGroups.slice(appliedGroups.indexOf(g))
  }
  if (undo.length === 0) throw refused('no applied group to undo')
  const latest = undo.at(-1)
  const allowed = new Map()
  const allow = (rel, sha) => (allowed.get(rel) ?? allowed.set(rel, new Set()).get(rel)).add(sha)
  if (latest.state === 'applying') {
    const op = readJournalFile(runDir, latest.apply.opId)
    const { files: base } = readCheckpoint(runDir, latest.apply.opId)
    for (const [rel, c] of base) allow(rel, sha256(c))
    for (const e of op.entries) {
      allow(e.rel, e.from)
      allow(e.rel, e.to)
    }
  } else {
    for (const [rel, c] of groupResultFiles(runDir, latest)) allow(rel, sha256(c))
  }
  const rels = sortStrings(new Set([...target.keys(), ...allowed.keys()]))
  const actions = rels.map(rel => {
    const current = currentHash(eff.root, rel)
    const want = target.has(rel) ? sha256(target.get(rel)) : null
    if (!allowed.get(rel)?.has(current)) return { rel, action: 'refuse', current, expected: [...(allowed.get(rel) ?? [])], target: want }
    return { rel, action: current === want ? 'none' : want === null ? 'delete' : 'restore', current, target: want }
  })
  const token = sha256(canonicalJson({ to, undo: undo.map(g => g.id), actions })).slice(0, 24)
  return { to, undo: undo.map(g => g.id), actions, token, target, targetInstalled }
}

function cmdRestorePlan(opts) {
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { record, eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  const plan = computeRestorePlan(runDir, fresh, record, eff, opts.to)
  const refusals = plan.actions.filter(a => a.action === 'refuse')
  return {
    result: {
      to: plan.to, undo: plan.undo, token: refusals.length ? null : plan.token,
      actions: plan.actions.filter(a => a.action !== 'none'),
      unchanged: plan.actions.filter(a => a.action === 'none').length,
      refusals: refusals.length,
      then: ['pnpm install --frozen-lockfile (in the workspace, its own settings)', 'post-install checks against the target', 'check'],
    },
    exit: refusals.length ? EXIT.CONFLICT : EXIT.OK,
  }
}

function finishRestore({ runDir, eff, op, target, targetInstalled }) {
  const root = eff.root
  op.stage = 'files-restored'
  saveJournal(runDir, op)
  saveRun(runDir, r => {
    r.operations.find(o => o.opId === op.opId).status = 'files-restored'
  })
  faultPoint('restore:before-install')
  const install = frozenInstall(root)
  if (install.status !== 0) {
    fs.writeFileSync(path.join(runDir, 'journal', `${op.opId}.install.log`), install.output)
    return { result: { opId: op.opId, state: 'files-restored', installFailed: install.cause, next: 'restore --resume once the cause is resolved' }, exit: EXIT.DIFF }
  }
  const checks = postInstallChecks({ root, projects: eff.inventory.A, targetFiles: shaMap(target), baseline: eff, expectedInstalled: targetInstalled, previousManifests: null })
  const now = snapshotInstalled(root, eff.inventory.A.filter(p => p !== '.'))
  const orphans = now.storeDirs.filter(d => !(targetInstalled?.storeDirs ?? []).includes(d))
  op.stage = 'done'
  saveJournal(runDir, op)
  saveRun(runDir, r => {
    r.operations.find(o => o.opId === op.opId).status = checks.ok ? 'complete' : 'complete-postcheck-failed'
    r.knownOrphans = sortStrings(new Set([...(r.knownOrphans ?? []), ...orphans]))
    let first = r.groups.length
    for (const id of op.undo) {
      const rg = findGroup(r, id)
      rg.state = 'rolled-back'
      rg.rolledBack = { opId: op.opId, at: new Date().toISOString() }
      first = Math.min(first, r.groups.indexOf(rg))
    }
    invalidateAfter(r, r.groups.indexOf(findGroup(r, op.undo.at(-1))), `${op.undo.join(', ')} rolled back`)
  })
  return { result: { opId: op.opId, state: 'complete', rolledBack: op.undo, postcheck: checks, newOrphans: orphans }, exit: checks.ok ? EXIT.OK : EXIT.DIFF }
}

function cmdRestore(opts) {
  const runDir = runDirFor(opts, opts.root ? resolveWorkspaceRoot(opts.root) : undefined)
  const { record, eff } = loadRun(runDir)
  const fresh = readRunJson(runDir)
  if (opts.resume) {
    const opRec = (fresh.operations ?? []).find(o => o.opId === opts.resume && o.kind === 'restore')
    if (!opRec || !UNFINISHED_OPS.has(opRec.status)) throw refused(`no unfinished restore ${opts.resume}`)
    const op = readJournalFile(runDir, opRec.opId)
    const target = op.to === 'baseline' ? baselineFiles(runDir, fresh, record) : readCheckpoint(runDir, findGroup(fresh, op.to.slice('checkpoint:'.length)).apply.checkpoint).files
    const targetInstalled = op.to === 'baseline' ? eff.installed : readCheckpoint(runDir, findGroup(fresh, op.to.slice('checkpoint:'.length)).apply.checkpoint).installed
    const release = acquireLock(runDir, 'restore --resume')
    try {
      verifyForResume(eff.root, op)
      saveJournal(runDir, op)
      if (op.stage === 'writing') runEntries(eff.root, runDir, op, rel => target.get(rel) ?? null)
      return finishRestore({ runDir, eff, op, target, targetInstalled })
    } finally {
      release()
    }
  }
  if (!opts.to || !opts.token) throw usageError('restore --to <baseline|checkpoint:<group>> --token <token from restore-plan> | restore --resume <op-id>')
  const plan = computeRestorePlan(runDir, fresh, record, eff, opts.to)
  if (plan.actions.some(a => a.action === 'refuse')) throw conflict('the restore plan has conflicts; resolve them, then make a new plan', plan.actions.filter(a => a.action === 'refuse'))
  if (plan.token !== opts.token) throw conflict('the token no longer matches: something changed since the plan was shown. Make a new plan')
  const release = acquireLock(runDir, `restore --to ${opts.to}`)
  try {
    const opId = newOpId('restore')
    const op = {
      opId, kind: 'restore', to: plan.to, undo: plan.undo, stage: 'writing', createdAt: new Date().toISOString(),
      entries: plan.actions.filter(a => a.action === 'restore' || a.action === 'delete').map(a => ({ rel: a.rel, from: a.current, to: a.target, done: false })),
    }
    startJournal(runDir, op)
    saveRun(runDir, r => {
      r.operations = [...(r.operations ?? []), { opId, kind: 'restore', to: plan.to, status: 'restoring', at: op.createdAt }]
      for (const id of plan.undo) findGroup(r, id).state = 'rolling-back'
    })
    runEntries(eff.root, runDir, op, rel => plan.target.get(rel) ?? null)
    return finishRestore({ runDir, eff, op, target: plan.target, targetInstalled: plan.targetInstalled })
  } finally {
    release()
  }
}

// ---------------------------------------------------------------- main

const COMMANDS = { init: cmdInit, status: cmdStatus, check: cmdCheck, ack: cmdAck, diff: cmdDiff, preview: cmdPreview, approve: cmdApprove, defer: cmdDefer, vws: cmdVws, validate: cmdValidate, compare: cmdCompare, plan: cmdPlan, apply: cmdApply, 'capture-partial': cmdCapturePartial, 'restore-plan': cmdRestorePlan, restore: cmdRestore }

function print(out, json) {
  if (json) {
    process.stdout.write(`${JSON.stringify(out.result, null, 2)}\n`)
  } else if (out.text) {
    process.stdout.write(`${out.text}\n`)
  } else {
    process.stdout.write(`${JSON.stringify(out.result, null, 2)}\n`)
  }
}

function main(argv) {
  let parsed
  try {
    parsed = parseArgs(argv)
    const { command, opts } = parsed
    if (!command || command === 'help' || command === '--help') {
      process.stdout.write('usage: depstate <init|status|check|ack|diff|preview|approve|defer|plan|vws|validate|compare|apply|capture-partial|restore-plan|restore> [options]   (references/helper.md)\n')
      return command ? EXIT.OK : EXIT.USAGE
    }
    if (LATER[command]) throw refused(`${command} isn't available until stage ${LATER[command]}`)
    const fn = COMMANDS[command]
    if (!fn) throw usageError(`unknown command ${command}`)
    const out = fn(opts)
    print(out, opts.json)
    return out.exit
  } catch (err) {
    // Anything unexpected fails closed: nothing the command produced is trusted.
    const code = err instanceof DepstateError ? err.exitCode : EXIT.REFUSED
    const message = err instanceof DepstateError ? err.message : `internal error: ${err.message}`
    const payload = { error: message, ...(err.details ? { details: err.details } : {}) }
    if (parsed?.opts?.json) process.stdout.write(`${JSON.stringify(payload, null, 2)}\n`)
    process.stderr.write(`depstate: ${message}\n`)
    if (err.details && !parsed?.opts?.json) process.stderr.write(`${JSON.stringify(err.details, null, 2)}\n`)
    return code
  }
}

process.exitCode = main(process.argv.slice(2))
