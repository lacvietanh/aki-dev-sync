// One computer, several SSH names (docs/plan/done/ssh-one-machine.md): the link file, the route of one operation, and the question that creates a link.
import { ref, computed, watch } from 'vue'
import { invoke } from '../utils/tauri'
import { isHost } from '../services/bridge'
import { fire, toast } from '../services/popup'
import { askConfirm } from '../store/dialogStore'
import { sshHosts, sshLinks, lastRoutes, sshChecking } from '../store/sshStore'
import { auditLog } from '../utils/auditLog'
import { escHtml } from '../utils/escHtml'
import {
  linkOf, rowName, machineRows, machineLabel, namesOfMachine, routeKey, isApart,
  linkNames, keepApart, separateLink, renameSshName, removeSshNames, linkListRows,
} from './sshLinksPure'

const errorText = (e) => String(e).replace('Error: ', '')

let corruptReported = false

export async function loadSshLinks() {
  try {
    const { status, links, apart } = await invoke('load_ssh_links')
    sshLinks.value = { status, links: links || [], apart: apart || [] }
  } catch (e) {
    console.error('[ssh-links] load failed', e)
    return
  }
  if (sshLinks.value.status === 'corrupt' && !corruptReported) {
    corruptReported = true
    toast({ icon: 'warning', title: 'ssh-links.json is damaged, so SSH names work one by one. Fix or delete the file.', timer: 8000 })
  }
}

let saveQueue = Promise.resolve()

/** Host-only: applies `change` to the current links and saves; `false` when the save was refused. */
export function updateSshLinks(change, audit) {
  const run = async () => {
    // The file may have been repaired since it was read as damaged: changing the empty stand-in would overwrite it.
    if (sshLinks.value.status === 'corrupt') await loadSshLinks()
    const next = change(sshLinks.value)
    if (next === sshLinks.value) return true
    try {
      await invoke('save_ssh_links', { links: next.links, apart: next.apart })
    } catch (e) {
      toast({ icon: 'error', title: errorText(e) })
      return false
    }
    sshLinks.value = { ...next, status: 'ok' }
    auditLog('ssh-link', audit)
    return true
  }
  saveQueue = saveQueue.then(run, run)
  return saveQueue
}

// Unordered name pairs already warned about: the background check resolves routes every 60 s.
const warnedKeyPairs = new Set()

function warnNoSharedKey(stored, skipped) {
  for (const { name, no_shared_key } of skipped) {
    const pair = JSON.stringify([stored, name].sort())
    if (!no_shared_key || warnedKeyPairs.has(pair)) continue
    warnedKeyPairs.add(pair)
    toast({ icon: 'warning', title: `${escHtml(name)} and ${escHtml(stored)} no longer share a host key. Separate them in SSH Config if they are two computers.`, timer: 8000 })
  }
}

/** The route for one operation on a linked name, or `null` for a name in no link. Rejects with the sentence to show. */
export async function routeLink(name) {
  const link = linkOf(sshLinks.value.links, name)
  if (!link) return null
  const { via, skipped } = await invoke('resolve_route', { host: name })
  lastRoutes.value = { ...lastRoutes.value, [routeKey(link)]: via }
  warnNoSharedKey(name, skipped || [])
  return { stored: name, via, skipped: skipped || [] }
}

export async function routeHost(name) {
  if (!linkOf(sshLinks.value.links, name)) return name
  return (await routeLink(name)).via
}

export function routeLogLine({ via, skipped }) {
  const why = skipped.map((s) => `${s.name}: ${s.reason}`).join(', ')
  return `>>> ROUTE: ${via}${why ? ` (${why})` : ''}`
}

async function compareSshNames(key, stored, picked) {
  sshChecking.value = { ...sshChecking.value, [key]: picked }
  try {
    return (await invoke('compare_ssh_names', { stored, picked })).verdict
  } catch (e) {
    console.error('[ssh-links] compare failed', e)
    return 'unrelated'
  } finally {
    const { [key]: _done, ...rest } = sshChecking.value
    sshChecking.value = rest
  }
}

