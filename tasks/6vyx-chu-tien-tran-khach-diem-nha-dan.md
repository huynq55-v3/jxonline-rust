---
status: open
type: task
priority: 3
parent: zgnt
deps: [lb1t]
owner: hvhai
---

# [Art] Nâng cấp khách điếm và nhà dân ở Chu Tiên Trấn

## Bối cảnh

Khách điếm lớn ở quanh `54000,50400` là điểm nhấn của trấn. Các nhà dân còn lại dùng chung với 4 đến 13 map, nhiều nhà có ở Ba Lăng Huyện.

## Việc cần làm

Theo thiết kế chung của epic `zgnt` và `tools/art/prompts/upgrade-res.md`.

Trong `游戏资源/美术图素/城市/`:

- Khách điếm: `中原/室外/房屋/psd(fz)/house072/2.spr`
- Nhà dân, trong `中原/室外/房屋/psd(fz)/`: `house066-1/c`, `house066-2/b`, `house066-2/c`, `house067/d`, `house070/a-4`, `b-1`, `b-3`, `d-2`, `house071/house071-1`, `house076/2`, `house077/2`, `house078/1`, `2`, `3`, `5`
- `西北/室外/房屋/psd(fz)/house059/house059-1b.spr`
- Lò rèn và tiệm thuốc: `西南/室外/房屋/tga/house079-3`, `house081`, `house089`

Làm khách điếm trước. Nếu quá lớn cho một PR thì chuyển phần nhà dân sang task mới dưới epic `zgnt`.

## Hoàn thành khi

- [ ] Khung, điểm đặt, số khung hình của mọi file giống hình gốc và các phần ghép vẫn khớp trên map 100.
- [ ] `cargo test -p client new_res` đạt.
- [ ] Người dùng đã so sánh hình cũ và mới, và đồng ý.

## Ngoài phạm vi

Đồ vật bày trước nhà.
