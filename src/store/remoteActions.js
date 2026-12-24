// Seam A entry points: write side of remote control (docs/plan/done/remote-control.md §3, R-2).
// PERSIST-1: notes.json mutations serialize on host (docs/plan/done/1.22.0-notes-json-ssot.md & 1.20.0-terminal-and-remote-sync.md §2).
// Action dispatching resolves live host reactive objects by ID instead of detached copies (docs/plan/done/1.20.1-flow-audit-fixes.md §3.6).
import { action } from '../services/action'
import { toast } from '../services/popup'
import { invoke } from '../utils/tauri'
import {
  projects,
  projectRuntime,
  bumpEpoch,
  refreshProjectIcons,
  iconTimestamp,
  markProjectRemoved,
  isProjectRemoved,
} from './projectStore'
import {
  setProjectNotesEntry,
  getProjectNotesEntry,
  dropProjectNotesEntry,
  bumpProjectNotesGeneration,
  isCurrentProjectNotesGeneration,
  queueProjectNotesIo,
} from './projectNotesStore'
import { isProjectNotesWritable, refreshProjectNotes } from '../composables/useProjectNotes'
import { mergeTaskPatch } from '../utils/tasks'
import { setProjectConfigEntry, getProjectConfigEntry, dropProjectConfigEntry, queueConfigWrite } from './projectConfigStore'
import { canSaveProjectConfig, replaceProjectById } from '../composables/projectConfigPure'
import { sshHosts, sshLinks, sshChecking, hasSshUndo, hasSshRedo } from './sshStore'
import { linkOf, sameMachine, machineLabel, pinRoute, applyLinkOp, parseHostChoice, storedNameFor, hookConflicts } from '../composables/sshLinksPure'
import { offerSshLink, updateSshLinks, linkTwoNames, keepTwoNamesApart, separateSshName, useAsOneFromList, followSshNames } from '../composables/useSshLinks'
import { appendGlobalLogLines } from './logStore'
import { askConfirm } from './dialogStore'
import { auditLog } from '../utils/auditLog'
import { startSync, openSelectDialog, stopPreparing } from '../composables/useSync'
import { escHtml } from '../utils/escHtml'
import { refreshProject, refreshAllProjects } from '../composables/useBackgroundRefresh'
import { saveProjectsList, loadData, resolveHostSwitch, projectDisplayName } from '../composables/useProjectConfig'

function byId(id) {
  return projects.value.find((p) => p.id === id) || null
}

// Appends through logStore funnel (counted against LOG_CAP, uses delta mirror) without importing useLogs.
function logSsh(message) {
  appendGlobalLogLines([`[${new Date().toLocaleTimeString()}] [SSH] ${message}`])
}

// Dispatches PUSH/PULL on host where sync guards and mirrored delete confirmations execute.
export const requestSync = action('remoteActions.requestSync', (id, direction) => {
  const project = byId(id)
  if (!project) {
    console.warn('[remoteActions] requestSync: no project for id', id)
    return
  }
  rememberSyncDirection(id, direction)
  return startSync(project, direction)
})

// Records active sync direction before startSync so UI renders STOP on the active button; mirrors via runtime.
function rememberSyncDirection(id, direction) {
  projectRuntime.value[id] = { ...projectRuntime.value[id], syncDirection: direction }
}

// Cancels rsync process group on host; surfaces failure or already-finished state via toast.
export const requestCancelSync = action('remoteActions.requestCancelSync', async (id) => {
  const project = byId(id)
  if (!project) return
  // The step still running can take seconds to return, and the abort toast only follows it.
  if (stopPreparing(id)) {
    toast({ icon: 'info', title: 'Stopping\u2026' })
    return
  }
  try {
    // False indicates transfer finished before click; informs user so state is unambiguous.
    const killed = await invoke('cancel_sync', { projectId: id })
    if (killed === false) toast({ icon: 'info', title: `Nothing left to stop for "${projectDisplayName(project)}"` })
  } catch (e) {
    toast({ icon: 'error', title: `Could not stop sync: ${String(e).replace('Error: ', '')}` })
  }
})

