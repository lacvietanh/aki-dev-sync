# Plan: Đổi công thức RAM macOS trên statusline sang kiểu Activity Monitor & bắt lệch bản AGY

Status: done 2026-12-19 trên working tree, chưa commit (tạo 2026-12-16 trên mốc `1.39.0` · commit `4f255b6`). Cơ sở phân tích và toàn bộ số đo: [docs/research/statusline-macos-ram-metric.md](../../research/statusline-macos-ram-metric.md).

## 1. Mục tiêu

- Đổi công thức RAM macOS trong `src-tauri/src/statusline-unified.sh` từ `(active + wired + compressor)` sang kiểu Activity Monitor: `(Anonymous pages - Pages purgeable + Pages wired down + Pages occupied by compressor) × page_size / hw.memsize` (kẹp sàn `0` cho phần App Memory và kẹp kết quả `0–100%`).
- Không còn tình trạng AGY chạy bản script cũ mà modal Statusline Customizer vẫn hiện xanh như đã xảy ra sau commit `37ad507` (`cc` ở `v11` `vm_stat`, `ag` ở `v10` `memory_pressure`).

## 2. Vị trí hiện tại (đã xác minh theo code)

| Thành phần | Đường dẫn | Hành vi hiện tại |
|---|---|---|
| Template statusline | `src-tauri/src/statusline-unified.sh:31`, `:575-590` | `# aki-rlcache v11`; đọc `Pages active`, `Pages wired down`, `Pages occupied by compressor`; cache 3 cột `<epoch> <pct> <bytes>` TTL 15 giây. |
| Probe & `ag_outdated` | `src-tauri/src/statusline.rs:391-413` | `ag_outdated` chỉ so `PROBED_AG_AGQUOTA < shipped` (`# aki-agquota v4`), bỏ qua `PROBED_AG_RLCACHE < shipped`. Khi `37ad507` chỉ tăng `aki-rlcache v10 → v11`, thẻ AGY không bị đánh dấu cũ. |
| Auto-repair | `src/components/modals/ClaudeSettingModal.vue:573-601` | `repairCcStatusline` chỉ kiểm tra `cc_outdated` và chỉ ghi `selectedTargets: ['cc']` (đúng thiết kế "AGY is never written without being asked"). |
| Unit test RAM | `src-tauri/src/statusline.rs:943-977` | `VM_STAT_16GB` chỉ chứa `free`, `active`, `inactive`, `speculative`, `wired`, `occupied by compressor` (thiếu `Anonymous pages`, `Pages purgeable`). |
| Tài liệu hiện hành | `docs/feat/statusline-customizer.md:178`, `:226-235`, `:288`; `docs/ref/statusline-unified-spec.md:105` | Đang ghi `(active + wired + compressor)`. |

## 3. Quyết định & giới hạn phạm vi

- `Decided: Dùng (Anonymous pages - Pages purgeable + Pages wired down + Pages occupied by compressor) × page_size / hw.memsize (kẹp 0..100%) và tăng # aki-rlcache v11 → v12, đồng thời để ag_outdated bật khi PROBED_AG_RLCACHE < shipped_rlcache || PROBED_AG_AGQUOTA < shipped_agquota · because giữ nguyên 1 spawn vm_stat (~2 ms), 1 ô ⚅NN% xám tĩnh, schema cache 3 cột, sửa lỗi lẫn file cache / inactive anonymous, và phát hiện được mọi lần lệch thân script ở AGY mà vẫn giữ nguyên nguyên tắc không tự ghi đè AGY khi chưa bấm Apply · rejected tăng thêm # aki-agquota không cần thiết hoặc tự ghi đè AGY lúc mở app (trái docs/feat/statusline-customizer.md:290), thêm màu áp lực / cột swap, dùng sysctl vm.page_pageable_internal_count · reopen if máy lag nặng mới mà chỉ số vẫn < 75% (chụp vm_stat + kern.memorystatus_level + kern.memorystatus_vm_pressure_level + vm.swapusage)`
- **Điều chỉnh 2026-12-19:** quyết định không tăng `# aki-agquota` nay không còn đúng. Một thay đổi cùng đợt sửa cách khối `aki-agquota` chọn pool quota theo tên model (Orchestrator đọc nhầm pool 3P, effort giả lấy từ `(Neon)`; xem `docs/research/ag-orchestrator-helium-dec19.md`), nên khối này tăng `v4 → v5` vì phải tăng mỗi khi khối đổi. Phần còn lại của quyết định giữ nguyên: `ag_outdated` vẫn kiểm cả hai marker, `# aki-rlcache v11 → v12` vẫn là lần tăng để launch pass cập nhật CC hosts, và vẫn không tự ghi AGY.
- **Ngoài phạm vi:** không đổi nhánh Linux (`/proc/meminfo`), không đổi giao diện/toggle trong `ClaudeSettingModal.vue`, không thêm màu động hay swap cho RAM, không sửa `repairCcStatusline` để tự ghi AGY.

## 4. Các bước thực hiện

- [x] **Template (`src-tauri/src/statusline-unified.sh`):**
  - Đổi comment/tính toán tại khối RAM macOS (`:575-590`): đọc `Anonymous pages`, `Pages purgeable`, `Pages wired down`, `Pages occupied by compressor`; tính `_vm_app=$(( _vm_anon - _vm_purge ))` và kẹp `[ "$_vm_app" -lt 0 ] && _vm_app=0`; giữ nguyên phép làm tròn cộng `_ram_memsize / 2` và kẹp `_ram_new <= 100`. Thiếu bất kỳ dòng nào hoặc không phải số thì giữ rỗng (fail-closed, không đoán).
  - Tăng `# aki-rlcache v11` → `# aki-rlcache v12` (giữ nguyên thân khối rlcache, giống tiền lệ `37ad507` để launch pass tự cập nhật CC hosts và `ag_outdated` gắn cờ AGY). Giữ nguyên định dạng cache 3 cột `<epoch> <pct> <bytes>`.
  - Đảm bảo tương thích `bash 3.2` (không dùng bash 4+ feature, không thêm subprocess).
