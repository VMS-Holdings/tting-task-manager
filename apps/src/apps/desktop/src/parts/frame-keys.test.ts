import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { isShellKey } from '../screens/plugins/model'
import { KEYS_HASH, withKeys, withKeysOnly } from './frame-keys'

const SCRIPT = readFileSync(new URL('./send-keys.js', import.meta.url), 'utf8').trim()

describe('frame-keys', () => {
  it('is let through by the hash, here and in the app window', () => {
    const conf = JSON.parse(readFileSync(new URL('../../src-tauri/tauri.conf.json', import.meta.url), 'utf8')) as { app: { security: { csp: string } } }
    expect(KEYS_HASH).toBe(`sha256-${createHash('sha256').update(SCRIPT).digest('base64')}`)
    expect(conf.app.security.csp).toContain(`script-src 'self' '${KEYS_HASH}';`)
  })

  it('stays behind the doctype and in front of everything else', () => {
    const tag = `<script>${SCRIPT}</script>`
    expect(withKeys('\n<!DOCTYPE html><p>x')).toBe(`\n<!DOCTYPE html>${tag}<p>x`)
    expect(withKeys('<p>한글')).toBe(`${tag}<p>한글`)
    expect(withKeysOnly('<!doctype html><p>x')).toBe(`<!doctype html><meta http-equiv="Content-Security-Policy" content="script-src '${KEYS_HASH}'">${tag}<p>x`)
  })

  it('sends up the same keys the shell takes', () => {
    const sent = /'([^']+)'\.includes\(e\.key\)/.exec(SCRIPT)![1]!
    const taken = Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i)).filter((key) => isShellKey({ key, metaKey: true }))
    expect([...sent].sort()).toEqual(taken.sort())
  })
})
