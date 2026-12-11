# 网站源码

`zb.xjtx.cc` 的前后端全部在这里：静态页面在 `../web/`，服务端脚本在本目录，配置在 `systemd/` 与 `Caddyfile`。

## 组成

| 文件 | 部署位置 | 作用 |
|---|---|---|
| `../web/site-m3.html` | `/var/www/zb/index.html` | 首页 |
| `../web/dl.html` | `/var/www/zb/dl/index.html` | 下载页（主按钮是完整版，小安装器为备选） |
| `../web/market.html` | `/var/www/zb/market/index.html` | 模组市场，读 `mods.json` |
| `Caddyfile` | `/etc/caddy/Caddyfile` | 443 入口、gzip、静态目录、访问日志 |
| `serve.py` | `/opt/zb-serve.py` | 8082 端口：静态兜底 + 带签名的 OSS 清单（按 IP 限额） |
| `sync.py` | `/opt/zb-sync.py` | 每 10 分钟看上游 ZB 版本，需要时触发 GitHub Action |
| `stats/collect.py` | `/opt/zb-stats/collect.py` | 每分钟解析 Caddy 日志，统计 exe 下载量 |
| `systemd/*` | `/etc/systemd/system/` | 上面三个服务的 unit 与 timer |

## 服务

- `zb-static.service`：跑 `serve.py`，监听 `:8082`，给客户端做第二个下载源
- `zb-sync.timer`：每 10 分钟跑一次 `sync.py`
- `zb-stats.timer`：每 60 秒跑一次 `collect.py`，结果写 `/opt/zb-stats/stats.db` 与 `stats.json`

`stats.json` 只在服务器上留档，不对外提供，避免实时暴露下载量。

## 环境变量（不随仓库发布）

两个 env 文件在服务器上手工创建，权限 `600`：

```ini
# /opt/zb-oss.env
ZB_OSS_ENDPOINT=https://oss-cn-beijing.aliyuncs.com
ZB_OSS_BUCKET=zbbin-launcher
ZB_OSS_AK_ID=...
ZB_OSS_AK_SECRET=...

# /opt/zb-gh.env
GH_TOKEN=ghp_...
```

`sync.py` 还接受 `ZB_MIRROR_HOST`、`ZB_MIRROR_DIR`，默认 `http://127.0.0.1:8082` 和 `/opt/zb`。

## 部署

```bash
./deploy.sh root@<vps>
```

脚本会：

1. 建目录，推送三个页面、三个服务端脚本、systemd unit 和 Caddyfile
2. `systemctl daemon-reload`
3. 重启 `zb-static`、两个 timer，`reload` Caddy

首次部署还需要自己写两个 env 文件、放好证书（`/etc/caddy/certs/`），再 `systemctl enable --now zb-static zb-sync.timer zb-stats.timer`。

## 依赖

- Caddy 2（TLS 走 Cloudflare Origin 证书，80 被别的服务占用，所以只监听 443）
- Python 3 + `oss2`（`serve.py` 用它签名 OSS 链接）
- 其余全部标准库
