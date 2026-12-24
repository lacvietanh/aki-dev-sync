//! Asks OpenSSH whether two SSH names reach one computer and picks the name an operation travels by (docs/plan/done/ssh-one-machine.md §§ 3, 4.2).

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::ssh_links::{link_of, Link};
use crate::system::{create_command, validate_remote_host};

const AUTO_CAP: Duration = Duration::from_secs(5);
/// Matches the sync commands' own ConnectTimeout (sync.rs).
const PINNED_CAP: Duration = Duration::from_secs(10);
const PRIVATE_GRACE: Duration = Duration::from_millis(300);
const ROUTE_TTL: Duration = Duration::from_secs(20);
const PROFILE_BATCH: usize = 16;

const IDENTITY_CMD: &str = "sh -c 'uname -n; cat /proc/sys/kernel/random/boot_id 2>/dev/null || sysctl -n kern.bootsessionuuid'";

/// Which SSH setup is asked; [`SshEnv::user`] is the user's own files.
pub(crate) struct SshEnv {
    pub config: Option<PathBuf>,
    pub hosts: Vec<String>,
}

impl SshEnv {
    pub(crate) fn user() -> Self {
        SshEnv {
            config: None,
            hosts: crate::ssh::get_ssh_hosts().unwrap_or_default(),
        }
    }

    fn ssh(&self) -> Command {
        let mut c = create_command("ssh");
        if let Some(file) = &self.config {
            c.arg("-F").arg(file);
        }
        c
    }
}

/// One name as `ssh -G` resolves it, plus the host keys already accepted under it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Profile {
    user: String,
    hostname: String,
    port: u16,
    host_key_alias: String,
    /// User files first, then global ones.
    known_hosts: Vec<String>,
    jumps: bool,
    keys: HashSet<String>,
}

impl Profile {
    /// The name `ssh` files this host's key under in known_hosts.
    fn lookup_key(&self) -> String {
        if !self.host_key_alias.is_empty() {
            self.host_key_alias.clone()
        } else if self.port != 22 {
            format!("[{}]:{}", self.hostname, self.port)
        } else {
            self.hostname.clone()
        }
    }
}

/// `ssh -G` prints a file list unquoted, so a piece that does not start a path belongs to the one before it.
fn known_hosts_files(value: &str) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for piece in value.split(' ').filter(|p| !p.is_empty()) {
        match files.last_mut() {
            Some(last) if !piece.starts_with(['/', '~']) => {
                last.push(' ');
                last.push_str(piece);
            }
            _ => files.push(piece.to_string()),
        }
    }
    files.retain(|f| f != "none");
    files
}

fn parse_profile(dump: &str) -> Profile {
    let mut p = Profile::default();
    let mut global = Vec::new();
    for line in dump.lines() {
        let Some((key, value)) = line.split_once(' ') else {
            continue;
        };
        match key {
            "user" => p.user = value.to_string(),
            "hostname" => p.hostname = value.to_string(),
            "port" => p.port = value.parse().unwrap_or(22),
            "hostkeyalias" => p.host_key_alias = value.to_string(),
            "userknownhostsfile" => p.known_hosts = known_hosts_files(value),
            "globalknownhostsfile" => global = known_hosts_files(value),
            "proxyjump" | "proxycommand" => p.jumps |= value != "none",
            _ => {}
        }
    }
    p.known_hosts.extend(global);
    p
}

/// `keytype base64` of every plain line `ssh-keygen -F` found; authorities, revocations and wildcard entries prove nothing about one machine.
fn parse_known_keys(found: &str) -> HashSet<String> {
    found
        .lines()
        .filter(|l| !l.starts_with(['#', '@']))
        .filter_map(|l| {
            let mut fields = l.split_whitespace();
            let hosts = fields.next()?;
            if hosts.contains(['*', '?']) {
                return None;
            }
            Some(format!("{} {}", fields.next()?, fields.next()?))
        })
        .collect()
}

fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

fn lookup(env: &SshEnv, name: &str) -> Option<Profile> {
    validate_remote_host(name).ok()?;
    let dump = env
        .ssh()
        .args(["-G", name])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !dump.status.success() {
        return None;
    }
    let mut profile = parse_profile(&String::from_utf8_lossy(&dump.stdout));
    let key = profile.lookup_key();
    for file in profile.known_hosts.iter().map(|f| expand_home(f)) {
        if !Path::new(&file).exists() {
            continue;
        }
        let found = create_command("ssh-keygen")
            .args(["-F", &key, "-f"])
            .arg(&file)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        profile
            .keys
            .extend(parse_known_keys(&String::from_utf8_lossy(&found.stdout)));
    }
    Some(profile)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Reason {
    NoAnswer,
    WrongKey,
    NoCommonKey,
    AnotherUser,
}

impl Reason {
    fn text(self) -> &'static str {
        match self {
            Reason::NoAnswer => "no answer",
            Reason::WrongKey => "different host key",
            Reason::NoCommonKey => "no shared host key",
            Reason::AnotherUser => "another user",
        }
    }
}

/// § 3.1 step 1: offline, same login user and at least one host key in common. `git` is a code host, never a machine to sync with.
fn same_profile(stored: &Profile, other: &Profile) -> Result<(), Reason> {
    if stored.user != other.user || stored.user == "git" {
        Err(Reason::AnotherUser)
    } else if stored.keys.is_disjoint(&other.keys) {
        Err(Reason::NoCommonKey)
    } else {
        Ok(())
    }
}

fn history_names_with(
    name: &str,
    links: &[Link],
    profile: &dyn Fn(&str) -> Option<Profile>,
) -> Vec<String> {
    let mut names = vec![name.to_string()];
    let Some(link) = link_of(links, name) else {
        return names;
    };
    let Some(own) = profile(name) else {
        return names;
    };
    names.extend(
        link.names
            .iter()
            .filter(|n| *n != name)
            .filter(|n| profile(n).is_some_and(|p| same_profile(&own, &p).is_ok()))
            .cloned(),
    );
    names
}

/// `name` plus the names of its link that still share its profile, computed on every read (§ 4.2).
pub(crate) fn history_names(name: &str) -> Vec<String> {
    let links = crate::ssh_links::current().links;
    let env = SshEnv {
        config: None,
        hosts: Vec::new(),
    };
    history_names_with(name, &links, &|n| lookup(&env, n))
}

struct Finished {
    ok: bool,
    stdout: String,
    stderr: String,
}

/// `None` when the child was killed at `limit`, on `cancel`, or never started. Unlike `remote_shell::wait_within` it can be called off.
fn run_until(mut cmd: Command, limit: Duration, cancel: &AtomicBool) -> Option<Finished> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let (mut stdout, mut stderr) = (String::new(), String::new());
                if status.success() {
                    let _ = child.stdout.take()?.read_to_string(&mut stdout);
                } else {
                    let _ = child.stderr.take()?.read_to_string(&mut stderr);
                }
                return Some(Finished {
                    ok: status.success(),
                    stdout,
                    stderr,
                });
            }
            Ok(None) if start.elapsed() < limit && !cancel.load(Ordering::Relaxed) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// § 3.1 step 2: log in to `name`, demanding the key already accepted for `stored`.
fn probe_command(env: &SshEnv, stored: &Profile, name: &str, connect: Duration) -> Command {
    let files: Vec<String> = stored
        .known_hosts
        .iter()
        .map(|f| {
            if f.contains(' ') {
                format!("\"{}\"", f)
            } else {
                f.clone()
            }
        })
        .collect();
    let mut c = env.ssh();
    c.args(["-n", "-T"]);
    for option in [
        "BatchMode=yes".to_string(),
        format!("ConnectTimeout={}", connect.as_secs()),
        "StrictHostKeyChecking=yes".to_string(),
        format!("HostKeyAlias={}", stored.lookup_key()),
        format!("UserKnownHostsFile={}", files.join(" ")),
        "UpdateHostKeys=no".to_string(),
        "ControlPath=none".to_string(),
        "ClearAllForwardings=yes".to_string(),
        "PermitLocalCommand=no".to_string(),
        "NoHostAuthenticationForLocalhost=no".to_string(),
    ] {
        c.arg("-o").arg(option);
    }
    c.args([name, "exit 0"]);
    c
}

