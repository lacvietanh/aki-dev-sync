# One computer, several SSH names

> updated 2026-12-24 · v1.40.0

Two SSH names that reach the same computer with the same login (a home-network name and an internet name, a VPN name and a public one) can be **linked**. Their projects then share sync history, deploy and usage, and each operation connects by whichever name answers. A link only adds an entry to one file, so separating the names loses nothing. A name in no link syncs, deploys and reads usage exactly as before: no probe, no extra command, no extra control. Only picking another name for a project and opening SSH Config compare names. Design record: `docs/plan/done/ssh-one-machine.md`.

## The contract

1. **The stored name is the identity.** A project keeps the SSH name it has; a link never rewrites it.
2. **The other names are only routes to that identity.** One is used only when the machine behind it proves, at that moment, that it holds the host key accepted for the stored name. The stored name itself is never blocked: with no other route proven, the operation takes it and `ssh` judges as usual.
3. **One operation, one route.** The route is chosen once at the start; previews, confirmations and the transfer all use it. A route that breaks midway is an error, never a silent switch.
4. **The user links, the app only offers.** Nothing is linked automatically.

## The link file

`~/.aki/devsync/ssh-links.json` (`devsync-dev` in a debug build), owned by `src-tauri/src/ssh_links.rs`:

````json
{
  "schema": 1,
  "links": [{ "names": ["akicloud", "linuxlan"], "use": "" }],
  "apart": [["staging", "staging-clone"]]
}
````

- `use` is the pinned name; empty picks the route automatically. `apart` holds the pairs answered "Keep separate", so they are not asked about again.
- A name is in at most one link. Linking a name that already has a link merges the two and keeps an existing pin.
- A missing file means no link. A damaged file is reported once, counts as no link and is never overwritten.
- `~/.ssh` is only read.

## Is it the same computer

For a stored name S and another name C, both steps must pass (`src-tauri/src/ssh_route.rs`).

1. **Compare the profiles, offline, about 10 ms per name.** `ssh -G` gives the login, address, port and `known_hosts` files; `ssh-keygen -F` gives the host keys accepted under that name. C passes with the same login and at least one key in common. `@cert-authority`, `@revoked` and wildcard lines do not count, and the login `git` never passes: a code host is not a machine to sync with.
2. **One login to C that must present S's key.** `ssh` runs with `StrictHostKeyChecking=yes`, `HostKeyAlias` and `UserKnownHostsFile` of S, and `ControlPath=none`, because a shared connection already open skips the key check. The options exist only in this probe; the sync commands are built as before.

Before the app offers to link, it also asks both names for `uname -n` and the boot id. Two different answers behind one key are cloned machines: nothing is asked, and `usage.log` gets one line. When C proved its key but the two answers cannot both be read, the question is still asked and says it is not confirmed: many home routers do not let a machine reach its own public address, so S is often silent at home.

## Choosing the route

| Case | Route |
|---|---|
| Fewer than two of the link's names are in `~/.ssh/config`, or S is pinned | S, no probe |
| Another name is pinned | that name after a probe of at most 10 s; if it fails, the operation stops |
| Automatic | every name passing step 1 is probed at once, at most 5 s: a name on a private address wins immediately, any other waits 300 ms for a private one; nobody answers: S |

- Private means that every address the name resolves to is `10/8`, `172.16/12`, `192.168/16`, `169.254/16`, `fe80::/10`, `fc00::/7` or this Mac, and the name uses no jump host. Tailscale addresses (`100.64/10`, `fd7a:115c:a1e0::/48`) are not private, since they can go round through the internet; they still win when nothing private answers.
- A proven route is reused for 20 seconds per stored name, and callers waiting for a probe share its result. Linking, separating, pinning and saving the SSH config drop it at once.
- JavaScript picks the route once per operation (`routeHost` in `src/composables/useSshLinks.js`) and passes Rust a copy of the project with that name. A place that forgets to ask uses the stored name: slower, never the wrong machine.
- Editors (`ssh-remote+<name>`) take the pinned name, else the stored one, never the automatic route: they remember a workspace by its name.