// SELECT push funnel: file picking, stat diffing, and overwrite dialogs execute on host.
export const requestSelectPush = action('remoteActions.requestSelectPush', (id) => {
  const project = byId(id)
  if (!project) {
    console.warn('[remoteActions] requestSelectPush: no project for id', id)
    return
  }
  rememberSyncDirection(id, 'push')
  return openSelectDialog(project)
})

// Updates DRY toggle on host reactive projects ref and persists to disk.
export const setDryRun = action('remoteActions.setDryRun', (id, value) => {
  const project = byId(id)
  if (!project) return
  project.dry_run = !!value
  saveProjectsList()
})

// Hook sets a new link would leave behind, named for the question.
const conflictsFor = (names) => hookConflicts(projects.value, names).map(({ project, sets }) => ({ title: projectDisplayName(project), sets }))

// Host select of a project row: `value` is a plain SSH name, or `auto <name>` / `only <name>` of a linked computer.
export const setRemoteHost = action('remoteActions.setRemoteHost', async (id, value) => {
  const project = byId(id)
  if (!project || sshChecking.value[id]) return
  const stored = project.remote_host
  const { mode, name } = parseHostChoice(value)
  const link = mode ? linkOf(sshLinks.value.links, name) : null
  const use = mode === 'only' ? name : ''
  const host = link ? storedNameFor(link.names, project, { pinned: use }) : name
  const picked = use || host

  if (stored && !sameMachine(sshLinks.value.links, stored, picked)) {
    const choice = await offerSshLink({ key: id, state: sshLinks.value, stored, picked, conflictsFor })
    if (choice === 'cancel') return
    // Linked: the project keeps its stored name.
    if (choice === 'link') return linkTwoNames(stored, picked)
    if (choice === 'apart') await keepTwoNamesApart(stored, picked)
  }

  if (link && linkOf(sshLinks.value.links, name)?.use !== use) {
    const label = machineLabel(link.names)
    const saved = await updateSshLinks((s) => pinRoute(s, name, use), use ? `pin ${use} (${label})` : `unpin ${label}`)
    if (!saved) return
    toast({ icon: 'success', title: use ? `All ${label} projects now use ${use} only.` : `All ${label} projects now pick the route automatically.` })
  }

  const live = byId(id)
  if (!live || live.remote_host !== stored || host === stored) return
  switchStoredHost(live, host)
})

// Switches the stored host: `remote_path` and `deploy` stay, hooks restore from `targets` (F5); logged, resets counts, bumps the epoch, refreshes.
function switchStoredHost(project, host) {
  const next = resolveHostSwitch(project, host)
  auditLog('host', `${project.id} (${project.local_path}) remote_host ${project.remote_host || '(none)'} -> ${host} [table]`)
  Object.assign(project, { targets: next.targets, remote_host: next.remote_host, hooks: next.hooks })
  bumpEpoch(project.id)
  projectRuntime.value[project.id] = { ...projectRuntime.value[project.id], hasPendingPush: null, hasPendingPull: null, syncCheckError: null }
  saveProjectsList()
  refreshProject(project)
}

// `Same computer…` rows of the SSH Config dialog.
export const requestUseAsOne = action('remoteActions.requestUseAsOne', (a, b) => {
  if (sshChecking.value.list) return
  return useAsOneFromList(a, b, { isStored: (name) => projects.value.some((p) => p.remote_host === name), conflictsFor })
})

export const requestSeparateSshNames = action('remoteActions.requestSeparateSshNames', (name) => separateSshName(name))

// Refreshes single project status (git + remote diff + stack).
export const requestRefresh = action('remoteActions.requestRefresh', (id) => {
  const project = byId(id)
  if (!project) return
  refreshProject(project)
})

