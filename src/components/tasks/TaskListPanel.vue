<template>
  <div class="task-list-panel" @click="onPanelClick">
    <div class="tasks-summary-bar mb-3" v-if="summary.total > 0">
      <div class="tasks-summary">
        <span v-if="summary.doing > 0" class="stat s-doing">{{ summary.doing }} pinned</span>
        <span v-if="summary.todo > 0" class="stat s-todo">{{ summary.todo }} active</span>
        <span v-if="summary.done > 0" class="stat s-done">{{ summary.done }} done</span>
      </div>
      <label class="toggle-hide-done">
        <input
          type="checkbox"
          :checked="hideCompleted"
          @change="$emit('update:hideCompleted', $event.target.checked)"
        />
        <span>Hide Completed</span>
      </label>
    </div>

    <div class="task-add-row mb-3">
      <input
        :value="newTitle"
        @input="$emit('update:newTitle', $event.target.value)"
        @keyup.enter="submitNew"
        type="text"
        class="task-add-input"
        :placeholder="disabled ? 'Read-only — the notes file could not be read' : 'Add a new task...'"
        :maxlength="TASK_TITLE_MAX"
        :disabled="disabled"
      />
      <button class="btn-tech btn-tech-primary task-add-btn" :disabled="disabled || !newTitle.trim()" @click="submitNew" aria-label="Add task" title="Add task">
        <i class="fa-solid fa-plus"></i> Add
      </button>
    </div>

    <!-- List wrapper to cleanly separate empty state from transition group -->
    <div class="task-list-wrapper" :class="{ 'has-floor': tasks.length >= FLOOR_MIN_ROWS }">
      <div v-if="tasks.length === 0" class="task-empty-state">
        <i class="fa-regular fa-circle-check fa-2x mb-2 text-muted"></i>
        <p>No tasks yet. Add what you are working on.</p>
      </div>

      <transition-group name="task-list" tag="div" class="task-list" v-else>
        <div
          v-for="task in tasks"
          :key="task.id"
          :ref="(el) => setRowEl(task.id, el)"
          class="task-item-row"
          :class="[{ 'is-done': task.done, 'has-detail': !!task.detail, 'is-detail-open': openDetailId === task.id }]"
          @focusin="rememberFocus(task.id, $event)"
          @focusout="rememberFocus(task.id, $event)"
        >
          <div class="task-states-left">
            <button
              class="task-state-icon-btn pin-btn"
              :class="{ 'is-active': task.pin }"
              @click="toggleAndFollow(task, 'pin')"
              :disabled="disabled || task.done"
              title="Pin to top"
            >
              <i class="fa-solid fa-thumbtack"></i>
            </button>

            <button
              class="task-state-icon-btn wish-btn"
              :class="{ 'is-active': task.wish }"
              @click="toggleAndFollow(task, 'wish')"
              :disabled="disabled || task.done"
              title="Mark as wish (do it later)"
            >
              <i class="fa-regular fa-clock"></i>
            </button>
          </div>

          <div class="task-info">
            <input
              :value="task.title"
              @input="$emit('edit', 'title', task.id, $event.target.value)"
              @blur="$emit('commit', 'title', task.id)"
              @keyup.enter="$emit('toggle', task, 'done')"
              data-field="title"
              type="text"
              class="task-title-input"
              :maxlength="TASK_TITLE_MAX"
              :disabled="disabled || task.done"
            />
            <textarea
              :value="task.detail"
              @input="$emit('edit', 'detail', task.id, $event.target.value)"
              @blur="$emit('commit', 'detail', task.id)"
              data-field="detail"
              @click="openDetail(task.id)"
              @keyup="openDetail(task.id)"
              class="task-detail-textarea"
              :class="{ 'is-open': openDetailId === task.id }"
              placeholder="Add detail description..."
              :maxlength="TASK_DETAIL_MAX"
              :readonly="disabled || task.done"
              rows="1"
            ></textarea>
          </div>

          <span class="task-time" :title="'Updated ' + timeAgo(task.updated_at) + ' ago'">{{ timeAgo(task.updated_at) }}</span>

          <button
            class="task-check-btn"
            :class="{ 'is-completed': task.done }"
            @click="$emit('toggle', task, 'done')"
            :disabled="disabled"
            aria-label="Toggle Done"
            :title="task.done ? 'Mark Active' : 'Mark Done'"
          >
            <i class="fa-solid fa-circle-check" v-if="task.done"></i>
            <i class="fa-regular fa-circle" v-else></i>
          </button>

          <button class="task-copy-btn" @click="copyTaskText(task)" aria-label="Copy task text" title="Copy title & detail">
            <i class="fa-solid fa-circle-check text-green" v-if="copiedTaskId === task.id"></i>
            <i class="fa-regular fa-copy" v-else></i>
          </button>

          <button class="task-del-btn" :disabled="disabled" @click="$emit('remove', task)" aria-label="Delete task" title="Delete task">
            <i class="fa-solid fa-trash-can"></i>
          </button>
        </div>
      </transition-group>
    </div>
  </div>
