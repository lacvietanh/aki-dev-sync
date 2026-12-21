# Plan: Usage Section Intrinsic Sizing (CSS Auto Height + 5 Interlocking Fixes)

Status: done 2026-12-21. P1 to P6 built on 1.39.1 and measured in the hidden dev instance (§ 5); CHANGELOG `[Unreleased]`.

Nguyên nhân gốc của việc vùng usage thừa/thiếu không gian sau 4 đợt sửa là tồn tại hai nguồn sự thật về chiều cao (`SLOT_HEIGHT_PX` trong JS đối đầu chiều cao thật của DOM trong CSS). Quyết định chốt từ `/akithink` 8 vòng: chuyển về CSS intrinsic sizing thuần (`height: auto`, `flex: 0 1 auto; min-height: 0;`) đi kèm 5 mảnh ghép bắt buộc (bảo vệ sàn `ProjectTable`, warm boot cache hydration có cờ `settled`, chuyển `.ag-account-menu` sang native `popover` top-layer, dọn nhiễu chiều cao nội bộ thẻ, đồng bộ mock/docs).

## 1. Nguyên nhân gốc & Lịch sử 4 đợt sửa thất bại

| Đợt | Commit | Cơ chế | Điểm gãy tất yếu |
|---|---|---|---|
| Gốc | `348fe3b` | `height: auto`, không cố định | Nhảy UI liên tục do lỗi AG chớp mỗi 30s (đã sửa từ 1.9.1) và khởi động không nạp cache ngay |
| Đợt 1 | `760c42a` (1.14.0) | CSS cứng `height: 161px; overflow-y: auto` | Cắt tooltip ngay trong cùng commit; thừa trống ở thẻ ngắn; chỉ đúng cho 1 hàng |
| Đợt 2 | `4836696` (1.16.0) | JS `min(rows * 161 + (rows-1) * 10, 335)` | Sai `gap` (10 vs thực tế 13), lặp padding ngoài trên mỗi hàng, đóng trần cứng 335px |
| Đợt 3 | `338fd2e` (1.23.0) | Bỏ trần 335 → `rows * 161 + (rows-1) * 10` | Phóng đại sai số × 4 hàng (đến 674px); vẫn cắt thẻ dài và phình đáy ở thẻ ngắn |
| Đợt 4 | `992b0a2` (1.38.0) | JS `SLOT_HEIGHT_PX = { claudecode: 150, antigravity: 122 }` | Vẫn đoán chiều cao từ `agentId`, mù với số thanh thật, trạng thái `off`/`empty`/`error`/`cached` và wrap chữ |

Hai nguồn sự thật về chiều cao (`pattern.A1`) gây lệch ở cả hai chiều: [AgentUsageSection.vue](../../../src/components/AgentUsageSection.vue) ép inline `:style="{ height: sectionHeight }"` trong khi từng `.tier-row-container` tự ôm chiều cao thật. Khung cố định mỗi ô trước phần thanh là `~69px` (`.column-header` `31px` + gap `4px` + `.agent-header` `~26px` + `margin-bottom: 2px` + gap `6px`).

- **Thừa không gian (hố trống dưới đáy):** ví dụ cấu hình 3 hàng — Hàng 1 gồm AG Pro 2 pool (`~122px`) + CC Max 1 thanh 7-Day (`~105px`), cao thật `~122px` nhưng JS giữ chỗ `max(122, 150) = 150px` (`+28px` dư); Hàng 2 gồm 2× AG Pro 2 pool, cao thật `~122px` (`0px` dư); Hàng 3 gồm 2× AG Starter 1 pool Gemini (`~95px`) nhưng JS giữ chỗ `122px` (`+27px` dư). Cộng chrome (`13px`) và 2 đường ngăn (`26px`), inline height bị ép `433px` so với thực tế `~378px`, dồn toàn bộ `~55px` dư tụt xuống dưới Hàng 3.
- **Thiếu không gian (bị cắt / bật scrollbar 4px):** CC 3+ bucket (`5h + 7d + 7d_opus`, bắt buộc hỗ trợ theo [usage-claudecode.md](../../arch/usage-claudecode.md) §4.1 và [claude-quota-buckets.md](../../ref/claude-quota-buckets.md)) cao thật `~197px` vs `150px` (`-47px`); CC 2 thanh + `.cc-waiting-line` cao `~169px` (`-19px`); AG 3 pool cao `~159px` vs `122px` (`-37px`); lỗi circuit breaker nhiều dòng ở cột hẹp 214px cao `~160px` (`-38px` trên hàng AG); tiêu đề wrap ở khung 440px.

