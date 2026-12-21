# Backlog

Snapshot từ `.akidevsync/notes.json` và trạng thái repo ngày 2026-12-21: không có ghi chú nào chưa đóng. Chỉ giữ việc còn mở; việc đã làm nằm trong `docs/plan/done/`, kết quả điều tra nằm trong `docs/research/`. Một ghi chú đã đóng vẫn ở lại hộp thoại Tasks khi nó thuộc hai dòng release mới nhất (1.38, 1.39) hoặc còn chờ một việc bên ngoài; hiện có 14. Mã `task-…` nhắc ở đây và trong các doc khác, của 69 ghi chú đã rời danh sách lẫn 14 ghi chú còn lại, tra tại `docs/plan/done/task-notes-archive-dec20.md`.

## Đã quyết (2026-09-20, /akithink tự chạy)

- **Refresh all gọi `loadData()`:** giữ. Decided: giữ Refresh = reload config + `refreshAllProjects()` · because owner note `task-1787801054655` gọi restart app là tối kỵ (mất mọi terminal), research `startup-cached-state-audit.md` đã chọn đúng hướng này và dặn kiểm migration idempotent (đã kiểm, cả bốn đều guard theo field/entry), `loadData` đã có `isReloading`, nút bị khoá khi đang sync, epoch/`refreshCount` reset giống `bumpEpoch`; điều `refresh-controller.md` cấm thật ra là ba cơ chế refresh không liên quan, không phải việc đọc lại config · rejected: nút "Reload config" riêng (thêm control trái nguyên tắc extreme-narrow, người dùng phải biết bấm nút nào) · reopen if: nhấn Refresh lúc đang lưu config làm mất chỉnh sửa, hoặc reload chậm rõ rệt với danh sách dự án lớn. Doc đã sửa: `docs/arch/refresh-controller.md`, `docs/feat/sync-check-and-usage-switches.md`, amendment trong research.
- **Thang token `rgba()`:** đã chốt và áp dụng, xem `docs/plan/audit-akirule-2026-09-18.md` § Thang token. Finding 3: giữ `<style scoped>`.

## Việc của owner trên máy này

Không còn — statusline đã apply lại xong (owner xác nhận 2026-09-27).

## Runtime ledger

Không còn mục mở.

Đóng, 2026-12-14:
- **I1** (`docs/plan/done/fix-statusline-macos-jq-path.md`): đóng bằng chứng minh cơ học bậc 3–5 (`coding.B3`), không cần máy macOS < 15. (1) LaunchServices trên macOS 12–14 truyền `HOME` + `PATH=/usr/bin:/bin:/usr/sbin:/sbin` không có `/usr/bin/jq` (macOS 15 mới ship sẵn). (2) Đường gọi đầy đủ đi qua đúng một phễu: `apply_statusline_config` (`src-tauri/src/statusline.rs:483`) → `run_remote_script_bounded("local")` → `remote_shell::spawn_shell` (`src-tauri/src/remote_shell.rs:116`) → `system::create_command("sh")` (`src-tauri/src/system.rs:6`), nơi `macos_cli_path()` luôn chèn `/opt/homebrew/bin:/usr/local/bin:$HOME/.local/bin` lên trước `PATH`; `statusline-unified.sh:20` cũng nối thêm 3 thư mục này khi `OSTYPE=darwin*`. (3) Chạy thử cơ học trên Mac này với `sysbin` tách riêng chứa symlink `/bin` + `/usr/bin` **loại trừ `jq`** và đặt `jq` duy nhất tại `$TEMP_HOME/.local/bin/jq`: control không seed trả `command -v jq` exit 1; nhánh Apply đã seed trả exit 0 và giải đúng `$TEMP_HOME/.local/bin/jq`; `statusline-unified.sh` chạy dưới `PATH=sysbin` thô (`OSTYPE=darwin21`) trả exit 0 và render đủ quota `75%`, khớp 3 unit test Rust cùng passed.