const SAME_VERDICTS = ['same', 'unconfirmed']

function hooksSection(conflicts) {
  if (!conflicts.length) return ''
  const shown = conflicts.slice(0, 3)
  const more = conflicts.length > shown.length ? ` and ${conflicts.length - shown.length} more` : ''
  const blocks = shown.map(({ title, sets }) =>
    `<p><b>${escHtml(title)}</b><br>` + sets.map((s) => `${escHtml(s.name)}: ${escHtml(s.text || 'no hooks')}`).join('<br>') + '</p>').join('')
  return `<p>Different hooks are saved for: ${escHtml(shown.map((c) => c.title).join(', '))}${more}. The current ones stay. Change them in Project Settings.</p>${blocks}`
}

/** `'link'`, `'apart'` or `'cancel'`. The host asks through the mirrored dialog; a phone editing its own draft asks on its own screen. */
async function askSameComputer({ stored, picked, verdict, conflicts }) {
  const a = escHtml(stored)
  const b = escHtml(picked)
  const unconfirmed = verdict === 'unconfirmed'
  const spec = {
    kind: 'confirm',
    title: unconfirmed ? `Are ${a} and ${b} the same computer?` : `${a} and ${b} are the same computer`,
    html: '<p>Use them as one? All their projects share sync history, deploy and usage, and the app connects by whichever answers. Nothing on the computer changes.</p>' +
      (unconfirmed ? '<p>The host key matches, but the app could not confirm it on both names.</p>' : '') +
      hooksSection(conflicts),
    icon: 'question',
    confirmButtonText: 'Use as one',
    denyButtonText: 'Keep separate',
    cancelButtonText: 'Cancel',
  }
  let answer
  if (isHost) {
    answer = await askConfirm(spec)
  } else {
    const { kind: _kind, ...options } = spec
    const result = await fire({ ...options, allowOutsideClick: false, showCancelButton: true, showDenyButton: true })
    answer = { confirmed: result.isConfirmed, denied: result.isDenied }
  }
  if (answer?.confirmed) return 'link'
  return answer?.denied ? 'apart' : 'cancel'
}

/**
 * A name picked for something stored under another one: `'switch'` (nothing to ask), `'link'`, `'apart'` or `'cancel'`.
 * Saves nothing; `conflictsFor(names)` supplies the hook sets to name in the question.
 */
export async function offerSshLink({ key, state, stored, picked, conflictsFor }) {
  if (state.status === 'corrupt' || isApart(state, stored, picked)) return 'switch'
  const verdict = await compareSshNames(key, stored, picked)
  if (!SAME_VERDICTS.includes(verdict)) return 'switch'
  const names = [...new Set([...namesOfMachine(state.links, stored), ...namesOfMachine(state.links, picked)])]
  return askSameComputer({ stored, picked, verdict, conflicts: conflictsFor(names) })
}

export function linkTwoNames(first, second) {
  return updateSshLinks((s) => linkNames(s, first, second), `link ${first} + ${second}`)
}

export function keepTwoNamesApart(a, b) {
  return updateSshLinks((s) => keepApart(s, a, b), `keep apart ${a}, ${b}`)
}

export function separateSshName(name) {
  const link = linkOf(sshLinks.value.links, name)
  if (!link) return
  return updateSshLinks((s) => separateLink(s, name), `separate ${machineLabel(link.names)}`)
}

