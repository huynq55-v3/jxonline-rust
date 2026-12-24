---
status: done
type: task
priority: 3
parent: zgnt
deps: [64z1]
owner: hvhai
---

# [Art] Nâng cấp ba cầu đá song song ở Chu Tiên Trấn

## Bối cảnh

Ba cầu đá song song bắc qua kênh ở trung tâm trấn, quanh `52000,50560`. Hình gốc có mặt cầu lát đá, ba vòm, lan can và tháp nhỏ ở đầu cầu. Cầu và lan can có ở 3 map, tháp đầu cầu có ở các map dùng `building045` (5 map).

## Việc cần làm

Theo thiết kế chung của epic `zgnt` và `tools/art/prompts/upgrade-res.md`.

| File trong `游戏资源/美术图素/城市/通用/室外/桥(fz)/` | Phần |
|---|---|
| `building053/平行/a1.spr` | Thân cầu, một khung 570x374, bị cắt chéo ở đầu giáp bờ |
| `building053/垂直/a2.spr` | Trụ lan can |
| `building053/垂直/b3.spr` | Tấm lan can |
| `building053/垂直/a3.spr` | Tấm lan can kiểu khác. Map 100 không dùng, nhưng làm cùng để map Thúy Yên không lẫn hình cũ và mới |
| `building045/垂直/d.spr` | Tháp đầu cầu: khung 0 là nửa trái, khung 1 là nửa phải và bóng, khung 2 là hình đen |

Script: `tools/art/res/map/shi-qiao.py`.

## Hoàn thành khi

- [x] Khung, điểm đặt, số khung hình của mọi file giống hình gốc và các phần ghép vẫn khớp trên map 100.
- [x] `cargo test -p client new_res` đạt.
- [x] Người dùng đã so sánh hình cũ và mới, và đồng ý.

## Ngoài phạm vi

Hai cầu vòm `building045`, bờ kè, lan can bờ kênh, mặt nước.
