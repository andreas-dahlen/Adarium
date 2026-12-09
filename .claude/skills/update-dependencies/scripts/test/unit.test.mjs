// Unit tests: no pnpm, no network, no workspace.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { test } from 'node:test'
import { DepstateError, EXIT } from '../lib/errors.mjs'
import { buildInventory, expandPatterns, patternMatches, readWorkspacePatterns } from '../lib/inventory.mjs'
import { addFlags, indexState, semanticDiff } from '../lib/listdiff.mjs'
import { MODULES_FORMAT, parseModulesYaml, stripPeerSuffix } from '../lib/modules-yaml.mjs'
import { safeRelative } from '../lib/paths.mjs'
import { classifySyncOutput, readLockfilePnpmPin, workspaceEnv } from '../lib/pnpm.mjs'

const FIXTURE = fs.readFileSync(path.join(import.meta.dirname, 'fixtures', 'modules-yaml-pnpm-12.26.0.json'), 'utf8')
const refusedWith = pattern => err => err instanceof DepstateError && err.exitCode === EXIT.REFUSED && pattern.test(err.message)

test('.modules.yaml: the recorded pnpm 12.26.0 format is read', () => {
  const { skipped } = parseModulesYaml(FIXTURE)
  assert.deepEqual(skipped, ['@emnapi/core@2.0.0-beta.3', '@esbuild/aix-ppc64@0.28.2', '@esbuild/darwin-arm64@0.28.2'])
  assert.equal(stripPeerSuffix('react-dom@18.3.1(react@18.3.1)'), 'react-dom@18.3.1')
})

test('.modules.yaml: every unexpected format fails closed, never as an empty result', () => {
  const base = JSON.parse(FIXTURE)
  const variants = {
    'not JSON': '{"layoutVersion": 5,',
    'YAML text': 'layoutVersion: 5\nskipped: []\n',
    'an array': '[]',
    'missing layoutVersion': JSON.stringify({ ...base, layoutVersion: undefined }),
    'another layoutVersion': JSON.stringify({ ...base, layoutVersion: 6 }),
    'another pnpm': JSON.stringify({ ...base, packageManager: 'pnpm@12.27.0' }),
    'hoisted linker': JSON.stringify({ ...base, nodeLinker: 'hoisted' }),
    'another virtual store': JSON.stringify({ ...base, virtualStoreDir: 'node_modules/.store' }),
    'no skipped': JSON.stringify({ ...base, skipped: undefined }),
    'skipped not an array': JSON.stringify({ ...base, skipped: { a: 1 } }),
    'skipped entry not a string': JSON.stringify({ ...base, skipped: [42] }),
    'skipped entry without version': JSON.stringify({ ...base, skipped: ['esbuild'] }),
  }
  for (const [label, text] of Object.entries(variants)) {
    assert.throws(() => parseModulesYaml(text), refusedWith(/unrecognised .*pnpm 12\.26\.0 format/), label)
  }
  assert.equal(MODULES_FORMAT.packageManager, 'pnpm@12.26.0')
})

test('pnpm-workspace.yaml: only a block list of scalars is read', () => {
  assert.deepEqual(
    readWorkspacePatterns("packages:\n  - 'a/b'\n  # comment\n  - \"c\"\n  - d/*  # trailing\n  - '!e'\nstrictPeerDependencies: true\n"),
    ['a/b', 'c', 'd/*', '!e'],
  )
  assert.throws(() => readWorkspacePatterns("packages: ['a']\n"), refusedWith(/not a block list/))
  assert.throws(() => readWorkspacePatterns('allowBuilds: {}\n'), refusedWith(/no `packages:`/))
  assert.throws(() => readWorkspacePatterns('packages:\n  - *alias\n'), refusedWith(/unrecognised line/))
  assert.throws(() => readWorkspacePatterns('packages:\n  - !tag x\n'), refusedWith(/unrecognised line/))
  assert.throws(() => readWorkspacePatterns('packages:\n  - a: b\n'), refusedWith(/unrecognised line/))
  assert.throws(() => readWorkspacePatterns('packages:\nfoo: 1\n'), refusedWith(/empty/))
})

test('pattern expansion: *, **, literals, negations, dot directories, the root', () => {
  assert.ok(patternMatches('*', 'lint'))
  assert.ok(!patternMatches('*', 'a/b'))
  assert.ok(!patternMatches('*', '.claude'))
  assert.ok(patternMatches('packages/**', 'packages/a/b'))
  assert.ok(patternMatches('./tools/*/', 'tools/x'))
  assert.ok(patternMatches('a/b-*', 'a/b-1'))
  assert.ok(!patternMatches('a/b-*', 'a/c-1'))
  const dirs = ['.', 'lint', 'depend', 'depend/depend-vscode', '.nx/installation', 'ad-web-launcher/archive/web', 'rust-wasm-js/rust/pkg']
  assert.deepEqual(expandPatterns(["*", 'depend/depend-vscode'], dirs), ['.', 'depend', 'depend/depend-vscode', 'lint'])
  assert.deepEqual(expandPatterns(['*', '!lint'], dirs), ['.', 'depend'])
})