// Refreshes all projects (global header refresh).
export const requestRefreshAll = action('remoteActions.requestRefreshAll', () => {
  refreshAllProjects()
})

// Superset of requestRefreshAll: reloads projects.json + SSH hosts on the host (docs/arch/refresh-controller.md), so config edits need no restart.
export const requestReloadConfig = action('remoteActions.requestReloadConfig', () => {
  return loadData(sshHosts, true)
})

// Applies one patch `{ notes?, upsert?, remove? }` to ONE project's notes.json on host; Rust merges it into the file on disk (project_notes.rs merge_task_patch).
// Mutates host reactive store directly so updates mirror cleanly; returns the written file or null.
export const applyTaskEdit = action('remoteActions.applyTaskEdit', async (projectId, patch) => {
  const p = byId(projectId)
  if (!p || !patch) return null

  // Must reject before store mutation to avoid showing edits that cannot be persisted.
  if (!isProjectNotesWritable(projectId)) {
    toast({ icon: 'error', title: getProjectNotesEntry(projectId).error || 'Notes are not writable right now' })
    return null
  }

  // Synchronous optimistic update; the token invalidates reads in flight and lets only the newest edit's write re-seed the entry.
  const before = getProjectNotesEntry(projectId)
  const token = bumpProjectNotesGeneration(projectId)
  setProjectNotesEntry(projectId, {
    ...before,
    tasks: mergeTaskPatch(before.tasks, patch),
    ...(patch.notes !== undefined ? { notes: patch.notes } : {}),
  })

  return queueProjectNotesIo(projectId, async () => {
    try {
      const file = await invoke('write_project_notes', {
        localPath: p.local_path,
        // `null` over IPC tells Rust to leave that part of the file as it is on disk.
        notes: patch.notes ?? null,
        upsert: patch.upsert ?? null,
        remove: patch.remove ?? null,
      })
      // Re-seed from disk, which also carries outside writes merged in; a newer edit or read owns the entry otherwise.
      if (isCurrentProjectNotesGeneration(projectId, token)) {
        setProjectNotesEntry(projectId, {
          status: 'ok',
          notes: file.notes,
          tasks: file.tasks,
          updated_at: file.updated_at,
          error: '',
        })
      }
      return file
    } catch (e) {
      // Retains optimistic value on write failure to prevent losing user input.
      toast({ icon: 'error', title: `Could not save notes: ${e}` })
      return null
    }
  })
})

// Re-reads project notes file on host and mirrors result to companions.
export const requestProjectNotesRefresh = action('remoteActions.requestProjectNotesRefresh', (projectId) => {
  const p = byId(projectId)
  if (!p) return
  return refreshProjectNotes(p.id, p.local_path)
})

// Reorders projects by id list; validates 1:1 match against current projects to prevent dropping items.
export const reorderProjects = action('remoteActions.reorderProjects', (orderedIds) => {
  if (!Array.isArray(orderedIds)) return
  const byIdMap = new Map(projects.value.map((p) => [p.id, p]))
  const reordered = orderedIds.map((id) => byIdMap.get(id)).filter(Boolean)
  if (reordered.length !== projects.value.length) return
  projects.value = reordered
  return saveProjectsList()
})

