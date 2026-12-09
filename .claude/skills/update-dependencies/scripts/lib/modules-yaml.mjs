// Reader for pnpm's internal node_modules/.modules.yaml.
//
// This is a deliberate, version-specific dependency on pnpm internals (decided 2026-12-08,
// references/helper.md#modulesyaml-reader). No documented pnpm command lists the optional
// packages pnpm skipped on this platform (pnpm-behaviour.md Q26), and the installed package-set
// comparison needs that list. The reader therefore accepts exactly the format observed with
// pnpm 12.26.0 and fails closed on anything else: an unrecognised file is never read as an
// empty or successful result.

import fs from 'node:fs'
import { refused } from './errors.mjs'

export const MODULES_FORMAT = Object.freeze({
  packageManager: 'pnpm@12.26.0',
  layoutVersion: 5,
  nodeLinker: 'isolated',
  virtualStoreDir: '.pnpm',
})

const PACKAGE_REF = /^(?:@[^/@\s]+\/)?[^/@\s]+@[^\s]+$/

// Returns { skipped: string[] } or throws a refusal naming the first mismatch.
export function parseModulesYaml(text, source = '.modules.yaml') {
  const fail = why => refused(`unrecognised ${source} (expected the pnpm 12.26.0 format): ${why}`)
  let data
  try {
    data = JSON.parse(text)
  } catch (err) {
    throw fail(`not JSON (${err.message})`)
  }
  if (!data || typeof data !== 'object' || Array.isArray(data)) throw fail('not an object')
  for (const [key, expected] of Object.entries(MODULES_FORMAT)) {
    if (!(key in data)) throw fail(`missing field ${key}`)
    if (data[key] !== expected) throw fail(`${key} is ${JSON.stringify(data[key])}, expected ${JSON.stringify(expected)}`)
  }
  if (!('skipped' in data)) throw fail('missing field skipped')
  if (!Array.isArray(data.skipped)) throw fail('skipped is not an array')
  for (const entry of data.skipped) {
    if (typeof entry !== 'string' || !PACKAGE_REF.test(entry)) throw fail(`skipped entry ${JSON.stringify(entry)} is not a name@version`)
  }
  return { skipped: [...data.skipped] }
}

export function readModulesYaml(abs) {
  let text
  try {
    text = fs.readFileSync(abs, 'utf8')
  } catch (err) {
    throw refused(`cannot read ${abs}: ${err.code || err.message}`)
  }
  return parseModulesYaml(text, abs)
}

// 'name@version(peer...)' -> 'name@version'
export const stripPeerSuffix = ref => {
  const i = ref.indexOf('(')
  return i === -1 ? ref : ref.slice(0, i)
}
