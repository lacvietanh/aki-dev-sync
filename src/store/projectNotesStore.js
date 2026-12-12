// Per-project tasks & notes mirrored in-memory copy of <local_path>/.akidevsync/notes.json (docs/plan/done/1.22.0-notes-json-ssot.md).
// WHY STORE (NOT COMPOSABLE): services/mirror.js auto-mirrors src/store/ isRef exports host→companion; paired phone lacks filesystem/read commands so store placement provides phone notes for free.
import { ref } from 'vue'
import { createKeyedIo } from '../utils/keyedIo'

/**
 * `{ [projectId]: { status, notes, tasks, updated_at, error } }`
 * status: Rust ProjectNotesStatus ('ok' | 'missing' | 'unavailable' | 'corrupt') + 'unknown'. Only 'ok' and 'missing' are writable (isProjectNotesWritable) — others force read-only to prevent saving empty notes over real ones.
 */
export const projectNotes = ref({})

/** Frozen entry shape for unread id to prevent accidental mutation — every entry must arrive via setProjectNotesEntry. */
const UNKNOWN_ENTRY = Object.freeze({
  status: 'unknown',
  notes: '',
  tasks: [],
  updated_at: 0,
  error: '',
})

// ── The three id-scoped accessors ───────────────────────────────────────────────────────────────
// REGRESSION GUARD (CLAUDE.md multi-entity): projectNotes is a MAP OF ENTITIES. Functions affect only the given id; whole-store wipes (projectNotes.value = {}) are forbidden.

/** Replace ONE project's entry. */
export function setProjectNotesEntry(id, entry) {
  if (!id) return
  // New object identity, not an in-place field write: mirror.js watches this ref and a nested mutation on the same object would not always produce a delta for the companion.
  projectNotes.value = { ...projectNotes.value, [id]: { ...UNKNOWN_ENTRY, ...entry } }
}

/** Read ONE project's entry, or the frozen unknown default (never returns undefined). */
export function getProjectNotesEntry(id) {
  return projectNotes.value[id] || UNKNOWN_ENTRY
}

/** Remove ONE project's entry (scoped by id, called from removeProject). */
export function dropProjectNotesEntry(id) {
  bumpProjectNotesGeneration(id)
  if (!id || !(id in projectNotes.value)) return
  const next = { ...projectNotes.value }
  delete next[id]
  projectNotes.value = next
}

// ── Per-id ordering of reads and writes, and the generation that keeps a late read from landing over a newer edit (1.20.0 stale read regression) ──
export const {
  bump: bumpProjectNotesGeneration,
  isCurrent: isCurrentProjectNotesGeneration,
  queue: queueProjectNotesIo,
} = createKeyedIo()

