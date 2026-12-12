import { ref, computed } from 'vue'
import { projects } from '../store/projectStore'
import { invoke } from '../utils/tauri'
import { projectDisplayName } from './useProjectConfig'

// View-only sort + filter of the project table (docs/feat/project-table.md § Sort and filter). Nothing here writes `projects` or projects.json.
const SORT_STORAGE_KEY = 'aki-project-sort'

export const SORT_CHOICES = [
  { key: 'manual', label: 'Manual', defaultDir: 'asc' },
  { key: 'name', label: 'Name', defaultDir: 'asc' },
  { key: 'id', label: 'ID', defaultDir: 'asc' },
  { key: 'user', label: 'User', defaultDir: 'asc' },
  { key: 'activity', label: 'Activity', defaultDir: 'desc' },
]

const collator = new Intl.Collator('vi', { numeric: true, sensitivity: 'base' })

/** Lowercase, diacritics-free text so "dự án" matches "du an"; `đ` has no decomposition, so it is mapped by hand. */
export function normalizeText(text) {
  return String(text ?? '').toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/đ/g, 'd')
}

const SSH_KEYWORD_LINE = /^(\w+)(?:\s*=\s*|\s+)(.*)$/

/** The `User` of each `Host` block of an ssh config text, in file order (ssh lets the first matching block win); lines before the first `Host` apply to every host, `Match` blocks and `Include` are ignored. */
export function parseSshUserBlocks(text) {
  const blocks = [{ patterns: ['*'], user: '' }]
  let current = blocks[0]
  for (const raw of String(text ?? '').split(/\r?\n/)) {
    const m = raw.trim().match(SSH_KEYWORD_LINE)
    if (!m) continue
    const keyword = m[1].toLowerCase()
    const value = m[2].trim().replace(/^"(.*)"$/, '$1')
    if (keyword === 'host') {
      current = { patterns: value.split(/\s+/), user: '' }
      blocks.push(current)
    } else if (keyword === 'match') {
      current = null
    } else if (keyword === 'user' && current && !current.user) {
      current.user = value
    }
  }
  return blocks.filter((b) => b.user)
}

function sshPatternRegExp(pattern) {
  return new RegExp('^' + pattern.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$')
}

/** ssh Host-pattern semantics: some positive pattern matches and no `!negated` one does. */
function sshBlockMatches(patterns, host) {
  let hit = false
  for (const pattern of patterns) {
    const negated = pattern.startsWith('!')
    if (!sshPatternRegExp(negated ? pattern.slice(1) : pattern).test(host)) continue
    if (negated) return false
    hit = true
  }
  return hit
}

/** A project's user: the part before `@` in `user@host`, else the `User` ssh resolves for the host alias, else the host itself. */
export function projectUser(p, sshUserBlocks = []) {
  const host = p.remote_host || ''
  const at = host.indexOf('@')
  if (at > 0) return host.slice(0, at)
  if (!host) return ''
  return sshUserBlocks.find((b) => sshBlockMatches(b.patterns, host))?.user || host
}

const loadedSshUsers = ref([])

/** Reads ~/.ssh/config through the host app (a companion reaches it over the bridge); on any failure Users keep falling back to the host. */
export async function loadSshUsers() {
  try {
    loadedSshUsers.value = parseSshUserBlocks(await invoke('read_ssh_config'))
  } catch (_) { /* no readable ssh config: the host is the user */ }
}

// Activity = the newest sync the app recorded for the project (`last_sync_time`, the figure the LAST ACTION line shows); a project never synced has none.
const SORT_VALUE = {
  name: projectDisplayName,
  id: (p) => p.id,
  user: projectUser,
  activity: (p) => p.last_sync_time || 0,
}

const SORT_TIEBREAK = {
  user: (p) => p.remote_host || '',
}

function filterTerms(query) {
  return normalizeText(query).split(/\s+/).filter(Boolean)
}

function matchesTerms(p, terms) {
  const haystack = normalizeText([projectDisplayName(p), p.id, p.local_path, p.remote_host].join('\n'))
  return terms.every((t) => haystack.includes(t))
}

/** Filtered then sorted copy of `list`; 'manual' keeps the stored order. A project with no value for the sort key goes last in either direction. */
export function arrangeProjects(list, { key, dir }, query, sshUserBlocks = []) {
  const terms = filterTerms(query)
  const kept = terms.length ? list.filter((p) => matchesTerms(p, terms)) : list.slice()
  const valueOf = SORT_VALUE[key]
  if (!valueOf) return kept
  const tieOf = SORT_TIEBREAK[key]
  const sign = dir === 'desc' ? -1 : 1
  return kept
    .map((p, i) => ({ p, i, v: valueOf(p, sshUserBlocks), t: tieOf ? tieOf(p) : '' }))
    .sort((a, b) => {
      const aEmpty = a.v === '' || a.v === 0 || a.v == null
      const bEmpty = b.v === '' || b.v === 0 || b.v == null
      if (aEmpty || bEmpty) return aEmpty === bEmpty ? a.i - b.i : aEmpty ? 1 : -1
      const cmp = typeof a.v === 'number' ? a.v - b.v : collator.compare(a.v, b.v) || collator.compare(a.t, b.t)
      return cmp * sign || a.i - b.i
    })
    .map(({ p }) => p)
}

function readSort() {
  try {
    const saved = JSON.parse(localStorage.getItem(SORT_STORAGE_KEY))
    if (SORT_CHOICES.some((c) => c.key === saved?.key) && (saved.dir === 'asc' || saved.dir === 'desc')) return { key: saved.key, dir: saved.dir }
  } catch (_) { /* unreadable pref falls back to Manual */ }
  return { key: 'manual', dir: 'asc' }
}

export const sortState = ref(readSort())
export const filterText = ref('')

export const isFiltering = computed(() => filterTerms(filterText.value).length > 0)
export const isManualView = computed(() => sortState.value.key === 'manual' && !isFiltering.value)
export const viewProjects = computed(() => arrangeProjects(projects.value, sortState.value, filterText.value, loadedSshUsers.value))

/** Clicking another choice selects it at its natural direction; clicking the active one flips the direction (Manual has none). */
export function chooseSort(key) {
  const choice = SORT_CHOICES.find((c) => c.key === key)
  if (!choice) return
  const flip = sortState.value.key === key && key !== 'manual'
  sortState.value = { key, dir: flip ? (sortState.value.dir === 'asc' ? 'desc' : 'asc') : choice.defaultDir }
  localStorage.setItem(SORT_STORAGE_KEY, JSON.stringify(sortState.value))
}

export function clearFilter() {
  filterText.value = ''
}

/** Header tooltip: names the active sort and filter, or the entry-point hint when both are off. */
export const viewTooltip = computed(() => {
  const parts = []
  if (sortState.value.key !== 'manual') {
    const label = SORT_CHOICES.find((c) => c.key === sortState.value.key).label
    parts.push(`sorted by ${label} ${sortState.value.dir === 'asc' ? '↑' : '↓'}`)
  }
  if (isFiltering.value) parts.push(`filter "${filterText.value.trim()}"`)
  return parts.length ? `Projects: ${parts.join(', ')} - click to change (⌘F)` : 'Sort and filter projects (⌘F)'
})
