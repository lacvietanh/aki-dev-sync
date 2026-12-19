# Chọn công thức đo RAM trên macOS cho statusline hợp nhất

## Start time

2026-12-16 13:47 (+07:00), sau khi owner thấy trên cùng một máy Mac 16 GB (Activity Monitor báo `9,80 / 16,00 GB`, Memory Pressure xanh, `Cached Files 4,50 GB`, `Swap Used 878,8 MB`) nhưng statusline Claude Code hiện `⚅54%` còn statusline `agy` hiện `⚅27%`.

## Initial purpose

Xác định công thức đo RAM macOS hợp lý nhất cho ô `⚅NN%` xám tĩnh trong `src-tauri/src/statusline-unified.sh` (mốc `1.39.0`, commit `4f255b6`, sau khi commit `37ad507` đổi `memory_pressure` sang `vm_stat`). Câu hỏi gốc của owner: vì sao hai CLI lệch nhau (`54%` vs `27%`), và kiểu tính RAM nào hợp lý hơn (chạy `/akithink deep` 8 vòng).

Ràng buộc tại thời điểm nghiên cứu:
- **Sản phẩm & đối tượng (`docs/biz/backbone.md`):** công cụ cá nhân phát hành công khai, macOS-only (`.dmg`), 1 người bảo trì, UI cực hẹp, phục vụ workflow Mac nhẹ local + máy Linux mạnh remote qua SSH.
- **Ngân sách tiến trình (`docs/feat/statusline-customizer.md` § Process budget):** `agy` SIGKILL statusline chạy quá 5 giây; RAM được cache `RAM_CACHE_TTL_S=15` giây trong `.aki-ram-cache` (mỗi CLI một file: `~/.claude/.aki-ram-cache` và `~/.gemini/antigravity-cli/.aki-ram-cache`), tối đa 1 subprocess mỗi lượt làm mới (`hw.memsize` chỉ gọi `sysctl` một lần rồi lưu ở cột 3 của dòng cache).
- **Hợp đồng hiển thị (`docs/feat/statusline-customizer.md` § Color doctrine, `docs/ref/statusline-unified-spec.md` § 4–5):** một ô `⚅NN%` duy nhất màu xám tĩnh (`$GREY`), không tô màu theo ladder; nhánh Linux dùng `(MemTotal - MemAvailable) / MemTotal` từ `/proc/meminfo`; shell phải tương thích `bash 3.2`.

## Strategy

1. Kiểm chứng nguyên nhân lệch số trực tiếp giữa hai bản script đang cài (`~/.claude/statusline-command.sh` và `~/.gemini/antigravity-cli/statusline.sh`), template nguồn (`src-tauri/src/statusline-unified.sh`), cache `.aki-ram-cache`, commit `37ad507`, và logic probe/outdated trong `src-tauri/src/statusline.rs` + `src/components/modals/ClaudeSettingModal.vue`.
2. Thu hai ảnh chụp sống trên máy Mac 16 GB Apple Silicon (macOS `26.6.2`, build `25G83`, page size `16384` byte, tổng `17.179.869.184` byte = `1.048.576` trang) gồm `vm_stat`, `memory_pressure -Q`, `sysctl`, `top -l 1 -n 0`, kèm đo thời gian chạy `vm_stat` vs `memory_pressure`.
3. Chạy `/akithink` 8 vòng tự chạy (đóng khung → đào chuỗi mục tiêu → nguyên lý gốc & kiểm chứng đại số Mach VM → ứng suất 5 kịch bản → phản biện steelman/attack → inversion/pre-mortem/hiệu ứng bậc hai → techbiz/UX/phân loại B5 → hội tụ bản ghi quyết định).

## Checklist

