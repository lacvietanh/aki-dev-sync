# Một máy, nhiều tên SSH — Aki Dev Sync và AIObox

> Hoàn tất cho Aki Dev Sync (`1.40.0`) · 24/12/2026 · Aki Dev Sync `1.39.2` tại `4c5803d` → `1.40.0`, AIObox tại `bd16ec8f` · Bản này là bản gốc của § 2 và § 3 (hợp đồng chung) và giữ các ô việc của Aki Dev Sync (đã đóng toàn bộ 14/14). Bản kia: `docs/plan/ssh-one-machine.md` trong repo AIObox, giữ các ô việc của AIObox. Sửa § 2 hoặc § 3 thì sửa cả hai file.

**Kết luận.** Hai tên SSH dẫn tới cùng một máy và cùng một tài khoản được nối thành một **liên kết**. Dữ liệu, hook, deploy và usage tính theo máy. Đường đi do app tự chọn: ở nhà đi địa chỉ mạng nội bộ, ra ngoài đi địa chỉ internet, và một lần bấm ghim được một đường cho mọi dự án trên máy đó. Nối hai tên chỉ ghi đúng một file mới, không bản ghi cũ nào bị viết lại, nên tách ra lúc nào cũng được. App chỉ hỏi người dùng một câu, một lần cho mỗi cặp tên.

**Dành cho ai.** Mọi người dùng hai app có một máy với nhiều đường vào: mạng nhà và internet, VPN và IP công cộng, Tailscale và tên miền. Người chỉ có một tên cho mỗi máy không thấy gì mới và không tốn thêm một lệnh nào.

## 1. Vì sao hai app đang làm sai

Một tên SSH đang gánh hai việc: vừa là **danh tính** của máy, vừa là **đường đi** tới máy. Đổi đường nghĩa là đổi danh tính.

| App | Chỗ gộp hai việc | Người dùng gặp gì |
|---|---|---|
| Aki Dev Sync | `sync_state.rs › pair_dir` đặt trạng thái đồng bộ theo tên | Đổi từ `akicloud` sang `linuxlan` là mất mốc so sánh, app hỏi lại `First PUSH`, số file chờ đẩy và chờ kéo sai |
| Aki Dev Sync | `projectConfigPure.js › resolveHostSwitch` đưa hook về rỗng khi gặp tên chưa dùng | Lệnh restart hay build sau PUSH lặng lẽ không chạy nữa |
| Aki Dev Sync | `projectConfigPure.js › shouldOfferDeployAfterPush` so tên máy deploy với tên đang dùng | Hết được hỏi deploy sau PUSH |
| Aki Dev Sync | Mỗi dự án giữ một tên riêng | Rời nhà là phải đổi tay từng dự án, về nhà lại đổi tay từng dự án |
| Aki Dev Sync | Usage, statusline, allowlist liệt kê theo tên | Một máy hiện hai lần, mỗi lần một số liệu |
| AIObox | `host/registry.rs › HostRecord` có `id` ổn định nhưng chỉ một `ssh_target` | Đổi mạng là phải sửa tay địa chỉ, hoặc tạo thêm một host thứ hai cho cùng một máy |
| AIObox | `commands/host.rs › adopt_remote_profiles` chỉ so trùng trong một host | Một thư mục Chrome trên máy từ xa thành hai profile |
| AIObox | `commands/profile.rs › remove_profile` gọi `host/ssh.rs › delete_remote_profile_dir` | **Mất dữ liệu:** xoá một trong hai profile đó là xoá luôn thư mục mà profile kia đang dùng |

## 2. Hợp đồng chung cho hai app

Hai app không dùng chung mã nguồn. Chúng dùng chung bảy câu dưới đây và cùng một bộ ca kiểm (§ 9).

1. **Tên được lưu là danh tính.** Dự án giữ nguyên tên SSH nó đang có (Aki Dev Sync), host giữ nguyên `id` và `ssh_target` (AIObox). Liên kết không viết lại các trường đó.
2. **Tên khác trong liên kết chỉ là một đường khác tới đúng danh tính ấy.** Nó chỉ được đi khi máy ở đầu kia, ngay lúc đó, chứng minh được mình giữ khóa máy chủ đã ghi cho tên được lưu. Tên được lưu thì **không bao giờ bị chặn**: không chứng minh được đường nào khác thì đi tên đó, và `ssh` tự phán như hôm nay.
3. **Lịch sử chỉ được dùng chung khi hồ sơ SSH còn nói đó là một máy.** Mỗi lần đọc mốc đồng bộ của tên kia, app so lại khóa máy chủ đã ghi của hai tên (§ 3.1 bước 1). Tên bị trỏ sang máy khác thì hai bên hết dùng chung lịch sử, và app báo một lần (§ 5.5).
4. **Một thao tác, một đường.** Chọn đường đúng một lần ở đầu thao tác, rồi mọi bước của thao tác dùng tên đó: xem trước, hỏi xác nhận, chạy, ghi lịch sử. Đường hỏng giữa chừng thì báo lỗi, không tự chuyển đường.
5. **Người dùng xác nhận mới thành liên kết.** App nhận ra và hỏi. App không bao giờ tự nối.
6. **Tách ra không mất gì.** Gỡ liên kết là mỗi tên lại đọc dữ liệu của riêng nó.
7. **Tên không nằm trong liên kết nào thì chạy đúng như hôm nay:** không dò, không thêm lệnh, không thêm giao diện.

```mermaid
flowchart TD
  A[Người dùng bấm PUSH hoặc một lần kiểm nền] --> B{Tên được lưu có trong liên kết?}
  B -- không --> S[Đi tên được lưu, như hôm nay]
  B -- có --> D{Có ghim đường?}
  D -- ghim một tên khác --> P[Hỏi thử đúng tên đó]
  D -- tự chọn --> R[Hỏi thử mọi tên cùng lúc]
  P -- đúng máy --> G[Một tên SSH cho cả thao tác]
  P -- im hoặc sai khóa --> E[Dừng, nói rõ lý do và cách đổi]
  R -- có tên đúng máy --> G
  R -- không tên nào --> S
```

## 3. Nhận ra một máy và chọn đường

Chỉ dùng công cụ có sẵn của OpenSSH. Không thư viện mới, không theo dõi mạng, không ghi nhớ mạng nào là nhà, không ghi vào `~/.ssh`.

### 3.1. Hai bước: so hồ sơ, rồi hỏi thử

`S` là tên được lưu, `C` là một tên khác. Câu hỏi luôn là: *máy ở đầu `C` có đúng là máy mà `S` nói tới không?*

**Bước 1, so hồ sơ, không dùng mạng, khoảng 10 ms mỗi tên.** `ssh -G` cho tài khoản, địa chỉ, cổng, file khóa và máy trung gian. `ssh-keygen -F <khóa tra> -f <file>` cho các khóa máy chủ người dùng đã chấp nhận dưới tên đó, đọc được cả file đã băm. `C` đi tiếp khi **cùng tài khoản** và **có chung ít nhất một khóa** với `S`. Bước này loại ngay mọi cặp máy không liên quan, nên đổi sang một máy khác vẫn tức thì như hôm nay.

**Bước 2, hỏi thử, một lần đăng nhập.** `ssh` vào `C` nhưng bắt buộc khóa phải là khóa đã ghi cho `S`:

````bash
ssh -n -T -o BatchMode=yes -o ConnectTimeout=<5, hoặc 10 khi ghim> \
  -o StrictHostKeyChecking=yes -o HostKeyAlias=<khóa tra của S> \
  -o UserKnownHostsFile=<các file của S> -o UpdateHostKeys=no \
  -o ControlPath=none -o ClearAllForwardings=yes -o PermitLocalCommand=no \
  -o NoHostAuthenticationForLocalhost=no \
  C 'exit 0'
````

- Khóa tra là `hostkeyalias` nếu có, không thì `[địa chỉ]:cổng` khi cổng khác 22, còn lại là địa chỉ. Bỏ dòng `@cert-authority`, `@revoked` và dòng có ký tự đại diện.
- Khác tài khoản thì không phải một, vì quyền và đường dẫn khác nhau. Tài khoản `git` không bao giờ là ứng viên: đó là dịch vụ chứa mã, không phải máy để đồng bộ.
- Cần cả bước 1: nếu `C` chưa được chấp nhận khóa dưới tên của chính nó, phép hỏi thử vẫn qua nhưng lệnh thật sau đó sẽ bị `ssh` từ chối.
- Mã thoát 0 là đúng máy. `ssh` tự chứng minh máy kia giữ khóa, tự dùng cấu hình của người dùng, tự đi qua máy trung gian, và để lại một lần đăng nhập bình thường trong nhật ký máy chủ.
- Các tuỳ chọn này chỉ nằm trong phép hỏi thử. Lệnh đồng bộ thật dựng y như hôm nay.
- `ControlPath=none` là bắt buộc: một kết nối dùng chung đang mở bỏ qua bước kiểm khóa (đã tái hiện).

### 3.2. Nhận ra, một lần cho mỗi cặp

| Lúc nào | Aki Dev Sync | AIObox |
|---|---|---|
| Người dùng vừa đụng tới tên thứ hai | chọn nó cho một dự án | lưu hoặc thử một địa chỉ |
| Đã có sẵn hai tên từ trước | mở hộp SSH Config: so hồ sơ mọi cặp tên, không dùng mạng, dưới 0,2 giây cho 20 tên | mở trang quản lý host: như trên |

Không chạy lúc mở app, không chạy trong lúc đồng bộ. Bước 1 của § 3.1 chạy trước. Qua được, và người dùng đang chọn tên hoặc bấm `Use as one`, thì ba lệnh chạy cùng lúc, giới hạn 5 giây:

- hỏi thử `C` theo bước 2;
- `C` và `S`, mỗi tên một lần theo cấu hình riêng của nó, với lệnh `uname -n` và mã phiên khởi động (Linux `/proc/sys/kernel/random/boot_id`, macOS `sysctl -n kern.bootsessionuuid`). Trả lời hợp lệ là mã thoát 0, đúng hai dòng, dòng hai có dạng UUID.

| Kết quả | App làm |
|---|---|
| Hồ sơ không chung khóa hoặc khác tài khoản | Không đụng tới mạng, không hỏi gì. Đổi host như hôm nay |
| `C` không qua phép hỏi thử, hoặc không vào được bằng cấu hình riêng của nó | Không hỏi gì. Đổi host như hôm nay |
| `C` đúng khóa, hai câu trả lời khác nhau | Hai máy nhân bản mang chung khóa. Không hỏi, ghi một dòng log, đổi host như hôm nay |
| `C` đúng khóa, hai câu trả lời giống nhau | Hỏi người dùng bằng câu khẳng định |
| `C` đúng khóa, một trong hai câu trả lời không đọc được, hoặc `S` im | Vẫn hỏi, nói rõ là chưa xác nhận |

### 3.3. Chọn đường, mỗi thao tác một lần

1. Còn dưới hai tên của liên kết trong `~/.ssh/config`: đi `S`.
2. Ghim `S`: đi `S`, không hỏi thử. Ghim tên khác: hỏi thử đúng tên đó, chờ tối đa 10 giây như lệnh đồng bộ hôm nay (`sync.rs › SSH_CONNECT_TIMEOUT`), không qua được thì dừng.
3. Tự chọn: bỏ các tên không qua bước 1, hỏi thử cùng lúc các tên còn lại, kể cả `S`.
   - Tên có **địa chỉ nội bộ** qua được là thắng ngay.
   - Tên khác qua được thì chờ thêm 300 ms cho các tên nội bộ chưa trả lời, rồi thắng. Đăng nhập trong mạng nhà mà còn chậm hơn đường internet 300 ms thì đi nội bộ cũng không lợi gì.
   - Chỉ còn mình `S`, hoặc không tên nào qua được trong 5 giây: đi `S`, và `ssh` có đủ thời gian chờ của nó.
4. Địa chỉ nội bộ là địa chỉ **sau khi phân giải tên** thuộc `10/8`, `172.16/12`, `192.168/16`, `169.254/16`, `fe80::/10`, `fc00::/7` hoặc chính máy này, và tên đó không đi qua máy trung gian. Tên phân giải ra nhiều địa chỉ thì mọi địa chỉ đều phải thuộc các dải này. Địa chỉ Tailscale (`100.64/10`, `fd7a:115c:a1e0::/48`) không tính là nội bộ vì có thể đi vòng qua internet; nó vẫn thắng khi không có đường nội bộ.
5. Trần thời gian đặt ở kênh nhận kết quả, không ở kết nối: một tên `.local` không tồn tại giữ bước phân giải tới 5 giây. Tiến trình hỏi thử còn sót bị dừng.
6. Kết quả tốt dùng lại trong 20 giây cho mỗi `S`, và mỗi `S` chỉ có một lần hỏi cùng lúc: ai đang chờ lần hỏi đó thì nhận luôn kết quả của nó, kể cả khi không tên nào trả lời. Một lượt kiểm nền của nhiều dự án vì thế chỉ hỏi một lần. Nối, tách, đổi ghim hoặc lưu SSH config là xoá kết quả này ngay.

### 3.4. Kết quả của từng tình huống

| Tình huống | Kết quả |
|---|---|
| Ở nhà | Đi địa chỉ nội bộ |
| Ngoài đường, địa chỉ nội bộ im | Đi địa chỉ internet, sau khi nó trả lời 0,3 giây |
| Mạng lạ có một máy khác trùng địa chỉ nội bộ | Sai khóa nên bị bỏ qua, đi địa chỉ internet |
| Router cấp địa chỉ nội bộ cho máy khác, người dùng đã chấp nhận khóa mới | Vẫn bị bỏ qua, vì khóa phải là khóa của `S` |
| Cài lại máy chủ | `ssh` từ chối `S` như hôm nay. Chấp nhận khóa mới cho tên nào thì tên đó dùng được, chấp nhận cho cả hai là liên kết chạy tiếp, không phải nối lại |
| Đường đang dùng mất giữa lúc truyền | Thao tác báo lỗi. Bấm lại là chọn đường mới |
| Bật VPN, cả hai địa chỉ đều nội bộ | Tên nào trả lời trước thì đi |
| Mất mạng hẳn | Đi `S`, `ssh` báo lỗi của nó |
| Đổi tên một mục trong hộp SSH Config, dù có dự án nào đang lưu tên đó hay không | Tên trong liên kết đổi theo, không hỏi, khi hồ sơ của tên mới còn chung khóa với một tên khác của liên kết. Không chung thì tính như xoá |
| Xoá một mục trong hộp SSH Config | Tên đó ra khỏi liên kết. Còn một tên thì liên kết mất |
| Trỏ một tên sang máy khác, hoặc dùng lại tên cũ cho máy mới | Hai tên hết chung khóa: hết chọn đường chung, hết chung lịch sử. Dự án chuyển sang tên đó được hỏi `First PUSH`, trừ khi chính dự án từng lưu tên đó và đồng bộ thành công, như hôm nay. Nối lại phải qua § 3.2 |

