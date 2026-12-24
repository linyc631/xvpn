use super::*;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Smart,
    Global,
}

impl Mode {
    pub fn for_user(user: &User) -> Self {
        if user.smart_routing {
            Self::Smart
        } else {
            Self::Global
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preference {
    mode: Mode,
}

// Only change the caller's default for full profiles. No node reload or key rotation.
pub async fn set_mode(
    State(s): State<App>,
    h: HeaderMap,
    Json(pref): Json<Preference>,
) -> Result<Json<Value>> {
    check_post(&h)?;
    let user = current(&s, &h, false).await?;
    if user.admin {
        return Err(Failure(StatusCode::FORBIDDEN, "仅节点用户可设置分流"));
    }
    let result = sqlx::query(
        "update dev.xvpn_users set smart_routing=$1 where id=$2 and enabled and not admin",
    )
    .bind(pref.mode == Mode::Smart)
    .bind(user.id)
    .execute(&s.db)
    .await?;
    if result.rows_affected() != 1 {
        return Err(denied());
    }
    Ok(Json(json!({"mode": pref.mode})))
}

const LAN: &[&str] = &[
    "127.0.0.0/8",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
    "::1/128",
    "fc00::/7",
    "fe80::/10",
];

// Keep a small offline baseline while the client initializes its rule providers.
fn direct_rules() -> Vec<String> {
    let mut rules = vec!["DOMAIN,localhost,DIRECT".to_owned()];
    for suffix in [
        "local",
        "cn",
        "qq.com",
        "weixin.com",
        "taobao.com",
        "alipay.com",
        "jd.com",
        "bilibili.com",
        "douyin.com",
        "baidu.com",
        "meituan.com",
    ] {
        rules.push(format!("DOMAIN-SUFFIX,{suffix},DIRECT"));
    }
    for cidr in LAN {
        let kind = if cidr.contains(':') {
            "IP-CIDR6"
        } else {
            "IP-CIDR"
        };
        rules.push(format!("{kind},{cidr},DIRECT,no-resolve"));
    }
    rules
}

pub fn yaml(mode: Mode, fmt: &str, proxy: Value) -> String {
    let label = &proxy["name"];
    let mut body = format!(
        "mixed-port: 7890\nallow-lan: false\nmode: rule\nlog-level: warning\nproxies:\n  - {proxy}\nproxy-groups:\n  - {{\"name\":\"XVPN Select\",\"type\":\"select\",\"proxies\":[{label}]}}\n"
    );
    let mut rules = Vec::new();
    if mode == Mode::Smart {
        rules = direct_rules();
        body.push_str("rule-providers:\n");
        for (name, behavior) in [("direct", "domain"), ("cncidr", "ipcidr")] {
            let mut provider = json!({
                "type": "http", "behavior": behavior, "interval": 86400,
                "url": format!("https://raw.githubusercontent.com/Loyalsoldier/clash-rules/release/{name}.txt"),
                "path": format!("./ruleset/xvpn-{name}.yaml")
            });
            if fmt == "mihomo" {
                provider["proxy"] = json!("XVPN Select");
            }
            body.push_str(&format!("  xvpn-{name}: {provider}\n"));
        }
        rules.push("RULE-SET,xvpn-direct,DIRECT".into());
        // Never force a local DNS lookup for an unknown domain just to test its IP.
        rules.push("RULE-SET,xvpn-cncidr,DIRECT,no-resolve".into());
    }
    rules.push("MATCH,XVPN Select".into());
    body.push_str("rules:\n");
    for rule in rules {
        body.push_str(&format!("  - {rule}\n"));
    }
    body
}

pub fn singbox(mode: Mode, proxy: Value) -> Value {
    let mut outbounds = vec![proxy];
    let mut config = json!({
        "log": {"level":"warn"},
        "inbounds": [{"type":"mixed","tag":"local","listen":"127.0.0.1","listen_port":7890}],
        "route": {"final":"proxy"}
    });
    if mode == Mode::Smart {
        outbounds.push(json!({"type":"direct","tag":"direct"}));
        let sets = ["geosite", "geoip"].map(|kind| json!({
            "type":"remote", "tag":format!("{kind}-cn"), "format":"binary",
            "url":format!("https://raw.githubusercontent.com/SagerNet/sing-{kind}/rule-set/{kind}-cn.srs"),
            "download_detour":"proxy", "update_interval":"24h"
        }));
        config["route"]["rule_set"] = json!(sets);
        config["route"]["rules"] = json!([
            {"clash_mode":"Global","action":"route","outbound":"proxy"},
            {"domain":"localhost","domain_suffix":[".local",".cn"],"action":"route","outbound":"direct"},
            {"ip_cidr":LAN,"action":"route","outbound":"direct"},
            {"rule_set":["geosite-cn","geoip-cn"],"action":"route","outbound":"direct"}
        ]);
        config["experimental"] = json!({"cache_file":{"enabled":true}});
    }
    config["outbounds"] = Value::Array(outbounds);
    config
}

// Public configuration references the currently selected node in Shadowrocket.
pub async fn shadowrocket() -> impl IntoResponse {
    let mut rules = direct_rules();
    rules.push("RULE-SET,https://raw.githubusercontent.com/blackmatrix7/ios_rule_script/master/rule/Shadowrocket/ChinaMax/ChinaMax.list,DIRECT".into());
    rules.push("GEOIP,CN,DIRECT".into());
    rules.push("FINAL,PROXY".into());
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!("[Rule]\n{}\n", rules.join("\n")),
    )
}
