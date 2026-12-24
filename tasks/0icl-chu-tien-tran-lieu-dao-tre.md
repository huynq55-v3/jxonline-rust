---
status: open
type: task
priority: 4
parent: wob0
deps: [bhsm]
owner: hvhai
---

# [Art] Nâng cấp liễu, đào, tre và bụi cây ở Chu Tiên Trấn

## Bối cảnh

Liễu và đào đứng dọc kênh, tre ở rìa trấn. Chúng còn là hình gốc.

## Việc cần làm

Theo thiết kế chung của epic `zgnt` và `tools/art/prompts/upgrade-res.md`. Mọi đường dẫn nằm trong `游戏资源/美术图素/`, trừ chỗ ghi khác.

- `城市/江南/室外/树木/柳树/柳树1.spr`, `柳树2.spr`, `柳树3.spr`
- `野外/树木/桃树.spr`, `野外/树木/小桃树.spr`
- `野外/竹子.spr` (42 khung hình)
- `野外/树木/灌木丛.spr`, `野外/树木/树丛.spr`
- `野外/树桩(fz)/树桩2.spr`, `树桩4.spr`, `树桩6.spr`, `树桩7.spr`, `树桩8.spr`

Cành liễu rủ và lá tre cần hàm vẽ riêng trong `tools/art/res/map/shu-mu.py`.

## Hoàn thành khi

- [ ] Khung, điểm đặt, số khung hình của mọi file giống hình gốc.
- [ ] `cargo test -p client new_res` đạt.
- [ ] Người dùng đã so sánh hình cũ và mới, và đồng ý.

## Ngoài phạm vi

Cỏ và hoa trên mặt đất.
