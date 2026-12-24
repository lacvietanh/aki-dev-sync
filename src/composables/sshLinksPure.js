// Pure SSH-link logic (docs/plan/done/ssh-one-machine.md): no Vue or Tauri import, so `node --test` loads it directly.
// `state` is `{ status, links: [{ names, use }], apart: [[a, b]] }`; every change returns a new state, or the same object when nothing changed.

export function linkOf(links, name) {
  return (links || []).find((l) => l.names.includes(name)) || null
}

export function namesOfMachine(links, name) {
  return linkOf(links, name)?.names || [name]
}

/** The one name a machine's row is shown and cached under. */
export function rowName(links, name) {
  return linkOf(links, name)?.names[0] || name
}

export function sameMachine(links, a, b) {
  return rowName(links, a) === rowName(links, b)
}

export function machineLabel(names) {
  return names.join(' + ')
}

/** One row per machine, in the order of its first name in `hosts`. */
export function machineRows(hosts, links) {
  const rows = new Map()
  for (const host of hosts) {
    const names = namesOfMachine(links, host)
    if (!rows.has(names[0])) rows.set(names[0], { name: names[0], names, label: machineLabel(names) })
  }
  return [...rows.values()]
}

function samePair([x, y], a, b) {
  return (x === a && y === b) || (x === b && y === a)
}

export function isApart(state, a, b) {
  return state.apart.some((pair) => samePair(pair, a, b))
}

/** One computer: `stored` leads and a link either name already has is merged in. Linking pins nothing, and keeps a pin the user had set. */
export function linkNames(state, stored, other) {
  const names = [...new Set([stored, ...namesOfMachine(state.links, stored), ...namesOfMachine(state.links, other)])]
  return {
    ...state,
    links: [...state.links.filter((l) => !l.names.some((n) => names.includes(n))), { names, use: linkOf(state.links, stored)?.use || linkOf(state.links, other)?.use || '' }],
    apart: state.apart.filter(([a, b]) => !(names.includes(a) && names.includes(b))),
  }
}

export function keepApart(state, a, b) {
  return isApart(state, a, b) ? state : { ...state, apart: [...state.apart, [a, b]] }
}

export function applyLinkOp(state, { op, a, b }) {
  return op === 'link' ? linkNames(state, a, b) : keepApart(state, a, b)
}

export function separateLink(state, name) {
  const link = linkOf(state.links, name)
  return link ? { ...state, links: state.links.filter((l) => l !== link) } : state
}

/** `use` = '' picks the route automatically. */
export function pinRoute(state, name, use) {
  const link = linkOf(state.links, name)
  if (!link || link.use === use) return state
  return { ...state, links: state.links.map((l) => (l === link ? { ...l, use } : l)) }
}

function mentions(state, name) {
  return !!linkOf(state.links, name) || state.apart.some((pair) => pair.includes(name))
}

export function renameSshName(state, from, to) {
  if (!mentions(state, from)) return state
  const swap = (n) => (n === from ? to : n)
  return {
    ...state,
    links: state.links.map((l) => ({ names: l.names.map(swap), use: swap(l.use) })),
    apart: state.apart.map((pair) => pair.map(swap)),
  }
}

/** A link left with fewer than two names disappears. */
export function removeSshNames(state, gone) {
  if (!gone.some((name) => mentions(state, name))) return state
  return {
    ...state,
    links: state.links
      .map((l) => ({ names: l.names.filter((n) => !gone.includes(n)), use: gone.includes(l.use) ? '' : l.use }))
      .filter((l) => l.names.length > 1),
    apart: state.apart.filter((pair) => !pair.some((n) => gone.includes(n))),
  }
}

const HOOK_COMMANDS = [['pre_pull_cmd', 'pre-pull'], ['post_pull_cmd', 'post-pull'], ['pre_push_cmd', 'pre-push'], ['post_push_cmd', 'post-push']]

export function hookCommands(hooks) {
  return HOOK_COMMANDS
    .map(([key, label]) => [label, (hooks?.[key] || '').trim()])
    .filter(([, cmd]) => cmd)
    .map(([label, cmd]) => `${label}: ${cmd}`)
    .join(', ')
}

/** What the project has recorded under `name`; `undefined` when it never used that name. */
function recordedHooks(project, name) {
  if (name === project.remote_host) return project.hooks || null
  const target = project.targets?.[name]
  return target ? target.hooks || null : undefined
}

/**
 * The name to store when a field moves to a machine row: `current` if it is already on that machine,
 * else a name the project has hooks under, else the name just pinned, else the first one.
 */
export function storedNameFor(names, project, { current = project.remote_host, pinned = '' } = {}) {
  if (names.includes(current)) return current
  return names.find((n) => hookCommands(recordedHooks(project, n))) || pinned || names[0]
}

/** The name an editor remembers its workspace under: the pinned one, else the stored one, never the automatic route. */
export function editorName(links, stored) {
  return linkOf(links, stored)?.use || stored
}

/** Projects holding different hook commands under two of `names`, the set in use first. */
export function hookConflicts(projects, names) {
  const out = []
  for (const project of projects) {
    const ordered = [...names].sort((a, b) => Number(b === project.remote_host) - Number(a === project.remote_host))
    const sets = ordered
      .filter((name) => recordedHooks(project, name) !== undefined)
      .map((name) => ({ name, text: hookCommands(recordedHooks(project, name)) }))
    if (new Set(sets.map((s) => s.text)).size > 1) out.push({ project, sets })
  }
  return out
}

/** The rows of `Same computer…`: candidate pairs not yet answered (one per machine pair), links, pairs kept separate. */
export function linkListRows(state, candidates) {
  const open = new Map()
  for (const [a, b] of candidates) {
    if (sameMachine(state.links, a, b) || isApart(state, a, b)) continue
    const key = JSON.stringify([rowName(state.links, a), rowName(state.links, b)].sort())
    if (!open.has(key)) open.set(key, [a, b])
  }
  return [
    ...[...open.values()].map(([a, b]) => ({ kind: 'candidate', a, b, text: `${a}, ${b}: same host key`, action: 'Use as one' })),
    ...state.links.map((l) => ({ kind: 'linked', a: l.names[0], b: l.names[1], text: `${machineLabel(l.names)}: one computer`, action: 'Separate' })),
    ...state.apart.map(([a, b]) => ({ kind: 'apart', a, b, text: `${a}, ${b}: kept separate`, action: 'Use as one' })),
  ]
}

// Host select values: `auto <name>` / `only <name>` for a linked machine (an SSH alias cannot hold a space), the plain name otherwise.
export function parseHostChoice(value) {
  const [first, rest] = value.split(' ')
  return rest && (first === 'auto' || first === 'only') ? { mode: first, name: rest } : { mode: null, name: value }
}

export function hostChoiceOf(links, stored) {
  const link = linkOf(links, stored)
  if (!link) return stored
  return link.use ? `only ${link.use}` : `auto ${link.names[0]}`
}

export function routeKey(link) {
  return [...link.names].sort().join(' ')
}

export function hostGroups(hosts, links, lastRoutes) {
  return machineRows(hosts, links).map((row) => {
    const link = linkOf(links, row.name)
    if (!link) return { key: row.name, label: null, options: [{ value: row.name, label: row.name }] }
    const last = lastRoutes[routeKey(link)]
    return {
      key: row.name,
      label: `${row.label} (all their projects)`,
      options: [
        { value: `auto ${row.name}`, label: last ? `${last} (auto)` : 'auto' },
        ...row.names.map((name) => ({ value: `only ${name}`, label: `${name} only` })),
      ],
    }
  })
}