Đóng, 2026-12-13:
- **I2 — RAM trên statusline** (`task-1796408044518`): test `macos_ram_is_the_held_pages_over_installed_memory_and_reads_the_size_once` qua; công thức chạy trên `vm_stat` thật của Mac này ra 70% (11,1 / 16 GiB). Host Claude Code nhận block v11 khi mở app, host AGY khi bấm Apply.
- **I4, I5, I6, I7** — agent kiểm trên bản dev ẩn (`npm run dev:agent` + `npm run ctl -- eval`, `docs/ref/agent-control.md`). I4: sửa tiêu đề một task trong lúc `notes_cli.py` thêm task khác vào file của chính repo này, cả hai còn trên đĩa, 81 task còn lại và trường notes không đổi, task mới hiện trong 2 giây, task xoá từ ngoài rời dialog trong khoảng 1 giây. I5: gõ vào Global Note rồi Esc ngay, chữ đã nằm trong file; ghim một task khi đang focus tiêu đề hoặc không focus gì, task vẫn được focus và nằm trong tầm nhìn. I6: popup lọc ở bề ngang 720 px và 460 px (nhãn `PJ`) nằm trọn trong cửa sổ, dưới titlebar, không tràn ngang; `⌘F` focus ô lọc, Enter đóng, Esc xoá filter; kéo thả khoá khi lọc hoặc sort, mở lại ở Manual. I7: 146 chữ Việt có dấu (hoa và thường) đo bằng `measureText` trong `ui-monospace` cùng bề rộng với `M`, tức không chữ nào rơi sang font khác (Menlo lệch 46 chữ).
- **I3 — gõ tiếng Việt trong ô ghi chú mất dấu**: sau khi `build:app` khởi động lại app, owner gõ đúng trong terminal (`móa ắn điếng`) và Global Note (`ắ moắ`); nguyên nhân là trạng thái của process cũ (`docs/research/notes-vietnamese-ime-2.md` § Amendments).

