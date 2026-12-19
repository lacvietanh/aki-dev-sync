// Draft lifecycle of src/composables/useTaskCollection.js against an in-memory store (docs/feat/project-task-list.md § Saving).

import { test } from 'node:test'
import assert from 'node:assert/strict'
import { ref, nextTick } from 'vue'
import { useTaskCollection, flushDrafts } from '../../src/composables/useTaskCollection.js'

function collection(owner, store, writes) {
  return useTaskCollection({
    owner: () => owner,
    read: () => ({ ...store.value, tasksKnown: true }),
    apply: (_owner, patch) => {
      writes.push(patch)
    },
  })
}

test('a draft whose task was deleted outside the app is dropped, so the note stops reading unsaved', async () => {
  const store = ref({ tasks: [{ id: 'a', title: 'Buy milk', detail: '' }], notes: '' })
  const writes = []
  const tasks = collection('deleted-outside', store, writes)

  tasks.edit('title', 'a', 'Buy oat milk')
  assert.equal(tasks.unsaved.value, true)

  store.value = { tasks: [], notes: '' }
  await nextTick()
  assert.equal(tasks.unsaved.value, false)

  await flushDrafts()
  assert.deepEqual(writes, [])
})

test('a blur on a field nobody typed in writes nothing, even when its stored text ends in whitespace', async () => {
  const store = ref({ tasks: [{ id: 'b', title: 'Ship', detail: 'written by an agent \n' }], notes: 'scratch \n' })
  const writes = []
  const tasks = collection('untouched-blur', store, writes)

  await tasks.commit('detail', 'b')
  await tasks.commit('notes', '')
  assert.deepEqual(writes, [])
})

test('a blur while a mouse button is held trims after the release, so the control under the pointer does not move before the click completes', async () => {
  globalThis.window = new EventTarget()
  const store = ref({ tasks: [{ id: 'c', title: 'Ship', detail: '' }], notes: '' })
  const writes = []
  const tasks = collection('press-blur', store, writes)
  const shown = () => tasks.orderedTasks.value[0].detail

  tasks.edit('detail', 'c', 'text\n')
  window.dispatchEvent(new Event('pointerdown'))
  await tasks.commit('detail', 'c')
  assert.equal(shown(), 'text\n', 'the field keeps its height while the button is down')
  assert.equal(writes.at(-1).upsert[0].detail, 'text\n', 'what was typed is saved at once')

  window.dispatchEvent(new Event('pointerup'))
  await new Promise((resolve) => setTimeout(resolve, 20))
  assert.equal(shown(), 'text', 'trimmed after the release')
  assert.equal(writes.at(-1).upsert[0].detail, 'text', 'and the trimmed text is saved')

  tasks.edit('detail', 'c', 'more\n')
  await tasks.commit('detail', 'c')
  assert.equal(shown(), 'more', 'with no button held a blur still trims at once')
})