### 3.5. Vì sao chọn cách này

| Cách | Vì sao không |
|---|---|
| Thêm "máy" làm một thực thể có mã riêng | Phải chuyển toàn bộ dữ liệu cũ của mọi người dùng mà không được thêm gì so với một danh sách tên |
| Gộp hai mục trong `~/.ssh/config` (`Match exec`, `ProxyCommand`) | App phải viết lại cấu hình SSH của người dùng, và mỗi lệnh `ssh` bên ngoài app cũng đổi theo |
| Chỉ ghim tay, không tự chọn | Ít mã hơn, nhưng kiểm nền, usage và AIObox chạy khi không ai bấm, nên ra khỏi nhà là đứng cho tới khi người dùng nhớ ra |
| Nối thử cổng TCP | Nối được không chứng minh là đúng máy |
| `ssh-keyscan` | Đã thử và trượt: không đọc cấu hình của người dùng nên bỏ sót máy chủ mà `ssh` vào được, không chứng minh máy kia giữ khóa, để lại dòng nhật ký mà `fail2ban` chế độ gắt đếm là tấn công |
| Ghim khóa vào mọi lệnh `ssh` của Aki Dev Sync | Sửa tám chỗ dựng lệnh và làm mất kết nối dùng chung của người dùng, để chặn hai tình huống mà hôm nay đã có sẵn (§ 6) |

## 4. Aki Dev Sync: dữ liệu và mã nguồn

### 4.1. File mới duy nhất về liên kết

`~/.aki/devsync/ssh-links.json`

````json
{
  "schema": 1,
  "links": [{ "names": ["akicloud", "linuxlan"], "use": "" }],
  "apart": [["staging", "staging-clone"]]
}
````

- `use` rỗng là tự chọn, có tên là ghim. `apart` là các cặp người dùng đã nói là hai máy, để không hỏi lại.
- Một tên nằm trong nhiều nhất một liên kết. Nối một tên đã có liên kết thì nhập vào liên kết đó. Tên đang được lưu ở dự án đứng trước.
- File nằm trong thư mục dữ liệu của app (`app_paths.rs › app_data_dir`): bản cài là `~/.aki/devsync`, bản dev là `~/.aki/devsync-dev`. Mọi đường dẫn dữ liệu trong bản này đều hiểu như vậy.
- File không tồn tại nghĩa là chưa có liên kết nào. File hỏng: báo một lần, coi như chưa có liên kết, và **không ghi đè**.
- Bản app cũ hơn không biết file này nên chạy như trước, từng tên một.

### 4.2. Dữ liệu đang có

| Bản ghi | Ghi vào đâu | Đọc thế nào | Khi tách |
|---|---|---|---|
| `state/<id>/<tên>/baseline.json` | thư mục của tên thật sự đã đi | file mới nhất trong **các tên còn chung hồ sơ**, rồi so `remote_path` như hôm nay | mỗi tên đọc lại file của nó |
| `state/<id>/<tên>/last_sync.json` | thư mục của **tên được lưu**, dù đi đường nào. Nhờ vậy một tên chỉ có lịch sử thành công khi người dùng đã chọn nó cho dự án | bản **thành công** mới nhất trong các tên còn chung hồ sơ; không có thì bản của chính tên đang dùng | như trên |
| Hook (`targets.<tên>.hooks`) | dưới tên được lưu của dự án, như hôm nay | hook đang có của dự án, liên kết không đụng tới (§ 5.3) | không đổi gì |
| `deploy.host` | không đổi | so **máy** thay vì so tên khi mời deploy. Khác tên thì chỉ mời khi hai tên còn chung khóa ngay lúc đó. Deploy vẫn có host riêng ghi rõ, đúng quyết định trong `docs/research/sync-host-safety.md` | như hôm nay |
| Ô usage, lựa chọn statusline và allowlist | tên đã lưu giữ nguyên | tên nào trong liên kết cũng trỏ tới cùng một dòng máy | như hôm nay |

- **Các tên còn chung hồ sơ** của `X` là `X` cùng những tên trong liên kết qua được bước 1 của § 3.1 với `X`, tính lại ở mỗi lần đọc. Một hàm Rust trả danh sách này và là cửa duy nhất để đọc lịch sử của tên khác.
- `First PUSH` và `First PULL` được hỏi khi trong các tên đó không có bản nào thành công. Đường dẫn từ xa là của dự án, không theo tên, nên không đổi.
- **Một điều phải nói thẳng:** danh sách file đã xoá được nhớ chung giữa hai tên. Sau khi tách, số đếm PUSH/PULL của một tên có thể cũ cho tới lần đồng bộ kế. Chỉ số đếm bị ảnh hưởng, vì `rsync` không đọc mốc này.
- Xoá dự án vẫn xoá cả `state/<id>/` như hôm nay. Tính năng tạo đúng một file và không tạo thư mục nào.

### 4.3. Mã nguồn

| File | Việc duy nhất của nó |
|---|---|
| `src-tauri/src/ssh_links.rs` (mới) | Đọc, kiểm và ghi `ssh-links.json`; trả các tên cùng liên kết |
| `src-tauri/src/ssh_route.rs` (mới) | Hỏi OpenSSH: so hồ sơ (§ 3.1 bước 1), `ssh_candidates()` và `compare_ssh_names(s, c)` (§ 3.2), `resolve_route(tên)` (§ 3.3), `history_names(tên)` (§ 4.2). Gọi `ssh_links`, không có chiều ngược lại |
| `src-tauri/src/sync_state.rs` | Hai hàm đọc mốc chung theo `history_names`: một cho `baseline.json`, một cho `last_sync.json`. Chỗ duy nhất đọc lịch sử của tên khác |
| `src-tauri/src/sync.rs` | Ba chỗ đọc `baseline.json` (đếm trạng thái, phân loại xung đột, ghi tiếp mốc trong `run_sync_blocking`) và một chỗ đọc `last_sync.json` (`explain_sync_status`) gọi hai hàm đó. Không chỗ dựng lệnh nào đổi |
| `src/composables/sshLinksPure.js` (mới) | Hàm thuần: máy của một tên, danh sách máy, nối, tách, ghim, đổi tên, tên được lưu khi chọn một máy, tên cho trình soạn thảo, hook khác nhau khi nối |
| `src/composables/useSshLinks.js` (mới) | `routeHost(tên)`, câu hỏi khi chọn tên thứ hai, danh sách `Same computer…` |
| `src/store/sshStore.js` | Thêm `sshLinks` và `lastRoutes`, tự có trên điện thoại nhờ cơ chế đồng bộ sẵn có |