Đóng, 2026-10-20:
- **Điện thoại companion, nhiều tab**: owner xác nhận chạy đúng; agent cũng đã ghép cặp, mở hai tab, tự nối lại sau khi host khởi động lại (`docs/ref/agent-control.md`).
- **PUSH làm đứng app** (`task-1791428905665`): owner bấm PUSH không đứng; R1 qua (`docs/research/push-freeze-diagnosis.md` § Amendments).
- **Badge PULL 142 / 376 sau `touch` hàng loạt** (#9 cũ): ra trong 1.33.1, app trên Mac đang chạy 1.33.1; `project.json` của aki-gegrok-bot trên `grokvm` và trên Mac giờ giống hệt (`cmp`), nên ca F1 không còn.

Đóng, 2026-09-27:
- **Modal/màu token**: đợt đổi hex→`var()` đã chạy production 1 tuần (từ 1.31.0, 2026-09-20) qua dùng thật hàng ngày, owner xác nhận không thấy lệch màu — coi là đã qua ledger, không cần buổi duyệt riêng.
- **Refresh all không mất terminal**: xác nhận bằng đọc code, không cần tay bấm — `loadData()` (`src/composables/useProjectConfig.js:138`) chỉ ghi vào `projects.value`/`projectRuntime`/notes, không chạm bất kỳ state hay lệnh PTY nào (terminal tab sống hoàn toàn ở phía Rust, độc lập với danh sách project). Nút **Refresh all** là icon vòng xoay (`.btn-refresh-main`) ở góc trên bên phải titlebar, có từ 1.31.0 (2026-09-20) — nó đã bao gồm cả việc đọc lại `projects.json`/SSH hosts từ đĩa (`handleRefresh()` gọi `loadData()` rồi mới `refreshAllProjects()`), không phải nút refresh-per-project riêng (nút đó là icon nhỏ trên từng dòng project, chỉ chạy `refreshProject(p)`, không đọc lại config).

## Research / thiết kế

Không còn mục nào.

Đóng, 2026-11-16:
- **#5 phục hồi phiên làm việc sau quit/relaunch** (`task-1789604852739`): đã implement theo § Decision › Follow-up của `docs/research/terminal-session-restore.md`, owner duyệt 2026-11-16. `pty.rs` ghi `TabMeta` + `cwd` vào `terminal_tabs.json`; thiết kế ở `docs/arch/terminal-stack.md` § Tabs survive a relaunch.

Đóng, 2026-10-27:
- **#8 usage Claude Code qua RE lệnh `/usage`** (`task-1790294479640`): bỏ. RE dẫn tới endpoint `oauth/usage`, đã gỡ 2026-07-20 vì phải giả User-Agent trên token OAuth của người dùng, no-op trên Mac và bắt mỗi lượt poll gọi mạng (`docs/research/claudecode-usage-FINAL.md` §3). Mở lại khi Anthropic công bố một API hoặc lệnh CLI có tài liệu trả phần trăm quota mà không cần giả client.
- **#9 quota cho phiên chạy từ `CLAUDE_CONFIG_DIR` khác**: bỏ. Kiểm trên Mac: `~/.claude-prx` và `~/.claude-prx-dev` đi qua gateway (không email, không quota), `~/.claude-9rt` không có phiên nào từ 2026-09-14. Mở lại khi một login có quota chạy từ thư mục cấu hình khác (`docs/research/statusline-hook-upgrade.md` § Decision, Reopen if).

## Nợ kỹ thuật không chặn ship

- Code sạch `[WRAP]/[YAP]` và `cargo fmt`/`clippy --all-targets` (2026-10-20). `scythe.py --all` còn 9 `[YAP]`, toàn là code trích trong `docs/plan/done/` và `docs/research/`: bản ghi sự kiện, giữ nguyên có chủ ý.
- `npm run audit:ui` đã xanh (2026-09-29): detector sửa xong, literal lặp thành token, phần còn lại ghi exception có owner + lý do trong `scripts/ui-audit.config.json`. Không còn nợ từ `docs/plan/done/audit-akirule-2026-09-18.md`.
- **Host ngắt kết nối đúng lúc app mở thì không được cập nhật statusline trong phiên đó** (2026-12-21): lượt kiểm lúc mở app đánh dấu host là đã kiểm trước khi có câu trả lời (`launchChecked`, `ClaudeSettingModal.vue`), nên host không trả lời giữ hook cũ tới lần mở app sau, hoặc tới khi mở hộp thoại statusline. Thấy ở 1.39.1: `akicloud` lên v13, `bien` ngắt vài kết nối SSH cùng lúc đó và còn v12. Hỏi lại host không trả lời là đổi thiết kế "mỗi host một lần mỗi phiên" (`docs/feat/statusline-customizer.md` § Rollout to hosts), nên chờ owner quyết.

## Ngoài backlog này

- **Remote ingress**: code xong, plan đã vào `docs/plan/done/remote-ingress-rework.md`. Phần còn lại là cấu hình trên máy owner, không phải việc của repo: cài đặt Remote trên Mac này vẫn trỏ `https://lvamac.akitao.com`, một tên cũ không có DNS cũng không có tunnel, nên lúc này chỉ dùng được qua LAN. Ngày 2026-12-21 tên đó vẫn không phân giải và vẫn nằm trong cài đặt (`~/.aki/devsync/companion-server.json`, khoá `ingressOrigin`). Hướng đã chốt nằm ở `docs/research/remote-ingress-shared-vs-separate.md`: Dev Sync dùng subdomain và tunnel riêng, không chung với tunnel `mba20` của aki-mcp-sv.
- **Release**: 1.33.1 ra 2026-10-20, đóng `task-1789578897581` (usage AGY CLI). 1.33.0 ra 2026-10-07, đóng `task-1789604877926` (kéo-thả file từ ngoài làm app mất trang, commit `e37437c`). Chuỗi kiểm tra runtime của ba plan 1–3 đóng 2026-10-07: 1.32.0 chạy hằng ngày trên Mac từ hôm ra mà không lỗi, owner xác nhận; plan và `docs/plan/done/1.32.0-mac-handoff.md` đã vào `done/`, các task note #6 đã done.
- Ghi chú đã `done: true` không phải backlog. Khi danh sách dài, một ghi chú đã đóng rời hộp thoại Tasks sau khi có một dòng trong `docs/plan/done/task-notes-archive-dec20.md`, trừ khi nó thuộc hai dòng release mới nhất hoặc còn chờ một việc bên ngoài. Ghi chú đủ phức tạp phải có plan hoặc research doc riêng trước khi rời đi. Không giữ lịch sử ở file này.
