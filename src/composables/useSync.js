import { invoke } from '../utils/tauri'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { projects, projectRuntime } from '../store/projectStore'
import { toast } from '../services/popup'
import { syncCheckEnabled } from '../store/syncCheckStore'
import { askConfirm } from '../store/dialogStore'
import { useLogs } from './useLogs'
import { projectPathError, projectDisplayName } from './useProjectConfig'
import { getProjectConfigEntry } from '../store/projectConfigStore'
import { fetchGitStatus } from './useGit'
import { offerDeployAfterPush, resolveDeployCmd } from './useDeploy'
import { shouldOfferDeployAfterPush, deployRunOn, deployRemoteTarget } from './projectConfigPure'
import { routeLink, routeLogLine, sharesHostKey } from './useSshLinks'
import { checkProjectSyncStatus } from './useSyncStatus'
import { escHtml } from '../utils/escHtml'
import { sshLinks } from '../store/sshStore'

const { appendGlobalLog, appendLog, projectLogs, activeLogProjectId, isLogExpanded } = useLogs()

// App-managed artifacts: routine sync churn on these is expected and skips confirm dialogs.
const FLOW_APP_ARTIFACTS = ['REPORT.html']

// Auto-close timer handle to collapse the log panel after sync completion.
let logCloseTimer = null

// Project id -> `{ stopped }` while `startSync` has sent nothing yet; there is no transfer process for `cancel_sync` to find.
const preparing = new Map()

/** `true` when the project's operation was still preparing and is now marked to stop. */
export function stopPreparing(projectId) {
  const mark = preparing.get(projectId)
  if (mark) mark.stopped = true
  return !!mark
}

// An operation reads its own copy: the row stays editable (another host, from the Mac or the phone) while it runs.
const plainCopy = (project) => JSON.parse(JSON.stringify(project))

/**
 * Push-only dirs = dir-entries (`/`-suffixed) present in pull_excludes but absent
 * from push_excludes - e.g. `.git/` by default. Push carries them, pull ignores them.
 */
function pushOnlyDirs(project) {
  const pushSet = new Set((project.push_excludes || []).map(e => e.trim()))
  return (project.pull_excludes || [])
    .map(e => e.trim())
    .filter(e => e.endsWith('/') && !pushSet.has(e))
}

function matchesDirExclude(relPath, dirExcludes) {
  return dirExcludes.some(e => {
    const name = e.replace(/\/$/, '')
    return name && (relPath === name || relPath.startsWith(`${name}/`))
  })
}

function basename(relPath) {
  const parts = String(relPath).split('/')
  return parts[parts.length - 1]
}

/** N-e: the (project, computer) pair's own last sync, never the newest-across-computers figure `project.last_sync_time` carries (see call site). */
async function activeHostLastSyncTime(project) {
  if (!project.remote_host) return 0
  try {
    const entry = await invoke('read_last_sync_for_host', { projectId: project.id, host: project.remote_host })
    return entry?.time || 0
  } catch (e) {
    console.error('[sync] read_last_sync_for_host failed', e)
    return 0
  }
}

/** A dry run changes nothing on either side, so it must not overwrite the record of the last real transfer (the in-memory fields still show it until the next Refresh). */
function persistLastSync(op, fields) {
  invoke('write_last_sync', {
    projectId: op.id,
    host: op.remote_host,
    action: fields.last_sync_action,
    time: fields.last_sync_time,
    status: fields.last_sync_status,
  }).catch((e) => console.error('write_last_sync failed:', e))
}

/** Has a real transfer to this (project, computer) pair ever succeeded? A dry run moves nothing and a failed run proves nothing, so neither counts (a dry run of a wrong host must not switch the first-transfer confirm off). `null` = unknown (read failed) - callers treat it as "no". */
async function hostHasSyncHistory(project) {
  try {
    const entry = await invoke('read_last_sync_for_host', { projectId: project.id, host: project.remote_host })
    return !!entry && entry.status === 'success' && !entry.action.includes('(Dry)')
  } catch (e) {
    console.error('[sync] read_last_sync_for_host failed', e)
    return null
  }
}