- Rust nhận **tên** và đi đúng tên đó, như hôm nay. JS gọi `routeHost` một lần ở đầu thao tác rồi dùng **một bản sao** của dự án, `{ ...project, remote_host: đường }`, cho mọi lệnh gọi sang Rust của thao tác đó. Bản sao lấy trước bước chờ đầu tiên, nên đổi host giữa chừng không tách thao tác làm đôi: file, hook và lịch sử cùng thuộc về host lúc bấm, còn số đếm của host mới được kiểm lại khi thao tác xong. Mọi thứ ghi ngược lên màn hình và vào registry vẫn ghi trên dự án gốc, nên đường đi không bao giờ thành tên được lưu.
- Nơi nào quên gọi `routeHost` thì đi bằng tên được lưu, tức đúng hành vi hiện tại: chậm hơn chứ không sai máy.
- `resolve_route` và `compare_ssh_names` là lệnh `async` bọc `spawn_blocking`, vì chúng chờ tiến trình con. File trong `~/.ssh` chỉ được đọc.
- Nối, tách và đổi ghim mỗi lần ghi một dòng kiểm toán vào `usage.log` như đổi host hiện nay (`src/utils/auditLog.js`), vì chúng đổi nơi file sẽ tới.
- Tên biến trong mã là `link` và `route`, không gọi là `host` hay `machine`.

### 4.4. Nơi gọi `routeHost`

`routeHost` là lần chọn đường ở § 3.3, dùng lại trong 20 giây. `lastRoutes` chỉ để hiện chữ, không bao giờ để đi.

| Nơi | Dùng tên nào |
|---|---|
| `useSync.js › startSync` | một đường cho cả thao tác: hỏi lần đầu, hai danh sách xem trước, so xung đột, `run_sync`. Riêng `last_sync` đọc và ghi theo tên được lưu (§ 4.2) |
| `useSync.js`, chọn file rồi đẩy | một đường cho lần so xung đột và lần đẩy |
| `useSyncStatus.js › checkProjectSyncStatus` | `routeHost` |
| `usageMonitor.js` (`get_agent_usage`, `provision_agent_usage`) | `routeHost`; số liệu lưu theo dòng máy |
| `ClaudeSettingModal.vue`, `GeminiAllowlistModal.vue` | chọn theo máy, `routeHost` cho từng máy lúc chạy, kết quả gắn lại vào máy |
| `useDeploy.js › confirmAndDeploy` | `routeHost(deploy.host)`, tên đó hiện trong câu xác nhận |
| `ProjectTable.vue`: terminal từ xa, `resolve_remote_path`, `REPORT.html`, giải thích trạng thái | `routeHost`; nút vừa bấm giữ dạng đang chờ sẵn có của nó |
| Trình soạn thảo (`ssh-remote+<tên>`) và cửa sổ agy từ xa | tên được ghim, không thì tên được lưu của dự án, như hôm nay. Không dùng đường tự chọn, vì trình soạn thảo nhớ workspace theo tên |
| `remoteActions.js › applySshHostsChange` | đổi tên, xoá tên trong liên kết theo § 3.4 |

## 5. Aki Dev Sync: người dùng thấy gì

Không thêm hàng, nhãn hay banner. Mọi thứ nằm trong ô chọn host sẵn có, hộp thoại sẵn có và một nút biểu tượng trong hộp SSH Config.

### 5.1. Lần đầu gặp

Dự án đang ở `akicloud`, người dùng chọn `linuxlan` trong ô chọn của hàng dự án hoặc trong Project Settings. Hai tên không chung khóa máy chủ thì đổi ngay như hôm nay. Có chung thì ô chọn tạm khoá, tooltip `Checking linuxlan…`, thường dưới một giây, nhiều nhất năm giây.

| Tình huống | Tiêu đề | Nội dung |
|---|---|---|
| Cả hai trả lời và giống nhau | `akicloud and linuxlan are the same computer` | `Use them as one? All their projects share sync history, deploy and usage, and the app connects by whichever answers. Nothing on the computer changes.` |
| Đúng khóa, nhưng không đọc được câu trả lời của cả hai (thường vì `akicloud` im) | `Are akicloud and linuxlan the same computer?` | như trên, thêm `The host key matches, but the app could not confirm it on both names.` |
| Có hook khác nhau | như trên | thêm phần § 5.3 |

- Ba nút: `Use as one`, `Keep separate`, `Cancel`. Tiêu điểm đặt ở `Cancel`, nên bấm Enter theo phản xạ hay `Esc` đều không đổi gì.
- `Use as one`: nối, không ghim, tên được lưu của dự án giữ nguyên.
- `Keep separate`: nhớ cặp này là hai máy, rồi đổi host như hôm nay.
- `Cancel` hoặc `Esc`: không đổi gì, ô chọn trở về tên cũ, lần sau chọn lại thì hỏi lại. `DialogHost.vue` hiện chỉ có hai nút, nên thêm nút thứ ba (`showDenyButton` của SweetAlert2) và trả thêm `denied`.
- Trong Project Settings, câu trả lời nằm trong bản nháp: `Save` mới ghi liên kết hoặc đổi host, `Cancel` của hộp Settings bỏ hết.

### 5.2. Hằng ngày

Ô chọn của một dự án trên máy có liên kết:

````text
akicloud + linuxlan (all their projects)
    linuxlan (auto)        ← "auto" khi app chưa đi lần nào
    akicloud only
    linuxlan only
otherserver
````

- Dòng tên máy là tiêu đề nhóm, không chọn được. Chọn `(auto)` xoá ghim, chọn `… only` ghim tên đó.
- Dự án đang ở `otherserver` chọn một dòng của máy này: tên được lưu là tên trong liên kết mà dự án đã có hook, không có thì tên vừa ghim, không có nữa thì tên đầu của liên kết. Dự án đã ở trong máy này thì tên được lưu không đổi. `deploy.host` theo cùng một luật.
- Tooltip khi tự chọn: `One computer: akicloud + linuxlan. Auto, last used linuxlan. A choice here applies to all its projects.` Khi ghim: `Pinned to linuxlan for all projects on this computer.`
- Bấm STOP khi app còn đang chọn đường hay xem trước thì không file nào được gửi: `Stopped before anything was sent`.
- Đổi lựa chọn hiện `All akicloud + linuxlan projects now use linuxlan only.` hoặc `All akicloud + linuxlan projects now pick the route automatically.` Lựa chọn này không đụng tới dữ liệu, hook hay số đếm.
- Ô chọn ở Project Settings, usage, statusline, allowlist và deploy liệt kê **máy**, mỗi máy một dòng.
- Nhật ký của mỗi lần đồng bộ trên máy có liên kết có một dòng `>>> ROUTE: akicloud (linuxlan: no answer)`. Mọi câu xác nhận gọi đúng tên sẽ đi.

### 5.3. Hook khi nối

- Nối không đụng tới hook của dự án nào: bộ đang dùng vẫn là bộ đang dùng, và từ đó đổi đường không còn làm mất hook.
- Dự án mà hai tên đang giữ hai bộ khác nhau, kể cả một bên rỗng, được nêu trong hộp thoại: `Different hooks are saved for: A, B. The current ones stay. Change them in Project Settings.` Dưới mỗi tên là hai bộ lệnh, bộ đang dùng trước. Tối đa ba dự án rồi `and N more`.
- Bộ không dùng vẫn nằm trong `targets` như hôm nay.