fn probe_outcome(run: Option<Finished>) -> Result<(), Reason> {
    match run {
        Some(r) if r.ok => Ok(()),
        Some(r)
            if r.stderr.contains("Host key verification failed")
                || r.stderr.contains("REMOTE HOST IDENTIFICATION HAS CHANGED") =>
        {
            Err(Reason::WrongKey)
        }
        _ => Err(Reason::NoAnswer),
    }
}

/// Tailscale's 100.64/10 and fd7a:115c:a1e0::/48 are left out on purpose: they may go round through the internet.
fn is_private_address(ip: IpAddr, own: &[IpAddr]) -> bool {
    let ip = ip.to_canonical();
    own.contains(&ip)
        || match ip {
            IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
            IpAddr::V6(v6) => {
                let head = v6.segments()[0];
                let tailscale = v6.segments().starts_with(&[0xfd7a, 0x115c, 0xa1e0]);
                v6.is_loopback()
                    || head & 0xffc0 == 0xfe80
                    || (head & 0xfe00 == 0xfc00 && !tailscale)
            }
        }
}

/// Blocks for as long as the resolver does (a dead `.local` name takes 5 s), so it runs inside a probe thread.
fn reaches_privately(p: &Profile) -> bool {
    if p.jumps {
        return false;
    }
    let Ok(addresses) = (p.hostname.as_str(), p.port).to_socket_addrs() else {
        return false;
    };
    let own: Vec<IpAddr> = if_addrs::get_if_addrs()
        .map(|list| list.iter().map(|i| i.ip()).collect())
        .unwrap_or_default();
    let mut addresses = addresses.peekable();
    addresses.peek().is_some() && addresses.all(|a| is_private_address(a.ip(), &own))
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Resolved {
        index: usize,
        private: bool,
    },
    Done {
        index: usize,
        outcome: Result<(), Reason>,
    },
}

#[derive(Debug, PartialEq)]
enum Step {
    Win(usize),
    Nobody,
    /// Keep listening until this time since the start.
    Wait(Duration),
}

#[derive(Clone, Copy, Default)]
struct Seen {
    private: Option<bool>,
    outcome: Option<Result<(), Reason>>,
}

fn tally(count: usize, arrivals: &[(Duration, Event)]) -> Vec<Seen> {
    let mut seen = vec![Seen::default(); count];
    for (_, event) in arrivals {
        match *event {
            Event::Resolved { index, private } => seen[index].private = Some(private),
            Event::Done { index, outcome } => seen[index].outcome = Some(outcome),
        }
    }
    seen
}

/// § 3.3 item 3: a private pass wins at once; any other pass waits briefly for unanswered names that may be private.
fn choose(count: usize, arrivals: &[(Duration, Event)], now: Duration) -> Step {
    let seen = tally(count, arrivals);
    let mut first_other = None;
    for (at, event) in arrivals {
        if let Event::Done {
            index,
            outcome: Ok(()),
        } = *event
        {
            if seen[index].private == Some(true) {
                return Step::Win(index);
            }
            first_other.get_or_insert((index, *at));
        }
    }
    match first_other {
        Some((index, at)) => {
            let until = (at + PRIVATE_GRACE).min(AUTO_CAP);
            let awaited = seen
                .iter()
                .any(|s| s.outcome.is_none() && s.private != Some(false));
            if awaited && now < until {
                Step::Wait(until)
            } else {
                Step::Win(index)
            }
        }
        None if now >= AUTO_CAP || seen.iter().all(|s| s.outcome.is_some()) => Step::Nobody,
        None => Step::Wait(AUTO_CAP),
    }
}

