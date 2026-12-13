import crypto from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const appRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const layoutDir = path.join(appRoot, 'scripts/installer')
const SAVED_LAYOUT = /^dmg-layout-[0-9a-f]+\.DS_Store$/

// The DMG window's .DS_Store (bounds, background, icon size) that Finder wrote once, named after the tauri.conf.json settings it was made from: docs/ref/install-desktop.md § DMG window layout.
export function layoutFile() {
  const { productName, bundle } = JSON.parse(fs.readFileSync(path.join(appRoot, 'src-tauri/tauri.conf.json'), 'utf8'))
  const key = crypto.createHash('sha256').update(JSON.stringify({ productName, dmg: bundle.macOS.dmg })).digest('hex').slice(0, 8)
  return path.join(layoutDir, `dmg-layout-${key}.DS_Store`)
}

export function saveLayout(dsStorePath) {
  for (const name of fs.readdirSync(layoutDir)) if (SAVED_LAYOUT.test(name)) fs.rmSync(path.join(layoutDir, name))
  fs.copyFileSync(dsStorePath, layoutFile())
}