test('inventory: A and B must agree; manifests outside the workspace are listed', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'depstate-inv-'))
  for (const d of ['', 'a', 'b', 'b/node_modules/x', 'c/target', 'vendor/pkg']) fs.mkdirSync(path.join(root, d), { recursive: true })
  for (const d of ['', 'a', 'b', 'b/node_modules/x', 'c/target', 'vendor/pkg']) fs.writeFileSync(path.join(root, d, 'package.json'), '{}')
  fs.writeFileSync(path.join(root, 'c', 'target', 'CACHEDIR.TAG'), 'Signature: 8a477f597d28d172789f06886806bc55')
  fs.writeFileSync(path.join(root, 'pnpm-workspace.yaml'), "packages:\n  - '*'\n")
  const agree = buildInventory(root, [{ rel: '.' }, { rel: 'a' }, { rel: 'b' }])
  assert.deepEqual(agree.C, ['.', 'a', 'b', 'vendor/pkg'], 'node_modules and CACHEDIR.TAG directories are skipped')
  assert.deepEqual([agree.onlyA, agree.onlyB, agree.outside], [[], [], ['vendor/pkg']])
  const disagree = buildInventory(root, [{ rel: '.' }, { rel: 'a' }])
  assert.deepEqual(disagree.onlyB, ['b'])
})

test('sync check: the three causes of exit 1 are told apart', () => {
  assert.equal(classifySyncOutput(0, '').state, 'in-sync')
  assert.equal(classifySyncOutput(1, 'Error: ERR_PNPM_NO_OFFLINE_META ...').state, 'indeterminate')
  const local = classifySyncOutput(1, 'ERR_PNPM_OUTDATED_LOCKFILE\n  local dependency "rust-wasm" at "rust/pkg" is outdated')
  assert.deepEqual(local, { state: 'file-target-drift', local: [{ name: 'rust-wasm', path: 'rust/pkg' }] })
  const out = classifySyncOutput(1, 'ERR_PNPM_OUTDATED_LOCKFILE\n      * 1 dependency is mismatched:\n        - react-dom (lockfile: ^18.3.1, manifest: ^18.2.0)\n')
  assert.deepEqual(out, { state: 'out-of-sync', mismatches: [{ name: 'react-dom', lockfile: '^18.3.1', manifest: '^18.2.0' }] })
  assert.equal(classifySyncOutput(1, 'something else').state, 'failed')
})

test('lockfile pnpm pin: read only from the exact block, otherwise not found', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'depstate-pin-'))
  const write = text => fs.writeFileSync(path.join(root, 'pnpm-lock.yaml'), text)
  const block = "---\nlockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    configDependencies: {}\n    packageManagerDependencies:\n      pnpm:\n        specifier: 12.26.0\n        version: 12.26.0\n\npackages: {}\n\n---\nlockfileVersion: '9.0'\n"
  write(block)
  assert.deepEqual(readLockfilePnpmPin(root), { found: true, specifier: '12.26.0', version: '12.26.0' })
  write("lockfileVersion: '9.0'\n")
  assert.equal(readLockfilePnpmPin(root).found, false)
  write(block.replace('        version: 12.26.0\n', ''))
  assert.equal(readLockfilePnpmPin(root).found, false)
  write("---\nlockfileVersion: '9.0'\n")
  assert.equal(readLockfilePnpmPin(root).found, false)
})

test('workspace env: the skill-only pnpm settings are stripped for ~/dev commands', () => {
  const env = workspaceEnv({ PATH: '/bin', PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT: 'true', npm_config_verify_deps_before_run: 'error', PNPM_CONFIG_STORE_DIR: '/s' })
  assert.deepEqual(env, { PATH: '/bin', PNPM_CONFIG_STORE_DIR: '/s' })
})

test('path safety: absolute, .., outside, symlinked parents are rejected', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'depstate-path-'))
  fs.mkdirSync(path.join(root, 'real'))
  fs.symlinkSync('real', path.join(root, 'link'))
  assert.equal(safeRelative(root, 'real/file.txt'), 'real/file.txt')
  for (const bad of ['/etc/passwd', '../x', 'a/../../x', '', 'link/file.txt']) {
    assert.throws(() => safeRelative(root, bad), err => err.exitCode === EXIT.USAGE, bad)
  }
})

