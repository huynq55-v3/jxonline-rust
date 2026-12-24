---
status: done
type: task
priority: 3
parent: zgnt
deps: [lb1t]
owner: hvhai
---

# [Art] Nâng cấp tường thành và chòi đá ở Chu Tiên Trấn

## Bối cảnh

Tường đá và chòi đá bao quanh trấn xuất hiện khoảng 300 lần trong trấn. `wall025石头墙2` có ở 24 map, `wall024石头墙1` có ở 19 map, trong đó có Ba Lăng Huyện.

## Việc cần làm

Theo thiết kế chung của epic `zgnt` và `tools/art/prompts/upgrade-res.md`.

Trong `游戏资源/美术图素/城市/通用/室外/室外墙壁/`:

- `墙壁/wall024石头墙1/(45).spr`, `墙壁/wall024石头墙1/(135).spr`
- `墙壁/wall025石头墙2/(45).spr`, `墙壁/wall025石头墙2/(135).spr`
- `门头/wall024石头墙1/psd(fz)/左门1.spr`, `右门1.spr`
- `门头/wall025石头墙2/psd(fz)/左门1.spr`, `右门1.spr`, và `门头/wall025石头墙2/tga.spr`

Các đoạn tường phải nối liền nhau ở cả hai hướng.

## Hoàn thành khi

- [x] Khung, điểm đặt, số khung hình của mọi file giống hình gốc và các phần ghép vẫn khớp trên map 100.
- [x] `cargo test -p client new_res` đạt.
- [x] Người dùng đã so sánh hình cũ và mới, và đồng ý.

## Ngoài phạm vi

Hàng rào tre `wall026`, hàng rào gỗ `wall028`, tượng quan văn và quan võ.