/// Probes every name at once; returns the winner and why each passed-over name lost.
fn race(
    env: &SshEnv,
    stored: &Profile,
    candidates: &[(String, Profile)],
) -> (Option<usize>, Vec<Option<Reason>>) {
    let cancel = Arc::new(AtomicBool::new(false));
    let (send, receive) = mpsc::channel();
    let start = Instant::now();
    for (index, (name, profile)) in candidates.iter().enumerate() {
        let command = probe_command(env, stored, name, AUTO_CAP);
        let (profile, send, cancel) = (profile.clone(), send.clone(), Arc::clone(&cancel));
        std::thread::spawn(move || {
            let private = reaches_privately(&profile);
            let _ = send.send(Event::Resolved { index, private });
            if !cancel.load(Ordering::Relaxed) {
                let outcome = probe_outcome(run_until(command, AUTO_CAP, &cancel));
                let _ = send.send(Event::Done { index, outcome });
            }
        });
    }
    drop(send);

    let mut arrivals = Vec::new();
    let mut now = Duration::ZERO;
    let winner = loop {
        match choose(candidates.len(), &arrivals, now) {
            Step::Win(index) => break Some(index),
            Step::Nobody => break None,
            Step::Wait(until) => {
                match receive.recv_timeout(until.saturating_sub(start.elapsed())) {
                    Ok(event) => {
                        now = start.elapsed();
                        arrivals.push((now, event));
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => now = until,
                    Err(mpsc::RecvTimeoutError::Disconnected) => now = AUTO_CAP,
                }
            }
        }
    };
    cancel.store(true, Ordering::Relaxed);

    let seen = tally(candidates.len(), &arrivals);
    let winner_private = winner.is_some_and(|i| seen[i].private == Some(true));
    let lost = seen
        .iter()
        .map(|s| match s.outcome {
            Some(outcome) => outcome.err(),
            None => (winner.is_none() || (!winner_private && s.private != Some(false)))
                .then_some(Reason::NoAnswer),
        })
        .collect();
    (winner, lost)
}

#[derive(Serialize, Clone, Debug)]
pub struct Skipped {
    pub name: String,
    pub reason: &'static str,
    /// The link itself may be wrong, unlike a stranger answering on a foreign network.
    pub no_shared_key: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Route {
    pub via: String,
    pub skipped: Vec<Skipped>,
    /// A probe passed; only such a route is reused by a later caller.
    #[serde(skip)]
    proved: bool,
}

impl Route {
    fn direct(name: &str) -> Self {
        Route {
            via: name.to_string(),
            skipped: Vec::new(),
            proved: false,
        }
    }
}

fn skipped(name: &str, reason: Reason) -> Skipped {
    Skipped {
        name: name.to_string(),
        reason: reason.text(),
        no_shared_key: reason == Reason::NoCommonKey,
    }
}

/// A pinned name travels or the operation stops with the sentence of § 5.5.
fn pinned_outcome(
    stored: &str,
    pinned: &str,
    outcome: Result<(), Reason>,
) -> Result<Route, String> {
    match outcome {
        Ok(()) => Ok(Route {
            proved: true,
            ..Route::direct(pinned)
        }),
        Err(Reason::NoAnswer) => Err(format!(
            "{pinned} did not answer. Set the host to auto to try {stored}."
        )),
        Err(Reason::WrongKey) => Err(format!(
            "{pinned} has a different host key here. Nothing was sent. Check which network you are on."
        )),
        Err(Reason::NoCommonKey) => Err(format!(
            "{pinned} and {stored} have no host key in common in known_hosts. Nothing was sent. Connect to {pinned} once with ssh, set the host to auto, or separate the names in SSH Config if they are two computers."
        )),
        Err(Reason::AnotherUser) => Err(format!(
            "{pinned} logs in as another user now. Nothing was sent. Set the host to auto, or separate the names in SSH Config."
        )),
    }
}

fn probe_pinned(env: &SshEnv, stored: &str, pinned: &str) -> Result<(), Reason> {
    let own = lookup(env, stored).ok_or(Reason::NoAnswer)?;
    let other = lookup(env, pinned).ok_or(Reason::NoAnswer)?;
    same_profile(&own, &other)?;
    let command = probe_command(env, &own, pinned, PINNED_CAP);
    probe_outcome(run_until(command, PINNED_CAP, &AtomicBool::new(false)))
}

/// § 3.3: the name one operation travels by when the project stores `host`.
pub(crate) fn resolve_with(env: &SshEnv, links: &[Link], host: &str) -> Result<Route, String> {
    let Some(link) = link_of(links, host) else {
        return Ok(Route::direct(host));
    };
    let configured: Vec<&String> = link
        .names
        .iter()
        .filter(|n| env.hosts.contains(n))
        .collect();
    if configured.len() < 2 || link.pin == host {
        return Ok(Route::direct(host));
    }
    if !link.pin.is_empty() {
        return pinned_outcome(host, &link.pin, probe_pinned(env, host, &link.pin));
    }

    let Some(own) = lookup(env, host) else {
        return Ok(Route::direct(host));
    };
    let mut candidates = vec![(host.to_string(), own.clone())];
    let mut passed_over = Vec::new();
    for name in configured.into_iter().filter(|n| *n != host) {
        match lookup(env, name) {
            Some(p) => match same_profile(&own, &p) {
                Ok(()) => candidates.push((name.clone(), p)),
                Err(reason) => passed_over.push(skipped(name, reason)),
            },
            None => passed_over.push(skipped(name, Reason::NoAnswer)),
        }
    }
    if candidates.len() < 2 {
        return Ok(Route {
            skipped: passed_over,
            ..Route::direct(host)
        });
    }

    let (winner, lost) = race(env, &own, &candidates);
    let via = winner.map_or(host, |i| candidates[i].0.as_str());
    passed_over.extend(
        candidates
            .iter()
            .zip(lost)
            .filter(|((name, _), _)| name != via)
            .filter_map(|((name, _), reason)| Some(skipped(name, reason?))),
    );
    Ok(Route {
        via: via.to_string(),
        skipped: passed_over,
        proved: winner.is_some(),
    })
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Every remembered route stops counting, including one still being probed.
pub(crate) fn clear_cache() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

struct Cached {
    finished: Instant,
    generation: u64,
    link: Link,
    result: Result<Route, String>,
}

fn cached_routes() -> &'static Mutex<HashMap<String, Cached>> {
    static ROUTES: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
    ROUTES.get_or_init(Default::default)
}

pub(crate) fn resolve_cached(env: &SshEnv, links: &[Link], host: &str) -> Result<Route, String> {
    let Some(link) = link_of(links, host) else {
        return Ok(Route::direct(host));
    };
    let arrived = Instant::now();
    // One probe per stored name; the "route:" prefix keeps it apart from the lock remote scripts hold on the same host.
    let lock = crate::remote_shell::host_lock(&format!("route:{}", host));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let generation = GENERATION.load(Ordering::SeqCst);
    if let Some(c) = cached_routes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(host)
    {
        // Whoever waited out a probe takes its answer, failed or not, so callers never add their probe times up.
        let waited = c.finished >= arrived;
        let fresh = c.result.as_ref().is_ok_and(|r| r.proved) && c.finished.elapsed() < ROUTE_TTL;
        if c.generation == generation && c.link == *link && (waited || fresh) {
            return c.result.clone();
        }
    }
    let result = resolve_with(env, links, host);
    cached_routes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(
            host.to_string(),
            Cached {
                finished: Instant::now(),
                generation,
                link: link.clone(),
                result: result.clone(),
            },
        );
    result
}

/// § 3.2 offline pass: every pair of configured names that shares a profile.
pub(crate) fn candidates_with(env: &SshEnv) -> Vec<(String, String)> {
    let mut profiles: Vec<(&String, Profile)> = Vec::new();
    // A thread and its pipes per name, and a macOS GUI app gets 256 open files: a failed spawn would silently lose pairs.
    for chunk in env.hosts.chunks(PROFILE_BATCH) {
        std::thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|name| scope.spawn(move || Some((name, lookup(env, name)?))))
                .collect();
            profiles.extend(handles.into_iter().filter_map(|h| h.join().ok().flatten()));
        });
    }
    let mut pairs = Vec::new();
    for (i, (a, pa)) in profiles.iter().enumerate() {
        for (b, pb) in &profiles[i + 1..] {
            if a != b && same_profile(pa, pb).is_ok() {
                pairs.push(((*a).clone(), (*b).clone()));
            }
        }
    }
    pairs
}