## 2. Quyết định kiến trúc & Phương án bị loại (/akithink 8 vòng)

**Decided:** Chuyển `.agent-usage-section` sang CSS intrinsic sizing thuần (`height: auto`, `flex: 0 1 auto; min-height: 0;`) đi kèm đủ 5 mảnh ghép bắt buộc ở §3 · **because** trình duyệt trở thành SSoT duy nhất về số bucket, số pool, font metrics và text wrap nên không bao giờ thừa ở thẻ ngắn hay thiếu ở thẻ dài · **reopen if:** phát sinh yêu cầu bắt buộc hiệu ứng trượt 250ms khi đổi số ô, hoặc xuất hiện trình duyệt companion không hỗ trợ HTML `popover` / CSS Anchor Positioning.

| Phương án bị loại | Lý do loại |
|---|---|
| A — Mở rộng bảng JS đoán pixel theo `(uiStatus, bucketCount, poolCount, isCached)` | Dominated; vẫn lệch khi wrap chữ hoặc đổi padding/font; vi phạm `pattern.A1` (hai SSoT) và `pattern.A6` (cha đọc nội bộ con) |
| C — `ResizeObserver` + wrapper DOM + inline `height` để giữ `transition: height 0.25s` | Thêm DOM wrapper (trái `CLAUDE.md` Extreme Narrow), xung đột với cơ chế `flex-shrink` bảo vệ `ProjectTable`, rủi ro vòng lặp scrollbar↔wrap, tốn reflow không cần thiết cho thao tác hiếm |
| D — CSS `interpolate-size: allow-keywords` trên `height: auto` | Sai cơ chế: transition không chạy khi giá trị `height` giữ nguyên `auto` còn phần tử con thay đổi kích thước |
| `max-height: 50%` cứng trên `.agent-usage-section` hoặc `min-height: 140px` cứng trên `.projects-table-container` | Trần `50%` hỏng ở right-dock khi `LogStack` mở rộng và cắt oan 8 ô trên màn hình cao; sàn cứng `140px` làm bảng tràn khỏi `.dashboard-left` khi kéo dock 85% hoặc điện thoại mở bàn phím |

### 4 bẫy kỹ thuật bắt buộc khóa