function reportRouteFailure(project, err) {
  const reason = String(err).replace('Error: ', '')
  appendLog(project.id, `\n[ERROR] ${reason}`)
  appendGlobalLog("ERROR", `"${projectDisplayName(project)}": ${reason}`)
  toast({ icon: 'error', title: reason })
}

// The link file can outlive the SSH config: a deploy under another name is offered only while the two names still share a host key.
async function offerDeployOnSameComputer(op, cmd) {
  const { host } = deployRemoteTarget(op)
  if (deployRunOn(op) === 'remote' && host !== op.remote_host && !(await sharesHostKey(host, op.remote_host))) {
    appendLog(op.id, `>>> DEPLOY not offered: ${host} and ${op.remote_host} no longer share a host key`)
    return
  }
  await offerDeployAfterPush(op, cmd)
}

/** `project` is the live row and only receives what it shows; `selection` is `openSelectDialog`'s copy and route for this same operation. */
export async function startSync(project, direction, specificPaths = [], selection = null) {
  const op = selection?.op ?? plainCopy(project)
  if (!syncCheckEnabled.value) {
    toast({ icon: 'warning', title: 'Sync check is off' })
    return
  }
  if (projectRuntime.value[project.id]?.syncing) {
    toast({ icon: 'warning', title: `${projectDisplayName(project)} is syncing, please wait` })
    return
  }

  // Sync only on an 'ok' project.json: otherwise the excludes may be stale; this funnel also covers phone dispatches and a bypassed disabled button.
  if (getProjectConfigEntry(project.id).status !== 'ok') {
    toast({ icon: 'error', title: `"${projectDisplayName(project)}" settings (.akidevsync/project.json) are not ready - cannot sync yet` })
    return
  }

  // Guard against empty local/remote paths turning rsync into an operation on root.
  const pathError = projectPathError(op)
  if (pathError) {
    toast({ icon: 'error', title: pathError })
    return
  }

  projectRuntime.value[project.id] = { ...projectRuntime.value[project.id], syncing: true }
  // Specific path sync (e.g. SELECT push) bypasses dry-run setting.
  const isDryRun = specificPaths.length > 0 ? false : !!op.dry_run

  // Save previous log state so abortSync can restore it rather than force-closing.
  const prevLogProjectId = activeLogProjectId.value
  const prevLogExpanded = isLogExpanded.value

  activeLogProjectId.value = project.id
  isLogExpanded.value = true
  if (!projectLogs.value[project.id]) projectLogs.value[project.id] = []
  projectLogs.value[project.id] = []

  const isDeleteOp = !isDryRun && specificPaths.length === 0 &&
    ((direction === 'push' && op.delete_on_push) || (direction === 'pull' && op.delete_on_pull))

  const mark = { stopped: false }
  preparing.set(op.id, mark)

  // Looked up by id: a reload replaces the row object while the operation runs.
  const row = () => projects.value.find((p) => p.id === op.id) ?? project
  const hostChanged = () => row().remote_host !== op.remote_host

  // A status check started by a host switch during the operation was skipped because the row was syncing.
  const endSync = () => {
    projectRuntime.value[project.id] = { ...projectRuntime.value[project.id], syncing: false }
    if (hostChanged()) checkProjectSyncStatus(row())
  }

  const abortSync = () => {
    preparing.delete(op.id)
    endSync()
    activeLogProjectId.value = prevLogProjectId
    isLogExpanded.value = prevLogExpanded
  }

  // Checked after every await up to `run_sync`.
  const stopped = () => {
    if (!mark.stopped) return false
    abortSync()
    toast({ icon: 'info', title: 'Stopped before anything was sent' })
    return true
  }

  // One route for the whole operation: `routed` goes to every transfer call, records stay under the stored name.
  let route
  try {
    route = selection ? selection.route : await routeLink(op.remote_host)
  } catch (err) {
    if (stopped()) return
    reportRouteFailure(op, err)
    preparing.delete(op.id)
    endSync()
    return
  }
  if (stopped()) return
  const routed = { ...op, remote_host: route?.via ?? op.remote_host }

  // First real transfer to this computer: name it and ask, since both previews are blind on an empty destination (docs/research/sync-host-safety.md).
  const synced = isDryRun || await hostHasSyncHistory(op)
  if (stopped()) return
  if (!synced) {
    const from = direction === 'push' ? 'this Mac' : `${routed.remote_host}:${routed.remote_path}`
    const to = direction === 'push' ? `${routed.remote_host}:${routed.remote_path}` : op.local_path
    const answer = await askConfirm({
      kind: 'confirm',
      title: `First ${direction.toUpperCase()} to ${routed.remote_host}?`,
      html: `"${escHtml(projectDisplayName(op))}" has never synced with <b>${escHtml(routed.remote_host)}</b>.<br>` +
        `<b>${direction.toUpperCase()}</b> ${escHtml(from)} → <b class="u-select-text">${escHtml(to)}</b>` +
        ((direction === 'push' ? op.delete_on_push : op.delete_on_pull) && specificPaths.length === 0 ? '<br>Mirror mode: destination files absent from the source will be deleted.' : ''),
      icon: 'warning',
      confirmButtonText: `${direction.toUpperCase()} to ${routed.remote_host}`,
      cancelButtonText: 'Cancel',
    })
    if (stopped()) return
    if (!answer?.confirmed) {
      abortSync()
      return
    }
  }

  if (isDeleteOp) {
    appendLog(project.id, `>>> Checking files at risk for ${direction.toUpperCase()} --delete...`)
    let deleteList = []
    let overwriteList = []
    let previewFailed = false
    try {
      deleteList = await invoke('get_sync_delete_preview', { project: routed, direction })
    } catch (e) {
      previewFailed = true
    }
    if (stopped()) return
    try {
      // Mirror mode drops `-u`, so it also overwrites newer-or-equal destination files, which the `--delete` preview never sees.
      overwriteList = await invoke('get_sync_overwrite_preview', { project: routed, direction })
    } catch (e) {
      previewFailed = true
    }
    if (stopped()) return

    // When either preview fails, fall through to require confirmation since at-risk files are unknown.

    if (deleteList.length > 0) {
      // Auto-approve deletion of flow-app artifacts only if untouched on destination since last sync.
      const artifactEntries = deleteList.filter(f => FLOW_APP_ARTIFACTS.includes(basename(f)))
      if (artifactEntries.length > 0) {
        let staleArtifacts = []
        try {
          const info = await invoke('get_file_conflict_info', {
            localPath: op.local_path,
            remoteHost: routed.remote_host,
            remotePath: op.remote_path,
            relPaths: artifactEntries,
          })
          const destMtime = (rel) => {
            const entry = info.find(f => f.rel_path === rel)
            if (!entry) return Infinity // couldn't verify - treat as fresh, ask
            return direction === 'push' ? entry.remote_mtime : entry.local_mtime
          }
          // The active computer's own last sync: `op.last_sync_time` is the newest across computers and must not suppress this one's confirmation.
          const lastSync = await activeHostLastSyncTime(op)
          staleArtifacts = artifactEntries.filter(f => destMtime(f) <= lastSync)
        } catch (err) {
          console.error('Flow-app artifact mtime check failed, asking to be safe:', err)
        }
        if (stopped()) return
        if (staleArtifacts.length > 0) {
          appendLog(project.id, `>>> Auto-approved ${staleArtifacts.length} deletion(s) of flow-app artifact(s) unchanged since last sync (${FLOW_APP_ARTIFACTS.join(', ')})`)
        }
        // Fresh artifacts modified after last sync remain in deleteList for manual confirmation.
        deleteList = deleteList.filter(f => !staleArtifacts.includes(f))
      }
    }

    if ((deleteList.length > 0 || overwriteList.length > 0) && direction === 'push') {
      // Push-only paths (e.g. .git/) auto-approve deletions and overwrites: local stays authoritative there, as PULL's exclude already assumes.
      const pushOnly = pushOnlyDirs(op)
      const autoApprovedDeletes = deleteList.filter(f => matchesDirExclude(f, pushOnly))
      const autoApprovedOverwrites = overwriteList.filter(f => matchesDirExclude(f, pushOnly))
      deleteList = deleteList.filter(f => !matchesDirExclude(f, pushOnly))
      overwriteList = overwriteList.filter(f => !matchesDirExclude(f, pushOnly))
      const autoApprovedCount = autoApprovedDeletes.length + autoApprovedOverwrites.length
      if (autoApprovedCount > 0) {
        appendLog(project.id, `>>> Auto-approved ${autoApprovedCount} change(s) in push-only paths (${pushOnly.join(', ')})`)
      }
    }

    if (previewFailed || deleteList.length > 0 || overwriteList.length > 0) {
      const dest = direction !== 'push' ? 'Local' : route ? `Remote (${escHtml(route.via)})` : 'Remote'
      // Escape names for the dialog HTML; use the display name, since an empty registry `.name` would let an empty typed answer pass.
      const confirmName = projectDisplayName(op)
      const renderList = (list) => list.map(f => `  ${escHtml(f)}`).join('\n')
      const listBlock = (list) =>
        `<pre style="text-align:left;font-size:11px;line-height:1.5;background:#0a0f16;padding:10px;border-radius:6px;max-height:240px;overflow-y:auto;margin:10px 0;white-space:pre;word-break:break-all;border:1px solid #1f2937;color:#e5e7eb;">${renderList(list)}</pre>`
      const safeName = escHtml(confirmName)
      const totalAtRisk = deleteList.length + overwriteList.length
      const body = previewFailed
        ? `The remote could not be checked, so it is <b>unknown</b> which files are at risk.<br>` +
          `<b>${direction.toUpperCase()} --delete</b> will still permanently delete every file that exists only on <b>${dest}</b>, and silently overwrite any file <b>${dest}</b> currently holds a newer copy of.<br>`
        : (deleteList.length > 0
            ? `<b>${direction.toUpperCase()} --delete</b> will permanently delete <b>${deleteList.length}</b> file(s) that exist only on <b>${dest}</b> (absent from the source side):<br>` + listBlock(deleteList)
            : '') +
          (overwriteList.length > 0
            ? `<b>${direction.toUpperCase()}</b> will silently <b>overwrite ${overwriteList.length}</b> file(s) with older content - <b>${dest}</b> currently holds a newer/different copy that would be lost:<br>` + listBlock(overwriteList)
            : '')
      // Mirrored confirmation via dialogStore allows either host or companion to confirm.
      const answer = await askConfirm({
        kind: 'typed',
        title: previewFailed
          ? 'CONFIRM: IT IS UNKNOWN WHICH FILES ARE AT RISK'
          : `CONFIRM: ${totalAtRisk} FILE(S) AT RISK (${deleteList.length} to delete, ${overwriteList.length} to overwrite)`,
        width: '560px',
        // u-select-text allows copying the project name despite global user-select: none.
        html: body + `Type the project name <b class="u-select-text">${safeName}</b> to confirm:`,
        icon: previewFailed ? 'error' : 'warning',
        confirmButtonColor: '#ef4444',
        confirmButtonText: `Confirm ${direction.toUpperCase()}`,
        cancelButtonText: 'Cancel',
        inputPlaceholder: confirmName,
        // requireText validates exact project name match regardless of UI label translation.
        requireText: confirmName,
        mismatchText: `Type "${confirmName}" exactly to confirm`,
      })
      if (stopped()) return
      // Authoritative host validation of confirmation response.
      const typedOk = !!answer && answer.confirmed && answer.typed === confirmName
      if (!typedOk) {
        abortSync()
        return
      }
    }
    projectLogs.value[project.id] = []
  }

  let actionName = direction.toUpperCase()
  if (specificPaths.length === 1 && specificPaths[0] === ".git/") actionName = "SYNC GIT"
  else if (specificPaths.length > 0) actionName = "PUSH SPECIAL"

  appendLog(project.id, `>>> START SYNC [${actionName}] - ${projectDisplayName(project)}`)
  if (route) appendLog(project.id, routeLogLine(route))
  if (specificPaths.length > 0) {
    appendLog(project.id, `>>> TARGET: Partial Sync on ${specificPaths.length} specific item(s)`)
  }

  const dryText = isDryRun ? " (Dry Run)" : ""
  appendGlobalLog("SYNC", `Started ${actionName} for "${projectDisplayName(project)}"${dryText}`)

  preparing.delete(op.id)
  // Only what the row shows goes to the live project; the record is stored under the name the operation started with.
  const record = (status) => {
    const fields = {
      last_sync_action: actionName + (isDryRun ? " (Dry)" : ""),
      last_sync_time: Math.floor(Date.now() / 1000),
      last_sync_host: op.remote_host,
      last_sync_status: status,
    }
    Object.assign(project, fields)
    if (!isDryRun) persistLastSync(op, fields)
  }

  try {
    await invoke("run_sync", {
      project: routed,
      direction,
      dryRun: isDryRun,
      specificPaths,
    })
    // Persisted to `state/<id>/<host>/last_sync.json` (B2); the in-memory copy is UI feedback only and the save funnel strips it.
    record("success")
    fetchGitStatus(project.id)

    if (!isDryRun && specificPaths.length === 0) {
      if (direction === 'push') {
        const isMirror = op.delete_on_push
        // Pending counts describe the row's current host: a push to another one says nothing about them.
        if (!hostChanged()) {
          projectRuntime.value[project.id] = {
            ...projectRuntime.value[project.id],
            hasPendingPush: false, pushCount: 0,
            ...(isMirror ? { hasPendingPull: false, pullCount: 0 } : {}),
          }
        }
        // A real push success is the one moment `on_push` offers deploy; the command is resolved once and shared by the decision and the offer.
        const deployCmd = resolveDeployCmd(op)
        if (shouldOfferDeployAfterPush({ direction, isDryRun, specificPaths, project: op, deployCmd, links: sshLinks.value.links })) {
          offerDeployOnSameComputer(op, deployCmd).catch((e) => console.error('[useDeploy] offerDeployAfterPush failed', e))
        }
      } else if (direction === 'pull' && !hostChanged()) {
        const isMirror = op.delete_on_pull
        projectRuntime.value[project.id] = {
          ...projectRuntime.value[project.id],
          hasPendingPull: false, pullCount: 0,
          ...(isMirror ? { hasPendingPush: false, pushCount: 0 } : {}),
        }
      }
    }

    if (activeLogProjectId.value === project.id) {
      // 1.5s auto-close timer; verifies activeLogProjectId hasn't switched before collapsing.
      const closingProjectId = project.id
      if (logCloseTimer) clearTimeout(logCloseTimer)
      logCloseTimer = setTimeout(() => {
        logCloseTimer = null
        if (activeLogProjectId.value !== closingProjectId) return
        isLogExpanded.value = false
        activeLogProjectId.value = null
      }, 1500)
    }

    toast({ icon: 'success', title: isDryRun ? 'Dry run complete' : 'Sync complete' })
  } catch (err) {
    // Keep log panel open on error so user can inspect failure output.
    appendLog(project.id, `\n[ERROR] Sync failed: ${err}`)
    appendGlobalLog("ERROR", `Sync failed for "${projectDisplayName(project)}": ${err}`)
    record("error")
    toast({ icon: 'error', title: 'Sync failed' })
  } finally {
    endSync()
  }
}

