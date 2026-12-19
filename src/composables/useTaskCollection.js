import { ref, computed, reactive, markRaw, effectScope, watchEffect } from 'vue'
// Explicit extension: scripts/tests/task-drafts.test.mjs imports this module under plain Node.
import { sortTasks, summarize, makeTask } from '../utils/tasks.js'

// Typed text the store does not hold yet, shared by every collection so a close, a switch or a store refresh never loses it (docs/feat/project-task-list.md § Saving).
const drafts = reactive(new Map())
// Add-row text per owner; never saved, only kept across close and switch.
const addDrafts = reactive(new Map())
const SAVE_DELAY_MS = 400
let saveTimer = null

const draftKey = (owner, field, taskId) => `${owner}|${field}|${taskId}`

// A blur on mousedown that trims a field moves the control under the pointer before the click completes, so the trim waits for the release.
let pointerHeld = false
let tracking = false
const afterRelease = []
function trackPointer() {
  if (tracking || typeof window === 'undefined') return
  tracking = true
  const release = () => {
    pointerHeld = false
    setTimeout(() => afterRelease.splice(0).forEach((run) => run()), 0)
  }
  window.addEventListener('pointerdown', () => (pointerHeld = true), true)
  window.addEventListener('pointerup', release, true)
  window.addEventListener('pointercancel', release, true)
}

/** The stored text a draft shadows; undefined when its task is gone from the store. */
function storedText({ source, owner, field, taskId }) {
  const stored = source.read(owner)
  if (field === 'notes') return stored.notes || ''
  const task = (stored.tasks || []).find((t) => t.id === taskId)
  return task && (task[field] || '')
}

// A draft ends once the store holds its text, or once a trusted read no longer has its task (deleted elsewhere, nothing to save into).
effectScope(true).run(() =>
  watchEffect(() => {
    for (const [key, d] of drafts) {
      const text = storedText(d)
      if (text === d.text || (text === undefined && d.source.read(d.owner).tasksKnown)) drafts.delete(key)
    }
  })
)

/** Saves every draft now, one patch per owner; resolves when those writes settle. */
export function flushDrafts() {
  clearTimeout(saveTimer)
  saveTimer = null
  const batches = new Map()
  for (const d of drafts.values()) {
    // Task missing from a read that cannot be trusted yet: never re-create it as a partial task.
    if (d.field !== 'notes' && storedText(d) === undefined) continue
    let batch = batches.get(d.owner)
    if (!batch) batches.set(d.owner, (batch = { source: d.source, notes: undefined, upsert: new Map() }))
    if (d.field === 'notes') {
      batch.notes = d.text
      continue
    }
    const entry = batch.upsert.get(d.taskId) || { id: d.taskId }
    batch.upsert.set(d.taskId, { ...entry, [d.field]: d.text, updated_at: Date.now() })
  }
  return Promise.all(
    [...batches].map(([owner, { source, notes, upsert }]) =>
      source.apply(owner, {
        ...(notes !== undefined && { notes }),
        ...(upsert.size > 0 && { upsert: [...upsert.values()] }),
      })
    )
  )
}

/**
 * Task collection over one owner at a time, with every write sent as an entity-scoped patch `{ notes?, upsert?, remove? }` so it never touches a task it did not name (CLAUDE.md multi-entity guard).
 * @param {() => string|null} owner - Id of the entity shown now ('global', or a project id).
 * @param {(owner: string) => ({tasks: any[], notes: string, tasksKnown: boolean})} read - Live read of one owner (normalizeTasks output); `tasksKnown` is false while the list may be incomplete (file not read yet or unreadable).
 * @param {(owner: string, patch: object) => any} apply - Persist funnel for one owner.
 */