// Creates or updates a project. project.json is written FIRST; if it is not writable or the write fails, returns `{ ok: false }` having changed nothing.
export const applyProjectConfig = action('remoteActions.applyProjectConfig', async (draft) => {
  // `sshLinkOps` are the dialog's answers to the same-computer question: saved with the project, never part of it.
  const { sshLinkOps = [], ...plain } = draft || {}
  if (!plain.id) return { ok: false, reason: 'invalid' }
  const index = projects.value.findIndex((p) => p.id === plain.id)
  const isNew = index === -1

  // Rejects save if project was removed while modal was open, preventing accidental resurrection.
  if (isNew && isProjectRemoved(plain.id)) {
    toast({ icon: 'error', title: `"${projectDisplayName(plain)}" was removed - not saved` })
    return { ok: false, reason: 'removed' }
  }

  // Same `canSaveProjectConfig` as the Save button, so a save past a disabled button (Enter, a companion) is refused here too.
  const currentStatus = getProjectConfigEntry(plain.id).status
  if (!canSaveProjectConfig(isNew, currentStatus)) {
    toast({ icon: 'error', title: `Cannot save "${projectDisplayName(plain)}" - .akidevsync/project.json is ${currentStatus}` })
    return { ok: false, reason: 'not-writable' }
  }

  const prev = isNew ? null : projects.value[index]
  const localPathChanged = !isNew && prev.local_path !== plain.local_path
  const identityChanged = !isNew && (prev.remote_host !== plain.remote_host || prev.local_path !== plain.local_path)

  const writeResult = await queueConfigWrite(plain.id, async () => {
    try {
      // A new local_path whose folder already has an `ok` project.json adopts that file; the dialog's values may belong to the old path.
      if (localPathChanged) {
        const existing = await invoke('read_project_config', { localPath: plain.local_path })
        if (existing?.status === 'ok' && existing.file) {
          return { ok: true, kept: true, file: existing.file }
        }
      }
      const file = await invoke('write_project_config', {
        localPath: plain.local_path,
        config: {
          name: plain.name || '',
          production_url: plain.production_url || '',
          pull_excludes: plain.pull_excludes || [],
          push_excludes: plain.push_excludes || [],
          commands: { dev: plain.dev_cmd_override || '', build: plain.build_cmd_override || '', deploy: plain.deploy_cmd || '' },
        },
      })
      return { ok: true, kept: false, file }
    } catch (e) {
      console.error('[projectConfig] write failed', e)
      return { ok: false, error: e }
    }
  })

  if (!writeResult.ok) {
    // The write failed - nothing else in this function has run yet, so `projects.value`, the config store entry and the on-disk registry all stay exactly as they were before this call.
    toast({ icon: 'error', title: `Could not save project.json: ${String(writeResult.error).replace('Error: ', '')}` })
    return { ok: false, reason: 'write-failed' }
  }

  // From here on the write landed (or an existing file at the new path wins) - safe to mutate the store.
  let toSave = { ...plain }
  if (writeResult.kept) {
    toSave = {
      ...toSave,
      name: writeResult.file.name,
      production_url: writeResult.file.production_url,
      pull_excludes: [...writeResult.file.pull_excludes],
      push_excludes: [...writeResult.file.push_excludes],
      dev_cmd_override: writeResult.file.commands?.dev || '',
      build_cmd_override: writeResult.file.commands?.build || '',
      deploy_cmd: writeResult.file.commands?.deploy || '',
    }
  }

  if (!isNew) {
    // Resolve by id at mutation time, never the `index` captured before the await (see replaceProjectById).
    const replaced = replaceProjectById(projects.value, plain.id, toSave)
    if (!replaced.found) {
      toast({ icon: 'error', title: `"${projectDisplayName(plain)}" was removed - not saved` })
      return { ok: false, reason: 'removed' }
    }
    projects.value = replaced.list
    if (prev.remote_host !== plain.remote_host) {
      auditLog('host', `${plain.id} (${plain.local_path}) remote_host ${prev.remote_host || '(none)'} -> ${plain.remote_host} [settings]`)
    }
    if (JSON.stringify(prev.deploy || null) !== JSON.stringify(plain.deploy || null)) {
      auditLog('deploy', `${plain.id} (${plain.local_path}) deploy config ${JSON.stringify(prev.deploy || null)} -> ${JSON.stringify(plain.deploy || null)}`)
    }
    // Identity change invalidates in-flight status checks; bump epoch and reset pending diff counts.
    if (identityChanged) {
      bumpEpoch(plain.id)
      projectRuntime.value[plain.id] = {
        ...projectRuntime.value[plain.id],
        hasPendingPush: null,
        hasPendingPull: null,
        syncCheckError: null,
      }
      // Reset notes to 'unknown' synchronously so writes are locked until new path notes are loaded.
      setProjectNotesEntry(plain.id, { status: 'unknown' })
      refreshProjectNotes(plain.id, plain.local_path)
    }
  } else {
    // `isNew` predates the await; re-resolve by id so a second Save on a new project replaces instead of adding a duplicate.
    const replaced = replaceProjectById(projects.value, plain.id, toSave)
    if (replaced.found) {
      projects.value = replaced.list
    } else {
      projectRuntime.value[plain.id] = {
        git_status: '...',
        git_log: '',
        remote_url: '',
        syncing: false,
        // Live project epoch is always >= 1; increment ensures monotonic epoch even if id was previously used.
        epoch: (projectRuntime.value[plain.id]?.epoch ?? 0) + 1,
        refreshCount: 0,
      }
      projects.value.push(toSave)
    }
    // Seed 'unknown' status first to lock writes until notes are initially read from disk.
    setProjectNotesEntry(plain.id, { status: 'unknown' })
    refreshProjectNotes(plain.id, plain.local_path)
  }

  for (const op of sshLinkOps) {
    await updateSshLinks((s) => applyLinkOp(s, op), `${op.op === 'link' ? 'link' : 'keep apart'} ${op.a}, ${op.b}`)
  }

  setProjectConfigEntry(plain.id, { status: 'ok', ...writeResult.file, error: '' })
  if (writeResult.kept) {
    toast({ icon: 'info', title: `Kept the existing .akidevsync/project.json already at "${plain.local_path}"` })
  }

  const saved = projects.value.find((p) => p.id === plain.id)
  await saveProjectsList()
  if (saved) refreshProject(saved)
  // Refreshes icon cache after disk save and bumps timestamp to bust webview image cache.
  await refreshProjectIcons()
  iconTimestamp.value = Date.now()
  return { ok: true }
})

