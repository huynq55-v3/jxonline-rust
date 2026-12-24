---
status: done
type: task
priority: 4
parent: wob0
deps: []
owner: hvhai
---

# [Art] Nâng cấp cây tán lớn ở Chu Tiên Trấn

## Bối cảnh

Khu trấn có khoảng 40 cây tán lớn còn là hình gốc. Ba file bồ đề có hơn 1.600 cây trên cả map 100.

## Việc cần làm

Theo thiết kế chung của epic `zgnt` và `tools/art/prompts/upgrade-res.md`. Mọi đường dẫn nằm trong `游戏资源/美术图素/`, trừ chỗ ghi khác.

- `城市/两湖/室外/树木/菩提树1.spr`, `菩提树2.spr`, `菩提树3.spr` (cây bồ đề)
- `城市/西南/室外/树木/大橡树/1.spr`, `城市/西南/室外/树木/橡树/4.spr` (cây sồi)
- `城市/西南/室外/树木/小叶果树/3.spr` (cây quả lá nhỏ)

Thêm vào `tools/art/res/map/shu-mu.py`, dùng hàm `grown()`.

## Hoàn thành khi

- [x] Khung, điểm đặt, số khung hình của mọi file giống hình gốc.
- [x] `cargo test -p client new_res` đạt.
- [x] Người dùng đã so sánh hình cũ và mới, và đồng ý.

## Ngoài phạm vi

Liễu, đào, tre và bụi cây.
