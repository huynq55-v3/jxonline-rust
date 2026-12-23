---
status: open
type: task
priority: 2
parent: 0uix
deps: []
owner:
---

# [Client/Server] Hiệu ứng choáng (vòng trên đầu + đứng yên) và kiểm tra màu băng sát

## Bối cảnh

Server (`bins/gameserver/src/listen/mod.rs`, `role_status_flags`) đã gửi đủ 3 bit trạng thái cho NPC và người chơi:
- Bit `1`: trúng độc (`poison_ticks > 0`)
- Bit `2`: dính băng sát / làm chậm (`now < slow_until`)
- Bit `4`: choáng (`now < stun_until`)

Tuy nhiên phía client (`bins/client/src/main.rs`) hiện chỉ đổi màu cho bit `1` (độc xanh đậm `0.18, 0.24, 0.18`) và bit `2` (băng xanh dương `0.65, 0.85, 1.0`), **bỏ qua hoàn toàn bit `4` (choáng)** — chưa vẽ vòng choáng xoay trên đầu và chưa khóa chuyển động/hoạt ảnh khi choáng.

## Kết quả RE từ `jx_linux_y` (6.0 Bạch Kim)

- `KNpc::ProcessState` (`0x0809f6f0`):
  - **Băng sát (`m_FreezeState.nTime`):** mỗi frame giảm 1; ở các frame lẻ trả `nRet = 1` (bỏ qua xử lý hành động frame đó → giảm tốc độ chạy/đánh còn 1/2).
  - **Choáng (`m_StunState.nTime`):** mỗi frame giảm 1; luôn trả `nRet = 1` (dừng hoàn toàn di chuyển, xuất chiêu và hành động cho tới khi hết thời gian).
- **Sprite hiệu ứng choáng gốc:** trong `settings/npcres/状态图形对照表.txt` của SHXT 2006 đã có sẵn:
  - `Status50`: `\spr\skill\补充\mag_spe_眩晕.spr` (vị trí `Head`, `Loop`, 10 frame, tốc độ 10 fps).

## Việc cần làm

1. **Choáng (bit `4` — `stun_until`):**
   - Client vẽ sprite `Status50` (`\spr\skill\补充\mag_spe_眩晕.spr`) lặp vòng trên đầu nhân vật mình, người chơi khác và NPC khi `(status_flags & 4) != 0`.
   - Khi đang choáng, đứng yên hoạt ảnh (`Stand`), không gửi lệnh di chuyển/tấn công từ client; server xác nhận chặn di chuyển/đánh trong lúc `now < stun_until` (đối chiếu `KNpc::ProcessState` `0x0809f6f0`).
2. **Băng sát (bit `2` — `slow_until`):**
   - Kiểm tra lại màu tint băng sát trên client (hiện đang là xanh dương `0.65, 0.85, 1.0` ở 3 nơi: NPC, nhân vật mình, người chơi khác). Đối chiếu với client gốc VNG/SHXT nếu màu gốc là xanh hay vàng để thống nhất 1 màu duy nhất.
   - Đảm bảo khi dính băng sát, tốc độ di chuyển/hoạt ảnh giảm đúng 1/2 theo `KNpc::ProcessState` (`m_FreezeState`).
3. Ghi lại `KNpc::ProcessState` (`0x0809f6f0`) vào `RE.md` nếu chưa có.

## Hoàn thành khi

- [ ] NPC, nhân vật mình và người chơi khác khi bị choáng (bit `4`) hiện vòng `\spr\skill\补充\mag_spe_眩晕.spr` trên đầu và đứng yên cho tới khi hết choáng.
- [ ] Bị choáng thì không thể di chuyển hoặc xuất chiêu (cả phía server lẫn client), có test phía server.
- [ ] Băng sát (bit `2`) thống nhất màu tint và giảm đúng 1/2 tốc độ hành động theo `KNpc::ProcessState` (`0x0809f6f0`).
- [ ] `RE.md` có ghi chú `KNpc::ProcessState` (`0x0809f6f0`).

## Ngoài phạm vi

- Công thức tính thời gian làm chậm băng sát (`7hc7`).
- Phản đòn / bùa / `DoHurt` (`c3t3`).
