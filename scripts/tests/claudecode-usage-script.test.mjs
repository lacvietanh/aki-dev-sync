// Tests scripts/get-claudecode-usage.sh's .claude.json selection under /bin/dash (the POSIX sh remote hosts use) and /bin/bash.
import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync, utimesSync, rmSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'

const scriptPath = join(dirname(fileURLToPath(import.meta.url)), '..', 'get-claudecode-usage.sh')
const scriptSrc = readFileSync(scriptPath, 'utf8')
const lines = scriptSrc.split('\n')
const startIdx = lines.findIndex((l) => l.startsWith('CLAUDE_JSON_PATH='))
assert.ok(startIdx >= 0, 'CLAUDE_JSON_PATH assignment must exist in get-claudecode-usage.sh')
const snippet = lines.slice(startIdx, startIdx + 2).join('\n') + '\nprintf "%s" "$CLAUDE_JSON_PATH"\n'

function runChoice(shell, setup) {
  const home = mkdtempSync(join(tmpdir(), 'aki-cc-json-'))
  try {
    const env = { PATH: '/usr/bin:/bin', HOME: home }
    setup(home, env)
    const r = spawnSync(shell, ['-c', snippet], { env, encoding: 'utf8' })
    assert.equal(r.status, 0, `${shell} exited ${r.status}: ${r.stderr}`)
    return { picked: r.stdout, home }
  } finally {
    rmSync(home, { recursive: true, force: true })
  }
}

for (const shell of ['/bin/dash', '/bin/bash']) {
  test(`${shell}: picks outer ~/.claude.json when only outer exists`, () => {
    const { picked, home } = runChoice(shell, (h) => {
      writeFileSync(join(h, '.claude.json'), '{}')
    })
    assert.equal(picked, join(home, '.claude.json'))
  })

  test(`${shell}: picks inner ~/.claude/.claude.json when only inner exists`, () => {
    const { picked, home } = runChoice(shell, (h) => {
      mkdirSync(join(h, '.claude'), { recursive: true })
      writeFileSync(join(h, '.claude', '.claude.json'), '{}')
    })
    assert.equal(picked, join(home, '.claude', '.claude.json'))
  })

  test(`${shell}: picks outer when both exist and outer is newer`, () => {
    const { picked, home } = runChoice(shell, (h) => {
      mkdirSync(join(h, '.claude'), { recursive: true })
      const outer = join(h, '.claude.json')
      const inner = join(h, '.claude', '.claude.json')
      writeFileSync(outer, '{}')
      writeFileSync(inner, '{}')
      utimesSync(inner, 1_700_000_000, 1_700_000_000)
      utimesSync(outer, 1_700_003_600, 1_700_003_600)
    })
    assert.equal(picked, join(home, '.claude.json'))
  })

  test(`${shell}: picks inner when both exist and inner is newer`, () => {
    const { picked, home } = runChoice(shell, (h) => {
      mkdirSync(join(h, '.claude'), { recursive: true })
      const outer = join(h, '.claude.json')
      const inner = join(h, '.claude', '.claude.json')
      writeFileSync(outer, '{}')
      writeFileSync(inner, '{}')
      utimesSync(outer, 1_700_000_000, 1_700_000_000)
      utimesSync(inner, 1_700_003_600, 1_700_003_600)
    })
    assert.equal(picked, join(home, '.claude', '.claude.json'))
  })

  test(`${shell}: CLAUDE_CONFIG_DIR overrides both default paths`, () => {
    let customDir = ''
    const { picked } = runChoice(shell, (h, env) => {
      customDir = join(h, 'custom-cfg')
      mkdirSync(join(h, '.claude'), { recursive: true })
      mkdirSync(customDir, { recursive: true })
      writeFileSync(join(h, '.claude.json'), '{}')
      writeFileSync(join(h, '.claude', '.claude.json'), '{}')
      writeFileSync(join(customDir, '.claude.json'), '{}')
      env.CLAUDE_CONFIG_DIR = customDir
    })
    assert.equal(picked, join(customDir, '.claude.json'))
  })
}