/** `Use as one` from the list: no name was just picked, so a silent one is retried as the stored side. */
export async function useAsOneFromList(a, b, { isStored, conflictsFor }) {
  let [stored, picked] = [a, b]
  let verdict = await compareSshNames('list', stored, picked)
  if (verdict === 'silent') {
    ;[stored, picked] = [b, a]
    verdict = await compareSshNames('list', stored, picked)
  }
  if (!SAME_VERDICTS.includes(verdict)) {
    toast({ icon: 'warning', title: `${b} did not answer as the same computer. Try again when both names work.`, timer: 6000 })
    return
  }
  const names = [...new Set([...namesOfMachine(sshLinks.value.links, stored), ...namesOfMachine(sshLinks.value.links, picked)])]
  const choice = await askSameComputer({ stored, picked, verdict, conflicts: conflictsFor(names) })
  if (choice === 'link') {
    // A name a project stores leads the link.
    const [first, second] = !isStored(stored) && isStored(picked) ? [picked, stored] : [stored, picked]
    await linkTwoNames(first, second)
  } else if (choice === 'apart') {
    await keepTwoNamesApart(stored, picked)
  }
}

async function sshCandidates() {
  try {
    return await invoke('ssh_candidates')
  } catch (e) {
    console.error('[ssh-links] candidates failed', e)
    return []
  }
}

export async function sharesHostKey(a, b) {
  return (await sshCandidates()).some((pair) => pair.includes(a) && pair.includes(b))
}

/** Host-only, after `~/.ssh/config` changed: a single rename that still shares a host key is followed, any other gone name leaves its link. */
export async function followSshNames(oldHosts, newHosts) {
  const gone = oldHosts.filter((h) => !newHosts.includes(h))
  // An empty list is also what an unreadable config returns, so it removes nothing.
  if (!gone.length || !newHosts.length) return
  const added = newHosts.filter((h) => !oldHosts.includes(h))
  const link = gone.length === 1 && added.length === 1 ? linkOf(sshLinks.value.links, gone[0]) : null
  if (link) {
    const [from, to] = [gone[0], added[0]]
    const others = link.names.filter((n) => n !== from)
    const paired = (await sshCandidates()).some((pair) => pair.includes(to) && pair.some((n) => others.includes(n)))
    if (paired) return updateSshLinks((s) => renameSshName(s, from, to), `rename ${from} -> ${to}`)
  }
  return updateSshLinks((s) => removeSshNames(s, gone), `remove ${gone.join(', ')} (gone from SSH config)`)
}

/** The `Same computer…` rows, re-read whenever the list's owner opens or the SSH names change. */
export function useSameComputerList(isOpen) {
  const candidates = ref([])
  watch([isOpen, sshHosts], async ([open]) => {
    if (open) candidates.value = await sshCandidates()
  })
  return computed(() => linkListRows(sshLinks.value, candidates.value))
}

/** Statusline and allowlist targets: this Mac plus one row per machine the projects sync to. */
export function targetRows(projects) {
  const hosts = projects.map((p) => p.remote_host).filter((h) => h && h !== 'local' && h !== 'localhost')
  return ['local', ...machineRows(hosts, sshLinks.value.links).map((r) => r.name)]
}

export function targetRowsOf(selected) {
  return [...new Set(selected.map((h) => rowName(sshLinks.value.links, h)))]
}

export function targetLabel(row) {
  return row === 'local' ? 'Local' : machineLabel(namesOfMachine(sshLinks.value.links, row))
}

/** Routes each row, runs `run(names)` on the reachable ones and returns its results keyed by row again; an unreachable row comes back `unrouted`. */
export async function runOnRows(rows, run) {
  const routed = await Promise.all(rows.map(async (row) => {
    try {
      return { row, via: row === 'local' ? row : await routeHost(row) }
    } catch (e) {
      return { row, error: errorText(e) }
    }
  }))
  const reachable = routed.filter((r) => !r.error)
  const results = reachable.length ? await run(reachable.map((r) => r.via)) : []
  return [
    ...results.map((res) => ({ ...res, host: reachable.find((r) => r.via === res.host)?.row ?? res.host })),
    ...routed.filter((r) => r.error).map((r) => ({ host: r.row, ok: false, message: r.error, unrouted: true })),
  ]
}