### 5.4. Đổi ý

Hộp SSH Config có thêm một nút biểu tượng ở chân hộp, title `Same computer…`, chỉ hiện khi có gì để nói: một liên kết, một cặp đã nói là hai máy, hoặc một cặp chưa hỏi mà chung khóa máy chủ. Nó mở danh sách:

- `akicloud, linuxlan: same host key` → `Use as one`, chạy § 3.2 rồi hiện câu hỏi ở § 5.1. Đây là lối vào cho người đã có sẵn hai tên từ trước. Ở đây không ai vừa chọn tên nào, nên § 3.2 thử cả hai chiều: tên nào trả lời thì là `C`, tên im là `S`.
- `akicloud + linuxlan: one computer` → `Separate`, xong ngay, vì nối lại được bất cứ lúc nào.
- `staging, staging-clone: kept separate` → `Use as one`, như trên.
- Cả hai chiều đều không nhận ra được: `linuxlan did not answer as the same computer. Try again when both names work.`

Chữ đang gõ dở trong hộp SSH Config không bị mất.

### 5.5. Khi hỏng

| Lỗi | Câu hiện ra |
|---|---|
| Đường được ghim im | `linuxlan did not answer. Set the host to auto to try akicloud.` |
| Đường được ghim là máy khác | `linuxlan has a different host key here. Nothing was sent. Check which network you are on.` |
| Đường được ghim chưa được chấp nhận khóa dưới tên của nó | `linuxlan and akicloud have no host key in common in known_hosts. Nothing was sent. Connect to linuxlan once with ssh, set the host to auto, or separate the names in SSH Config if they are two computers.` |
| Đường được ghim nay dùng tài khoản khác | `linuxlan logs in as another user now. Nothing was sent. Set the host to auto, or separate the names in SSH Config.` |
| Tự chọn, một tên trong liên kết không còn chung khóa đã ghi với tên được lưu | Đi đường còn lại, và nhắc một lần mỗi cặp cho tới khi thoát app: `linuxlan and akicloud no longer share a host key. Separate them in SSH Config if they are two computers.` Tên im hay máy lạ ở địa chỉ nội bộ là chuyện thường khi ra đường nên chỉ nằm ở dòng `ROUTE` |
| Tự chọn mà không tên nào trả lời | Lỗi của `ssh` như hôm nay, sau dòng `>>> ROUTE: akicloud (linuxlan: no answer)` trong nhật ký |

Điện thoại thấy cùng câu và làm được cùng việc, qua cơ chế hộp thoại và hành động sẵn có.

## 6. An toàn: khi liên kết sai

| Hành động có thể phá | Cái chặn | Ca kiểm |
|---|---|---|
| Đi nhầm sang máy khác qua tên thứ hai | phải qua cả hai bước § 3.1, nhiều nhất 20 giây trước thao tác | hai `sshd` khác khóa: tên trỏ tới máy lạ không bao giờ được chọn |
| Mirror PUSH/PULL (`--delete`) | xem trước và chạy dùng cùng một tên; danh sách file sống; gõ tên dự án | xem trước và `run_sync` nhận cùng tên |
| PUSH sang máy mới dùng lại tên cũ | lịch sử của tên kia chỉ được dùng khi hai tên còn chung khóa (§ 4.2), nên dự án chưa từng đồng bộ dưới tên của chính nó được hỏi `First PUSH`; mọi trường hợp đều có lời nhắc ở § 5.5 | một tên trỏ sang máy khác khóa: không mượn được lịch sử |
| Hook và deploy từ xa | tên trong câu xác nhận là tên sẽ đi | câu xác nhận mang tên đường |
| Xoá profile ở AIObox | § 7.1 | hai bản ghi, một thư mục |

**Rủi ro được chấp nhận, có điều kiện mở lại**

| Rủi ro | Vì sao chấp nhận | Mở lại khi |
|---|---|---|
| Máy nhân bản giữ nguyên khóa xuất hiện ở địa chỉ thứ hai **sau khi** đã nối | Kém hơn hôm nay ở một điểm: hôm nay đổi sang tên chưa từng đồng bộ thì app hỏi, còn sau khi nối thì app có thể đi thẳng tới bản sao ở địa chỉ nội bộ. Bản sao mang cùng nội dung lúc chép, và tên đường có trong nhật ký và mọi câu xác nhận. Tách ra là hết | có người chuyển máy chủ bằng cách chép ổ đĩa rồi để cả hai cùng chạy |
| Người dùng nối khi tên kia đang im | Nhiều router không cho máy trong nhà gọi ra địa chỉ công cộng của chính nó, nên có người không bao giờ có lúc cả hai cùng trả lời. Tên vừa chọn đã chứng minh đúng khóa, và câu hỏi nói rõ là chưa xác nhận | có báo cáo nối nhầm |
| Tên được lưu bị trỏ sang máy khác, và dự án đã từng đồng bộ thành công dưới tên đó | Hôm nay đã như vậy khi chưa có liên kết: `ssh` hỏi khóa mới, còn app coi tên là máy. Lời nhắc ở § 5.5 là phần hơn hôm nay | có người đẩy nhầm máy vì chuyện này |
| Kết nối dùng chung (`ControlMaster`) mở sẵn tới máy cũ đúng lúc địa chỉ đổi chủ | Hôm nay đã như vậy với mọi lệnh `ssh`; phải trùng cả hai việc trong vài phút | có người gặp thật |
| Đổi mạng trong 20 giây sau một lần chọn đường | `ssh` vẫn kiểm khóa của tên đang đi nên máy lạ bị từ chối; thao tác báo lỗi, bấm lại là đúng | người dùng thấy phiền |

## 7. AIObox

`HostRecord` đã là "máy" với `id` ổn định, nên AIObox không cần file mới.

### 7.1. Làm trước, phát hành trước: không xoá thư mục của profile khác

`remove_profile` chỉ xoá thư mục từ xa khi **không còn bản ghi profile nào khác, trên bất kỳ host nào, có cùng `remote_folder()`**. Tên thư mục là duy nhất cho mỗi profile, nên không so `remote_profiles_dir`: `~/x` và đường dẫn đầy đủ là một chỗ mà khác chữ.

- Còn một bản ghi như vậy: giữ thư mục, chỉ gỡ khỏi app, báo `Removed from AIObox. The folder stays on <host>: "<name>" may use it.`
- Không so khóa, không so tài khoản, không hỏi máy từ xa: hai khóa khác nhau không chứng minh được là hai máy. Cái giá là đôi khi để lại một thư mục thừa trên máy từ xa, có báo rõ.
- Phép kiểm không dựa vào trường mới nào, nên không phụ thuộc phần còn lại của kế hoạch.
- Phải ra **trước** một bản phát hành so với § 7.2: người dùng lùi bản vẫn còn phép chặn.

### 7.2. Một host, nhiều địa chỉ