1. **Cờ `settled` thay vì `loading` cho `.cc-waiting-line` (`+19px`):** nạp cache lúc boot với `isCached: true` để số cũ không trông như số sống, nhưng chỉ cho dòng `.cc-waiting-line` chờ `settled` (nếu hiện ngay lúc boot, một câu trả lời sống ở poll đầu sẽ làm nó biến mất và giật 19px), và tuyệt đối không ẩn `.cc-waiting-line` theo `!loading` (sẽ làm thẻ CC offline chớp 19px mỗi 30s). Đồng thời phải khởi tạo `lastFetchedAt = cached.fetchedAt` để khi poll đầu trả `null` / `STALE_RESET` không ghi đè `cachedAt: null`.
2. **Bẫy ngang specificity CSS (cascade trap):** [main.css](../../../src/assets/main.css) khai báo `.dashboard-left > .projects-table-container` (specificity `(0,2,0)`), còn `<style scoped>` của [ProjectTable.vue](../../../src/components/ProjectTable.vue) khai báo `.projects-table-container` (biên dịch kèm `[data-v-xxx]`, cũng specificity `(0,2,0)` và nạp sau `main.css`). Phải xóa `flex: 1;` trùng lặp trong `ProjectTable.vue` nếu không nó sẽ âm thầm ghi đè ngược về `flex: 1 1 0%`.
3. **`.ag-account-menu` bị cắt dưới `overflow-y: auto`:** khi 1 hàng AG Starter co khít xuống `~108px`, khoảng trống dưới `.agent-header` chỉ còn `~39px`, chém cụt menu `position: absolute`. Phải chuyển menu sang native `popover` top-layer + CSS Anchor Positioning (`--acc-anchor-<slotId>` + `@position-try` 2 trục), dùng chung cơ chế với `.open-popup` trong [main.css](../../../src/assets/main.css).
4. **Nhiễu chiều cao nội bộ thẻ:** `.cached-note` gãy 2 dòng (`2h57m / ago`, `104h33m / ago`) trong header hẹp 440px do thiếu `min-width: 0` / `white-space: nowrap` / `flex-shrink: 0`; và thẻ `<br>` + `mb-1` thừa trong flex column `.usage-empty` làm trạng thái `off`/`empty` phình ~35px vô ích.

## 3. Kế hoạch triển khai (5 mảnh ghép bắt buộc + đồng bộ)

- [x] **P1 — Pure CSS intrinsic sizing ([AgentUsageSection.vue](../../../src/components/AgentUsageSection.vue))**: xóa `:style="{ height: sectionHeight }"`, import `slotTarget`, `SLOT_HEIGHT_PX`, `SECTION_CHROME_PX`, `ROW_SEPARATOR_PX`, `sectionHeight` và `transition: height` chết; thêm `flex: 0 1 auto; min-height: 0;` cho `.agent-usage-section` (giữ nguyên `overflow-y: auto; overflow-x: hidden; box-sizing: border-box;`).
  - P1 done: `AgentUsageSection.vue` lost `sectionHeight`, the three pixel constants, the `slotTarget` import and `transition: height`. Deviation: no `flex`/`min-height` declaration was added, because `flex: 0 1 auto` is the default and `overflow-y: auto` already gives `min-height: 0` (measured: the section shrinks, EC-5/EC-8).
- [x] **P2 — Bảo vệ sàn `ProjectTable` & gỡ ghi đè CSS ([main.css](../../../src/assets/main.css), [ProjectTable.vue](../../../src/components/ProjectTable.vue))**: đổi `.dashboard-left > .projects-table-container` trong `src/assets/main.css` thành `flex: 1 0.15 110px; min-height: 0;`; xóa `flex: 1;` trùng lặp khỏi `.projects-table-container` trong `<style scoped>` của `src/components/ProjectTable.vue` để tránh ghi đè ngang specificity `(0,2,0)`.
  - P2 done: `main.css` `flex: 1 0.15 110px; min-height: 0`, duplicate `flex: 1` removed from `ProjectTable.vue` (its only use is `App.vue:12`).
- [x] **P3 — Warm boot cache hydration không giật ([usageMonitor.js](../../../src/composables/usageMonitor.js), [AgentUsageSlot.vue](../../../src/components/AgentUsageSlot.vue))**: trong `createUsageMonitor` (chỉ host), nạp đồng bộ `data`, `dataAt` và `lastFetchedAt` từ `accountCache.load(lastActive, host)` với `isCached: true` và theo dõi trạng thái poll đầu đã hoàn tất (`settled`); trong `slotAccountInfo` của `AgentUsageSlot.vue`, cho phép đọc `accountCache.load(key, host)` cho slot ghim kể cả khi `src.data` đang `null`; ghim chỉ khớp sống khi reading của monitor không cached (`!src.isCached`), nếu không slot trả cache của chính account đó với `isCached: true`; riêng `.cc-waiting-line` hiện khi `isCached && settled` (không bao giờ ẩn theo `loading`).
  - P3 done. Deviation (lead ruling): `settled` lives in `EMPTY_READING` (`usageReadingStore.js`) and is set in the `finally` of `checkUsage` and in the disabled branch; round 2 (review of round 1): hydration writes `isCached: true, cachedAt` beside `data` and `dataAt`, so a days-old reading is marked cached from the first frame and an Antigravity card shows its age note at once; a pin counts as live only against a monitor reading that is not cached (`!src.isCached`), so a pin on a cached reading, a Claude Code payload kept past its reset included, falls through to that account's cache entry, always `isCached: true` (round 3); only the Claude Code waiting line waits, on `isCached && settled` (`AgentUsage.vue` prop `settled`, passed from `monitor.settled`). A Claude Code host with no live session therefore shows the waiting line once, after the first poll answers. Round 1 measured the other account's cache entry byte-identical after hydrate and poll (hydration never writes the cache; not re-measured in round 2).