## What is shared, and what separating does

| Record | Written under | Read from | After separating |
|---|---|---|---|
| `state/<id>/<name>/baseline.json` | the name actually used | the newest among the link's names | each name reads its own file |
| `state/<id>/<name>/last_sync.json` | the stored name | the newest successful real sync among the link's names, else the stored name's own record | same |
| Hooks (`targets.<name>.hooks`) | the stored name | the project's own set; linking never changes or copies hooks | unchanged |
| `deploy.host` | unchanged | compared by computer when a push offers a deploy, and only while the two names still share a host key | compared by name |
| Usage readings and switches | the link's first name | any of the link's names | each name reads its own |

- "The link's names" are recomputed on every read as those that still pass step 1 (`history_names`). A name repointed to another machine stops lending its history at once and is lent none.
- After separating, one name's PUSH/PULL counts can be stale until its next sync, because the remembered local deletions were shared. Only the counts: rsync never reads the baseline.

## In the app

- **Picking a second name** for a project (table or Project Settings) compares the two; the select is disabled with the tooltip `Checking <name>…`, at most 5 s. On a match the dialog offers `Use as one`, `Keep separate` and `Cancel`, with the focus on Cancel. In Project Settings the answer is part of the draft: only Save stores it.
- **The host select of a linked computer** is a group: `<last route> (auto)`, then `<name> only` per name. The choice applies to all projects of that computer and touches no data.
- **Every other host list** (Project Settings, deploy, usage, statusline, AGY allowlist) shows one row per computer, `akicloud + linuxlan`. The `SSH Host Missing` question lists every name, since it replaces one name by another.
- **SSH Config, link icon `Same computer…`**: pairs that share a host key and were never asked about, existing links (`Separate`) and pairs kept separate. The icon is absent when there is nothing to list.
- **Renaming one linked name in SSH Config** is followed when the new name still passes step 1 with another name of the link. In every other case (no shared key, several names changed at once, a removal) the names that are gone leave their link.
- **The project log** of a linked computer has one line per sync, `>>> ROUTE: akicloud (linuxlan: no answer)`, and every confirmation about files on the remote names the route that will be used. Linking, separating and pinning each write an audit line to `usage.log`.

## When it fails

| Pinned name | Message |
|---|---|
| silent | `linuxlan did not answer. Set the host to auto to try akicloud.` |
| another machine at that address | `linuxlan has a different host key here. Nothing was sent. Check which network you are on.` |
| no key accepted under it yet | `linuxlan and akicloud have no host key in common in known_hosts. Nothing was sent. Connect to linuxlan once with ssh, set the host to auto, or separate the names in SSH Config if they are two computers.` |
| now another login | `linuxlan logs in as another user now. Nothing was sent. Set the host to auto, or separate the names in SSH Config.` |

In automatic mode a name that fails is skipped and named in the `ROUTE` line with its reason (`no answer`, `different host key`, `no shared host key`, `another user`); when none answers, the error is `ssh`'s own. Only `no shared host key` puts the link itself in doubt, so it is also shown as a warning, once per pair until the app quits: `linuxlan and akicloud no longer share a host key. Separate them in SSH Config if they are two computers.`

## Accepted limits

- A name repointed to another machine keeps its place in the group and in the lists until the names are separated; the warning above is what tells the user. Until then the other names' projects never travel to it, but whatever is stored under that name goes to the new machine, as it does without a link: a project that stores it, and the statusline, allowlist and usage of the row it leads. `First PUSH` asks only when that project has no successful sync recorded under that name.
- A cloned machine that keeps the original host key and appears at the second address after linking is taken for the original. Separating the names ends it.
- A network change within 20 seconds of choosing a route makes that operation fail; `ssh` still checks the key of the name it uses, so a stranger's machine is refused.

Reasons and reopen conditions: `docs/plan/done/ssh-one-machine.md` § 6 and § 11.