| Trường mới trên `HostRecord` | Nghĩa |
|---|---|
| `other_targets: Vec<String>` | các đường khác tới máy này |
| `use_target: String` | rỗng là tự chọn, có giá trị là ghim |
| `merged_into: Option<String>` | host này đã nhập vào host kia, ẩn khỏi danh sách |

- Mọi trường có `#[serde(default)]`. `upsert_sync_at` thay cả bản ghi bằng bản nháp, nên `normalize_draft` và `domain/remoteHost.ts` phải mang các trường này theo, không thì một lần sửa host là mất.
- `host/ssh.rs` chọn đường theo § 3.3 với `S = ssh_target`, một lần cho mỗi lần nối. Trong lúc đang nối, mọi `run_ssh_script` của phiên đó dùng đúng đường đã mở. `forward_port` trả lại đường đã dùng, bản ghi phiên giữ nó, `cancel_forward` và `close_master` dùng đúng nó. Trên Windows tiến trình con được tra theo `(ssh_target, local_port)`, nên hủy bằng tên khác là để sót tiến trình.
- `base_ssh_args` là một chỗ dựng lệnh duy nhất và có `StrictHostKeyChecking=accept-new`, tức một địa chỉ lạ được chấp nhận ngay. Vì vậy khi đi bằng địa chỉ phụ, nó thêm `HostKeyAlias` và `UserKnownHostsFile` của `S`: mọi kết nối của AIObox tới máy này đều bị kiểm theo khóa của `S`.
- Đang nối thì không đổi đường. Đổi đường chỉ xảy ra ở lần nối lại, sau khi hủy đường cũ.

### 7.3. Lưu một địa chỉ của máy đã có

`Save` hoặc `Test` một địa chỉ mà § 3.2 nhận ra là máy đã lưu: `This is the same computer as <label>.` với hai nút `Add as another address` và `They are different`.

### 7.4. Đã lỡ có hai host cho một máy

- Mở trang quản lý host là app so hồ sơ mọi cặp host (§ 3.1 bước 1, không dùng mạng). Cặp chung khóa hiện trên thẻ: `Same computer as <label>?` với nút `Use as one`, bấm mới chạy § 3.2. Trước khi nhập, hiện các khác biệt về chế độ hiển thị, chính sách khi thoát và thư mục profile. Khác thư mục profile thì không cho nhập.
- Nhập: mỗi profile của host thứ hai trỏ sang host thứ nhất và nhớ `previous_host_id`; địa chỉ của nó vào `other_targets`; bản ghi host thứ hai ở lại với `merged_into`. `Separate` trả mọi thứ về.
- Hai profile cùng một thư mục: **không ẩn, không tự gộp**, vì mỗi bên có số `P`, ghi chú, proxy và phiên đăng nhập riêng. Cả hai hiện `Same folder as "<name>"`, và người dùng tự gỡ một bên. § 7.1 bảo đảm gỡ không xoá thư mục.

### 7.5. Hiển thị

Nhãn host có tooltip `<label> · connected via linuxlan`. Thông báo nối lại: `Re-attached 4 profiles on <label> via akicloud.` Lỗi dùng câu ở § 5.5 với tên địa chỉ của AIObox.

## 8. Nhớ cửa sổ

### 8.1. Vì sao đang sai ở Aki Dev Sync

Ô `remember` tắt sẵn. Khi bật, app chỉ chụp kích thước lúc bấm một preset hoặc lúc bật ô; kéo tay không được ghi. Lúc mở lại, app ép cửa sổ vào gọn trong một màn hình.

### 8.2. Hành vi đúng

Mở app lên là cửa sổ ở **đúng chỗ, đúng cỡ** như lúc thoát, dù thoát bằng cách nào.

- File `window.json` trong thư mục dữ liệu của app: `{ "x", "y", "width", "height", "fullscreen" }`, đơn vị điểm của macOS. Vị trí và cỡ chia cho tỉ lệ của chính cửa sổ, đọc trong cùng một lần xử lý sự kiện, nên đúng cả khi hai màn hình khác tỉ lệ.
- **Ghi ngay ở mỗi lần cửa sổ đổi chỗ hoặc đổi cỡ** (ghi file tạm rồi đổi tên, bỏ qua khi số không đổi). Không ghi lúc thoát: Cmd+Q trên macOS không báo đóng cửa sổ, và `killall` hay app sập thì không báo gì.
- Đang toàn màn hình thì chỉ ghi cờ, giữ khung bình thường trước đó. Các sự kiện macOS bắn ra giữa lúc phóng vào hay thu ra không được ghi đè khung đó.
- Thu nhỏ xuống Dock, cỡ nhỏ hơn cỡ tối thiểu hay số không hợp lệ thì không ghi. Stage Manager dời cửa sổ thì ghi như người dùng dời: chỗ cuối cùng trên màn hình là chỗ được nhớ.
- Cửa sổ được **tạo ra ở đúng khung** đã lưu: `"create": false` trong `tauri.conf.json`, rồi `setup` dựng từ cấu hình đó với `x`, `y`, `width`, `height`. Không có lúc nào hiện sai chỗ rồi nhảy.
- Đặt y nguyên, kể cả khi lửng ra ngoài mép hay nằm vắt hai màn hình. Ngoại lệ duy nhất: không còn mảng thanh tiêu đề nào từ 60 × 20 điểm trở lên trên bất kỳ màn hình nào đang nối (ví dụ đã rút màn hình rời), khi đó giữ cỡ và đặt giữa màn hình chính.
- File thiếu hoặc hỏng: mở ở cỡ mặc định, không báo lỗi.
- Bỏ ô `remember`, `captureBounds`, `restoreView`, `savedBounds` và các bản giả cho điện thoại. Hai khóa `aki-devsync-remember-view` và `aki-devsync-window-bounds-pt` trong `localStorage` được dọn qua `LEGACY_KEYS`.
- Preset, `F1`, `F2`, `F3`, `F12` và cách tô sáng trong menu giữ nguyên như `docs/feat/window-presets.md` § 1 và § 3.

`Decided:` tự viết khoảng một file Rust · `because` plugin `window-state` chính thức chỉ ghi khi nhận sự kiện thoát, lưu theo pixel vật lý và dùng một thư mục chung cho bản dev và bản phát hành · `rejected` plugin đó, và `setFrameAutosaveName` của AppKit vì chỉ có trên macOS và tự chỉnh khung theo luật không được ghi ra · `reopen if` plugin đổi sang ghi liên tục.

### 8.3. Các dự án khác

| Dự án | Tình trạng | Việc |
|---|---|---|
| UNIDOC Tauri | Không có luật nào về nhớ cửa sổ | Thêm `STANDARD.md` § 1.8 với đúng hành vi § 8.2 |
| UNIDOC Web | Trang web không sở hữu cửa sổ trình duyệt | Không có gì |
| AIObox | Có nhớ, nhưng còn tám chỗ chưa đúng | Đã ghim trong `.akidevsync/notes.json` của repo đó (`task-1798059385209`), liệt kê đủ tám chỗ; phiên AIObox làm |

## 9. Hiệu năng và ca kiểm