- [x] **P4 — Di chuyển `.ag-account-menu` sang native `popover` top-layer ([AgentUsage.vue](../../../src/components/AgentUsage.vue), [AgentUsageSlot.vue](../../../src/components/AgentUsageSlot.vue))**: dùng `popover` + CSS Anchor Positioning (`anchor-name: --acc-anchor-<slotId>`, `position-anchor`, `@position-try` 2 trục tương tự `.open-popup` ở `src/assets/main.css`), giữ mở khi hover với close-grace ~200ms giữa trigger và menu (`ui.B5`) đồng thời hỗ trợ click/tap cho companion; xóa `popupPosition` ở `AgentUsageSlot.vue` và 4 class `popup-pos-tl/tr/bl/br` + cầu `::after` ở `AgentUsage.vue`. Xác minh `@position-try` 2 trục trên WKWebView macOS.
  - P4 done. Deviations: the menu reuses the `.open-popup.is-dropdown` shell with a skin override instead of a new anchor shell; vertical fallback is on `.ag-account-menu` (`position-try-fallbacks: --open-popup-left, flip-block, --open-popup-left flip-block`); anchor name from `useId()`; hover is small JS (mouse pointers only, 200ms grace timer cleared on unmount); `slotIndexOf` deleted from `usageTierStore.js` (no caller left). WKWebView flip proven at 720x500 with 9 accounts (see § 5).
- [x] **P5 — Dọn nhiễu chiều cao nội bộ thẻ ([AgentUsage.vue](../../../src/components/AgentUsage.vue))**: thêm `min-width: 0` cho `.agent-usage-card`, `.agent-title-group`, `.agent-name-row`, `.ag-account-wrap`; thêm `white-space: nowrap` cho `.cached-note`, `flex-shrink: 0` cho `.agent-status-badges`, và `overflow: hidden; text-overflow: ellipsis; white-space: nowrap` dự phòng cho `.agent-account` (giữ nguyên design lock `truncEmail()`); xóa thẻ `<br>` và class `mb-1` trong `.usage-empty`, thay bằng `padding: 6px 8px; gap: 4px;`.
  - P5 done. Deviations: the `min-width: 200px` floor and the `@container main-view (max-width: 700px)` override are deleted (no column wider than its content at 440px); `min-width: 0` added only on `.agent-name-row` and `.agent-title-group`; `.agent-org` got ellipsis and a tooltip (a long org name wrapped the header to 60px); `.agent-account` untouched (no overflow measured); `mb-1` removed from the script icon strings, not from `.usage-empty` markup.
