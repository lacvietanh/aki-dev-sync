/**
 * Ordering for the reads and writes of one file per key: requests run one at a time in the order they were asked for, and a generation token tells a request whether a newer one superseded it (docs/feat/project-task-list.md § Data and persistence).
 */
export function createKeyedIo() {
  const chains = Object.create(null)
  const generations = Object.create(null)

  /** Runs `run` after every request already queued for `key`; a failure does not block the next one. */
  function queue(key, run) {
    const next = (chains[key] || Promise.resolve()).then(run, run)
    chains[key] = next.catch(() => {})
    return next
  }

  /** Supersedes every request for `key` still in flight and returns the new token. */
  function bump(key) {
    generations[key] = (generations[key] || 0) + 1
    return generations[key]
  }

  /** Is `token` still the newest request for `key`, i.e. may its result land? */
  function isCurrent(key, token) {
    return (generations[key] || 0) === token
  }

  return { queue, bump, isCurrent }
}
