# XVPN

提供独立的中文用户门户和管理控制台。Vue 3、TypeScript 和 Vite 编译为静态页面，Rust、Axum、SQLx 处理认证、订阅与节点授权。单台 Ubuntu x86_64 上运行三个 Compose 服务，外接 PostgreSQL 16。未引入第三方管理面板。旧原型在本地 legacy 目录，不参与当前构建。

## 使用

- [管理后台](https://64.83.11.41/admin) 初始用户名为 admin，首次登录请用右上角「改密」。初始口令保存在部署主机 /opt/xvpn/secrets/bootstrap，本机交付副本在 secrets/initial-admin.txt。修改密码后这两个文件中的值不再有效。管理员不能直接用作节点账号。
- 点击「新建用户」，设置单独的账号和随机密码，可选配额和到期时间。流量单位按 1 GB = 1024³ 字节计算。配额为 0 表示不限量。有效期按操作设备本地时间填写。用户列表中的「备注」仅管理员可见，可填写、修改并保存，最多 200 字；已有账号默认为空。「订阅」显示该账号的凭据，「编辑」可停用、改配额和续期，「更多」可重置订阅、清零用量、改密码和删除账号。重置订阅同时轮换节点密码，用户需重新导入。只修改登录密码不会轮换订阅。
- [个人中心](https://64.83.11.41/) 登录后按客户端选择订阅。链接包含个人凭据，二维码在浏览器本地生成。不要公开分享地址、截图、配置文件或上传到订阅转换站点。
- 管理员登录后默认进入「数据看板」。该页是运行总览：节点状态、账号构成、今日/当月/累计流量、近 14 日与近 12 个月用量、当月和今日排行、配额与到期关注，以及最近操作。适合在大屏上查看，也可在普通桌面和手机上使用。可点「全屏看板」。节点页可修改展示名称、暂停和恢复整台节点。操作记录显示最近 25 条管理操作。「流量统计」按北京时间（Asia/Shanghai）展示全部用户或单个用户的当月用量、近 12 个月柱状图，以及当日每小时用量。网页可见且无弹窗时每 15 秒更新数据。用户资料和订阅接口仅在授权后返回。
- 浏览器和管理后台共用 HTTPS 入口，权限由后端校验。管理员登录页对公网开放，未实现 MFA。生产环境可进一步限制管理员来源，使用独立长密码，保护 SSH 登录和服务器文件。

| 平台 | 客户端 | 导入 |
| --- | --- | --- |
| Windows | Clash Verge Rev | Mihomo 远程订阅或 YAML 文件 |
| Android | FlClash | Mihomo 远程订阅、二维码或 YAML |
| iOS | Shadowrocket | 新增 Subscribe，粘贴订阅地址，或扫单节点二维码 |
| 其他 | v2rayN、v2rayNG、Stash、sing-box | Base64 节点列表、YAML 或 JSON，按客户端选择 |

TXT 是节点 URI 列表。单节点、手填及下载文件不会自动更新。sing-box 文件配置本地混合代理，不自动启用系统 TUN。客户端实际接管的流量范围由系统代理、路由和 TUN 设置决定。首版仅支持单节点 Shadowsocks AEAD，密钥按用户分配。同一账号多设备合计用量。无计费、设备绑定或自助注册。

### 智能分流与全局代理

升级后保留已有账号的订阅地址、节点密码和全局代理默认行为。管理员新建的用户默认智能分流。**不用重置订阅**，重置会使原地址失效。

- **沿用原地址**。登录个人中心，在「设备与分流」选择 Clash Verge Rev / FlClash、Stash 或 sing-box，切换模式并点「设为所有设备的订阅默认模式」。在客户端刷新原远程订阅并应用配置。手动导入的文件需重新下载。已建立的连接可能需要重连。
- **仅为本设备选择不同模式**。选中与账号默认值不同的模式后，直接复制地址、扫码或下载。带 `mode=smart` 或 `mode=global` 的链接固定使用该模式，不受以后修改默认值的影响。未指定模式的完整配置订阅跟随账号设置。
- **Windows / Android**。Clash Verge Rev 和 FlClash 使用「规则」模式。智能配置可在客户端随时切换到「全局」并选中 XVPN 节点，切回「规则」恢复分流。全局配置只有代理兜底规则，切到「规则」也不会自动启用直连。
- **iOS**。Stash 导入整份 YAML 并启用规则。Shadowrocket 保留现有节点订阅，在个人中心选择「小火箭 → 智能分流」，复制独立的分流配置地址，在「配置」中添加并使用一次。开启规则自动更新。之后将「全局路由」切到「配置」或「代理」即可切换。公共路径 `/rules/shadowrocket.conf` 不含节点或个人凭据。若首次下载规则失败，可先连上原节点再重试。
- **仅节点的格式**。Base64、TXT、单节点二维码不携带分流策略。v2rayN / v2rayNG 用户在客户端切换「绕过局域网及大陆地址」和全局路由，更新本地路由资源。

智能模式在设备上匹配局域网、国内域名与 IP，未命中时通过代理。直连网站可看到用户本地公网 IP，直连流量不经过 XVPN 节点。规则按请求匹配，同一个应用的不同服务可能走不同路径。保留客户端原有 DNS 设置，YAML 中的 IP 规则使用 `no-resolve`，不为判断 IP 强制解析未知域名。全局模式只覆盖客户端实际接管的流量。

完整配置中，Clash 系列和 Stash 每 24 小时更新 [Loyalsoldier 域名与网段](https://github.com/Loyalsoldier/clash-rules)，sing-box 每 24 小时更新 SagerNet 的 [域名](https://github.com/SagerNet/sing-geosite) 和 [IP](https://github.com/SagerNet/sing-geoip) 二进制规则。小火箭使用 [ChinaMax](https://github.com/blackmatrix7/ios_rule_script/tree/master/rule/Shadowrocket/ChinaMax) 及内置 GeoIP，更新周期由客户端控制。第三方规则会改变直连范围，下载地址不带个人订阅参数。规则更新依赖客户端运行、网络可达和缓存，首次下载失败时可能只能部分分流或无法加载配置。需要严格全量代理时请使用全局配置。

升级时 API 在启动事务内幂等新增 `dev.xvpn_users.smart_routing` 和 `dev.xvpn_users.note`，数据库角色需能修改该表。备注只出现在管理员用户列表，个人中心接口不返回该字段。个人中心通过登录态调用 `POST /api/routing` 只修改本人默认模式，不触发节点重载。上线后用测试账号检查同一订阅地址两种模式的连接日志，例如智能配置中 `www.zhihu.com`、`114.114.114.114` 应命中直连，`www.google.com` 走节点，全局配置中三者都应选择节点。

## 运行与数据

服务器目录为 /opt/xvpn。Caddy 负责 TCP 80、443 和 Let's Encrypt 短期 IP 证书续期，保持这两个端口可达。Xray 内核通过独立网络发布 8388 TCP/UDP。无有效用户时不会启动对外的 SS 入站。控制 API 限于容器回环地址。没有挂载 Docker 控制套接字。内核只读获取由后端生成的节点配置，无法读取数据库密码。

数据库 TLS 使用证书主机名和 verify-full，Compose 在容器内将证书名称映射到指定数据库 IP。服务启动时在 dev 架构中幂等创建 xvpn_users、xvpn_sessions、xvpn_audit、xvpn_node 四张表。账号密码以 Argon2id 哈希保存。会话有效期 12 小时，Cookie 使用 HttpOnly、Secure 与 SameSite=Strict。建议数据库防火墙只允许应用主机连接，应用角色仅授予所需架构权限。

流量由内核每 5 秒采样，合并上下行后异步入库。后端按时间水位去重，并把同一批增量累加到 `dev.xvpn_usage_hourly` 的小时桶。小时和月份边界使用 Asia/Shanghai。升级前数据库只保存账号累计 `used`，无法还原历史月份、日期或当日分时；统计页和数据看板会标明采集起点，缺失区间显示为无法还原，不会补估算值。数据看板只汇总现有账号、配额、到期、节点心跳和小时统计，不提供实时带宽、连接数或主机资源。`GET /api/dashboard` 仅管理员可访问。清零用量只把配额计数归零，不删除小时统计。删除用户后，该账号已记录的小时用量仍计入全部用户合计。变更授权会重载内核，其他连接可能短暂重连。采样间隔和重载可能造成少量流量误差，配额会有短暂延迟，不适合作为精确计费依据。数据库或后端持续不可用超过约 100 秒时内核停止转发，恢复同步后重启。生产环境应监控数据库跨境链路、容器状态及证书续期。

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

上传脚本会等待 Compose 服务运行，最长等待 90 秒。服务器上的 Docker Compose v2 需支持 `up --wait --wait-timeout`。

### Jenkins 发布

1. 配置可信的 Unix 构建节点，标签为 `xvpn-builder`。在 Jenkins 用户的 PATH 中准备上述构建工具，以及 Git、Python 3、tar、OpenSSH 客户端、curl 和 cmp。节点需要能访问生产服务器的 SSH 和 HTTPS 端口。
2. 安装 Pipeline（含 Declarative）、Git、Credentials Binding、SSH Credentials 和 Plain Credentials 插件。在发布任务所在的受限文件夹中添加以下凭据。只允许可信人员修改任务、推送到发布分支或执行发布。

   | 凭据 ID | Jenkins 类型 | 内容 |
   | --- | --- | --- |
   | `xvpn-deploy-ssh` | SSH Username with private key | 用户名 `root`，可用于非交互登录的专用私钥，上传脚本固定使用 root |
   | `xvpn-known-hosts` | Secret file | 含 `64.83.11.41` 主机公钥的 OpenSSH known_hosts 文件，先通过可信渠道核对指纹 |

3. 新建 Pipeline 任务，选择 **Pipeline script from SCM**，配置本仓库、分支 `*/master` 和脚本路径 `Jenkinsfile`。私有仓库另配只读检出凭据。首次构建会注册参数，默认仅构建、测试并归档 `xvpn-linux-amd64.tar.gz`。发行包包含源代码，限制构件下载权限。
4. 确认已备份并进入维护窗口后，选择 **Build with Parameters**，勾选 `DEPLOY`。流水线将本次构建的运行文件上传至已初始化的 `/opt/xvpn`，保留服务器上的 `.env` 和 `secrets/`。如需更换服务器，同步更新 `Jenkinsfile` 的 `SERVER` 和主机公钥凭据。

发布后 Jenkins 通过 HTTPS 比对首页与本次构建的 `index.html`，并确认未登录访问 `/api/summary` 返回 401。检查持续失败会将构建标记为失败，已部署的文件不会自动回滚。此检查不验证节点转发。

### 初始化新服务器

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
