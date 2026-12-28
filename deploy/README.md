# Triển khai tự động lên VPS (GitHub Actions + systemd)

Workflow `.github/workflows/deploy-server.yml` tự động chạy mỗi khi có push mới lên `main` (hoặc bấm **Run workflow** thủ công):

1. Build release 3 binary: `goddess`, `bishop`, `gameserver` (trên `ubuntu-22.04` để tương thích glibc với Ubuntu 22.04/24.04 và Debian 12).
2. Copy gói binary lên VPS vào `/opt/jxonline/bin/` (swap nguyên tử bằng `mv -f`, **không** đụng vào `data/` hay `data/roledb/`).
3. Nếu VPS chưa có `/opt/jxonline/data/simbot/config.json` thì tạo từ `data/simbot/config.example.json` với bot được bật. File đã có thì giữ nguyên.
4. Thay các gói game có trong repo ở `/opt/jxonline/packs/`. `gameserver` đọc `packs/jx` khi khởi động; gói khác trên VPS được giữ nguyên.
5. Tự động chạy `systemctl restart jxonline-server`.

Muốn tắt bot hoặc đổi số bot, sửa `enabled`, `target_online`, `online_min` và `online_max` trong file đó rồi khởi động lại dịch vụ.

---

## Bước 1: Chuẩn bị VPS (chỉ làm 1 lần)

SSH vào VPS (Ubuntu 22.04/24.04 hoặc Debian 12):

```bash
# Cài git (Lua 5.4 đã được biên dịch tĩnh sẵn trong binary gameserver)
sudo apt update && sudo apt install -y git

# Tạo thư mục server
sudo mkdir -p /opt/jxonline/bin /opt/jxonline/data/roledb
```

## Bước 2: Pull `data` thủ công từ `jxonline-data`

```bash
git clone <URL_REPO_JXONLINE_DATA> /opt/jxonline/data/repo
# Hoặc nếu repo jxonline-data có sẵn thư mục server/ thì tạo symlink:
ln -s /opt/jxonline/data/repo/server /opt/jxonline/data/server
```

> Lưu ý: `gameserver` cần `/opt/jxonline/data/server/settings/` (có `maplist.ini`) và `/opt/jxonline/data/server/maps/` (có `worldset.ini`).
> Khi cần cập nhật data sau này, chỉ cần:
> ```bash
> git -C /opt/jxonline/data/repo pull --ff-only
> sudo systemctl restart jxonline-server
> ```

## Bước 3: Tạo file cấu hình `server.env`

Sao chép `deploy/server.env.example` thành `/opt/jxonline/server.env` và sửa `JX_PUBLIC_HOST` thành IP công khai của VPS:

```bash
sudo nano /opt/jxonline/server.env
```

Mở cổng firewall trên VPS (chỉ cần cổng `5622` Bishop và `6666` GameServer; `5001` và `5632` chỉ dùng nội bộ):

```bash
sudo ufw allow 5622/tcp
sudo ufw allow 6666/tcp
```

## Bước 4: Cài dịch vụ `systemd` để tự chạy lại server

Copy `deploy/jxonline-server.service` lên VPS:

```bash
sudo cp jxonline-server.service /etc/systemd/system/jxonline-server.service
sudo systemctl daemon-reload
sudo systemctl enable jxonline-server
```

(Nếu dùng user không phải `root` để deploy, cấp quyền restart không cần mật khẩu qua `sudo visudo`:
`<user> ALL=(ALL) NOPASSWD: /bin/systemctl restart jxonline-server, /bin/systemctl is-active --quiet jxonline-server`.)

## Bước 5: Tạo SSH key & cấu hình GitHub Secrets

Trên máy local hoặc VPS, tạo một cặp SSH key riêng cho deploy:

```bash
ssh-keygen -t ed25519 -f ~/.ssh/jx_deploy -N "" -C "github-actions-deploy"
cat ~/.ssh/jx_deploy.pub >> ~/.ssh/authorized_keys   # trên VPS
```

Trên GitHub repo → **Settings → Secrets and variables → Actions → New repository secret**, thêm:

| Secret | Bắt buộc | Giá trị |
|---|---|---|
| `VPS_HOST` | Có | IP hoặc domain của VPS |
| `VPS_USER` | Có | User SSH (ví dụ `root` hoặc `ubuntu`) |
| `VPS_SSH_KEY` | Có | Toàn bộ nội dung private key `~/.ssh/jx_deploy` |
| `VPS_PORT` | Không | Cổng SSH (mặc định `22`) |
| `VPS_DEPLOY_DIR` | Không | Thư mục trên VPS (mặc định `/opt/jxonline`) |

---

## Các lệnh quản lý thường dùng trên VPS

```bash
# Xem trạng thái server
sudo systemctl status jxonline-server

# Xem log realtime
sudo journalctl -u jxonline-server -f

# Khởi động lại / dừng thủ công
sudo systemctl restart jxonline-server
sudo systemctl stop jxonline-server
```
