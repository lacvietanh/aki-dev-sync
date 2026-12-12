import { ref, computed } from 'vue'
import { invoke } from '../utils/tauri'
import {
  noteContent, globalTasks, applyGlobalNoteEdit, reloadGlobalNote, isGlobalNoteWriting,
} from '../store/noteStore'
import { useTaskCollection, flushDrafts } from './useTaskCollection'
import { normalizeTasks, summarize } from '../utils/tasks'

// Re-export store refs for backward compatibility; state mirrors host→companion in noteStore.js.
export { noteContent, globalTasks, isGlobalNoteWriting }

// Transient, clicker-local UI — not shared state, so intentionally NOT in a store.
export const showGlobalNote = ref(false)

// Silent startup load to populate noteContent/globalTasks for AppHeader badges without opening modal.
export const initGlobalNote = reloadGlobalNote

export function openGlobalNote() {
  showGlobalNote.value = true
  reloadGlobalNote()
}

export function closeGlobalNote() {
  flushDrafts()
  showGlobalNote.value = false
}

// Host poll (App.vue): re-reads the note when its file changed on disk, so an outside write shows up (docs/feat/project-task-list.md § Outside writers).
let seenMtime = null
export async function pollGlobalNote() {
  try {
    const mtime = await invoke('read_global_note_mtime')
    if (mtime === seenMtime) return
    // Recorded only once the read succeeded, so an unreadable or half-written file is read again on the next tick.
    if (await reloadGlobalNote()) seenMtime = mtime
  } catch (e) {
    console.error('[globalNote] poll failed', e)
  }
}

// Global task collection routed via applyGlobalNoteEdit (isolated from project notes.json multi-entity state).
export function useGlobalTaskCollection() {
  return useTaskCollection({
    owner: () => 'global',
    // A failed read never lands (reloadGlobalNote), so the stored list is always the last good read.
    read: () => ({ tasks: normalizeTasks(globalTasks.value), notes: noteContent.value, tasksKnown: true }),
    apply: (_owner, patch) => applyGlobalNoteEdit(patch),
  })
}

// For the header badge (AppHeader.vue) — pinned/open counts without opening the modal.
export const globalNoteSummary = computed(() => summarize(normalizeTasks(globalTasks.value)))