1. So sánh MD5, mtime và nội dung `~/.claude/statusline-command.sh`, `~/.claude/statusline-command.sh.aki-bak-1797083032`, `~/.gemini/antigravity-cli/statusline.sh` và `src-tauri/src/statusline-unified.sh`.
2. Đọc `docs/feat/statusline-customizer.md` (§ Color doctrine, § What each field prints, § Process budget, § RAM reading, § Rollout to hosts), `docs/ref/statusline-unified-spec.md`, `docs/biz/backbone.md`, `docs/plan/done/fix-statusline-macos-jq-path.md`, và `git show 37ad507`.
3. Đọc `src-tauri/src/statusline.rs` (`from_probe`, `PROBE`, fixture `VM_STAT_16GB`, test `macos_ram_is_the_held_pages_over_installed_memory_and_reads_the_size_once`) và `src/components/modals/ClaudeSettingModal.vue` (`repairCcStatusline`).
4. Thu dữ liệu sống `vm_stat`, `memory_pressure -Q`, `sysctl vm.swapusage kern.memorystatus_level kern.memorystatus_vm_pressure_level vm.page_pageable_internal_count vm.page_purgeable_count vm.pagesize hw.memsize`, `top -l 1 -n 0`, `man memory_pressure`, và benchmark độ trễ.
5. Kiểm chứng đẳng thức `active + inactive + speculative == Anonymous + File-backed` và tính toàn bộ công thức ứng viên trên hai mốc sống (13:48, 14:52) cộng đối chiếu sự cố lag ngày 12/12.
6. Hoàn tất phản biện 5 lăng kính, đánh giá UX/Techbiz và chốt quyết định kèm điều kiện mở lại.

## Result

### 1. Nguyên nhân lệch số `54%` (Claude) vs `27%` (`agy`)

- `~/.claude/statusline-command.sh` (`2026-12-12 20:43`, `32.088` byte, MD5 `1ca2fd8bee3bcd5aa8a9f19e347dc7d5`, `# aki-rlcache v11`) đã nhận bản sửa `37ad507` dùng `vm_stat` (`active + wired + occupied by compressor`). Ngoài vùng config (`TRUNC_BRANCH=12` vs `10`) và một dòng trống cuối file, nội dung giống `src-tauri/src/statusline-unified.sh`.
- `~/.gemini/antigravity-cli/statusline.sh` (`2026-11-25 00:23`, `30.652` byte, MD5 `06fca27609c5a76002789321247b14de`, `# aki-rlcache v10`) vẫn ở bản cũ dùng `100 - memory_pressure free%` — khớp từng byte với bản backup `~/.claude/statusline-command.sh.aki-bak-1797083032`.
- **Cơ chế gây lệch thầm lặng:** commit `37ad507` chỉ tăng `# aki-rlcache v10 → v11` (không đổi `# aki-agquota v4`). Trong `src/components/modals/ClaudeSettingModal.vue:573-601`, `repairCcStatusline` chỉ tự sửa `cc_outdated` (`selectedTargets: ['cc']`). Nghiêm trọng hơn, trong `src-tauri/src/statusline.rs:399-403`, `ag_outdated` chỉ kiểm tra `PROBED_AG_AGQUOTA < shipped` chứ không kiểm tra `PROBED_AG_RLCACHE < shipped`, nên ngay cả khi mở modal Customizer, thẻ `agy` cũng không hiện cảnh báo vàng `outdated` dù hai file đã trái cam kết giống nhau từng byte ngoài vùng config (`docs/ref/statusline-unified-spec.md:42`).

### 2. Dữ liệu đo sống & sự cố lịch sử (16 GB Apple Silicon, macOS 26.6.2, page 16.384 B)

