---
status: open
type: task
priority: 2
parent: ygzd
deps: []
owner: datnm0992-beep
---

# [Art] Nâng cấp hình: Công trình b002 (6 file)

## Bối cảnh

Thư mục: `游戏资源/美术图素/城市/两湖/室外/树木`. Các file là từng phần ghép lại, nên phải giữ nguyên đường viền.

## Việc cần làm

Làm theo `tools/art/prompts/upgrade-res.md`. Bắt đầu bằng:

```bash
tools/art/art new-file b002-feng-shu-1 "游戏资源/美术图素/城市/两湖/室外/树木/枫树1.spr"
tools/art/art new-file b002-feng-shu-4 "游戏资源/美术图素/城市/两湖/室外/树木/枫树4.spr"
tools/art/art new-file b002-pu-ti-shu-1 "游戏资源/美术图素/城市/两湖/室外/树木/菩提树1.spr"
tools/art/art new-file b002-pu-ti-shu-2 "游戏资源/美术图素/城市/两湖/室外/树木/菩提树2.spr"
tools/art/art new-file b002-pu-ti-shu-3 "游戏资源/美术图素/城市/两湖/室外/树木/菩提树3.spr"
```

## Hoàn thành khi

- [ ] Hình mới chi tiết hơn và vẫn giữ "hồn" của hình gốc.
- [ ] Đã so sánh hình cũ và mới trong `tools/art/art see`, người dùng đồng ý.
- [ ] Đã chạy `tools/art/art use`, và `cargo test -p client new_res` đạt.

## Ngoài phạm vi

Sát thương, tốc độ, đường bay, âm thanh và dữ liệu trong `data/`.

## Ghi chú kiểm tra

- Đã render và đóng gói 5 sprite với đủ số khung, kích thước gốc; chưa bật phiên bản mới.
- `cargo test -p client new_res` không trả kết quả sau khi build xong; test runner đứng ở bước khởi chạy. Lệnh mặc định MSVC thiếu `link.exe`.
- Chưa có người dùng duyệt hình trong `art see`, nên task vẫn `open`.
