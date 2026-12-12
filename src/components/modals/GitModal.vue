<template>
  <BaseModal :show="showGitModal && !!gitProject" @close="closeGitModal">
    <template #title>
      <div class="modal-title-row">
        <img
          v-if="gitProject && !failedIcons[gitProject.id] && projectIconSrc(gitProject.id, iconTimestamp)"
          :src="projectIconSrc(gitProject.id, iconTimestamp)"
          class="modal-title-icon"
          alt=""
          @error="failedIcons[gitProject.id] = true"
        />
        <i v-else class="fa-solid fa-code-branch modal-title-glyph"></i>
        <span>Git Version Control: {{ gitProject?.name }}</span>
      </div>
    </template>
    <div class="modal-body scrollable">
      <div v-if="gitProject && projectRuntime[gitProject.id]?.remote_url" class="form-group full-width mb-2">
        <label>Remote Git URL</label>
        <a v-if="remoteWebUrl" @click.prevent="openUrl(remoteWebUrl)" class="git-url-link u-select-text">
          <i class="fa-brands fa-git-alt mr-1"></i>{{ remoteWebUrl }}
        </a>
        <span v-else class="u-select-text">
          <i class="fa-brands fa-git-alt mr-1"></i>{{ projectRuntime[gitProject.id].remote_url }}
        </span>
      </div>
      
      <!-- Git Actions Panel -->
      <div class="git-actions-panel mb-3">
        <div class="form-group full-width">
          <label>Commit Message</label>
          <div class="commit-input-wrapper">
            <input
              type="text"
              v-model="commitMessage"
              class="large-input"
              placeholder="Enter commit message (stages all changes)..."
              :disabled="isGitLoading"
              @keyup.enter="handleCommit"
            />
            <button
              class="btn-tech btn-tech-primary"
              :disabled="!commitMessage.trim() || isGitLoading"
              @click="handleCommit"
            >
              <i class="fa-solid fa-check"></i> COMMIT
            </button>
          </div>
        </div>
      </div>

      <div class="form-group full-width mt-3">
        <label class="git-status-header">
          <span><i class="fa-solid fa-clock-rotate-left mr-1"></i> Git Status History</span>
          <button class="btn-refresh-status" @click="handleStatus" :disabled="isGitLoading" title="Refresh Git Status">
            <i class="fa-solid fa-arrows-rotate" :class="{ 'fa-spin': isGitLoading }"></i>
          </button>
        </label>
        <pre class="git-status-log u-select-text" v-html="formattedGitLog"></pre>
      </div>
    </div>
    <div class="modal-footer">
      <button class="btn-tech btn-tech-secondary" @click="closeGitModal" :disabled="isGitLoading" title="Close">CLOSE</button>
      <button v-if="projectChangelogText" class="btn-tech btn-tech-secondary" @click="showChangelog = true" :disabled="isGitLoading" title="Changelog">
        <i class="fa-solid fa-scroll"></i> <span class="u-narrow-hide">CHANGELOG</span>
      </button>
      <button class="btn-tech btn-tech-secondary" @click="handleFetch" :disabled="isGitLoading" title="Fetch">
        <i class="fa-solid fa-download"></i> <span class="u-narrow-hide">FETCH</span>
      </button>
      <button class="btn-tech btn-tech-secondary" @click="handlePull" :disabled="isGitLoading" title="Pull">
        <i class="fa-solid fa-cloud-arrow-down"></i> <span class="u-narrow-hide">PULL</span>
      </button>
      <button class="btn-tech btn-tech-secondary" @click="handlePush" :disabled="isGitLoading" title="Push">
        <i class="fa-solid fa-upload"></i> <span class="u-narrow-hide">PUSH</span>
      </button>
    </div>
    <!-- Project Changelog Preview -->
    <ChangelogModal
      :show="showChangelog"
      :title="'Changelog: ' + gitProject?.name"
      :content="projectChangelogText"
      :projectId="gitProject?.id"
      @close="showChangelog = false"
    />
  </BaseModal>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { invoke } from '../../utils/tauri'
import { iconTimestamp } from '../../store/projectStore'
import { projectIconSrc } from '../../utils/projectIcon'
import { remoteToWebUrl } from '../../utils/gitRemote'
import BaseModal from './BaseModal.vue'
import ChangelogModal from './ChangelogModal.vue'
import { useProjects } from '../../composables/useProjects'

const {
  showGitModal,
  gitProject,
  gitStatusText,
  projectRuntime,
  isGitLoading,
  closeGitModal,
  fetchGitStatus,
  runGitFetch,
  runGitPush,
  runGitPull,
  runGitCommit,
  projectChangelogText
} = useProjects()