- **Ảnh chụp Activity Monitor (13:47):** `Physical Memory 16,00 GB`, `Memory Used 9,80 GB` (`~61,25%`), `Cached Files 4,50 GB`, `Swap Used 878,8 MB`, `App Memory 4,x GB`, `Wired Memory 3,x GB`, `Compressed ~1.002 MB`, biểu đồ Memory Pressure xanh thấp. Lúc `13:47:49`, `~/.claude/.aki-ram-cache` ghi `1797403669 56 17179869184` (ảnh chụp lấy mẫu `54%` trước đó vài giây); lúc `13:48:19`, `~/.gemini/antigravity-cli/.aki-ram-cache` ghi `1797403699 27`.
- **Đo sống `13:48` (máy mượt):** `memory_pressure -Q` = `73% free` (`27%`); `swap used = 878,75M / 2048M`. Các dòng `vm_stat` (đơn vị trang `16 KiB`): `free=106.643`, `active=318.404`, `inactive=264.864`, `speculative=53.385`, `wired=205.802`, `purgeable=31.227`, `file-backed=277.288`, `anonymous=359.365`, `stored_in_compressor=514.999`, `occupied_by_compressor=63.576`.
- **Đo sống `14:52` (máy mượt):** `memory_pressure -Q` = `70% free` (`30%`), khớp tuyệt đối `kern.memorystatus_level = 70`; `kern.memorystatus_vm_pressure_level = 1` (bình thường); `swap used = 870,75M / 2048M` (`0,85 GiB`). `top -l 1 -n 0`: `PhysMem: 13G used (3559M wired, 1150M compressor), 2941M unused`. `vm_stat`: `free=137.066`, `active=287.118`, `inactive=235.153`, `speculative=51.802`, `wired=227.860`, `purgeable=37.992`, `file-backed=277.109`, `anonymous=296.964`, `stored_in_compressor=541.270`, `occupied_by_compressor=73.644`. Trong snapshot Python chạy nối tiếp: `free=2,07 GiB`, `spec=0,79 GiB`, `active=4,39 GiB`, `inactive=3,60 GiB`, `wired=3,47 GiB`, `purge=0,59 GiB`, `file=4,23 GiB`, `anon=4,55 GiB`, `stored_in_comp=8,26 GiB`, `occ_by_comp=1,12 GiB` (tỷ lệ nén `~7,4×`; khoảng hụt `~0,56 GiB` so với `16,00 GiB` không nằm trong 6 dòng trang trên).
- **Đối chiếu `sysctl` lúc `14:52`:** `vm.page_pageable_internal_count = 296.747` vs `Anonymous pages = 296.964` (lệch `217` trang ≈ `3,4 MiB`, `0,02%` của 16 GB); `vm.page_purgeable_count = 38.304` vs `Pages purgeable = 37.992` (lệch `312` trang ≈ `4,9 MiB`, đo cách nhau ~0,1 s ở hai lệnh riêng).
- **Độ trễ lệnh:** `vm_stat >/dev/null` = `0,002 s`; `memory_pressure >/dev/null` = `0,002 s`; `memory_pressure -Q >/dev/null` = `0,002 s`. `man memory_pressure` mô tả đây là công cụ gây/mô phỏng áp lực bộ nhớ tới ngưỡng `warn`/`critical` (Jetsam).
- **Sự cố lag nặng `2026-12-12` (trích `docs/feat/statusline-customizer.md:228`):** máy 16 GB lag nặng với `active 4,14 GB`, `wired 3,04 GB`, `compressor 3,21 GB`, `swap 2,37 / 4 GB`; `memory_pressure` vẫn báo `59% free` (`41%`), còn `active + wired + compressor` = `10,39 / 16 GB` (`65%`). Không có bản ghi `Anonymous pages`, `Pages purgeable` hay `kern.memorystatus_vm_pressure_level` của thời điểm đó.

### 3. Đẳng thức đại số Mach VM & bảng so sánh công thức

Trên Mach VM, trục `active / inactive / speculative` là trục **độ mới truy cập**, trực giao với trục **khả năng thu hồi** (`Anonymous` vs `File-backed`):
- Kiểm chứng sống: `active + inactive + speculative == Anonymous + File-backed` khớp chính xác cả hai lần (`13:48`: `318.404 + 264.864 + 53.385 = 636.653 == 359.365 + 277.288`; `14:52` trong cùng 1 snapshot Python: `575.739 == 575.739`).
- Vì `active = active_anon + active_file` và `anon = active_anon + inactive_anon + spec_anon`, chênh lệch giữa công thức kiểu Activity Monitor (**C**) và công thức hiện tại (**B**) là:
  `C - B = (anon - purgeable) - active = (inactive_anon + spec_anon - purgeable) - active_file`.
- Điều này giải thích cả hai chiều lệch đã đo: lúc `13:48`, `C - B = +0,9` điểm % (`57,0%` vs `56,1%`); lúc `14:52` (ngay sau loạt lệnh đọc file repo), `C - B = -2,7` điểm % (`53,5%` vs `56,2%`). Lưu ý nếu viết theo dạng trừ `total - free - spec - file - purge` sẽ **trừ kép `spec`** (vì `spec` đã nằm trong `anon + file`, nên ra `52,0%` thay vì `57,0%` ở `total - free - file - purge`).

