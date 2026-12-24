<template>
  <BaseModal :show="showIntroModal" @close="closeIntroModal">
    <template #title>
      <i class="fa-solid fa-book-open mr-1 icon-guide"></i> User Guide - Aki Dev Sync
    </template>

    <div class="modal-body scrollable intro-content u-select-text">
      <div class="intro-header mb-3">
        <h3>🚀 Aki Dev Sync</h3>
        <p>
          Command center for syncing code between a <strong>Local</strong> and a <strong>Remote</strong> machine over SSH/rsync - no UI freeze, no junk commits polluting your Git history.
        </p>
      </div>

      <!-- Mental Model: Local <-> Remote -->
      <div class="model-flow mb-3">
        <div class="model-node local">
          <div class="model-role">LOCAL</div>
          <div class="model-title">Source of Truth</div>
          <div class="model-meta">Git · Antigravity</div>
        </div>
        <div class="model-arrows">
          <span class="arrow-push"><i class="fa-solid fa-arrow-right"></i> PUSH</span>
          <span class="arrow-pull">PULL <i class="fa-solid fa-arrow-left"></i></span>
        </div>
        <div class="model-node remote">
          <div class="model-role">REMOTE</div>
          <div class="model-title">AI Workspace</div>
          <div class="model-meta">Claude Code · Heavy jobs</div>
        </div>
      </div>

      <!-- Use Cases -->
      <div class="alert-box info mb-3">
        <h4 class="alert-title"><i class="fa-solid fa-earth-americas"></i> Who is this for?</h4>
        <ul class="custom-list">
          <li><strong>Weak machine ↔ powerful server:</strong> Keep the laptop light, push heavy builds / AI work to the server.</li>
          <li><strong>Source protection:</strong> Keep the core code on your own Remote, separate from the work machine.</li>
          <li><strong>Multi-device sync:</strong> Sync fast across PC, laptop and server without draft commits on GitHub.</li>
          <li><strong>AI Workspace:</strong> Push the whole project (including <code>.git/</code>) so the AI has full context.</li>
        </ul>
      </div>

      <!-- SYNC features -->
      <div class="subgroup-label intro-gap-tight">⚡ SYNC</div>
      <div class="features-grid mb-3">
        <div class="feature-card">
          <div class="feature-icon icon-push"><i class="fa-solid fa-arrow-up"></i></div>
          <div class="feature-text">
            <strong>PUSH</strong>
            <span>Push Local → Remote with everything not listed in <code>push_excludes</code>, plus a per-project "Mirror / Delete" setting. A folder listed only in <code>pull_excludes</code> is <strong>push-only</strong> - sent up, never pulled back, never counted as a change (<code>.git/</code> by default: the AI gets full history, and the PUSH badge stays dark through git's own housekeeping). While a sync is running that project's button becomes <strong>STOP</strong> - it kills rsync and its ssh, and quitting the app kills them too.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-select"><i class="fa-solid fa-bolt"></i></div>
          <div class="feature-text">
            <strong>SELECT (Push Special)</strong>
            <span>Opens the native macOS file picker (multi-select). If a file already exists on Remote, shows a Local / Remote mtime comparison before you confirm the overwrite.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-pull"><i class="fa-solid fa-arrow-down"></i></div>
          <div class="feature-text">
            <strong>PULL</strong>
            <span>Pull back what was written on Remote so you can review and commit it on Local.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-dryrun"><i class="fa-solid fa-shield-halved"></i></div>
          <div class="feature-text">
            <strong>DRY RUN</strong>
            <span>Preview exactly which files would change - nothing is written until you turn this off.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-syncstatus"><i class="fa-solid fa-circle-dot"></i></div>
          <div class="feature-text">
            <strong>Sync Status</strong>
            <span>Checked automatically - the PUSH/PULL buttons light up when the two sides drift apart. They sit right after TASKS and GIT, ahead of the terminal, OPEN, refresh, LOG and config buttons, so they stay in view when the right part of the window is covered.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-syncstatus"><i class="fa-solid fa-triangle-exclamation"></i></div>
          <div class="feature-text">
            <strong>Conflict Detection</strong>
            <span>Both badges lit does not mean conflict on its own - a real conflict (the same file edited on both sides since the last common sync with this host) shows as a <code>⚠ n</code> badge on PUSH, kept out of the push/pull counts. Click any lit badge - PUSH count, PULL count, or the conflict badge - for the same read-only PUSH | PULL popover and an <strong>Explain</strong> button that opens <code>agy</code> in a terminal tab to brief you - it describes, never recommends, and nothing here acts on either side. Explain shows its reason and stays disabled when <code>agy</code> is not installed.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-hooks"><i class="fa-solid fa-code"></i></div>
          <div class="feature-text">
            <strong>Pre / Post Hooks</strong>
            <span>Scripts run before/after each sync (build, restart a service, notify...), on Local or Remote as you choose. Sync-only - shipping to production is the separate DEPLOY action, never a hook side effect.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-hooks"><i class="fa-solid fa-rocket"></i></div>
          <div class="feature-text">
            <strong>Deploy</strong>
            <span>A third button beside DEV/BUILD, auto-detected from <code>package.json</code>'s own <code>scripts.deploy</code>. Runs local or on its own named SSH host (never the sync host implicitly) in its own in-app terminal tab; always shows one confirm dialog with the exact command and target first (the button, or an optional after-push offer that never fires on a dry run). Tiny <code>D</code>/<code>H</code> badges on PUSH show at a glance whether a push here offers a deploy and whether it has sync hooks configured.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-delete"><i class="fa-solid fa-clone"></i></div>
          <div class="feature-text">
            <strong>Mirror / Delete</strong>
            <span>Turn on <code>--delete</code> for an exact mirror. Push never deletes by default; once enabled, pushing over newer Remote changes asks for confirmation first. The first real sync with a computer a project has never used always asks first, naming the exact destination. Whichever direction is armed shows a small red trash glyph on a faint chip in the bottom corner of its button (bottom-left for PUSH, bottom-right for PULL) - hidden while that button reads STOP, so a running sync never looks like the deletion is what's happening.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-presets"><i class="fa-solid fa-layer-group"></i></div>
          <div class="feature-text">
            <strong>Exclude Presets</strong>
            <span>Separate rsync excludes for Push and Pull, with 1-click presets: Nuxt 4, Tauri v2, Aki Default.</span>
          </div>
        </div>
      </div>

      <!-- TOOLS & MONITOR features -->
      <div class="subgroup-label intro-gap-tight">🛠 TOOLS & MONITOR</div>
      <div class="features-grid">
        <div class="feature-card">
          <div class="feature-icon icon-tasks"><i class="fa-solid fa-list-check"></i></div>
          <div class="feature-text">
            <strong>Project Tasks & Notes</strong>
            <span>Task management: Pin 📌, Wish 🕒 and Done (which auto-unpins). A long detail shows its first three lines until you click it. Includes a Project Notes card that grows with its content, up to 40% of the window height, and trims stray whitespace. Shares its task engine and list UI with Global Note below. Tasks and notes live in the project itself (<code>.akidevsync/notes.json</code>), travel with Push/Pull, and show edits made outside the app (a <code>git pull</code>, an agent) within 2 seconds, even in an open dialog.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-tasks"><i class="fa-solid fa-arrow-down-a-z"></i></div>
          <div class="feature-text">
            <strong>Project Sort & Filter</strong>
            <span>Click the <strong>PROJECTS</strong> header or press <code>⌘F</code> to filter by name, id, path or host and sort by Manual, Name, ID, User or Activity - view only, your drag order is never rewritten.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-openpopup"><i class="fa-solid fa-grip"></i></div>
          <div class="feature-text">
            <strong>Open Popup & Stack Launcher</strong>
            <span>Quick-open Local and Remote IDEs - hover to open on the Mac, or <strong>tap</strong> on a paired phone (tap again, Esc, or a tap outside closes it; the popup's position is per-screen, so it no longer jumps to the Mac's coordinates on a phone). Only <strong>Upload (select files)</strong> is gated by the SYNC switch - SSH Terminal, VSCode/Antigravity Remote and COPY stay usable with sync off. <strong>DEV</strong> (green) and <strong>BUILD</strong> (amber) follow the detected stack, tooltip shows the exact command, and pressing one opens/focuses that project's own tab in the <strong>in-app terminal</strong> instead of an external window - a running dev server or an already-visible build is never re-triggered by another click, an exited one is respawned and re-run automatically; a project with no detected command still shows both, dimmed, pointing at Project Settings. Lockfile scan picks the right package manager. Every Terminal window still opened externally (local, SSH, the AkiDevRule installer) snaps to 124 columns in the top-right of the main display.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-globalnote"><i class="fa-solid fa-note-sticky"></i></div>
          <div class="feature-text">
            <strong>Global Note</strong>
            <span>A global notepad on the titlebar - the icon turns amber when it has content, now paired with a full task list (pin/wish/done, same as per-project tasks). Not tied to any project, auto-saved after 500ms to <code>~/.aki/devsync/globalnote.json</code> as <code>{content, tasks}</code> - an older content-only file still loads. Header badges show pinned/open counts.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-usage"><i class="fa-solid fa-chart-bar"></i></div>
          <div class="feature-text">
            <strong>Agent Usage</strong>
            <span>Real quota: <strong>Claude Code</strong> reads Anthropic's <code>rate_limits</code> - on this Mac or on any SSH host - showing plan tier, email and org name. Several Claude Code logins on one machine each keep their own reading; hover, click, or press Enter on the email to switch. One bar per quota bucket the account actually has: 5-Hour and 7-Day today, plus any per-model weekly (Opus, Sonnet, …) automatically, with no update needed when Anthropic adds one; Antigravity renders compact bars for its two pools: Gemini (Gemini and Orchestrator models) and Claude/GPT. <strong>Antigravity</strong> covers all 3 surfaces: <code>AG</code> (Desktop App), <code>IDE</code> (VS Code extension) and <code>CLI</code> (terminal, read through agy's own <code>/usage</code> at most once a minute), with a lightweight 1-pass Smart Deduplicate. Every Antigravity account shows its plan badge (e.g. Pro); an account seen only through the agy CLI gets it once the agy statusline is applied, from the next agy turn. Every account with an agy session in the last 6 hours shows its own quota, not only the account <code>agy /usage</code> signs in as. Both agents can be watched <strong>locally or on any number of SSH hosts at once</strong>: every slot has its own host picker, so one slot watches Claude Code on host A while another watches host B under a different account. Menu ☰ → <code>Usage slots:</code> picks <strong>2, 4, 6 or 8</strong> slots, filling two per row. Two slots pointed at the same source is <em>allowed</em> - they share one instance and one poll instead of doubling it. Each monitor has its own power icon; switch one off to stop polling (the card shows Monitoring off while keeping its saved reading), switch it back on and it resumes. Reset countdowns tick in real time. When Claude Code's 7-day quota hits 100%, its 5-hour number is dimmed and dropped from the colour ladder - a spent pool makes its 5h figure meaningless, so your eye goes to the number that still counts. A bar at 100% stays red. Each Antigravity pool has its own faint tint (Gemini light blue, Claude/GPT orange); in a pool with a window at 100%, its other windows dim, so you see at a glance which pools are still usable. A window whose reset time has passed reads 0% until the next reading arrives. A thin marker on each bar with a known reset shows how far its 5-hour or 7-day window has elapsed: fill ahead of the marker means you are burning quota faster than the window passes.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-hooks"><i class="fa-solid fa-terminal"></i></div>
          <div class="feature-text">
            <strong>Statusline Customizer</strong>
            <span>Build one statusline for Claude Code and agy, then apply it to this Mac and any SSH host. Tags: CC = Claude Code, AG = agy; hollow = missing or older version. Claude Code updates itself at launch; for agy, press Apply.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-cloud"><i class="fa-solid fa-cloud"></i></div>
          <div class="feature-text">
            <strong>Sync Check & remote monitors - independent switches</strong>
            <span>The power icon in the SYNC column toggles PUSH/PULL/SELECT, the Open popup's <strong>Upload (select files)</strong> item, and sync diff checks (background + manual) - the popup's REMOTE column itself stays available, since SSH Terminal and the remote IDE entries only reach the server, they do not sync files. In Agent Usage's REMOTE tab, the <code>AG</code> and <code>CC</code> tabs each have their own power icon, toggling the Antigravity and Claude Code monitors independently. Switching one off never switches off another. Every monitor is on by default; each active remote monitor costs one SSH round-trip per refresh cycle, and its power icon stops it completely. If a host stops answering, that monitor gives up rather than probing a dead machine forever: its power icon turns <strong>amber</strong>, the tooltip names the host, and clicking it retries. A project whose own power icon (under its icon) is off skips its own background sync/git polling; its manual Refresh, PUSH/PULL and git actions keep working.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-ssh"><i class="fa-solid fa-key"></i></div>
          <div class="feature-text">
            <strong>SSH Config</strong>
            <span>Manage <code>~/.ssh/config</code> with undo/redo - no terminal needed. Two names for one computer (home network and internet)? Pick the second name for a project, or press the link icon in SSH Config, and <strong>Use as one</strong>: projects share sync history, deploy and usage, and the app connects by whichever name answers. The host picked here is the <strong>default</strong> for any Agent Usage slot that has not chosen its own; to change a slot's host, use the picker in that slot's header.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-background"><i class="fa-solid fa-rotate"></i></div>
          <div class="feature-text">
            <strong>Background Refresh</strong>
            <span>Checks Git status, sync diff and agent usage on a configurable cycle. A countdown ring shows live progress right on the GIT and ACTIONS column headers.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-refresh"><i class="fa-solid fa-arrows-rotate"></i></div>
          <div class="feature-text">
            <strong>Refresh - 1 unit of work</strong>
            <span>The per-project Refresh button and background cycles run the refresh step (git status + sync diff + stack detection, in parallel) - the one unit of work. The titlebar Refresh does that too, but first re-reads <code>projects.json</code>, SSH hosts and every project's notes from disk - no app restart, open terminals untouched. Spinner state lives on each check itself, so a background cycle spins the icon at the right moment too.</span>
          </div>
        </div>

        <div class="feature-card">
          <div class="feature-icon icon-git"><i class="fa-brands fa-git-alt"></i></div>
          <div class="feature-text">
            <strong>Git & Changelog Visual Preview</strong>
            <span>The Git modal renders log/status in ANSI terminal colours, handles Vietnamese accents (quotepath=false), and supports stage & commit, fetch, push, plus a Visual Changelog Preview of the project.</span>
          </div>
        </div>
        <div class="feature-card">
          <div class="feature-icon icon-update"><i class="fa-solid fa-cloud-arrow-down"></i></div>
          <div class="feature-text">
            <strong>App Update Check</strong>
            <span>Checks for updates silently on launch, or manually from the App-icon menu, showing a version badge and a toast when a new release is out.</span>
          </div>
        </div>
      </div>

      <!-- Engineering Highlights -->
      <div class="alert-box tech mt-3">
        <h4 class="alert-title"><i class="fa-solid fa-flask"></i> Engineering Highlights</h4>
        <ul class="custom-list">
          <li><strong>Git terminal colours & Unicode:</strong> Git output renders in real terminal colours, and Vietnamese filenames show accents correctly instead of octal escapes.</li>
          <li><strong>Stack Detector & Lockfile Analyzer:</strong> Detects Tauri vs Node and picks the right package manager automatically - no manual config.</li>
          <li><strong>Real quota, never simulated:</strong> Quota numbers come straight from Anthropic's server via Claude Code's status line hook, including a patched-in reset time when the CLI itself would hide it at 100%.</li>
          <li><strong>Antigravity quota via native RPC:</strong> Skips Google's slow/empty cloud API - reads the IDE's local process directly, ~40ms.</li>
          <li><strong>App-icon menu & window presets:</strong> The ☰ titlebar menu holds View Changelog (moved out of the clickable titlebar version, which is now plain text), update checks, SSH Config, Enable SSH Terminal Color, a <strong>Glass Effect</strong> toggle (frosted-glass blur on translucent chrome, off by default - costs GPU when on), Statusline Customizer, Claude Code Cleanup, Remote Control, a <code>Usage slots:</code> picker (2/4/6/8), and window presets (<code>F1</code> Narrow+Stick Top-Left on the current monitor, <code>F2</code> toggle Ultra 1400px/Narrow, <code>F3</code> Center Primary, <code>F12</code> toggle Pin). These four F-keys always reach the app, even while the in-app terminal is focused and running a full-screen program such as <code>claude</code>. The window reopens exactly where and as large as you left it.</li>
          <li><strong>Remote Control:</strong> Control the app from a phone browser - on the same LAN, over Tailscale, or through a public HTTPS origin you run (Tailscale is one option, not a requirement) - pair once per address with a 6-digit code, then it reconnects silently. Confirmation dialogs (delete, remove project) mirror to both screens and are still verified on the Mac.</li>
          <li><strong>In-app terminal & groups:</strong> A real shell (genuine PTY) runs inside the app, scoped into one tab group per project plus a global group. A paired phone gets the same real terminal (full TUI support - <code>vim</code>, <code>htop</code>, Claude Code's own UI) plus a key row for Esc/Tab/Ctrl/Shift/arrows, since a phone has no physical keyboard - and a "Fit to my screen" button that sizes the shared terminal to the phone with one tap (the Mac can always reclaim it with one tap of its own). Above 900px window width the terminal + log dock moves to a right-hand column instead of the bottom; the column has no width splitter (it follows the window), while the log stack inside it stays draggable. An external <code>Terminal.app</code> session launched from this app is now tagged with the project that launched it, so the external-sessions list shows "launched from X" instead of only guessing by folder. A 3-dot menu in the terminal header lets you hide/show individual chrome pieces (compose input, key row, tab strip, and more) per device. Tabs come back after a quit and relaunch with their group, title, pin and last directory, as fresh shells.</li>
          <li><strong>Tasks &amp; notes live in the repo, not in the app:</strong> A project's tasks and notes live in <code>&lt;project&gt;/.akidevsync/notes.json</code>, travel with the repo, and now sync along with it - a mirroring PUSH/PULL still cannot erase them.</li>
          <li><strong>Project facts live in the repo too:</strong> Name, production URL, excludes and DEV/BUILD commands are project facts, not per-machine settings, so they also live in <code>&lt;project&gt;/.akidevsync/project.json</code> and travel the same way. Everything that genuinely differs per machine - host, local path, remote path, hooks, delete-on-sync - stays in <code>projects.json</code>; the Project Config dialog labels every field with where it is saved.</li>
          <li><strong>Vietnamese typing in the terminal:</strong> OpenKey/EVKey retype a corrected syllable as one event carrying the whole string; the terminal now reads typed text from the input surface itself instead of the key event, so nothing gets truncated.</li>
        </ul>
      </div>

      <!-- Origin Story - moved to bottom, preserved -->
      <div class="alert-box origin mt-3">
        <h4 class="alert-title"><i class="fa-solid fa-bullseye"></i> Origin Story</h4>
        <p class="intro-gap-tight">Built to serve the author's own (Lạc Việt Anh) need to streamline a daily coding workflow:</p>
        <ul class="custom-list">
          <li><strong>Local - Source of Truth:</strong> code kept safe with its Git history, edited in a personal <em>Antigravity Pro</em>.</li>
          <li><strong>Remote - AI Workspace:</strong> code pushed up for <em>Claude Code / MAX</em> (a separate account) to generate at scale from the Terminal.</li>
          <li><strong>Reverse Engineering Quota:</strong> Antigravity's quota measured by reverse-engineering the IDE - scan native processes, find the Connect RPC port with <code>lsof</code>, query the local proxy directly.</li>
        </ul>
      </div>
    </div>

    <div class="modal-footer modal-footer-right">
      <button class="btn-tech btn-tech-primary" @click="closeIntroModal">
        <i class="fa-solid fa-check"></i> GOT IT
      </button>
    </div>
  </BaseModal>
</template>

<script setup>
import BaseModal from './BaseModal.vue';
import { useIntro } from '../../composables/useIntro';

const { showIntroModal, closeIntroModal } = useIntro();
</script>

<style scoped>
.intro-content {
  font-size: 14px;
  line-height: 1.5;
  color: var(--gray-300);
}
.intro-header h3 {
  margin: 0 0 8px 0;
  color: var(--text-light);
  font-size: 18px;
}
.intro-header p {
  margin: 0;
  color: var(--text-muted);
}
.alert-box {
  padding: 14px;
  border-radius: 6px;
  background: rgba(5, 7, 12, 0.4);
  border: 1px solid var(--border-color);
}
.alert-box.info {
  background: rgba(59, 130, 246, 0.05);
  border-color: rgba(59, 130, 246, 0.2);
}
.alert-box.origin {
  background: rgba(110, 231, 183, 0.04);
  border-color: rgba(110, 231, 183, 0.15);
}
.alert-box.tech {
  background: rgba(167, 139, 250, 0.05);
  border-color: rgba(167, 139, 250, 0.2);
}
.alert-box.tech .alert-title {
  color: var(--violet-400);
}
.alert-title {
  margin: 0 0 10px 0;
  font-size: 14px;
  font-weight: 600;
  display: flex;
  align-items: center;
  gap: 8px;
}
.alert-box.info .alert-title {
  color: var(--blue-400);
}
.alert-box.origin .alert-title {
  color: var(--emerald-300);
  opacity: 0.8;
}
.model-flow {
  display: flex;
  align-items: stretch;
  gap: 8px;
}
.model-node {
  flex: 1;
  padding: 10px 12px;
  border-radius: 6px;
  background: var(--scrim);
  border: 1px solid var(--border-color);
}
.model-node.local {
  border-color: var(--color-local-edge);
  background: color-mix(in srgb, var(--color-local) 4%, transparent);
}
.model-node.remote {
  border-color: var(--color-remote-edge);
  background: color-mix(in srgb, var(--color-remote) 4%, transparent);
}
.model-role {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.08em;
  color: rgba(255, 255, 255, 0.45);
}
.model-node.local .model-role { color: var(--color-local); }
.model-node.remote .model-role { color: var(--color-remote); }
.model-title {
  font-size: 13px;
  font-weight: 700;
  color: var(--gray-200);
  margin: 2px 0;
}
.model-meta {
  font-size: 10px;
  color: var(--text-muted);
}
.model-arrows {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 6px;
  flex-shrink: 0;
}
.arrow-push, .arrow-pull {
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.05em;
  white-space: nowrap;
}
.arrow-push { color: var(--color-local); }
.arrow-pull { color: var(--color-remote); }
.subgroup-label {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.1em;
  color: var(--text-faint);
  text-transform: uppercase;
}
.custom-list {
  margin: 0;
  padding-left: 20px;
}
.custom-list li {
  margin-bottom: 6px;
}
.custom-list li:last-child {
  margin-bottom: 0;
}
.features-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
.feature-card {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  background: var(--scrim);
  padding: 10px 12px;
  border-radius: 6px;
  border: 1px solid var(--border-color);
}
.feature-icon {
  font-size: 16px;
  color: var(--violet-400);
  margin-top: 2px;
  flex-shrink: 0;
  width: 16px;
  text-align: center;
}
.feature-text strong {
  display: block;
  color: var(--gray-200);
  font-size: 12px;
  font-weight: 700;
  margin-bottom: 3px;
}
.feature-text span {
  font-size: 11px;
  color: var(--text-muted);
}
.intro-gap-tight { margin-bottom: 4px; }

/* Icon colors - using design system colors */
.icon-guide { color: var(--emerald-300); }
.icon-push { color: var(--violet-400); }
.icon-select { color: var(--amber-500); }
.icon-pull { color: var(--blue-500); }
.icon-dryrun { color: var(--green-500); }
.icon-syncstatus { color: var(--violet-400); }
.icon-hooks { color: #f97316; }
.icon-delete { color: var(--accent-red); }
.icon-presets { color: #14b8a6; }
.icon-tasks { color: var(--accent-cyan); }
.icon-openpopup { color: #06b6d4; }
.icon-globalnote { color: var(--amber-500); }
.icon-usage { color: var(--indigo-400); }
.icon-cloud { color: var(--amber-500); }
.icon-ssh { color: var(--slate-400); }
.icon-background { color: #ec4899; }
.icon-refresh { color: var(--amber-400); }
.icon-git { color: var(--red-400); }
.icon-update { color: var(--accent-green); }

.modal-footer-right {
  justify-content: flex-end;
}

/* Long inline <code> spans (file paths, shell snippets) are the only unbreakable runs in this guide - let them break instead of widening the modal. */
.intro-content code {
  overflow-wrap: anywhere;
}

/* Narrow mode (SSoT 700px, main.css). Two feature columns leave ~135px of text each at 420px, which turns every card into a ragged column of 2-3 words. One column instead. */
@media (max-width: 700px) {
  .features-grid {
    grid-template-columns: 1fr;
  }

  .model-flow {
    flex-wrap: wrap;
  }

  .model-arrows {
    flex-direction: row;
    justify-content: center;
    gap: 12px;
    width: 100%;
    order: 3;
  }

  .alert-box {
    padding: 10px;
  }
}
</style>