// Removes a project from reactive list, marks id removed, cleans runtime/notes entries, and persists.
export const removeProject = action('remoteActions.removeProject', async (id) => {
  if (!id) return
  projects.value = projects.value.filter((p) => p.id !== id)
  // Records removed id so any open config modal cannot resurrect it.
  markProjectRemoved(id)
  // Deleting runtime entry cancels in-flight status checks (currentEpoch reports 0).
  delete projectRuntime.value[id]
  // Drops memory notes/config entries; on-disk repo files are intentionally preserved.
  dropProjectNotesEntry(id)
  dropProjectConfigEntry(id)
  // Removes this project's `state/<id>/` only (B5); best-effort, never blocks removing it from the list.
  try {
    await invoke('delete_project_state', { projectId: id })
  } catch (e) {
    console.error('delete_project_state failed:', e)
  }
  return saveProjectsList()
})

// Mirrored removal confirmation dialog executed on host; returns boolean removal status.
export const requestRemoveProject = action('remoteActions.requestRemoveProject', async (id, name) => {
  const answer = await askConfirm({
    kind: 'confirm',
    title: 'Remove Project?',
    text: `Remove "${name}" from the app list? Your actual code files will NOT be touched.`,
    icon: 'warning',
    confirmButtonColor: '#ef4444',
    confirmButtonText: 'Yes, remove it',
  })
  if (!answer || !answer.confirmed) return false
  await removeProject(id)
  return true
})