| Phương án | Công thức (macOS) | 13:48 (mượt) | 14:52 (mượt) | 12/12 (lag nặng) | Spawn / 15s | Khớp Activity Monitor | Khớp Linux `MemTotal - MemAvailable` |
|---|---|---:|---:|---:|---:|---|---|
| **A** (cũ, `agy` v10) | `100 - memory_pressure free%` | `27%` | `30,0%` | `41%` | 1 | Không (đo dư địa Jetsam) | Không |
| **B** (hiện tại, CC v11) | `(active + wired + occ_comp) / total` | `56,1%` (`8,97 GiB`) | `56,2%` (`8,98 GiB`) | `64,9%` (`10,39 GB`) | 1 | Gần (lẫn `active file` & sót `inactive anon`) | Gần |
| **C** (Activity Monitor) | `(anon - purge + wired + occ_comp) / total` | `57,0%` (`9,12 GiB`) | `53,5%` (`8,55 GiB`) | *chưa ghi `anon`/`purge`* | 1 | Rất sát (`App + Wired + Compressed`) | **Đúng cùng ngữ nghĩa** |
| **D1** (C + màu áp lực) | C + màu theo `kern.memorystatus_vm_pressure_level` (`1` xám, `2` vàng, `4` đỏ) | `57%` (xám) | `53,5%` (xám) | *chưa ghi level* | 2 | Số + màu áp lực | Một phần |
| **D2** (C + swap) | C + hiện hoặc cộng `swap_used` | — | `58,8%` (nếu cộng `0,85 GiB`) | `79,8%` (nếu cộng `2,37 GB` vào `10,39`) | 2 | Lệch vì `swap_used` tồn dư | Không |
| **E** (`total - free - spec` / `stored`) | Đếm cả file cache / dung lượng chưa nén | — | `82,1%` / `98,1%` | — | 1 | Không (quá báo động) | Không |

### 4. Tổng hợp phân tích `/akithink` (8 vòng)

- **Vòng 1 — Đóng khung:** Quyết định **hai chiều** (chỉnh ~4 dòng shell + test + 2 dòng doc, đảo ngược rẻ), nhưng độ tin cậy khi đối chiếu Activity Monitor/Linux và cơ chế đồng bộ CC ↔ AGY là hai yếu tố dính lâu. Câu hỏi thật: trong 1 ô `⚅NN%` xám tĩnh, công thức nào giúp đưa ra quyết định đúng trong `<1 s` mà không báo ảo lẫn không giấu lag?
- **Vòng 2 — Chuỗi mục tiêu & xung đột:** Nhìn 1 số `%` → biết RAM thoáng hay chật (khớp Activity Monitor và Linux remote) → phát hiện sớm tiến trình rò rỉ (ví dụ `workerd` mồ côi, Chrome/Node treo) trước khi swap gây khựng mà không phải mở Activity Monitor → giữ mạch code trên Mac 16 GB. Ba xung đột bị ép vào 1 số: (1) dung lượng đã chiếm vs tốc độ thrash/lag; (2) ô siêu hẹp xám tĩnh vs độ chi tiết chẩn đoán; (3) nhất quán đa bề mặt vs triết lý "chỉ nhìn Memory Pressure" của Apple.
- **Vòng 3 — Nguyên lý gốc:** Lật 5 giả định: không chỉ có 2 lựa chọn A/B; B không phải thuần bộ nhớ không thu hồi được; `%` thấp không đồng nghĩa máy khỏe; màu xám tĩnh là quy ước thiết kế chứ không phải giới hạn vật lý; `swap_used` trên macOS không đo lag hiện tại vì macOS thu hồi swap lười (`870,75 MB` vẫn còn lúc máy xanh).
- **Vòng 4 — Ứng suất 5 kịch bản:**
  1. *Rảnh sau tải nặng (hiện tại):* A `30%`, B `56%`, C `54%` (khớp `~9–10/16 GB`); E `82–98%` vô dụng.
  2. *Đọc file nặng (`rsync`, `ffmpeg`, `cargo build` nạp `4 GiB` file cache sạch vào `active`):* B nhảy giả `+25` điểm %; **C đứng yên**.
  3. *Rò rỉ nền im lặng (`workerd` mồ côi / tab Chrome/Node, `4 GiB` trôi từ `active` sang `inactive` trước khi nén):* B tụt giả `-25` điểm % (che leak); **C giữ nguyên**.
  4. *Nén nặng + swap thrashing (kiểu 12/12):* A `41%` (chỉ `+11` điểm so với rảnh), B `65%` (chỉ `+9` điểm so với rảnh); C bắt được `inactive_anon` nên cao hơn B khi `inactive_anon > active_file + purgeable`, nhưng cả B và C đều bị nén biên độ do compressor + swap.
  5. *Một tác vụ nặng mượt, không swap (`12 GiB` anonymous):* B và C cùng báo `~75–80%` (trung thực rằng sắp đầy); A thường thấp hơn.