/**
 * SELECT: opens native OS file dialog, checks for remote conflicts, then pushes selected files.
 *
 * HOST-ONLY, like `startSync`: the native file picker is the Mac's, and the overwrite confirm below
 * is a mirrored dialog (`askConfirm` writes host state and only the host can resolve its waiter).
 * A companion reaches it through `remoteActions.requestSelectPush`, never by calling this directly.
 */
export async function openSelectDialog(project) {
  const op = plainCopy(project)
  // Guard against empty paths before resolving relative paths and opening dialog.
  const pathError = projectPathError(op)
  if (pathError) {
    toast({ icon: 'error', title: pathError })
    return
  }

  let selected
  try {
    selected = await openDialog({
      title: `Select files to push - ${projectDisplayName(op)}`,
      multiple: true,
      defaultPath: op.local_path,
    })
  } catch (err) {
    console.error('File dialog error:', err)
    return
  }

  if (!selected || (Array.isArray(selected) && selected.length === 0)) return

  const selectedArr = Array.isArray(selected) ? selected : [selected]

  // Convert absolute paths → relative paths (relative to local_path)
  const localBase = op.local_path.endsWith('/') ? op.local_path : op.local_path + '/'
  const relPaths = []
  const outsideProject = []
  for (const abs of selectedArr) {
    if (abs.startsWith(localBase)) {
      relPaths.push(abs.slice(localBase.length))
    } else {
      outsideProject.push(abs)
    }
  }

  if (outsideProject.length > 0) {
    toast({
      icon: 'warning',
      title: `${outsideProject.length} file(s) outside project path - skipped`,
    })
  }

  if (relPaths.length === 0) return

  // Check for remote conflicts
  let conflicts = []
  let route = null
  if (op.remote_host && op.remote_path) {
    try {
      route = await routeLink(op.remote_host)
    } catch (err) {
      reportRouteFailure(op, err)
      return
    }
    try {
      const info = await invoke('get_file_conflict_info', {
        localPath: op.local_path,
        remoteHost: route?.via ?? op.remote_host,
        remotePath: op.remote_path,
        relPaths,
      })
      conflicts = info.filter(f => {
        if (!f.remote_exists) return false
        // Flow-app artifacts prompt only when destination is newer than source.
        if (FLOW_APP_ARTIFACTS.includes(basename(f.rel_path)) && f.remote_mtime <= f.local_mtime) {
          return false
        }
        return true
      })
    } catch (err) {
      console.error('Conflict check failed:', err)
      toast({ icon: 'error', title: 'Could not check the remote for conflicts - push cancelled' })
      return
    }
  }

  if (conflicts.length > 0) {
    const rows = conflicts.map(f =>
      `<tr>
        <td style="text-align:left;padding:3px 8px;font-size:11px;font-family:var(--font-mono);word-break:break-all">${escHtml(f.rel_path)}</td>
        <td style="padding:3px 8px;font-size:11px;white-space:nowrap">${escHtml(f.local_mtime_fmt)}</td>
        <td style="padding:3px 8px;font-size:11px;white-space:nowrap;color:#f59e0b">${escHtml(f.remote_mtime_fmt)}</td>
      </tr>`
    ).join('')

    // Mirrored overwrite confirmation dialog via dialogStore.
    const answer = await askConfirm({
      kind: 'confirm',
      title: `${conflicts.length} file(s) already exist on ${route ? escHtml(route.via) : 'the remote'}`,
      html:
        `<p style="font-size:12px;margin:0 0 10px">Push will overwrite these files:</p>` +
        `<div style="overflow-x:auto">` +
        `<table style="width:100%;border-collapse:collapse;font-size:12px">` +
        `<thead><tr>
          <th style="text-align:left;padding:4px 8px;border-bottom:1px solid #374151;font-size:10px;color:#9ca3af">FILE</th>
          <th style="padding:4px 8px;border-bottom:1px solid #374151;font-size:10px;color:#9ca3af">LOCAL</th>
          <th style="padding:4px 8px;border-bottom:1px solid #374151;font-size:10px;color:#f59e0b">REMOTE</th>
        </tr></thead>` +
        `<tbody>${rows}</tbody></table></div>`,
      icon: 'warning',
      confirmButtonColor: '#f59e0b',
      confirmButtonText: 'Overwrite & Push',
      cancelButtonText: 'Cancel',
    })
    if (!answer || !answer.confirmed) return
  }

  startSync(project, 'push', relPaths, { op, route })
}
