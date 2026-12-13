import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import { layoutFile, saveLayout } from './dmg-layout.js'

const VALUE_SIZES = { long: 4, shor: 4, type: 4, bool: 1, comp: 8, dutc: 8 }

// Layout: https://metacpan.org/dist/Mac-Finder-DSStore/view/DSStoreFormat.pod (offsets inside the allocator count from byte 4).
function recordTree(store) {
  if (store.toString('latin1', 4, 8) !== 'Bud1') throw new Error('not a .DS_Store file')
  const allocator = 4 + store.readUInt32BE(8)
  const blockCount = store.readUInt32BE(allocator)
  const block = (id) => {
    const address = store.readUInt32BE(allocator + 8 + 4 * id)
    return { offset: 4 + (address & ~31), size: 1 << (address & 31) }
  }
  const toc = allocator + 8 + 4 * Math.ceil(blockCount / 256) * 256
  let treeId
  for (let entries = store.readUInt32BE(toc), i = 0, at = toc + 4; i < entries; i++) {
    const length = store[at]
    if (store.toString('latin1', at + 1, at + 1 + length) === 'DSDB') treeId = store.readUInt32BE(at + 1 + length)
    at += 5 + length
  }
  const header = block(treeId)
  if (store.readUInt32BE(header.offset + 4) !== 0) throw new Error('the .DS_Store record tree has more than one level; writing icon positions into it is not supported')
  return { header, leaf: block(store.readUInt32BE(header.offset)) }
}

function leafRecords(store, leaf) {
  const records = []
  let p = leaf.offset + 8
  for (let i = store.readUInt32BE(leaf.offset + 4); i > 0; i--) {
    const start = p
    const nameLength = store.readUInt32BE(p)
    const name = Buffer.from(store.subarray(p + 4, p + 4 + 2 * nameLength)).swap16().toString('utf16le')
    p += 4 + 2 * nameLength
    const id = store.toString('latin1', p, p + 4)
    const type = store.toString('latin1', p + 4, p + 8)
    p += 8
    if (type === 'blob') p += 4 + store.readUInt32BE(p)
    else if (type === 'ustr') p += 4 + 2 * store.readUInt32BE(p)
    else if (type in VALUE_SIZES) p += VALUE_SIZES[type]
    else throw new Error(`unknown .DS_Store value type "${type}"`)
    records.push({ name, id, bytes: store.subarray(start, p) })
  }
  return records
}

function iconRecord(name, [x, y]) {
  const location = Buffer.alloc(16, 0xff)
  location.writeUInt32BE(x, 0)
  location.writeUInt32BE(y, 4)
  const lengths = Buffer.alloc(4)
  lengths.writeUInt32BE(name.length)
  return Buffer.concat([lengths, Buffer.from(name, 'utf16le').swap16(), Buffer.from('Ilocblob', 'latin1'), Buffer.from([0, 0, 0, 16]), location])
}

const byFinderOrder = (a, b) => {
  const [x, y] = [a.name.toLowerCase(), b.name.toLowerCase()]
  return x < y ? -1 : x > y ? 1 : a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

// Positions go straight into the volume's .DS_Store: Finder saves a position an AppleScript sets only when it chooses to (seen on macOS 26.6), so a scripted placement could ship icons off screen.
export function setIconPositions(dsStorePath, icons) {
  const store = fs.readFileSync(dsStorePath)
  const { header, leaf } = recordTree(store)
  const positions = new Map(icons.map(({ name, at }) => [name, at]))
  const records = leafRecords(store, leaf).filter((r) => !(r.id === 'Iloc' && positions.has(r.name)))
  for (const [name, at] of positions) records.push({ name, id: 'Iloc', bytes: iconRecord(name, at) })
  records.sort(byFinderOrder)
  const node = Buffer.concat([Buffer.alloc(8), ...records.map((r) => r.bytes)])
  if (node.length > leaf.size) throw new Error(`the icon positions do not fit the .DS_Store node (${node.length} of ${leaf.size} bytes)`)
  node.writeUInt32BE(records.length, 4)
  store.fill(0, leaf.offset, leaf.offset + leaf.size)
  node.copy(store, leaf.offset)
  store.writeUInt32BE(records.length, header.offset + 8)
  fs.writeFileSync(dsStorePath, store)
}

// Tauri's dmg bundler has no "extra files" option: convert the DMG to read-write, copy the files in, give it the window layout, set every icon position, reseal.
export function injectIntoDmg(dmgPath, files, pinned = []) {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'dmg-inject-'))
  try {
    const rwDmg = path.join(tmpDir, 'rw.dmg')
    execFileSync('hdiutil', ['convert', dmgPath, '-format', 'UDRW', '-o', rwDmg], { stdio: 'inherit' })
    const attached = execFileSync('hdiutil', ['attach', rwDmg, '-mountrandom', '/Volumes', '-readwrite', '-noverify', '-noautoopen', '-nobrowse'], { encoding: 'utf8' })
    const mountPoint = attached.match(/\/Volumes\/\S+/)[0]
    try {
      for (const { src } of files) {
        const dest = path.join(mountPoint, path.basename(src))
        fs.copyFileSync(src, dest)
        fs.chmodSync(dest, fs.statSync(src).mode & 0o777)
      }
      const placed = files.filter((f) => f.at).map((f) => ({ name: path.basename(f.src), at: f.at }))
      const dsStore = path.join(mountPoint, '.DS_Store')
      // Tauri writes a .DS_Store only when it ran Finder, which it does only while no layout is saved for the current settings.
      if (fs.existsSync(dsStore)) saveLayout(dsStore)
      else fs.copyFileSync(layoutFile(), dsStore)
      setIconPositions(dsStore, [...pinned, ...placed])
    } finally {
      execFileSync('hdiutil', ['detach', mountPoint, '-force'], { stdio: 'inherit' })
    }
    // Sealed beside the read-write copy and only then copied over, so a failed step leaves the original DMG intact.
    const sealed = path.join(tmpDir, 'sealed.dmg')
    execFileSync('hdiutil', ['convert', rwDmg, '-format', 'UDZO', '-o', sealed], { stdio: 'inherit' })
    fs.copyFileSync(sealed, dmgPath)
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true })
  }
}