const commitMessage = ref('')
const showChangelog = ref(false)
const failedIcons = ref({})

// Reset changelog preview state when active project changes to prevent it from carrying over
watch(gitProject, () => {
  showChangelog.value = false
})

const remoteWebUrl = computed(() => remoteToWebUrl(projectRuntime.value[gitProject.value?.id]?.remote_url))

const formattedGitLog = computed(() => {
  if (!gitStatusText.value) return ''
  // Escape HTML tags to prevent XSS injection
  let html = gitStatusText.value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')

  // Map ANSI color codes to styled HTML spans. Covers what `git status`/`log` emit plus the extra codes `fetch`/`push`/`pull` use for progress and ref updates (magenta, blue, etc).
  html = html
    .replace(/\u001b\[31m/g, '<span style="color: var(--accent-red, #ef4444);">')
    .replace(/\u001b\[32m/g, '<span style="color: var(--accent-green, #10b981);">')
    .replace(/\u001b\[33m/g, '<span style="color: #f59e0b;">')
    .replace(/\u001b\[34m/g, '<span style="color: #3b82f6;">')
    .replace(/\u001b\[35m/g, '<span style="color: #d946ef;">')
    .replace(/\u001b\[36m/g, '<span style="color: #06b6d4;">')
    .replace(/\u001b\[1m/g, '<span style="font-weight: bold;">')
    .replace(/\u001b\[(?:0)?m/g, '</span>')
    // Any other/unrecognized SGR or cursor-control sequence (e.g. \x1b[K clear-line during fetch/push progress) - drop silently rather than leaving raw escape bytes on screen.
    .replace(/\u001b\[[0-9;]*[a-zA-Z]/g, '')

  return html
})

async function openUrl(url) {
  try { await invoke('macos_open', { args: [url] }) } catch (e) { console.error(e) }
}

async function handleStatus() {
  if (!gitProject.value) return
  await fetchGitStatus(gitProject.value.id)
}

async function handleFetch() {
  if (!gitProject.value) return
  try {
    await runGitFetch(gitProject.value)
  } catch (e) {
    console.error(e)
  }
}

async function handlePush() {
  if (!gitProject.value) return
  try {
    await runGitPush(gitProject.value)
  } catch (e) {
    console.error(e)
  }
}

async function handlePull() {
  if (!gitProject.value) return
  try {
    await runGitPull(gitProject.value)
  } catch (e) {
    console.error(e)
  }
}

async function handleCommit() {
  if (!gitProject.value || !commitMessage.value.trim()) return
  try {
    await runGitCommit(gitProject.value, commitMessage.value)
    commitMessage.value = '' // Clear input on success
  } catch (e) {
    console.error(e)
  }
}
</script>

<style scoped>
.large-input {
  width: 100%;
  padding: 8px 12px;
  background: var(--scrim);
  border: 1px solid var(--border-color);
  color: var(--text-light, var(--text-light));
  border-radius: 4px;
  outline: none;
}
.large-input:focus {
  border-color: var(--accent-cyan, var(--accent-cyan));
  background: rgba(5, 7, 12, 0.8);
}

.commit-input-wrapper {
  display: flex;
  gap: 8px;
  width: 100%;
}
/* min-width:0 - an <input> has an intrinsic width (~200px) and flex:1 alone will not shrink past
   it, so the COMMIT button was pushed out of the row at 420px. */
.commit-input-wrapper .large-input {
  flex: 1;
  min-width: 0;
}

.git-status-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;
}
.btn-refresh-status {
  background: transparent;
  border: none;
  color: var(--accent-cyan, var(--accent-cyan));
  cursor: pointer;
  padding: 4px;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: transform 0.2s;
}
.btn-refresh-status:hover {
  transform: scale(1.1);
}
.btn-refresh-status:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.git-url-link {
  display: inline-flex;
  align-items: center;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--accent-cyan, var(--accent-cyan));
  cursor: pointer;
  word-break: break-all;
  text-decoration: none;
  opacity: 0.85;
  transition: opacity 0.2s;
}
.git-url-link:hover { opacity: 1; text-decoration: underline; }
.git-status-log {
  background: #0d1117;
  color: #e6edf3;
  padding: 12px;
  border-radius: 6px;
  border: 1px solid #30363d;
  font-family: 'Courier New', Courier, monospace;
  font-size: 13px;
  white-space: pre-wrap;
  word-wrap: break-word;
  max-height: 250px;
  overflow-y: auto;
}
</style>