| Việc | Chi phí | Lặp lại |
|---|---|---|
| Tên không có liên kết | 0 | mọi lúc |
| So hồ sơ hai tên | khoảng 20 ms | mỗi lần hỏi |
| Đổi một dự án sang máy không liên quan | thêm khoảng 20 ms, không dùng mạng | mỗi lần đổi host |
| Chọn đường khi ở nhà | một lần đăng nhập trong mạng nhà, khoảng 0,3 giây | tối đa 3 lần mỗi phút cho một máy |
| Chọn đường khi ngoài đường | một lần đăng nhập qua internet, khoảng 0,5 đến 1 giây | như trên |
| Mất mạng hẳn | thêm tối đa 5 giây trước lỗi của `ssh` | mỗi lần bấm |
| Đọc lịch sử của máy có liên kết | thêm khoảng 20 ms, không dùng mạng | mỗi lần kiểm hoặc đồng bộ |
| Mở hộp SSH Config | dưới 0,2 giây cho 20 tên, chạy ngầm | mỗi lần mở |
| Ghi khung cửa sổ | một file khoảng 100 byte | mỗi lần cửa sổ đổi |

**Ca kiểm chung cho hai app**

1. Nội bộ và công cộng cùng qua được: chọn nội bộ. Nội bộ im: chọn công cộng. Nội bộ qua sau công cộng dưới 300 ms: chọn nội bộ.
2. Nội bộ sai khóa, công cộng đúng: chọn công cộng, ghi lý do.
3. Không tên nào qua được: trả tên được lưu, không báo lỗi thay cho `ssh`.
4. Ghim tên khác mà im hoặc sai khóa: lỗi, không tự sang đường kia. Ghim tên được lưu: không có phép hỏi thử nào.
5. Khác tài khoản, hoặc hồ sơ không chung khóa: tên đó bị bỏ qua khi tự chọn mà không tạo kết nối nào, là lỗi khi được ghim.
6. Dựng đúng khóa tra từ `ssh -G`: có `hostkeyalias`, cổng khác 22, cổng 22. Đọc đúng khóa từ `ssh-keygen -F`: file đã băm, bỏ `@cert-authority` và dòng đại diện.
7. Một tên trong liên kết đổi sang khóa khác: không còn là đường, và lịch sử của nó không còn được dùng.

**Riêng Aki Dev Sync:** đi bằng tên kia thì `last_sync.json` vẫn nằm dưới tên được lưu; mốc mới nhất trong hai tên được chọn, dự án thứ hai không đổi một byte; lần đồng bộ hỏng mới nhất không che lần thành công trước đó của tên kia; `run_sync` nhận tên đường còn dự án lưu xuống vẫn giữ tên cũ; đổi tên và xoá tên trong SSH config; một tên không vào được hai liên kết; file hỏng không bị ghi đè; tách xong mỗi tên đọc lại dữ liệu của mình; nối không đổi hook của dự án nào; mời deploy khi `deploy.host` là tên kia của cùng máy; khung cửa sổ: giữ nguyên khi lửng mép, về giữa khi màn hình đã rút.

## 10. Không làm, và rác phát sinh

**Không làm:** thực thể máy; chuyển dữ liệu cũ; theo dõi thay đổi mạng; ghi nhớ mạng; thư viện dùng chung giữa hai app; lưu kết quả dò ra đĩa; tự quét mọi cặp tên lúc mở app; sắp thứ tự tên theo địa chỉ công cộng hay nội bộ; tự nối khi đổi tên trong SSH config (đổi tên chưa chứng minh là cùng máy); nén theo từng đường; gộp hay chép hook; đổi khóa của các khóa chờ và bộ nhớ đệm trong tiến trình; mang khung cửa sổ cũ sang (khung đó là của lần bấm preset cuối, không phải lần thoát cuối).

**Dọn trong cùng lần sửa:** hai bản `hostOptions` giống hệt nhau trong `ClaudeSettingModal.vue` và `GeminiAllowlistModal.vue` thành một danh sách máy; toàn bộ phần `remember` ở § 8.2.

| File sinh ra | Khi nào mất |
|---|---|
| `ssh-links.json` | cùng thư mục dữ liệu app. Liên kết cuối cùng được tách thì còn khung rỗng |
| `window.json` | cùng thư mục dữ liệu app |

## 11. Quyết định

- `Decided:` tự chọn đường, kèm một lần bấm để ghim cho cả máy · `because` người dùng bấm `linuxlan` vẫn được đúng điều họ bấm, còn phần chạy nền không cần ai bấm · `rejected` chỉ ghim tay (ghế cắt giảm đề nghị, ít mã hơn) · `reopen if` việc dò làm chậm thấy rõ hoặc chọn sai đường khi dùng thật.
- `Decided:` so hồ sơ trước, rồi hỏi thử bằng chính `ssh`, tuỳ chọn chỉ nằm trong phép hỏi thử · `because` một phép hỏi vừa nhận ra, vừa chọn đường, vừa chứng minh đúng máy, và không đụng tám chỗ dựng lệnh · `rejected` `ssh-keyscan` (đã thử, trượt), ghim khóa vào mọi lệnh · `reopen if` có người gặp một trong hai rủi ro `ControlMaster` hoặc đổi mạng ở § 6.
- `Decided:` tên được lưu không bao giờ bị chặn · `because` ai vào được bằng tên đó hôm nay thì ngày mai vẫn vào được · `rejected` dừng khi hồ sơ hai tên lệch nhau · `reopen if` không có.
- `Decided:` JS chọn đường, Rust nhận tên · `because` chỗ quên gọi vẫn chạy như hôm nay, và lịch sử vẫn có một người ghi · `rejected` kiểu `Route` bắt buộc trong Rust, phải sửa mọi hàm từ xa · `reopen if` xuất hiện nơi gọi `ssh` do Rust tự khởi động.
- `Decided:` lịch sử đi kèm phép so khóa, tính lại mỗi lần đọc · `because` tên bị trỏ sang máy khác là chuyện thường, và bỏ câu hỏi `First PUSH` lúc đó là ghi đè nhầm máy · `rejected` tin liên kết mãi mãi · `reopen if` không có.
- `Decided:` nối không đụng tới hook · `because` chép hook là ghi vào bản ghi cũ và không tách lại được · `rejected` tự lấy bộ có hook thay cho bộ rỗng · `reopen if` người dùng phải gõ lại hook sau khi nối.
- `Decided:` vẫn hỏi khi tên cũ im, miễn tên vừa chọn đã chứng minh đúng khóa · `because` có mạng nhà không bao giờ thấy cả hai cùng lúc · `rejected` chỉ cho nối khi cả hai trả lời (ghế dữ liệu đề nghị) · `reopen if` có báo cáo nối nhầm.
- `Decided:` giữ `F2` và cách tô sáng preset như tài liệu · `because` `docs/feat/window-presets.md` § 3 nêu lý do không đo bề rộng thật · `rejected` đo bề rộng thật (ghế trải nghiệm đề nghị) · `reopen if` chủ dự án đổi luật đó.

## 12. Việc của Aki Dev Sync

Mỗi nhóm tự đứng được và có kiểm chứng riêng. Không ô nào bao gồm commit hay phát hành.

**A. Nhớ cửa sổ**
- [x] `window_state.rs`: đọc, ghi, đặt khung; `"create": false`; dựng cửa sổ trong `setup`
- [x] Bỏ `remember` khỏi `useAppWindow.js` và `AppHeader.vue`, dọn khóa cũ
- [x] Một lần chạy thật trên bản dev ẩn: đổi khung, thoát, mở lại, khung bằng nhau