- **Vòng 5 — Phản biện (Steelman vs Attack):**
  - *Steelman A:* Apple tối ưu cho RAM hợp nhất nén `3–7×`, tránh gây lo thừa khi OS vẫn còn dư địa.
  - *Steelman B:* Đã ship ở `37ad507`, có test, `0` diff, ở trạng thái ổn định chỉ lệch C `1–2,7` điểm %.
  - *Tấn công C:* (a) vẫn dựa vào nhãn text của `vm_stat` (4 dòng thay vì 3; cả B và C cùng rủi ro và đều fail-closed về rỗng); (b) vẫn không phân biệt "65% mượt" với "65% đang thrash" khi dữ liệu bị nén vào compressor hoặc đẩy sang swap; (c) vẫn lệch nhẹ Activity Monitor `±2–5%` do khoảng hụt `~0,56 GiB`, chênh `~3,4 MiB` giữa `Anonymous pages` và `vm.page_pageable_internal_count`, và cache `15s`; (d) cần kẹp sàn `anon - purge >= 0` phòng giá trị bất thường.
  - *Tấn công D1:* Tốn thêm 1 `sysctl` mỗi `15s`, phá quy ước màu xám tĩnh, và chưa có bằng chứng `kern.memorystatus_vm_pressure_level` nhảy lên `2` ở ca lag 12/12 (khi `kern.memorystatus_level` vẫn ở `59%`).
- **Vòng 6 — Inversion, Pre-mortem & Hiệu ứng bậc hai:**
  - *Inversion:* cài 2 bản khác nhau cho CC/AGY (đã xảy ra); dùng số ngược trực giác với Activity Monitor (đã xảy ra với A); dùng lệnh nặng (`top -l 1`) hoặc thêm màu gây chai lỳ; thêm dropdown chọn công thức khiến chính chủ quên máy nào dùng kiểu nào.
  - *Pre-mortem (6 tháng):* (1) máy giật vì swap `3 GB` trong khi C hiện `⚅68%` xám — đó là giới hạn của 1 con số dung lượng, đúng điểm mở lại ở `docs/feat/statusline-customizer.md:232`; (2) đổi B → C nhưng AGY lại bị bỏ quên ở bản cũ; (3) công việc ít đụng file cache lớn hoặc `workerd` inactive nên C và B gần như trùng nhau.
  - *Hiệu ứng bậc hai:* Giữ nguyên định dạng cache 3 cột `<epoch> <pct> <bytes>` (không cần migration); đồng nhất ngữ nghĩa khi đảo mắt giữa Mac local và Linux remote.
- **Vòng 7 — Techbiz, UX & Phân loại B5:** Cả `rsync`/`ffmpeg` lẫn `workerd` mồ côi đều là workload thật hằng ngày, còn chi phí đổi B → C chỉ là ~4 dòng shell + test + 2 dòng doc (`0` UI mới, `0` spawn thêm, `0` đổi cache). Phân loại:
  - *Nghiêm trọng:* lệch bản CC (`v11`) ↔ AGY (`v10`) và `ag_outdated` không phát hiện khi chỉ `aki-rlcache` tăng.
  - *Đáng kể:* lỗi ngữ nghĩa của `active` trong B (sửa bằng C); giới hạn 1 con số không đo thrash (giữ điều kiện mở lại, chưa thêm màu/swap).
  - *Nhỏ:* lệch `~3,4 MiB` giữa `vm_stat` và `vm.page_pageable_internal_count`, làm tròn `±1%`, kẹp sàn `>= 0`, trễ cache `15s`.
  - *Tín hiệu kiểm chứng hành vi:* `⚅NN%` khớp Activity Monitor `Memory Used / Physical Memory` trong `~3–5%`, không vọt giả khi `rsync`/`ffmpeg`, không tụt giả khi `workerd` idle.
- **Vòng 8 — Hội tụ:** Thứ hạng không đổi sau phản biện: **C > B >> A**.

### 5. Verification & Corroborating links

