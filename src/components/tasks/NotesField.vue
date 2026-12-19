<template>
  <div class="project-notes-section">
    <div class="notes-header">
      <span class="notes-title"><i class="fa-regular fa-note-sticky mr-1"></i> {{ label }}</span>
    </div>
    <!-- `readonly`, not `disabled`: the text must stay selectable and copyable. When the file could
         not be read this field may still hold the user's unsaved words, and that is the moment they
         most need to be able to copy them out. -->
    <textarea
      :value="modelValue"
      @input="handleInput"
      @blur="handleBlur"
      class="project-notes-textarea"
      :placeholder="placeholder"
      :maxlength="maxlength"
      :rows="rows"
      :readonly="readonly"
    ></textarea>
  </div>
</template>

<script setup>
import { NOTES_MAX } from '../../constants/taskLimits'

const props = defineProps({
  modelValue: { type: String, default: '' },
  placeholder: { type: String, default: '' },
  maxlength: { type: Number, default: NOTES_MAX },
  rows: { type: Number, default: 2 },
  label: { type: String, default: 'Notes' },
  readonly: { type: Boolean, default: false },
})
// Controlled: keystrokes emit `update:modelValue`, blur emits `commit`; the draft lives in useTaskCollection.js, never only here.
const emit = defineEmits(['update:modelValue', 'commit'])

// Backstop for `readonly`: the attribute stops typing, but a paste-via-menu or an automation can still fire an event. Emitting then would push an edit the store is going to refuse anyway.
function handleInput(e) {
  if (!props.readonly) emit('update:modelValue', e.target.value)
}

function handleBlur() {
  if (!props.readonly) emit('commit')
}
</script>

<style scoped>
.project-notes-section {
  background: var(--surface-faint);
  border: 1px solid var(--border-color);
  border-radius: 6px;
  padding: 8px 12px;
}

.notes-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 6px;
}

.notes-title {
  font-size: 11px;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

.project-notes-textarea {
  background: transparent;
  border: none;
  color: var(--text-light);
  font-size: 12px;
  outline: none;
  padding: 0;
  resize: none;
  overflow-y: auto;
  max-height: 40vh;
  font-family: inherit;
  width: 100%;
  line-height: 1.5;
  border-bottom: 1px solid transparent;
  field-sizing: content;
}

.project-notes-textarea:focus {
  border-bottom-color: var(--border-color);
}
</style>
