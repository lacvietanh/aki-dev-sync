import { test } from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { setIconPositions } from '../inject-dmg-file.js'

// Smallest valid Bud1 file: header, allocator with blocks 0 (allocator), 1 (DSDB header at 0x40), 2 (one leaf), TOC entry "DSDB" → block 1.
function dsStoreWith({ leafSize = 4096, records = [] } = {}) {
  const dsdbOff = 0x40
  const leafOff = 0x1000
  const allocOff = leafOff + leafSize
  const allocSize = 2048
  const store = Buffer.alloc(4 + allocOff + allocSize)
  store.writeUInt32BE(1, 0)
  store.write('Bud1', 4, 'latin1')
  store.writeUInt32BE(allocOff, 8)
  store.writeUInt32BE(allocSize, 12)
  store.writeUInt32BE(allocOff, 16)

  const alloc = 4 + allocOff
  store.writeUInt32BE(3, alloc)
  store.writeUInt32BE(allocOff | Math.log2(allocSize), alloc + 8)
  store.writeUInt32BE(dsdbOff | 5, alloc + 12)
  store.writeUInt32BE(leafOff | Math.log2(leafSize), alloc + 16)
  const toc = alloc + 8 + 256 * 4
  store.writeUInt32BE(1, toc)
  store[toc + 4] = 4
  store.write('DSDB', toc + 5, 'latin1')
  store.writeUInt32BE(1, toc + 9)

  const dsdb = 4 + dsdbOff
  store.writeUInt32BE(2, dsdb)
  store.writeUInt32BE(0, dsdb + 4)
  store.writeUInt32BE(records.length, dsdb + 8)
  store.writeUInt32BE(1, dsdb + 12)
  store.writeUInt32BE(leafSize, dsdb + 16)

  const leaf = 4 + leafOff
  store.writeUInt32BE(0, leaf)
  store.writeUInt32BE(records.length, leaf + 4)
  Buffer.concat(records).copy(store, leaf + 8)
  return { store, dsdb, leaf }
}

function record(name, id, type, value) {
  const head = Buffer.alloc(4)
  head.writeUInt32BE(name.length)
  return Buffer.concat([head, Buffer.from(name, 'utf16le').swap16(), Buffer.from(id + type, 'latin1'), value])
}

function ilocRecord(name, x, y) {
  const value = Buffer.alloc(20, 0xff)
  value.writeUInt32BE(16, 0)
  value.writeUInt32BE(x, 4)
  value.writeUInt32BE(y, 8)
  return record(name, 'Iloc', 'blob', value)
}

function readLeaf(store, leaf) {
  const out = []
  let p = leaf + 8
  for (let i = store.readUInt32BE(leaf + 4); i > 0; i--) {
    const nameLength = store.readUInt32BE(p)
    const name = Buffer.from(store.subarray(p + 4, p + 4 + 2 * nameLength)).swap16().toString('utf16le')
    p += 4 + 2 * nameLength
    const id = store.toString('latin1', p, p + 4)
    const type = store.toString('latin1', p + 4, p + 8)
    p += 8
    if (type === 'blob') {
      out.push({ name, id, at: [store.readUInt32BE(p + 4), store.readUInt32BE(p + 8)] })
      p += 4 + store.readUInt32BE(p)
    } else {
      out.push({ name, id, value: store.readUInt32BE(p) })
      p += 4
    }
  }
  return out
}

function withDsStore(bytes, run) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'aki-dsstore-test-'))
  try {
    const file = path.join(dir, '.DS_Store')
    fs.writeFileSync(file, bytes)
    run(file)
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
}

test('adds missing icon positions, replaces existing ones, keeps other records, in Finder order', () => {
  const vSrn = Buffer.alloc(4)
  vSrn.writeUInt32BE(1)
  const { store, dsdb, leaf } = dsStoreWith({
    records: [record('.', 'vSrn', 'long', vSrn), ilocRecord('Aki Dev Sync.app', 10, 20), ilocRecord('Applications', 30, 40)],
  })
  withDsStore(store, (file) => {
    setIconPositions(file, [
      { name: 'RUN BETA.command', at: [270, 288] },
      { name: 'README.png', at: [270, 70] },
      { name: 'Applications', at: [414, 210] },
      { name: 'Aki Dev Sync.app', at: [127, 210] },
    ])
    const written = fs.readFileSync(file)
    assert.equal(written.readUInt32BE(dsdb + 8), 5)
    assert.deepEqual(readLeaf(written, leaf), [
      { name: '.', id: 'vSrn', value: 1 },
      { name: 'Aki Dev Sync.app', id: 'Iloc', at: [127, 210] },
      { name: 'Applications', id: 'Iloc', at: [414, 210] },
      { name: 'README.png', id: 'Iloc', at: [270, 70] },
      { name: 'RUN BETA.command', id: 'Iloc', at: [270, 288] },
    ])
  })
})

test('refuses positions that do not fit the leaf', () => {
  withDsStore(dsStoreWith({ leafSize: 64 }).store, (file) => {
    assert.throws(() => setIconPositions(file, [{ name: 'RUN BETA.command', at: [270, 288] }]), /do not fit the \.DS_Store node/)
  })
})

test('refuses a file without the Bud1 header', () => {
  withDsStore(Buffer.from('not a .DS_Store file at all ..............'), (file) => {
    assert.throws(() => setIconPositions(file, [{ name: 'A', at: [1, 2] }]), /not a \.DS_Store file/)
  })
})