- **Verification:** Toàn bộ số đo `13:48` và `14:52`, đẳng thức `636.653` / `575.739`, benchmark `2 ms`, MD5 và vị trí dòng code được lấy trực tiếp từ lệnh chạy trên máy ngày 2026-12-16 (chỉ đọc, 0 file nguồn bị sửa). Phần **chưa xác minh**: giá trị thực của C và `kern.memorystatus_vm_pressure_level` ở sự cố lag `2026-12-12` (không được ghi lại khi đó), và hành vi hiển thị sau khi build/Apply bản C mới.
- **Corroborating links:** `src-tauri/src/statusline-unified.sh` (dòng 560–605); `src-tauri/src/statusline.rs` (dòng 391–465, 943–977); `src/components/modals/ClaudeSettingModal.vue` (dòng 570–620); `docs/feat/statusline-customizer.md` (§ Color doctrine, § Process budget, § RAM reading, § Rollout to hosts); `docs/ref/statusline-unified-spec.md` (§ 5, dòng 42); `docs/biz/backbone.md`; `docs/plan/done/fix-statusline-macos-jq-path.md`; commit `37ad507`; `docs/research/statusline-hook-upgrade.md`.

## Decision

Decided: Chọn **C** — `(Anonymous pages - Pages purgeable + Pages wired down + Pages occupied by compressor) × page_size / hw.memsize` (kẹp sàn `0` cho phần `anon - purge` và kẹp tổng `0–100%`) làm chuẩn macOS trong `src-tauri/src/statusline-unified.sh`, đồng thời để `ag_outdated` phát hiện khi `aki-rlcache` cũ hơn bản ship · because giữ nguyên 1 lần spawn `vm_stat` (`~2 ms`), 1 ô `⚅NN%` xám tĩnh và schema cache 3 cột, khắc phục 2 lỗi ngữ nghĩa của B (tăng giả khi active file cache, tụt giả khi anonymous trôi sang inactive), khớp Activity Monitor lẫn Linux `MemTotal - MemAvailable`, và không còn giấu trạng thái lệch bản AGY trong modal · rejected **A** (`100 - memory_pressure free%`: đo dư địa Jetsam, từng báo `41%` khi lag nặng 12/12), **B** (`active + wired + compressor`: trộn trục recency với reclaimability), **D1/D2** (thêm màu áp lực hoặc swap: thêm spawn/độ rộng, phá màu xám tĩnh, chưa có bằng chứng `vm_pressure_level` bật sớm khi lag), **E** (`total - free - spec` / `stored`: báo `82–98%` ngay khi máy mượt), và toggle UI chọn công thức (đẩy quyết định sang người dùng, tăng bề mặt bảo trì) · reopen if một lần máy lag nặng mới mà C vẫn `< 75%` (khi đó thu đồng thời `vm_stat`, `kern.memorystatus_level`, `kern.memorystatus_vm_pressure_level` và `vm.swapusage`).

- **Action:** Thực thi theo [docs/plan/done/statusline-macos-ram-activity-monitor.md](../plan/done/statusline-macos-ram-activity-monitor.md) (chuyển B → C, vá kiểm tra `ag_outdated`, cập nhật test + doc + CHANGELOG).
- **Rejected / closed:** A (`memory_pressure`), D1 (màu theo `vm_pressure_level`), D2 (cộng/hiện swap), E (`total - free - spec` / `stored`), và toggle UI chọn công thức.
- **No action:**
  - *Nhánh Linux (`/proc/meminfo` `MemTotal - MemAvailable`):* giữ nguyên vì đã cùng ngữ nghĩa với C.
  - *Tự động ghi đè AGY lúc mở app:* giữ ngoài phạm vi theo quyết định hiện hành ở `docs/feat/statusline-customizer.md:290` ("AGY is never written without being asked"); chỉ sửa `ag_outdated` để báo trung thực khi bản AGY cũ, chờ bấm Apply.
  - *Dùng `sysctl vm.page_pageable_internal_count`:* bỏ qua vì chênh `~3,4 MiB` (`0,02%` của 16 GB), không đáng tốn thêm 1 subprocess.
- **Cross-references:** `docs/feat/statusline-customizer.md` (§ What each field prints, § RAM reading, § Rollout to hosts), `docs/ref/statusline-unified-spec.md` (§ 5 RAM), `CHANGELOG.md` (`[Unreleased]`), `docs/research/statusline-hook-upgrade.md`.