// A synthetic two-state example for the semantic diff.
const W = '/w'
const node = (name, version, dir, deps) => ({ from: name, version, path: `${W}/node_modules/.pnpm/${dir}/node_modules/${name}`, ...(deps ? { dependencies: deps } : {}) })
const before = {
  root: W,
  manifests: new Map([['app', { dependencies: { 'react-dom': '^18.2.0', lib: 'workspace:*' }, devDependencies: { typescript: '^5.0.0' } }]]),
  list: [
    { path: W, private: true },
    {
      name: 'app', path: `${W}/app`,
      dependencies: {
        'react-dom': node('react-dom', '18.2.0', 'react-dom@18.2.0_react@18.2.0', { react: node('react', '18.2.0', 'react@18.2.0'), 'loose-envify': node('loose-envify', '1.4.0', 'loose-envify@1.4.0') }),
        lib: { from: 'lib', version: 'link:../lib', path: `${W}/lib` },
      },
      devDependencies: { typescript: node('typescript', '5.0.0', 'typescript@5.0.0') },
    },
  ],
}
const after = {
  root: W,
  manifests: new Map([['app', { dependencies: { 'react-dom': '^18.3.1', lib: 'workspace:*' }, devDependencies: { typescript: '^5.1.0' } }]]),
  list: [
    { path: W, private: true },
    {
      name: 'app', path: `${W}/app`,
      dependencies: {
        'react-dom': node('react-dom', '18.3.1', 'react-dom@18.3.1_react@18.3.1', { react: node('react', '18.3.1', 'react@18.3.1'), scheduler: node('scheduler', '0.23.2', 'scheduler@0.23.2') }),
        lib: { from: 'lib', version: 'link:../lib', path: `${W}/lib` },
      },
      devDependencies: { typescript: node('typescript', '5.1.0', 'typescript@5.1.0') },
    },
  ],
}
const META = {
  'react-dom@18.2.0': { peerDependencies: { react: '^18.2.0' } },
  'react-dom@18.3.1': { peerDependencies: { react: '^18.3.1' } },
  'typescript@5.0.0': { engines: { node: '>=12.20' } },
  'typescript@5.1.0': { engines: { node: '>=14.17' } },
  'react@18.2.0': {}, 'react@18.3.1': {},
  'scheduler@0.23.2': { deprecated: 'use something else' },
}

test('semantic diff: direct vs transitive, peer resolution, flags', () => {
  const b = indexState(before)
  const a = indexState(after)
  const diff = addFlags(semanticDiff(b, a), b, a, (n, v) => META[`${n}@${v}`] ?? {})
  const byName = Object.fromEntries(diff.direct.map(d => [d.name, d]))
  assert.deepEqual(Object.keys(byName).sort(), ['react-dom', 'typescript'], 'the workspace link is unchanged and not reported')
  assert.equal(byName['react-dom'].from.specifier, '^18.2.0')
  assert.equal(byName['react-dom'].to.dir, 'react-dom@18.3.1_react@18.3.1')
  // Both versions require react, which app doesn't declare: an existing condition, not flagged again.
  assert.deepEqual(byName['react-dom'].flags, ['peer-range-change'])
  assert.deepEqual(byName.typescript.flags, ['toolchain', 'engines-changed'])
  const t = Object.fromEntries(diff.transitive.map(x => [x.name, x]))
  assert.deepEqual(Object.keys(t).sort(), ['loose-envify', 'react', 'scheduler'])
  assert.deepEqual(t.react.from, ['18.2.0'])
  assert.deepEqual(t.react.to, ['18.3.1'])
  assert.deepEqual(t.scheduler.flags, ['new-package', 'deprecated: use something else'])
  assert.deepEqual(t['loose-envify'].flags, ['removed-package'])
  assert.deepEqual(diff.packagesAdded, ['scheduler'])
  assert.deepEqual(diff.packagesRemoved, ['loose-envify'])
})

test('semantic diff: auto-installed-peer flags only a peer the new version newly requires', () => {
  const b = indexState(before)
  const a = indexState(after)
  const meta = { ...META, 'react-dom@18.2.0': {} } // pretend the old version required no peer
  const diff = addFlags(semanticDiff(b, a), b, a, (n, v) => meta[`${n}@${v}`] ?? {})
  assert.ok(diff.direct.find(d => d.name === 'react-dom').flags.includes('auto-installed-peer: react'))
})

test('semantic diff: a peer-resolution-only change carries no version flags', () => {
  const moved = structuredClone(before.list)
  moved[1].dependencies['react-dom'].path = `${W}/node_modules/.pnpm/react-dom@18.2.0_react@18.2.1/node_modules/react-dom`
  const b = indexState(before)
  const a = indexState({ ...before, list: moved })
  const diff = addFlags(semanticDiff(b, a), b, a, () => { throw new Error('no metadata needed') })
  const rd = diff.direct.find(d => d.name === 'react-dom')
  assert.equal(rd.change, 'peer-resolution')
  assert.deepEqual(rd.flags, [])
})

test('semantic diff: without metadata, flags that need it are unevaluated, not clear', () => {
  const b = indexState(before)
  const a = indexState(after)
  const diff = addFlags(semanticDiff(b, a), b, a, () => null)
  const rd = diff.direct.find(d => d.name === 'react-dom')
  assert.deepEqual(rd.flags, [])
  assert.deepEqual(rd.unevaluated, ['peer-range-change', 'engines-changed', 'deprecated', 'auto-installed-peer'])
  assert.deepEqual(diff.direct.find(d => d.name === 'typescript').flags, ['toolchain'])
})

test('semantic diff: a manifest reordering alone is not a change', () => {
  const reordered = { ...before, manifests: new Map([['app', { devDependencies: { typescript: '^5.0.0' }, dependencies: { lib: 'workspace:*', 'react-dom': '^18.2.0' } }]]) }
  const diff = semanticDiff(indexState(before), indexState(reordered))
  assert.deepEqual([diff.direct, diff.transitive], [[], []])
})
