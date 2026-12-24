<template>
  <BaseModal :show="showSshModal" @close="closeSshModal" container-class="ssh-modal">
    <template #title>
      <i class="fa-solid fa-server mr-1"></i> SSH Config (~/.ssh/config)
    </template>
    
    <div class="modal-body ssh-editor-container">
      <textarea v-model="sshConfigText" class="code-editor" spellcheck="false" placeholder="Host bien-guest\n  HostName 192.168..." @keydown.tab.prevent="handleEditorTab"></textarea>
    </div>
    <div class="modal-footer">
      <div class="row-gap-8 push-left">
        <button class="btn-tech btn-tech-secondary" @click="undo" title="Undo" :disabled="!hasSshUndo">
          <i class="fa-solid fa-rotate-left"></i> UNDO
        </button>
        <button class="btn-tech btn-tech-secondary" @click="redo" title="Redo" :disabled="!hasSshRedo">
          <i class="fa-solid fa-rotate-right"></i> REDO
        </button>
        <button v-if="sameRows.length" class="btn-tech btn-tech-secondary" popovertarget="ssh-same-computer" :disabled="!!sshChecking.list" :title="sshChecking.list ? `Checking ${sshChecking.list}…` : 'Same computer…'" aria-label="Same computer…">
          <i class="fa-solid fa-link"></i>
        </button>
        <div id="ssh-same-computer" ref="samePopover" class="same-computer" popover>
          <div v-for="row in sameRows" :key="`${row.kind} ${row.a} ${row.b}`" class="same-computer-row">
            <span>{{ row.text }}</span>
            <button class="btn-tech btn-tech-secondary" @click="onSameRow(row)">{{ row.action }}</button>
          </div>
        </div>
      </div>
      <div class="row-gap-8">
        <button class="btn-tech btn-tech-secondary" @click="closeSshModal">CANCEL</button>
        <button class="btn-tech btn-tech-primary" @click="save"><i class="fa-solid fa-floppy-disk"></i> SAVE</button>
      </div>
    </div>
  </BaseModal>
</template>

<script setup>
import { ref } from 'vue'
import BaseModal from './BaseModal.vue'
import { useSsh } from '../../composables/useSsh'
import { useSameComputerList } from '../../composables/useSshLinks'
import { sshChecking } from '../../store/sshStore'
import { requestUseAsOne, requestSeparateSshNames } from '../../store/remoteActions'

const {
  showSshModal, sshConfigText, hasSshUndo, hasSshRedo,
  closeSshModal, handleEditorTab, saveSshConfig, undoSshConfig, redoSshConfig
} = useSsh()

const sameRows = useSameComputerList(showSshModal)
const samePopover = ref(null)

function onSameRow(row) {
  if (row.kind === 'linked') return requestSeparateSshNames(row.a)
  // The question opens below the popover's top layer, so the list closes first.
  samePopover.value.hidePopover()
  requestUseAsOne(row.a, row.b)
}

// Save, undo, and redo actions delegate to useSsh composable.
function save() { saveSshConfig() }
function undo() { undoSshConfig() }
function redo() { redoSshConfig() }
</script>

<style scoped>
.push-left { margin-right: auto; }
.same-computer {
  max-width: calc(100vw - 32px);
  max-height: 60vh;
  overflow-y: auto;
  padding: 10px 12px;
  background: var(--surface-raise);
  color: var(--text-light);
  border: 1px solid var(--border-card);
  border-radius: 8px;
}
.same-computer-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
  font-size: 12px;
}
.same-computer-row span { min-width: 0; overflow-wrap: anywhere; }
/* Narrow mode container padding (<=700px). */
@media (max-width: 700px) {
  .ssh-editor-container {
    padding: 10px;
  }
}
</style>