</template>

<script setup>
import { ref, nextTick, watch } from 'vue'
import { toast } from '../../services/popup'
import { copyText } from '../../utils/clipboard'
import { TASK_TITLE_MAX, TASK_DETAIL_MAX } from '../../constants/taskLimits'

const props = defineProps({
  tasks: { type: Array, default: () => [] },
  summary: { type: Object, default: () => ({ total: 0, open: 0, doing: 0, todo: 0, done: 0 }) },
  hideCompleted: { type: Boolean, default: false },
  // Read-only when notes file is unreadable; copy action stays enabled so user can still export text.
  disabled: { type: Boolean, default: false },
  // Add-row text, owned by the collection so it survives a close or a switch.
  newTitle: { type: String, default: '' },
})

// `edit` (field, taskId, text) on every keystroke and `commit` (field, taskId) on blur; the collection saves them (useTaskCollection.js).
const emit = defineEmits(['add', 'toggle', 'remove', 'edit', 'commit', 'update:hideCompleted', 'update:newTitle'])

const copiedTaskId = ref(null)

// Three rows are already taller than the 120px list floor; with fewer the list is never squeezed (the dialog body scrolls) and the dialog stays as short as its content.
const FLOOR_MIN_ROWS = 3

// One detail shows in full at a time. Opened by click or keyup, never focus or blur: those fire on mousedown, the rows below would move before mouseup and the click on a button there would be lost.
const openDetailId = ref(null)
function onPanelClick(e) {
  if (!e.target.matches('[data-field="detail"]')) openDetailId.value = null
}

// Opening closes the previous detail, which may sit above this row: scroll back by however far the row moved so it stays under the pointer, then far enough to show its new end, never past its own top.
async function openDetail(taskId) {
  if (openDetailId.value === taskId) return
  const row = rowEls.get(taskId)
  const list = row.parentElement
  const before = row.offsetTop - list.scrollTop
  openDetailId.value = taskId
  await nextTick()
  const hiddenBelow = Math.min(before + row.offsetHeight - list.clientHeight, before)
  list.scrollTop += row.offsetTop - list.scrollTop - before + Math.max(0, hiddenBelow)
}

function submitNew() {
  // Backstop for the disabled input: `@keyup.enter` still fires on some IME/automation paths.
  if (props.disabled) return
  const text = props.newTitle.trim()
  if (!text) return
  addedAt = Date.now()
  emit('add', text)
}

// utils/clipboard.js, not `navigator.clipboard` directly: the companion is a non-secure context where that API does not exist, so this button was silently dead on the phone.
async function copyTaskText(task) {
  const text = task.detail ? `${task.title}\n${task.detail}` : task.title
  if (!(await copyText(text))) {
    toast({ icon: 'error', title: 'Could not copy - select the task text and copy it by hand' })
    return
  }
  copiedTaskId.value = task.id
  setTimeout(() => {
    if (copiedTaskId.value === task.id) {
      copiedTaskId.value = null
    }
  }, 1500)
}

function timeAgo(ts) {
  if (!ts) return ''
  const s = Math.floor(Date.now() / 1000) - Math.floor(ts / 1000)
  if (s < 60) return 'now'
  if (s < 3600) return `${Math.floor(s / 60)}m`
  if (s < 86400) return `${Math.floor(s / 3600)}h`
  return `${Math.floor(s / 86400)}d`
}

// Scoped template refs prevent document query collisions across multiple TaskListPanel instances.
const rowEls = new Map()
function setRowEl(taskId, el) {
  if (el) rowEls.set(taskId, el)
  else rowEls.delete(taskId)
}
const fieldEl = (taskId, field) => rowEls.get(taskId)?.querySelector(`[data-field="${field}"]`)

// Pin and wish re-sort the list: keep the toggled task in view and focused so it does not vanish from under the user.
const FOLLOW_WINDOW_MS = 2000
let lastFocus = null
let follow = null

function rememberFocus(taskId, e) {
  const field = e.target.dataset?.field
  if (field) lastFocus = { taskId, field, at: Date.now() }
}