- [x] **P6 — Đồng bộ mock/tài liệu & nghiệm thu ([sfc.css](../../../dev/html-render/mock/sfc.css), [usage-antigravity.md](../../arch/usage-antigravity.md))**: đồng bộ CSS thay đổi vào `dev/html-render/mock/sfc.css`, cập nhật mô tả `popupPosition` trong `docs/arch/usage-antigravity.md` (kèm cập nhật stamp `docs.A4`), chạy `npm run audit:ui`, `npx vite build`, `scythe.py`, và nghiệm thu runtime qua `npm run dev:agent` + `npm run ctl` theo ma trận biên ở §4.
  - P6 done. Deviation: `dev/html-render/mock/sfc.css` is generated and gitignored, so it was regenerated with `node dev/html-render/mock/build-css.mjs` (0 `popup-pos` left), not hand-edited. `docs/arch/usage-antigravity.md` and `usage-claudecode.md` updated with stamps. Checks (all exit 0): `npm run audit:ui`, `npx vite build`, `lint:scripts`, `lint:simpleview`, `test:config`, `test:replay`, `test:ui-audit`, `test:tasks`, `scythe.py` on the changed files, `release_lint.py --latest .`.

## 4. Ma trận nghiệm thu biên (EC-1..EC-10)

| Mã | Kịch bản | Kết quả đạt yêu cầu |
|---|---|---|
| EC-1 | 6 ô đều AG Starter 1 pool | Chiều cao vùng usage giảm từ `405px` xuống `~324px` (`-81px`), 0px thừa/thiếu |
| EC-2 | CC có 3–5 bucket (`5h + 7d + opus + sonnet + oauth`) | Chỉ hàng chứa ô đó tự nở (`~243–290px`), các hàng khác vẫn gọn `~95–122px`, không cắt |
| EC-3 | CC có danh tính nhưng `rate_limits: {}` (0 thanh) | `.agent-body` cao `0px`, ô giữ `.column-header + .agent-header` (`~65px`), không hố trống |
| EC-4 | Cùng hàng: 1 ô CC 4 thanh + 1 ô AG 1 pool | Hàng cao theo `max(left, right)` (giữ bất biến cặp slot), ô ngắn tự căn giữa chiều dọc |
| EC-5 | 8 ô đầy trên cửa sổ `500px` mở bottom dock 40% | Usage co mượt xuống `~155px` kèm scrollbar 4px; `ProjectTable` giữ `~103px` (không về `0px`) |
| EC-6 | `dockMaximized = true` | Cả usage và `ProjectTable` có `min-height: 0`, thu sạch về `0px`, không tràn |
| EC-7 | Right-dock `≥ 900px` mở rộng `LogStack` | Flexbox 3 con tự cân; usage chỉ cuộn khi `LogStack` chiếm sát phần còn lại |
| EC-8 | Companion iOS mở bàn phím mềm (`--vvh` còn `~350px`) | Co mượt như EC-5, không phụ thuộc CSS chỉ có trên Chrome |
| EC-9 | Toàn bộ nguồn OFF hoặc Proxy mode | Xóa `<br>` ở `.usage-empty` giảm mỗi hàng từ `~150px` xuống `~80px` |
| EC-10 | 1 hàng Starter co khít (`~108px`) + boot/poll 30s | `.ag-account-menu` mở đủ mục bằng hover/click không bị cắt; header giữ 1 dòng (`.cached-note` không gãy dòng); không chớp `.cc-waiting-line` lúc boot hay mỗi 30s |

## 5. Measured results (2026-12-21)

Hidden dev instance (`npm run dev:agent` + `npm run ctl`), window 720x768 unless noted, readings fed in memory for fake hosts, CSS transitions off. "Before" is the code at base 1.39.1, "after" the working tree. Heights in px.

