// Pure-function coverage for src/composables/sshLinksPure.js (docs/plan/done/ssh-one-machine.md). Zero Vue/Tauri imports.

import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  machineRows,
  linkNames,
  keepApart,
  separateLink,
  pinRoute,
  renameSshName,
  removeSshNames,
  storedNameFor,
  editorName,
  hookConflicts,
  hostGroups,
  hostChoiceOf,
  parseHostChoice,
} from '../../src/composables/sshLinksPure.js'

// Two links and a kept-apart pair, so every change can show the other one survived untouched.
function twoLinks() {
  return { status: 'ok', links: [{ names: ['cloud', 'lan'], use: 'lan' }, { names: ['box', 'box-vpn'], use: '' }], apart: [['stage', 'stage-clone']] }
}
const BOX = { names: ['box', 'box-vpn'], use: '' }

test('linking puts the stored name first and merges an existing link without dropping its pin or the other link', () => {
  const state = linkNames(twoLinks(), 'tail', 'lan')
  assert.deepEqual(state.links, [BOX, { names: ['tail', 'cloud', 'lan'], use: 'lan' }])
  assert.deepEqual(state.apart, [['stage', 'stage-clone']])
  assert.deepEqual(linkNames(keepApart(twoLinks(), 'x', 'y'), 'x', 'y').apart, [['stage', 'stage-clone']])
})

test('separating and pinning touch only the link of the given name', () => {
  assert.deepEqual(separateLink(twoLinks(), 'lan').links, [BOX])
  assert.deepEqual(pinRoute(twoLinks(), 'cloud', '').links, [{ names: ['cloud', 'lan'], use: '' }, BOX])
})

test('a rename follows in links, pin and apart; a removal drops a link left with one name', () => {
  const renamed = renameSshName(twoLinks(), 'lan', 'lan2')
  assert.deepEqual(renamed.links, [{ names: ['cloud', 'lan2'], use: 'lan2' }, BOX])
  assert.deepEqual(renameSshName(twoLinks(), 'stage', 's2').apart, [['s2', 'stage-clone']])

  const removed = removeSshNames(twoLinks(), ['lan', 'stage'])
  assert.deepEqual(removed.links, [BOX])
  assert.deepEqual(removed.apart, [])
})

test('a machine is one row, and a linked one is offered as auto or one name only', () => {
  const { links } = twoLinks()
  assert.deepEqual(machineRows(['cloud', 'other', 'lan', 'box'], links).map((r) => r.label), ['cloud + lan', 'other', 'box + box-vpn'])
  const [linked, plain] = hostGroups(['cloud', 'other'], links, { 'cloud lan': 'cloud' })
  assert.equal(linked.label, 'cloud + lan (all their projects)')
  assert.deepEqual(linked.options.map((o) => o.label), ['cloud (auto)', 'cloud only', 'lan only'])
  assert.deepEqual(plain.options, [{ value: 'other', label: 'other' }])
  assert.equal(hostChoiceOf(links, 'cloud'), 'only lan')
  assert.deepEqual(parseHostChoice('auto box'), { mode: 'auto', name: 'box' })
})

test('the stored name stays inside its machine, else follows hooks, then the pin, then the first name', () => {
  const names = ['cloud', 'lan']
  const hooks = { post_push_cmd: 'restart' }
  assert.equal(storedNameFor(names, { remote_host: 'lan', targets: { cloud: { hooks } } }, { pinned: 'cloud' }), 'lan')
  assert.equal(storedNameFor(names, { remote_host: 'other', targets: { lan: { hooks } } }, { pinned: 'cloud' }), 'lan')
  assert.equal(storedNameFor(names, { remote_host: 'other' }, { pinned: 'lan' }), 'lan')
  assert.equal(storedNameFor(names, { remote_host: 'other' }), 'cloud')
  assert.equal(editorName(twoLinks().links, 'cloud'), 'lan')
  assert.equal(editorName(twoLinks().links, 'box-vpn'), 'box-vpn')
})

test('only a project whose two names hold different hook sets is reported, its current set first', () => {
  const same = { post_push_cmd: 'restart' }
  const projects = [
    { id: 'p1', remote_host: 'lan', hooks: { post_push_cmd: 'build' }, targets: { cloud: { hooks: {} } } },
    { id: 'p2', remote_host: 'cloud', hooks: same, targets: { lan: { hooks: same } } },
    { id: 'p3', remote_host: 'cloud', hooks: same, targets: {} },
  ]
  const conflicts = hookConflicts(projects, ['cloud', 'lan'])
  assert.deepEqual(conflicts.map((c) => c.project.id), ['p1'])
  assert.deepEqual(conflicts[0].sets, [{ name: 'lan', text: 'post-push: build' }, { name: 'cloud', text: '' }])
})