function toggleAndFollow(task, prop) {
  const recent = lastFocus?.taskId === task.id && Date.now() - lastFocus.at < FOLLOW_WINDOW_MS
  const field = recent ? lastFocus.field : 'title'
  follow = { taskId: task.id, field, until: Date.now() + FOLLOW_WINDOW_MS }
  emit('toggle', task, prop)
}

watch(
  () => props.tasks,
  () => {
    if (!follow) return
    const { taskId, field, until } = follow
    follow = null
    const row = rowEls.get(taskId)
    if (!row || Date.now() > until) return
    const list = row.parentElement
    // offsetTop, not getBoundingClientRect: the list's move transition still offsets the row visually.
    if (row.offsetTop < list.scrollTop) list.scrollTop = row.offsetTop
    else if (row.offsetTop + row.offsetHeight > list.scrollTop + list.clientHeight) {
      list.scrollTop = row.offsetTop + row.offsetHeight - list.clientHeight
    }
    // The dialog body scrolls too and may show only part of the list: bring the list fully into view so the row is visible in the dialog, not only in the list.
    list.scrollIntoView({ block: 'nearest' })
    fieldEl(taskId, field)?.focus({ preventScroll: true })
  },
  { flush: 'post' }
)

// Focus and scroll to the newest task's detail field when a task is added here; a task an outside writer added, or one landing long after a refused add, must not steal focus.
let addedAt = 0
watch(
  () => props.tasks.length,
  (newLen, oldLen) => {
    if (Date.now() - addedAt > FOLLOW_WINDOW_MS || newLen <= (oldLen || 0)) return
    addedAt = 0
    nextTick(() => {
      const newest = props.tasks.reduce(
        (a, b) => (!a || (b.created_at || 0) > (a.created_at || 0) ? b : a),
        null
      )
      if (!newest) return
      const el = fieldEl(newest.id, 'detail')
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'nearest' })
        el.focus()
      }
    })
  }
)
</script>

<style scoped>
.tasks-summary-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  border-bottom: 1px solid var(--border-color);
  padding-bottom: 10px;
}

.tasks-summary {
  display: flex;
  gap: 12px;
  font-size: 11px;
}

.toggle-hide-done {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  color: var(--text-muted);
  cursor: pointer;
}

.toggle-hide-done input {
  cursor: pointer;
}

.stat {
  padding: 2px 6px;
  border-radius: 4px;
  font-weight: 700;
}
.stat.s-doing {
  background: var(--accent-amber-wash);
  color: var(--accent-amber);
  border: 1px solid var(--accent-amber-edge);
}
.stat.s-todo {
  background: var(--accent-cyan-wash);
  color: var(--accent-cyan);
  border: 1px solid var(--accent-cyan-edge);
}
.stat.s-done {
  background: var(--bg-tertiary);
  color: var(--text-muted);
  border: 1px solid var(--border-color);
}

.task-add-row {
  display: flex;
  gap: 8px;
}

.task-add-input {
  flex: 1;
  min-width: 0;
  background: var(--surface-faint);
  border: 1px solid var(--border-color);
  border-radius: 4px;
  color: var(--text-light);
  padding: 6px 10px;
  font-size: 13px;
  outline: none;
}

.task-add-input:focus {
  border-color: var(--accent-cyan);
  background: var(--bg-tertiary);
}

.task-add-btn {
  padding: 6px 12px;
  font-size: 13px;
}

/* The dialog body is a flex column (`.notes-dialog > .modal-body`, main.css): panel, wrapper and list hand down the height left, and the list stays the scroller. */
.task-list-panel {
  display: flex;
  flex-direction: column;
  flex: 1 1 auto;
  min-height: 0;
}

.task-list-wrapper {
  display: flex;
  flex-direction: column;
  flex: 0 0 auto;
}

.task-list-wrapper.has-floor {
  flex: 1 1 auto;
  min-height: 120px;
}

.task-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  position: relative;
}

.task-empty-state {
  text-align: center;
  padding: 20px 0;
  color: var(--text-muted);
  font-size: 12px;
}

/* Vue Transition Group Animation */
.task-list-move {
  transition: transform 0.3s cubic-bezier(0.25, 0.8, 0.25, 1);
}
.task-list-enter-active {
  transition: opacity 0.25s ease, transform 0.25s ease;
}
.task-list-leave-active {
  transition: none !important;
  display: none !important;
}
.task-list-enter-from {
  opacity: 0;
  transform: translateY(12px);
}
.task-list-leave-to {
  opacity: 0;
}

