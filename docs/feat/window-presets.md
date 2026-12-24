# Window Presets (AppWindow)

> updated 2026-12-24 · v1.40.0

Các preset kích thước/vị trí cửa sổ nằm trong menu ☰ ở titlebar, mục `AppWindow:`. Ngoài preset, cửa sổ luôn mở lại đúng chỗ và đúng cỡ của lần trước (§ 2), không cần bật gì. Phím tắt là F-key trần (`F1`/`F2`/`F3`/`F12`), không kèm modifier nào.

Code: `src/composables/useAppWindow.js` (preset, pin), `src/components/AppHeader.vue` (markup menu, phím tắt, CSS) và `src-tauri/src/window_state.rs` (lưu và khôi phục cửa sổ).

## 1. Hai trục độc lập

Preset **không** phải một danh sách phẳng mà là hai trục riêng, vì chúng thay đổi hai thứ khác nhau và phải cùng tồn tại được:

| Trục | Preset | Tác dụng |
|---|---|---|
| `width` | `narrow` (440px) / `wide` (768px) / `ultrawide` (1400px) | Đổi chiều rộng, giữ nguyên chiều cao và vị trí |
| `place` | `stick` / `center` | `stick`: dán vào góc trên-trái của màn hình app **đang ở** (`currentMonitor()`, fallback về màn hình trên-trái nhất nếu không xác định được), chiều cao luôn bằng trọn work area của màn hình đó (đã trừ menu bar). `center`: căn giữa màn hình chính, không đổi kích thước |

Nếu gộp thành một trục (chỉ giữ "nút bấm cuối cùng") thì chọn Narrow rồi chọn Center Primary sẽ xoá mất trạng thái tô sáng của Narrow.

`applyView(axis, name)` là cửa duy nhất để áp một preset. Preset được tô sáng (`is-active`) là preset bấm gần nhất trong phiên hiện tại (`savedView`, chỉ nằm trong bộ nhớ), không phản ánh cửa sổ sẽ mở lại ở lần sau.

## 2. Lưu cửa sổ

`src-tauri/src/window_state.rs` là chủ duy nhất của file `window.json` trong thư mục dữ liệu app: `{ x, y, width, height, fullscreen }`, đơn vị logical point, gốc trên-trái.

- Ghi ngay mỗi lần cửa sổ di chuyển hoặc đổi cỡ (kéo tay hay preset như nhau), chỉ khi giá trị đổi. Không có bước lưu lúc thoát: `⌘Q` và `killall` không phát sự kiện cửa sổ nào.
- Đang full screen thì chỉ ghi `fullscreen: true`, giữ nguyên khung thường.
- Bỏ qua khung nhỏ hơn `minWidth`/`minHeight` của config, và khung đổi cỡ thành đúng bằng một màn hình (hoạt ảnh vào/ra full screen).
- Các key `localStorage` của cách lưu cũ bị xoá khi app khởi động.

## 3. Phím tắt F1 / F2 / F3 / F12

- `F1` = tổ hợp cả một cột của lưới 2x2 (`applyViewCombo(1)`): Narrow + Stick Top-Left, tức snap vào màn hình app **đang ở**, không phải màn hình trên-trái nhất của cả hệ thống.
- `F2` = toggle riêng trục `width` (`toggleUltrawide()`): `ultrawide` (1400px) ↔ `narrow`, đọc trạng thái hiện tại từ `savedView.width` chứ không đo bề rộng cửa sổ thật — bề rộng có thể đã bị kéo tay, đo nó sẽ khiến toggle nhảy lung tung. Không đụng trục `place`.
- `F3` = chỉ áp preset `place: center` (`applyView('place', 'center')`), không đụng trục `width`.
- `F12` = `togglePin()`, tương đương bấm nút pin trên titlebar — không thuộc hai trục `width`/`place`.

F1/F2/F3 đi qua đúng `applyView`/`applyViewCombo` như khi bấm chuột.

Listener gắn ở `window` (global trong app) vì mục đích của phím tắt chính là không phải mở menu ra trước. Chỉ nhận phím chức năng trơn: có thêm Shift/Alt/Ctrl/Cmd, hoặc auto-repeat khi giữ phím, đều bị bỏ qua để không giành tổ hợp của thứ khác.

Không có thẻ nhãn phím tắt nào phủ lên menu — phím tắt được tra cứu qua modal **Keyboard Shortcuts** riêng (nút ⌨ trên titlebar), không thêm hàng/nhãn nào vào lưới preset (luật Extreme Narrow trong `CLAUDE.md`).

## 4. Khôi phục lúc khởi động

Cửa sổ chính có `"create": false` trong `tauri.conf.json`; `window_state::open_main_window` tạo nó ngay ở khung đã lưu (không nhảy từ cỡ mặc định), rồi vào lại full screen nếu lần trước đang full screen (trừ agent mode, cửa sổ ẩn).

- Đặt lại đúng y khung cũ, không kẹp: nửa ngoài cạnh hay vắt qua hai màn hình vẫn giữ nguyên.
- Ngoại lệ duy nhất: không màn hình nào còn thấy ít nhất 60×20 point của dải titlebar 42 point để nắm kéo thì giữ cỡ, căn giữa work area của màn hình chính, mép trên không vượt lên trên work area.
- Chưa có `window.json` hoặc file hỏng: dùng cỡ mặc định của config; file hỏng ghi một dòng log.