// Reconciles SSH hosts on host: updates undo/redo state, detects missing hosts, and prompts migration.
export const applySshHostsChange = action('remoteActions.applySshHostsChange', async () => {
  const oldHosts = [...sshHosts.value]

  try {
    const status = await invoke('get_ssh_history_status')
    hasSshUndo.value = status.can_undo
    hasSshRedo.value = status.can_redo
  } catch (_) {
    hasSshUndo.value = false
    hasSshRedo.value = false
  }

  const newHosts = await invoke('get_ssh_hosts')
  sshHosts.value = newHosts
  await followSshNames(oldHosts, newHosts)

  const missingHosts = oldHosts.filter((h) => !newHosts.includes(h))
  const addedHosts = newHosts.filter((h) => !oldHosts.includes(h))
  if (missingHosts.length === 0) return

  let needsSave = false

  if (missingHosts.length === 1 && addedHosts.length === 1) {
    const missingHost = missingHosts[0]
    const newHost = addedHosts[0]
    const affected = projects.value.filter((p) => p.remote_host === missingHost)
    if (affected.length > 0) {
      // Prompts confirmation before repointing projects to prevent unintended --delete pushes to wrong server.
      const list = affected.map((p) => `<li>${escHtml(projectDisplayName(p))}</li>`).join('')
      const answer = await askConfirm({
        kind: 'confirm',
        title: 'SSH host renamed?',
        html:
          `Host <b>${escHtml(missingHost)}</b> is gone and <b>${escHtml(newHost)}</b> is new. ` +
          `Repoint these <b>${affected.length} project(s)</b> to <b>${escHtml(newHost)}</b>?` +
          `<ul style="text-align:left; margin: 8px auto 0; max-width: 320px;">${list}</ul>` +
          `<br>If it was not a rename, keep them as they are - a wrong host makes the next ` +
          `<b>--delete</b> PUSH mirror onto the wrong server.`,
        icon: 'warning',
        confirmButtonColor: '#f59e0b',
        confirmButtonText: `Repoint ${affected.length} project(s)`,
        cancelButtonText: `Keep '${missingHost}'`,
      })
      if (answer && answer.confirmed) {
        // Re-resolve each id after the await, so a project removed or replaced meanwhile is skipped, not mutated stale.
        affected.forEach((p) => { const live = byId(p.id); if (live) live.remote_host = newHost })
        needsSave = true
        logSsh(`Repointed ${affected.length} projects from '${missingHost}' to '${newHost}' (user confirmed).`)
        toast({ icon: 'info', title: `Repointed projects to '${newHost}'` })
      } else {
        logSsh(`Kept ${affected.length} projects on '${missingHost}' - repoint to '${newHost}' declined.`)
      }
    }
  } else {
    for (const missingHost of missingHosts) {
      const affected = projects.value.filter((p) => p.remote_host === missingHost)
      if (affected.length === 0) continue

      const inputOptions = {}
      newHosts.forEach((h) => { inputOptions[h] = h })

      // Prompts selection dialog for replacement host across mirrored screens.
      const answer = await askConfirm({
        kind: 'select',
        title: '⚠️ SSH Host Missing',
        html: `Host <b>${escHtml(missingHost)}</b> no longer exists in SSH config, but is used by <b>${affected.length} project(s)</b>.<br><br>Select a replacement host to update them automatically:`,
        icon: 'warning',
        inputOptions,
        inputPlaceholder: '--- Select replacement host ---',
        confirmButtonText: 'Update',
        cancelButtonText: 'Skip',
        color: '#e2e8f0',
      })
      const newHost = answer && answer.confirmed ? answer.value : null

      if (newHost) {
        // Same re-resolution as the single-rename branch above.
        affected.forEach((p) => { const live = byId(p.id); if (live) live.remote_host = newHost })
        needsSave = true
        logSsh(`Migrated ${affected.length} projects from ${missingHost} to ${newHost}.`)
      }
    }
  }

  if (needsSave) {
    await saveProjectsList()
    if (missingHosts.length !== 1 || addedHosts.length !== 1) {
      toast({ icon: 'success', title: 'Projects updated with new hosts' })
    }
  }
})