/// How a name answered `IDENTITY_CMD` under its own configuration.
#[derive(Debug, PartialEq)]
enum Answer {
    Silent,
    Unreadable,
    Id(String),
}

fn parse_identity(stdout: &str) -> Answer {
    let lines: Vec<&str> = stdout.lines().map(str::trim).collect();
    let is_uuid = |s: &str| {
        s.len() == 36
            && s.char_indices().all(|(i, c)| match i {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
    };
    match lines[..] {
        [node, boot] if is_uuid(boot) => Answer::Id(format!("{}\n{}", node, boot)),
        _ => Answer::Unreadable,
    }
}

fn identity(env: &SshEnv, name: &str) -> Answer {
    let mut c = env.ssh();
    c.args(["-n", "-T"]);
    // A shared connection could answer for the machine that held the address before.
    for option in [
        "BatchMode=yes",
        "ConnectTimeout=5",
        "ControlPath=none",
        "ClearAllForwardings=yes",
        "PermitLocalCommand=no",
    ] {
        c.args(["-o", option]);
    }
    c.args([name, IDENTITY_CMD]);
    match run_until(c, AUTO_CAP, &AtomicBool::new(false)) {
        Some(r) if r.ok => parse_identity(&r.stdout),
        _ => Answer::Silent,
    }
}

/// § 3.2: whether `picked` is the computer `stored` names.
pub(crate) fn compare_with(env: &SshEnv, stored: &str, picked: &str) -> &'static str {
    let (Some(own), Some(other)) = (lookup(env, stored), lookup(env, picked)) else {
        return "unrelated";
    };
    if same_profile(&own, &other).is_err() {
        return "unrelated";
    }
    let (proved, theirs, ours) = std::thread::scope(|scope| {
        let theirs = scope.spawn(|| identity(env, picked));
        let ours = scope.spawn(|| identity(env, stored));
        let command = probe_command(env, &own, picked, AUTO_CAP);
        let proved = probe_outcome(run_until(command, AUTO_CAP, &AtomicBool::new(false))).is_ok();
        (
            proved,
            theirs.join().unwrap_or(Answer::Silent),
            ours.join().unwrap_or(Answer::Silent),
        )
    });
    match (theirs, ours) {
        _ if !proved => "silent",
        (Answer::Silent, _) => "silent",
        (Answer::Id(a), Answer::Id(b)) if a == b => "same",
        (Answer::Id(_), Answer::Id(_)) => "different",
        _ => "unconfirmed",
    }
}

#[derive(Serialize)]
pub struct Comparison {
    pub verdict: &'static str,
}

/// Lives here, not in `ssh_links`, because a save also drops remembered routes and `ssh_links` never calls back into this module.
#[tauri::command]
pub fn save_ssh_links(links: Vec<Link>, apart: Vec<(String, String)>) -> Result<(), String> {
    crate::ssh_links::save(links, apart)?;
    clear_cache();
    Ok(())
}

#[tauri::command]
pub async fn ssh_candidates() -> Result<Vec<(String, String)>, String> {
    tauri::async_runtime::spawn_blocking(|| candidates_with(&SshEnv::user()))
        .await
        .map_err(|e| format!("ssh_candidates task join error: {}", e))
}

#[tauri::command]
pub async fn compare_ssh_names(stored: String, picked: String) -> Result<Comparison, String> {
    validate_remote_host(&stored)?;
    validate_remote_host(&picked)?;
    tauri::async_runtime::spawn_blocking(move || {
        let verdict = compare_with(&SshEnv::user(), &stored, &picked);
        if verdict == "different" {
            crate::logger::audit(
                "SSH",
                &format!(
                    "{} and {} share a host key but answer as two computers",
                    stored, picked
                ),
            );
        }
        Comparison { verdict }
    })
    .await
    .map_err(|e| format!("compare_ssh_names task join error: {}", e))
}

#[tauri::command]
pub async fn resolve_route(host: String) -> Result<Route, String> {
    validate_remote_host(&host)?;
    tauri::async_runtime::spawn_blocking(move || {
        resolve_cached(&SshEnv::user(), &crate::ssh_links::current().links, &host)
    })
    .await
    .map_err(|e| format!("resolve_route task join error: {}", e))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(user: &str, keys: &[&str]) -> Profile {
        Profile {
            user: user.to_string(),
            keys: keys.iter().map(|k| k.to_string()).collect(),
            ..Profile::default()
        }
    }

    #[test]
    fn the_lookup_key_follows_the_alias_then_the_port() {
        let key = |dump: &str| parse_profile(dump).lookup_key();
        assert_eq!(
            key("hostname h.example\nport 2222\nhostkeyalias nick"),
            "nick"
        );
        assert_eq!(key("hostname h.example\nport 2222"), "[h.example]:2222");
        assert_eq!(key("hostname h.example\nport 22"), "h.example");

        let p = parse_profile(
            "globalknownhostsfile /etc/a /etc/b\nuserknownhostsfile /home/u/my files/kh ~/kh2\n",
        );
        assert_eq!(
            p.known_hosts,
            ["/home/u/my files/kh", "~/kh2", "/etc/a", "/etc/b"]
        );
    }

    #[test]
    fn only_plain_known_hosts_lines_yield_keys() {
        let found = "# Host h found: line 1\n\
            |1|c2FsdA==|aGFzaA== ssh-ed25519 AAAAhashed\n\
            # Host h found: line 2 CA\n\
            @cert-authority h ssh-ed25519 AAAAauthority\n\
            # Host h found: line 3 REVOKED\n\
            @revoked h ssh-ed25519 AAAArevoked\n\
            # Host h found: line 4\n\
            *.example ssh-rsa AAAAwildcard\n\
            # Host h found: line 5\n\
            h,10.0.0.1 ssh-rsa AAAAplain a comment\n";
        let mut keys: Vec<String> = parse_known_keys(found).into_iter().collect();
        keys.sort();
        assert_eq!(keys, ["ssh-ed25519 AAAAhashed", "ssh-rsa AAAAplain"]);
    }

    #[test]
    fn step_one_needs_the_same_user_and_one_shared_key() {
        let s = profile("aki", &["k1", "k2"]);
        assert_eq!(same_profile(&s, &profile("aki", &["k2", "k3"])), Ok(()));
        assert_eq!(
            same_profile(&s, &profile("aki", &["k3"])),
            Err(Reason::NoCommonKey)
        );
        assert_eq!(
            same_profile(&s, &profile("root", &["k1"])),
            Err(Reason::AnotherUser)
        );
        let git = profile("git", &["k1"]);
        assert_eq!(same_profile(&git, &git), Err(Reason::AnotherUser));
        // What the UI reads: only a link whose names share no key is worth telling the user about.
        let told = |reason| serde_json::to_value(skipped("lan", reason)).unwrap();
        assert_eq!(
            told(Reason::NoCommonKey),
            serde_json::json!({"name": "lan", "reason": "no shared host key", "no_shared_key": true})
        );
        assert_eq!(
            told(Reason::WrongKey),
            serde_json::json!({"name": "lan", "reason": "different host key", "no_shared_key": false})
        );
    }

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }
    fn resolved(ms: u64, index: usize, private: bool) -> (Duration, Event) {
        (at(ms), Event::Resolved { index, private })
    }
    fn done(ms: u64, index: usize, outcome: Result<(), Reason>) -> (Duration, Event) {
        (at(ms), Event::Done { index, outcome })
    }

    /// Name 0 is public and stored, name 1 is private.
    #[test]
    fn the_winner_prefers_a_private_address_within_the_grace() {
        let both = [resolved(1, 0, false), resolved(1, 1, true)];
        let after = |more: &[(Duration, Event)], now: u64| {
            choose(2, &[both.as_slice(), more].concat(), at(now))
        };

        assert_eq!(after(&[done(50, 1, Ok(()))], 50), Step::Win(1));
        let public_first = [done(500, 0, Ok(()))];
        assert_eq!(after(&public_first, 500), Step::Wait(at(800)));
        assert_eq!(after(&public_first, 800), Step::Win(0));
        assert_eq!(
            after(&[done(500, 0, Ok(())), done(700, 1, Ok(()))], 700),
            Step::Win(1)
        );
        let wrong_private = [done(100, 1, Err(Reason::WrongKey)), done(500, 0, Ok(()))];
        assert_eq!(after(&wrong_private, 500), Step::Win(0));
        assert_eq!(
            after(
                &[
                    done(100, 0, Err(Reason::NoAnswer)),
                    done(100, 1, Err(Reason::NoAnswer))
                ],
                100
            ),
            Step::Nobody
        );
        assert_eq!(after(&[], 4999), Step::Wait(AUTO_CAP));
        assert_eq!(after(&[], 5000), Step::Nobody);
    }

    #[test]
    fn a_pinned_name_that_fails_stops_instead_of_taking_another_way() {
        let error = |reason| pinned_outcome("cloud", "lan", Err(reason)).unwrap_err();
        assert_eq!(
            error(Reason::NoAnswer),
            "lan did not answer. Set the host to auto to try cloud."
        );
        assert_eq!(
            error(Reason::WrongKey),
            "lan has a different host key here. Nothing was sent. Check which network you are on."
        );
        assert_eq!(
            error(Reason::NoCommonKey),
            "lan and cloud have no host key in common in known_hosts. Nothing was sent. Connect to lan once with ssh, set the host to auto, or separate the names in SSH Config if they are two computers."
        );
        assert_eq!(
            error(Reason::AnotherUser),
            "lan logs in as another user now. Nothing was sent. Set the host to auto, or separate the names in SSH Config."
        );
        assert_eq!(pinned_outcome("cloud", "lan", Ok(())).unwrap().via, "lan");
    }

    #[test]
    fn tailscale_ranges_are_not_private() {
        let private = |ip: &str| is_private_address(ip.parse().unwrap(), &[]);
        assert!(!private("100.101.102.103"));
        assert!(!private("fd7a:115c:a1e0::1"));
        assert!(private("fd00::1"));
    }

    #[test]
    fn a_name_whose_key_changed_lends_no_history() {
        let links = [Link {
            names: vec!["cloud".into(), "lan".into(), "moved".into()],
            pin: String::new(),
        }];
        let lookup =
            |name: &str| Some(profile("aki", &[if name == "moved" { "new" } else { "k" }]));
        assert_eq!(
            history_names_with("cloud", &links, &lookup),
            ["cloud", "lan"]
        );
        assert_eq!(history_names_with("moved", &links, &lookup), ["moved"]);
        let none = |_: &str| -> Option<Profile> { panic!("a name in no link asks nothing") };
        assert_eq!(history_names_with("solo", &links, &none), ["solo"]);
    }
}