**B. Liên kết và chọn đường (Rust)**
- [x] `ssh_links.rs` và `ssh_route.rs` cùng ca kiểm § 9
- [x] `sync_state.rs`: hai hàm đọc mốc chung; bốn chỗ gọi trong `sync.rs`

**C. Giao diện**
- [x] `sshLinksPure.js`, `useSshLinks.js`, `sshStore.js`, ca kiểm `node --test`
- [x] Mọi nơi gọi ở § 4.4; danh sách lệnh điện thoại được gọi (`hostInvoke.js`)
- [x] Ô chọn, hộp thoại, nút `Same computer…`, câu lỗi (§ 5); `DialogHost.vue` có nút thứ ba
- [x] Mời deploy theo máy; đổi tên và xoá tên trong SSH config (`applySshHostsChange`)

**D. Đóng**
- [x] `cargo test`, `node --test`, bản đóng gói macOS dựng được, lệnh và mã thoát ghi ở § 14
- [x] Tài liệu: `docs/feat/window-presets.md` § 2 và § 4, `docs/feat/sync-flow.md`, `docs/feat/project-table.md`, `docs/feat/deploy.md`, `docs/arch/settings-and-state.md`, `docs/research/sync-host-safety.md` (một mục bổ sung: `First PUSH` và mời deploy nay tính theo máy), `README.md`, `IntroModal.vue`, `CHANGELOG.md`
- [x] Việc ghim về cửa sổ trong `.akidevsync/notes.json` của AIObox
- [x] UNIDOC Tauri `STANDARD.md` § 1.8
- [x] Một ghế ngoài phản biện bản sửa

## 13. Việc của AIObox

Theo dõi ở bản trong repo AIObox. Ở đây chỉ liệt kê để biết thứ tự.

**Phát hành trước**
- § 7.1: `remove_profile` không xoá thư mục mà bản ghi khác có thể đang dùng, kèm ca kiểm hai bản ghi một thư mục
- Nhớ cửa sổ có việc ghim riêng (`task-1798059385209`), không phụ thuộc kế hoạch này

**Sau đó**
- § 7.2: trường mới, mang qua `normalize_draft` và `domain/remoteHost.ts`, chọn đường, hủy đúng đường đã mở (macOS, Windows, Linux)
- § 7.3 và § 7.4: nhận ra khi lưu, nhập hai host đã có, tách ra
- § 7.5 và `shared/guide/aiobox.md`
- Ca kiểm chung § 9

## 14. Hồ sơ

- Hội đồng sáu ghế, 24/12/2026: cấu trúc, đường đi và cửa sổ, dữ liệu, cắt giảm, trải nghiệm, phản biện. Hai vòng chấm thiết kế, hai vòng thử trên `sshd` riêng, hai vòng phản biện bản này; vòng đầu bác bản nháp, vòng sau cho qua kèm ba điều kiện đã sửa ở § 3.4, § 4.2 và § 5.4. Vòng đầu làm đổi § 2, § 3.3, § 4.2, § 5 và § 7.1.
- Đã đo trên OpenSSH 9.6p1 (Linux): `ssh -G` 4,1 ms; `ssh-keygen -F` 4,7 ms trên file băm 503 dòng; một lần đăng nhập `ssh` khoảng 0,3 giây trên chính máy đó; phân giải một tên `.local` không tồn tại 5,0 giây. Trên hai `sshd` riêng, § 3.1 nhận đúng máy qua địa chỉ thứ hai và từ chối máy khác, kể cả khi máy khác đã được tin dưới tên của nó, và với `known_hosts` đã băm. Chưa đo trên macOS và trên mạng thật.
- Kiểm trên Mac, 24/12/2026: `node --test` cả bộ `scripts/tests` 74/74, mã thoát 0 (Node 25.2.1); `npm run build` mã thoát 0; sau khi cài lại Rust 1.91.1 và Node 22.24.0: `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` đạt 428/428 (1 ignored `rehearse_migration_against_a_real_devsync_copy`, 0 fail, mã thoát 0, không rác temp); `NO_REVEAL=1 npm run build:rmaa` đạt mã thoát 0 (`src-tauri/target/aarch64-apple-darwin/release/bundle/macos/Aki Dev Sync.app`).
- Chạy thật trên Mac bằng bản dev ẩn (`npm run dev:agent` + `npm run ctl`, `aki.devsync.dev`, `~/.aki/devsync-dev`), 24/12/2026: khung tuỳ ý `(137, 89, 612, 543)` ghi ngay vào `window.json` và khôi phục đúng nguyên sau `SIGKILL`; khung lửng mép `(-120, 95, 612, 543)` khôi phục đúng nguyên không bị kẹp sau `SIGKILL`; không còn ô `remember` và đã xoá các khóa `localStorage` cũ. Trên OpenSSH macOS và mạng LAN thật: `ssh_candidates` tìm đúng `[["akicloud", "linuxlan"]]`; `compare_ssh_names("akicloud", "linuxlan")` trả `verdict: "same"`; `resolve_route("akicloud")` tự chọn `via: "linuxlan"`, ghim `akicloud` trả `via: "akicloud"`. App đang chạy (`/Applications/Aki Dev Sync.app`) không bị ảnh hưởng.
- Kiểm trên Linux: ca kiểm Rust của `ssh_links`, `ssh_route`, `sync_state`, `window_state` 16/16, mã thoát 0; 26/26 ca chạy thật với ba `sshd` riêng, mã thoát 0; `cargo check --locked --tests --target aarch64-apple-darwin` mã thoát 0, không cảnh báo; `cargo clippy --locked --target aarch64-apple-darwin` mã thoát 0, hai cảnh báo ở file không đụng tới; `audit-ui-architecture.mjs` và `lint-simpleview-boundary.js` mã thoát 0. Giao diện được đi thử trên nền Rust giả lập, 17/17 ca, các ca của lỗi đã sửa đều đỏ trên bản trước.
- Ghế ngoài phản biện bản sửa hai vòng. Vòng đầu bác: đổi host giữa lúc đồng bộ ghi lịch sử nhầm host, `STOP` trước lúc gửi không dừng, mời deploy theo tên đã trỏ sang máy khác, file liên kết vừa sửa tay bị ghi đè. Vòng sau cho qua kèm hai điều kiện (số đếm của host mới, lời nhắc khi hai tên hết chung khóa), đã sửa và có ca kiểm.
- Chi phí, mỗi lượt gọi đếm một lần: 12 ghế và người làm hết 6,6 triệu token vào, 60,1 triệu đọc từ bộ đệm, 0,8 triệu ra; phiên điều phối 3,1, 43,6 và 0,4 triệu. `council_cost.py` in ra số cao gấp ba tới năm lần vì cộng lại cùng một lượt gọi trên mỗi dòng nhật ký.
- Chưa chứng minh vật lý: toàn màn hình thật, hai màn hình rời, thoát bằng `⌘Q` trên cửa sổ hiển thị, và điều khiển từ điện thoại (bản dev ẩn đã chứng minh khôi phục khung thường, khung lửng mép sau ép thoát và chọn đường LAN trên macOS).