.task-item-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px;
  background: var(--surface-faint);
  border: 1px solid var(--border-color);
  border-radius: 6px;
  transition: background 0.2s, opacity 0.2s, filter 0.2s, transform 0.3s cubic-bezier(0.25, 0.8, 0.25, 1);
}

.task-item-row:hover {
  background: var(--surface-faint);
}

.task-item-row.is-done {
  background: rgba(0, 0, 0, 0.15);
}

/* An open detail is being read, so its row drops the dimming. */
.task-item-row.is-done:not(.is-detail-open) {
  opacity: 0.45;
  filter: grayscale(0.6);
}

.task-states-left {
  display: flex;
  gap: 4px;
  align-items: center;
  flex: none;
}

.task-state-icon-btn {
  background: transparent;
  border: none;
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  font-size: 10px;
  color: var(--text-darker);
  opacity: 0.35;
  transition: background 0.12s, opacity 0.12s, color 0.12s;
  border-radius: 4px;
  padding: 0;
  flex: none;
}

.task-state-icon-btn:hover:not(:disabled) {
  background: var(--surface-hover);
  opacity: 0.8;
  color: var(--text-light);
}

.task-state-icon-btn.pin-btn.is-active {
  color: var(--accent-amber);
  opacity: 1;
}

.task-state-icon-btn.wish-btn.is-active {
  color: var(--blue-400);
  opacity: 1;
}

.task-state-icon-btn:disabled {
  cursor: not-allowed;
  opacity: 0.1 !important;
  color: var(--text-darker) !important;
}

/* min-width:0 overrides flex item default to prevent ~200px input from overflowing at narrow widths */
.task-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.task-title-input {
  background: transparent;
  border: none;
  color: var(--text-light);
  font-size: 13px;
  font-weight: 600;
  outline: none;
  padding: 0;
  border-bottom: 1px solid transparent;
}

.task-title-input:focus:not(:disabled) {
  border-bottom-color: var(--border-strong);
}

.is-done .task-title-input {
  text-decoration: line-through;
  color: var(--text-darker);
}

.task-detail-textarea {
  --detail-line-height: 1.4;
  background: transparent;
  border: none;
  color: var(--text-muted);
  font-size: 11px;
  outline: none;
  padding: 0;
  border-bottom: 1px solid transparent;
  resize: none;
  overflow-y: hidden;
  font-family: inherit;
  width: 100%;
  line-height: var(--detail-line-height);
  field-sizing: content;
  /* Collapsed: three lines plus a half line that fades out, so a fourth line is visibly cut and a three-line detail looks untouched. */
  max-height: calc(3.5 * var(--detail-line-height) * 1em);
  mask-image: linear-gradient(to bottom, black calc(3 * var(--detail-line-height) * 1em), transparent calc(3.5 * var(--detail-line-height) * 1em));
}

.task-detail-textarea.is-open {
  max-height: none;
  mask-image: none;
}

.task-detail-textarea:focus:not(:read-only) {
  border-bottom-color: var(--border-color);
  color: var(--text-light);
}

.is-done .task-detail-textarea:not(.is-open) {
  color: var(--text-darker);
}

.task-time {
  font-size: 10px;
  color: var(--text-darker);
  white-space: nowrap;
}

.task-check-btn {
  background: transparent;
  border: none;
  color: var(--text-darker);
  font-size: 14px;
  cursor: pointer;
  padding: 2px;
  border-radius: 4px;
  transition: color 0.12s, transform 0.12s;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
}

.task-check-btn:hover {
  color: var(--accent-cyan);
  transform: scale(1.1);
}

.task-check-btn.is-completed {
  color: var(--accent-green);
}

.task-check-btn.is-completed:hover {
  color: var(--accent-red);
}

.task-copy-btn {
  background: transparent;
  border: none;
  color: var(--text-darker);
  font-size: 12px;
  cursor: pointer;
  padding: 4px;
  border-radius: 4px;
  transition: color 0.12s, background 0.12s;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.task-copy-btn:hover {
  color: var(--accent-cyan);
  background: var(--accent-cyan-wash);
}

.task-del-btn {
  background: transparent;
  border: none;
  color: var(--text-darker);
  font-size: 12px;
  cursor: pointer;
  padding: 4px;
  border-radius: 4px;
  transition: color 0.12s, background 0.12s;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.task-del-btn:hover {
  color: var(--accent-red);
  background: var(--accent-red-wash);
}

/* Narrow mode (700px): tighter gaps and padding preserve ~60px for title without hiding state controls. */
@media (max-width: 700px) {
  .task-item-row {
    gap: 5px;
    padding: 6px;
  }
}
</style>
