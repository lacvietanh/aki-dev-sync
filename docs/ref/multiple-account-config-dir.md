# Reference: CLI Multi-Account Configuration Directory Switching (`CLAUDE_CONFIG_DIR` & `GEMINI_DIR`)

**Date:** 2026-07-30  
**Topic:** Custom Configuration Directory Aliases for Claude Code (`claude`) and Google Antigravity (`agy`)  
**Location:** `docs/ref/multiple-account-config-dir.md`  

---

## 1. Overview

When managing multiple accounts or isolated profiles for AI coding CLIs (Claude Code and Antigravity / Gemini CLI), each CLI supports environment variables to override the default configuration directory path. This enables distinct credentials, history, and settings per account or environment without file swapping.

---

## 2. CLI Environment Variables Comparison

| CLI Agent | Default Config Path | Environment Variable | Example Usage |
| :--- | :--- | :--- | :--- |
| **Claude Code** (`claude`) | `~/.claude` | `CLAUDE_CONFIG_DIR` | `CLAUDE_CONFIG_DIR=~/.claude-2 claude` |
| **Google Antigravity** (`agy`) | `~/.gemini` | `GEMINI_DIR` | `GEMINI_DIR=~/.gemini-2 agy` |

---

## 3. Shell Aliases Configuration (`~/.zshrc`)

Add the following aliases to your shell configuration (`~/.zshrc` or `~/.bashrc`) to quickly launch CLI instances for specific account profiles:

```zsh
# Claude Code Multi-Account Profiles
alias cc1="CLAUDE_CONFIG_DIR=~/.claude claude"
alias cc2="CLAUDE_CONFIG_DIR=~/.claude-2 claude"

# Antigravity (AGY) Multi-Account Profiles
alias ag1="GEMINI_DIR=~/.gemini agy"
alias ag2="GEMINI_DIR=~/.gemini-2 agy"
```

---

## 4. Key Isolation Characteristics

1. **Config & Token Isolation**: Overriding the config directory creates an independent storage tree containing authentication tokens, history logs, plugins, and custom settings.
2. **Concurrent Sessions**: Terminal windows using different config directories can run side-by-side without credential collisions or token refresh overwrites.
3. **The login is keyed by the variable's string, not the directory.** Claude Code stores credentials in the macOS Keychain as `Claude Code-credentials` when `CLAUDE_CONFIG_DIR` is unset and `Claude Code-credentials-<sha256(value)[:8]>` when set, so `claude` and `CLAUDE_CONFIG_DIR=~/.claude claude` are two separate logins sharing one directory. Checked 2026-10-20 on this Mac: sha256 of `/Users/aki/.claude` starts `05a20467`, matching a Keychain item, and `claude auth status` returned a different email with and without the variable. Shared files in that directory (`.claude.json`) then hold whichever account wrote last.
4. **Where `.claude.json` lives.** With `CLAUDE_CONFIG_DIR` set it is `$CLAUDE_CONFIG_DIR/.claude.json`; unset, it is `$HOME/.claude.json` on the current CLI and `$HOME/.claude/.claude.json` on CLI 2.1.220 (07/2026), and the app reads whichever is newer (`docs/arch/usage-claudecode.md` § 6b).
5. **In-RAM Persistence**: Processes load environment settings at invocation; modifying disk configuration while a process is running does not alter the active in-RAM session state.
