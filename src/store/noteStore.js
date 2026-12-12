import { ref } from 'vue'
import { invoke } from '../utils/tauri'
import { action } from '../services/action'
import { Toast } from './projectStore'
import { mergeTaskPatch } from '../utils/tasks'
import { createKeyedIo } from '../utils/keyedIo'

// Mirrored global note text (SCOPE-1: shared session state across host and companion).
export const noteContent = ref('')

// Mirrored global task list (WP-F: shared across host and companion via useTaskCollection).
export const globalTasks = ref([])

// Host bookkeeping, shared with projectNotesStore.js: reads and writes of the file run in the order they were asked for, and only the newest edit or read lands in the refs.
// Not exported on purpose: every exported ref of src/store/ is mirrored to the companion.
const NOTE = 'globalnote'
const noteIo = createKeyedIo()
const writesInFlight = ref(0)

// Only a real change touches the refs: each assignment re-renders every view of the note and mirrors to the companion.
function landFile(file) {
  if (file.content !== noteContent.value) noteContent.value = file.content
  if (JSON.stringify(file.tasks) !== JSON.stringify(globalTasks.value)) globalTasks.value = file.tasks
}

export function isGlobalNoteWriting() {
  return writesInFlight.value > 0
}

// Host action: applies one entity-scoped patch `{ notes?, upsert?, remove? }` to the refs at once, then writes it; Rust merges it into the file as it is on disk (global_note.rs).
export const applyGlobalNoteEdit = action('noteStore.applyGlobalNoteEdit', (patch) => {
  if (patch.notes !== undefined) noteContent.value = patch.notes
  if (patch.upsert || patch.remove) globalTasks.value = mergeTaskPatch(globalTasks.value, patch)
  const token = noteIo.bump(NOTE)
  writesInFlight.value++
  return noteIo.queue(NOTE, async () => {
    try {
      const file = await invoke('write_global_note', {
        content: patch.notes ?? null,
        upsert: patch.upsert ?? null,
        remove: patch.remove ?? null,
      })
      if (noteIo.isCurrent(NOTE, token)) landFile(file)
      return file
    } catch (e) {
      // The refs keep the edit, so the text stays on screen to retry or copy out.
      Toast.fire({ icon: 'error', title: `Could not save the global note: ${e}` })
      return null
    } finally {
      writesInFlight.value--
    }
  })
})

/** Re-reads the file after any queued write; an edit made meanwhile wins over the read. Resolves false when the file could not be read, leaving the note as it is. */
export function reloadGlobalNote() {
  const token = noteIo.bump(NOTE)
  return noteIo.queue(NOTE, async () => {
    try {
      const file = await invoke('read_global_note')
      if (noteIo.isCurrent(NOTE, token)) landFile(file)
      return true
    } catch (_) {
      return false
    }
  })
}
