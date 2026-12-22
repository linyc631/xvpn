# XVPN

提供独立的中文用户门户和管理控制台。Vue 3、TypeScript 和 Vite 编译为静态页面，Rust、Axum、SQLx 处理认证、订阅与节点授权。单台 Ubuntu x86_64 上运行三个 Compose 服务，外接 PostgreSQL 16。未引入第三方管理面板。旧原型在本地 legacy 目录，不参与当前构建。

## 使用

- [管理后台](https://64.83.11.41/admin) 初始用户名为 admin，首次登录请用右上角「改密」。初始口令保存在部署主机 /opt/xvpn/secrets/bootstrap，本机交付副本在 secrets/initial-admin.txt。修改密码后这两个文件中的值不再有效。管理员不能直接用作节点账号。
- 点击「新建用户」，设置单独的账号和随机密码，可选配额和到期时间。流量单位按 1 GB = 1024³ 字节计算。配额为 0 表示不限量。有效期按操作设备本地时间填写。用户列表中的「订阅」显示该账号的凭据，「编辑」可停用、改配额和续期，「更多」可重置订阅、清零用量、改密码和删除账号。重置订阅同时轮换节点密码，用户需重新导入。只修改登录密码不会轮换订阅。
- [个人中心](https://64.83.11.41/) 登录后按客户端选择订阅。链接包含个人凭据，二维码在浏览器本地生成。不要公开分享地址、截图、配置文件或上传到订阅转换站点。
- 节点页可修改展示名称、暂停和恢复整台节点。操作记录显示最近 25 条管理操作。网页可见且无弹窗时每 15 秒更新数据。用户资料和订阅接口仅在授权后返回。
- 浏览器和管理后台共用 HTTPS 入口，权限由后端校验。管理员登录页对公网开放，未实现 MFA。生产环境可进一步限制管理员来源，使用独立长密码，保护 SSH 登录和服务器文件。

| 平台 | 客户端 | 导入 |
| --- | --- | --- |
| Windows | Clash Verge Rev | Mihomo 远程订阅或 YAML 文件 |
| Android | FlClash | Mihomo 远程订阅、二维码或 YAML |
| iOS | Shadowrocket | 新增 Subscribe，粘贴订阅地址，或扫单节点二维码 |
| 其他 | v2rayN、v2rayNG、Stash、sing-box | Base64 节点列表、YAML 或 JSON，按客户端选择 |

TXT 是节点 URI 列表。单节点、手填及下载文件不会自动更新。sing-box 文件配置本地混合代理，不自动启用系统 TUN。客户端实际接管的流量范围由系统代理、路由和 TUN 设置决定。首版仅支持单节点 Shadowsocks AEAD，密钥按用户分配。同一账号多设备合计用量。无计费、设备绑定或自助注册。

## 运行与数据

服务器目录为 /opt/xvpn。Caddy 负责 TCP 80、443 和 Let's Encrypt 短期 IP 证书续期，保持这两个端口可达。Xray 内核通过独立网络发布 8388 TCP/UDP。无有效用户时不会启动对外的 SS 入站。控制 API 限于容器回环地址。没有挂载 Docker 控制套接字。内核只读获取由后端生成的节点配置，无法读取数据库密码。

数据库 TLS 使用证书主机名和 verify-full，Compose 在容器内将证书名称映射到指定数据库 IP。服务启动时在 dev 架构中幂等创建 xvpn_users、xvpn_sessions、xvpn_audit、xvpn_node 四张表。账号密码以 Argon2id 哈希保存。会话有效期 12 小时，Cookie 使用 HttpOnly、Secure 与 SameSite=Strict。建议数据库防火墙只允许应用主机连接，应用角色仅授予所需架构权限。

流量由内核每 5 秒采样，合并上下行后异步入库。后端按时间水位去重。变更授权会重载内核，其他连接可能短暂重连。采样间隔和重载可能造成少量流量误差，配额会有短暂延迟，不适合作为精确计费依据。数据库或后端持续不可用超过约 100 秒时内核停止转发，恢复同步后重启。生产环境应监控数据库跨境链路、容器状态及证书续期。

```sh
cd /opt/xvpn
docker compose ps
docker stats --no-stream
docker compose logs --tail 50 api core
docker compose config -q
```

不要公开日志或 runtime/config 中的配置。加密备份数据库、.env、secrets/key、数据库证书和网关证书卷。丢失或更改 key 将使所有节点密码和订阅失效。轮换数据库密码时同步更新 secrets/db_password，不带换行，属主 10001，权限 0400，再重启 api。更换数据库证书时先核对指纹及证书名，更新 db.crt 和 DB_HOST 后重建 api。不要关闭 TLS 校验。

## 构建和更新

本地使用 Node 22、Rust stable、x86_64-unknown-linux-musl target、cargo-zigbuild 和 Zig 0.14.1。前后端锁文件纳入项目。运行以下命令前确认 SSH 主机指纹已核实，且有对应的 SSH 访问权限。上传脚本用于已初始化的服务器，会重建三个容器，安排在维护窗口执行。

```sh
sh deploy/build.sh
SERVER=64.83.11.41 sh deploy/upload.sh
```

已构建的发行包内含 bin/xvpn 和 web/dist，无需在 2 GB 主机上编译。首次迁移至新服务器时：

1. 安装 Docker Engine 和 Compose v2，建立权限为 0700 的 /opt/xvpn，并解压发行包。复制 .env.example 为 .env，填入实际公网 IPv4 及数据库信息。准备空的 dev 架构并授予应用账号建表和使用权限。
2. 在服务器创建 secrets 目录，置入核对过的数据库证书 db.crt 和只含密码原文的 db_password。用随机源各生成一次 key 和 bootstrap，已有环境恢复原密钥。不要把本机管理员交付文件上传。
3. 以下命令仅供空白服务器初始化。先检查数据库和端口，避免误用现有业务库。已有服务器切勿重新生成密钥。

```sh
cd /opt/xvpn
umask 077
test ! -e secrets/key && openssl rand -hex 32 > secrets/key
test ! -e secrets/bootstrap && openssl rand -base64 24 > secrets/bootstrap
chown -R 10001:10001 secrets
chmod 700 secrets
chmod 400 secrets/*
install -d -o 10001 -g 10001 -m 750 runtime/config
install -d -o 10002 -g 10001 -m 750 runtime/status
docker compose config -q
docker compose up -d --build
```

测试脚本 deploy/smoke.py 仅在初次改密前执行，需在 /opt/xvpn 下设置 PUBLIC_HOST。脚本会临时创建账号和本机测试容器，访问 example.com，验证计量与权限并删除测试账号。操作审计保留。更新前保留上一版发行包与一致的数据库备份，回滚时恢复匹配版本并验证授权和订阅。