| EC | Before | After |
|---|---|---|
| EC-1 six AG Starter 1 pool | section 405 inline, table 231 | section 312 (content 311), table 324 |
| EC-2 CC 3 buckets row | section 433, content 448, 16 clipped, table 203 | section 449, no scroll, table 187 |
| EC-2 CC 5 buckets row | section 433, content 542, 110 clipped, table 203 | section 526 of 542 (usage gives 16 to keep the table at its floor), table 110 |
| EC-3 CC with `rate_limits: {}` + AG 1 pool | section 163 | section 104; CC + CC pair: `.agent-body` 0, section 77, table 559 |
| EC-4 CC 4 buckets + AG 1 pool | section 163, content 256 (94 clipped), row 244 | section 257, content 256, both columns 244 (pair max holds), table 379 |
| EC-5 8 slots, `--vvh` 500, dock 200 | usage clipped (inline 596), table 6 | usage 158 (content 752, scrolls), table 97 |
| EC-6 `dockMaximized` | usage 13, table 6 | usage 13, table 6, `.dashboard-left` 1. Accepted miss of the estimate: §4 expected both at 0px. The 13 is the section's own padding and border; the 6 is not isolated. The maximised dock is meant to fill the window, so nothing was changed |
| EC-7 right dock at 1000px wide | not measured | LogStack collapsed: usage 565, table 106; expanded: usage 467, table 104; collapsing restores 565 and 106 |
| EC-8 `--vvh` 350, dock 0, 8 slots | usage clipped, table 6 | usage 207 (scrolls), table 98; a real iOS keyboard was not available, only `--vvh` emulated |
| EC-9 six sources off | section 489, rows 135/142/142 | section 351, rows 104/111/111. Accepted miss of the estimate: §4 expected about 80 per row from about 150. The row body went from 71 to 40, and the rest is the fixed column and card header (about 65 to 69, §1), which the estimate left out |
| EC-10 header at 440px wide | `.cached-note` wraps, long org name header 60 | header 21 to 22 on one line, no horizontal scroll (440/440) |
| EC-10 menu at 720x768, 3 accounts, 6 slots | n/a | all six menus inside the window, below the trigger; left column left-aligned, right column right-aligned |
| EC-10 menu flip at 720x500, 9 accounts | not measured (plan: clipped by the section) | bottom-row triggers y 299 to 311, menus 92 to 290 (above, via `flip-block`); top-row menus 108 to 306 (below); all inside the window |
| EC-10 hover, click, pick | n/a | mouse enter opens; leave then re-enter inside 200ms stays open; 400ms after leave closed; touch pointer does not open; click opens; picking an account closes it and stores the pin; unmounting a slot while open leaves no open popover |
| EC-10 Antigravity card, cache entry two days old | n/a | before the first poll answers: bars and the age note `48h ago`, header 21; after the poll answered null: same note, header 21; after a live answer: note gone, header 21 |
| EC-10 Claude Code card, cached host | n/a | before the first poll: bars, no waiting line (`settled` false); after a null answer: waiting line once (row 150 to 169); two more polls: line present in every sample, no blink, row stays 169; after a live answer: line gone, row 150 |
| EC-10 pinned account that is not the live one | n/a | pinned x, live y: before the first poll the card shows x with note `1h ago`, no waiting line; after the null answer the line appears; after a live answer for y the card still shows x as cached with the line |
| EC-10 pin on the last active account, Antigravity card | n/a | cache entry 2 days old, pin x = last active: before the first poll bars and note `47h59m ago`, header 21 (`settled` false); after the null answer note `48h ago`, header 21, still cached; after a live answer for x note gone, header 21 |
| EC-10 pin on the last active account, Claude Code card | n/a | before the first poll bars and the note, no waiting line, header 30; after the null answer the waiting line, header 30, note stays; after a live answer for x line and note gone, header 30 |
| EC-10 Claude Code payload with `allAccounts` [x, y] kept past its reset, one slot pinned to x and one to y | n/a | live: both slots live, no line; after a null answer (monitor keeps the payload, `isCached` true): both slots show their own account as cached with the line, header 30 unchanged; the Claude Code cache store is byte-identical before and after |
| EC-10 hover with another popup open | n/a | sort and filter popup open and its text box focused: mouse enter on an email leaves the popup open and the focus in the box; click on the email opens the menu (and closes the popup); control: calling `showPopover()` on the menu directly closes the popup and drops the focus |
| EC-10 hover with no popup open | n/a | hover opens the menu; moving from one card's email straight to another's opens the second and closes the first; leaving closes it after the grace |

Not measured: iOS Safari companion fallback for anchor positioning (no device here); the app's real keyboard-driven `--vvh` change.