- [x] **Phát hiện lệch bản AGY (`src-tauri/src/statusline.rs:399-403`):**
  - Cập nhật `ag_outdated` để trả `true` khi `ag_configured` và `PROBED_AG_RLCACHE` có mặt, và (`installed_rlcache < shipped_rlcache` hoặc `installed_agquota < shipped_agquota`). Giữ nguyên luật: script không có marker `aki-rlcache` (không do app sinh) không bao giờ bị đánh dấu outdated.
  - Kiểm tra doc comment của `ag_outdated` (`:374`) và cập nhật cho khớp.
- [x] **Cập nhật & bổ sung test (`src-tauri/src/statusline.rs`):**
  - Cập nhật `VM_STAT_16GB` (`:943-954`) và `macos_ram_is_the_held_pages_over_installed_memory_and_reads_the_size_once` (`:956-977`) với số trang rõ ràng kiểm tra cả đọc `sysctl` lần đầu lẫn tái sử dụng cache 3 cột.
  - Bổ sung test ca biên: (a) tăng mạnh `Pages active` + `File-backed pages` không làm tăng `%`; (b) `Pages inactive` tăng trong khi `Anonymous pages` giữ nguyên không làm tụt `%`; (c) `Pages purgeable > Anonymous pages` kẹp phần App về `0` (không âm); (d) thiếu `Anonymous pages` làm trống ô RAM; (e) `from_probe` bật `ag_outdated = true` khi `AG_agquota` đã mới nhưng `AG_rlcache` cũ hơn bản ship.
  - Kiểm tra các test ghim version/hash của `# aki-rlcache` và test `generated_defaults_match_template` (nếu bị ảnh hưởng).
- [x] **Đồng bộ tài liệu & CHANGELOG:**
  - Cập nhật `docs/feat/statusline-customizer.md` (§ What each field prints, § RAM reading — trỏ link tới `docs/research/statusline-macos-ram-metric.md`, § Rollout to hosts ghi rõ `ag_outdated` kiểm cả hai marker) và cập nhật anchor stamp theo `RULE-docs.md` A4 (`1.39.0`).
  - Cập nhật `docs/ref/statusline-unified-spec.md` (§ 5 dòng RAM) và anchor stamp.
  - Thêm mục ngắn vào `CHANGELOG.md` dưới `[Unreleased]`. Kiểm tra nhanh `README.md` và `src/components/modals/IntroModal.vue` xem có nhắc công thức RAM không (chỉ sửa nếu có).
- [x] **Kiểm chứng & Apply thực tế:**
  - Chạy `npm run test:statusline` (hoặc `cargo test` trong `src-tauri/`).
  - Bấm Apply trong Statusline Customizer cho cả `cc` và `ag` trên máy Mac (chỉ chạy `npm run build:app` khi không có terminal đang mở trong app hoặc khi owner duyệt, theo `CLAUDE.md`; dùng `npm run build:rmaa` để kiểm biên dịch/đóng gói nếu cần).
  - Xác nhận `diff` giữa `~/.claude/statusline-command.sh` và `~/.gemini/antigravity-cli/statusline.sh` chỉ khác trong vùng `AKI-GENERATED-CONFIG`, và đối chiếu `⚅NN%` với Activity Monitor `Memory Used / Physical Memory` (chênh trong khoảng `~3–5%` do cache `15s` và khoảng hụt `~0,56 GiB`).
  - **Kết quả 2026-12-19:** `cargo test --lib` 404 đạt, 0 lỗi, 1 bỏ qua. Trước Apply, probe trên máy Mac trả `cc_outdated` và `ag_outdated` đều `true`. Apply cho cả hai chạy qua instance dev ẩn (`docs/ref/agent-control.md`) với đúng cấu hình đang cài (chỉ khác mặc định ở `TRUNC_BRANCH=12`); sau Apply hai file giống nhau từng byte, vùng `AKI-GENERATED-CONFIG` không đổi so với trước. Trên cùng một mẫu `vm_stat` của máy Mac, script đã cài in `⚅76%`; bộ đếm kernel dựng nên App Memory (`vm.page_pageable_internal_count - vm.page_purgeable_count`) cộng wired và compressor ra `75,96%`; công thức cũ ra `69%`. Chưa đọc trực tiếp số trên cửa sổ Activity Monitor.
- [x] **Đóng plan:** Di chuyển file này sang `docs/plan/done/statusline-macos-ram-activity-monitor.md` và cập nhật `docs/index.md` sau khi mọi ô đều xong.

## 5. Rủi ro & hoàn tác

- **Đổi nhãn `vm_stat` ở bản macOS tương lai:** script fail-closed (ẩn ô RAM thay vì in số sai); đã có test khóa hành vi thiếu dòng.
- **Đánh dấu vàng AGY trên host cũ:** sau khi nâng lên `v12`, mọi host AGY chưa Apply sẽ hiện chip vàng trong modal — đây là hành vi mong muốn để owner chủ động Apply, không tự ghi đè.
- **Hoàn tác:** revert commit; định dạng `.aki-ram-cache` 3 cột giữ nguyên nên không phát sinh dọn dữ liệu hay migration ngược.