export function useTaskCollection({ owner, read, apply }) {
  trackPointer()
  const source = markRaw({ read, apply })
  const hideCompleted = ref(false)
  // Fields typed in since their last blur; only those are trimmed, so a blur on an untouched field writes nothing.
  const typedSinceBlur = new Set()

  const draftText = (id, field, taskId) => drafts.get(draftKey(id, field, taskId))?.text

  const view = computed(() => {
    const id = owner()
    const stored = id == null ? { tasks: [], notes: '' } : read(id)
    const tasks = (stored.tasks || []).map((t) => {
      const title = draftText(id, 'title', t.id)
      const detail = draftText(id, 'detail', t.id)
      if (title === undefined && detail === undefined) return t
      return { ...t, ...(title !== undefined && { title }), ...(detail !== undefined && { detail }) }
    })
    return { tasks, notes: draftText(id, 'notes', '') ?? (stored.notes || '') }
  })

  const notes = computed(() => view.value.notes)
  const summary = computed(() => summarize(view.value.tasks))
  const orderedTasks = computed(() => {
    const list = sortTasks(view.value.tasks)
    return hideCompleted.value ? list.filter((t) => !t.done) : list
  })
  const unsaved = computed(() => [...drafts.values()].some((d) => d.source === source && d.owner === owner()))

  const newTitle = computed({
    get: () => addDrafts.get(owner()) || '',
    set: (text) => {
      const id = owner()
      if (id == null) return
      if (text) addDrafts.set(id, text)
      else addDrafts.delete(id)
    },
  })

  /** One keystroke in a title, a detail (`taskId`) or the notes (`taskId` ''): shown at once, saved within SAVE_DELAY_MS. */
  function edit(field, taskId, text) {
    const id = owner()
    if (id != null) setDraft(id, field, taskId, text)
  }

  function setDraft(id, field, taskId, text) {
    const key = draftKey(id, field, taskId)
    drafts.set(key, { source, owner: id, field, taskId, text })
    typedSinceBlur.add(key)
    if (!saveTimer) saveTimer = setTimeout(flushDrafts, SAVE_DELAY_MS)
  }

  /** Trims one typed field of the owner `id` names, which may no longer be the one shown (a dialog closed by the same click). */
  function trimTyped(id, field, taskId) {
    const text = draftText(id, field, taskId) ?? storedText({ source, owner: id, field, taskId })
    if (typeof text === 'string' && text.trim() !== text) setDraft(id, field, taskId, text.trim())
    typedSinceBlur.delete(draftKey(id, field, taskId))
  }

  /** Blur: typed detail and notes are trimmed as they always were (after the release when a button is held), then everything pending is saved now. */
  function commit(field, taskId) {
    const id = owner()
    if (id == null) return
    const key = draftKey(id, field, taskId)
    if (field !== 'title' && typedSinceBlur.has(key)) {
      if (pointerHeld) afterRelease.push(() => { trimTyped(id, field, taskId); flushDrafts() })
      else trimTyped(id, field, taskId)
    }
    typedSinceBlur.delete(key)
    return flushDrafts()
  }

  function addTask(title) {
    const id = owner()
    const text = (title || '').trim()
    if (id == null || !text) return null
    const task = makeTask(text)
    addDrafts.delete(id)
    apply(id, { upsert: [task] })
    return task
  }

  // Done auto-unpins; every toggle stamps updated_at.
  function toggleProp(task, prop) {
    const id = owner()
    if (id == null) return
    const change = { id: task.id, [prop]: !task[prop], updated_at: Date.now() }
    if (prop === 'done' && change.done) change.pin = false
    apply(id, { upsert: [change] })
  }

  function removeTask(task) {
    const id = owner()
    if (id == null) return
    drafts.delete(draftKey(id, 'title', task.id))
    drafts.delete(draftKey(id, 'detail', task.id))
    apply(id, { remove: [task.id] })
  }

  return {
    orderedTasks,
    summary,
    notes,
    hideCompleted,
    newTitle,
    unsaved,
    edit,
    commit,
    addTask,
    toggleProp,
    removeTask,
  }
}
