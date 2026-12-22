use super::*;
use axum::extract::Query;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, Mac};
use std::collections::BTreeMap;

const METHOD: &str = "chacha20-ietf-poly1305";
fn sign(key: &str, u: &User, purpose: &str) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC key");
    m.update(format!("{purpose}:{}:{}", u.id, u.generation).as_bytes());
    m
}
fn secret(key: &str, u: &User, purpose: &str) -> String {
    B64.encode(sign(key, u, purpose).finalize().into_bytes())
}
fn uri(host: &str, pw: &str) -> String {
    format!(
        "ss://{}@{host}:8388#XVPN",
        B64.encode(format!("{METHOD}:{pw}"))
    )
}
pub fn info(s: &App, u: &User, n: &Node) -> Value {
    let token = secret(&s.key, u, "sub");
    let url = format!("https://{}/sub/{}.{token}", s.host, u.id);
    if !u.active() || !n.enabled {
        return json!({"url":url,"active":false});
    }
    let pw = secret(&s.key, u, "node");
    json!({"url":url,"active":true,"host":s.host,"port":8388,"method":METHOD,"password":pw,"uri":uri(&s.host,&pw)})
}
fn render(fmt: &str, host: &str, pw: &str, label: &str) -> Result<(&'static str, String)> {
    let proxy = json!({"name":label,"type":"ss","server":host,"port":8388,"cipher":METHOD,"password":pw,"udp":true});
    match fmt {
 "mihomo"|"clash"|"stash"=>Ok(("application/yaml",format!("mixed-port: 7890\nallow-lan: false\nmode: rule\nlog-level: warning\nproxies:\n  - {proxy}\nproxy-groups:\n  - {{\"name\":\"XVPN Select\",\"type\":\"select\",\"proxies\":[{},\"DIRECT\"]}}\nrules:\n  - MATCH,XVPN Select\n",json!(label)))),
 "singbox"=>Ok(("application/json",json!({"log":{"level":"warn"},"inbounds":[{"type":"mixed","tag":"local","listen":"127.0.0.1","listen_port":7890}],"outbounds":[{"type":"shadowsocks","tag":"proxy","server":host,"server_port":8388,"method":METHOD,"password":pw}],"route":{"final":"proxy"}}).to_string())),
 "base64"=>Ok(("text/plain",STANDARD.encode(uri(host,pw)))),
 "txt"=>Ok(("text/plain",uri(host,pw))),
 _=>Err(bad("订阅格式无效"))
 }
}
#[derive(Deserialize)]
pub struct Format {
    format: Option<String>,
}
pub async fn subscription(
    State(s): State<App>,
    Path(token): Path<String>,
    Query(q): Query<Format>,
    h: HeaderMap,
) -> Result<Response> {
    let (id, sig) = token.split_once('.').ok_or_else(missing)?;
    let id: i64 = id.parse().map_err(|_| missing())?;
    let sig = B64.decode(sig).map_err(|_| missing())?;
    let (u, n) = tokio::try_join!(
        sqlx::query_as::<_, User>("select * from dev.xvpn_users where id=$1 and not admin")
            .bind(id)
            .fetch_optional(&s.db),
        sqlx::query_as::<_, Node>("select * from dev.xvpn_node where id=1").fetch_one(&s.db)
    )?;
    let u = u.ok_or_else(missing)?;
    sign(&s.key, &u, "sub")
        .verify_slice(&sig)
        .map_err(|_| missing())?;
    if !u.active() || !n.enabled {
        return Err(missing());
    }
    let ua = h
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let fmt = q.format.as_deref().unwrap_or_else(|| {
        if ua.contains("clash") || ua.contains("mihomo") || ua.contains("stash") {
            "mihomo"
        } else if ua.contains("sing-box") || ua.contains("singbox") {
            "singbox"
        } else {
            "base64"
        }
    });
    let (mime, body) = render(fmt, &s.host, &secret(&s.key, &u, "node"), &n.label)?;
    let expiry = u.expires_at.map(|d| d.timestamp()).unwrap_or_default();
    let mut meta = format!("upload=0; download={}; total={}", u.used, u.quota);
    if expiry > 0 {
        meta.push_str(&format!("; expire={expiry}"))
    }
    Ok((
        [
            ("content-type", mime.to_string()),
            ("subscription-userinfo", meta),
            ("profile-update-interval", "12".into()),
        ],
        body,
    )
        .into_response())
}
fn config(s: &App, n: &Node, users: &[User]) -> Value {
    let clients:Vec<_>=users.iter().filter(|u|u.active()&&n.enabled).map(|u|json!({"email":format!("u{}@xvpn",u.id),"method":METHOD,"password":secret(&s.key,u,"node")})).collect();
    // No public listener at all when there are no valid clients.
    let mut inbound = vec![
        json!({"tag":"control","protocol":"dokodemo-door","listen":"127.0.0.1","port":10085,"settings":{"address":"127.0.0.1"}}),
    ];
    if !clients.is_empty() {
        inbound.push(json!({"tag":"ss","port":8388,"listen":"0.0.0.0","protocol":"shadowsocks","settings":{"network":"tcp,udp","clients":clients}}))
    }
    json!({"log":{"loglevel":"warning","access":"none"},"stats":{},"api":{"tag":"api","services":["StatsService"]},
 "policy":{"levels":{"0":{"statsUserUplink":true,"statsUserDownlink":true}}},
 "inbounds":inbound,"outbounds":[{"protocol":"freedom","tag":"direct","settings":{"domainStrategy":"UseIP"}},{"protocol":"blackhole","tag":"block"}],
 "routing":{"domainStrategy":"IPOnDemand","rules":[
 {"type":"field","inboundTag":["control"],"outboundTag":"api"},
 {"type":"field","ip":["geoip:private","169.254.0.0/16","100.64.0.0/10","0.0.0.0/8","::/128","fc00::/7",s.db_ip,s.host],"outboundTag":"block"},
 {"type":"field","port":"25,5432,10085,3000","outboundTag":"block"}]}})
}
#[derive(Default)]
pub struct Status {
    expected: String,
    seen: String,
    time: i64,
    db_ok: bool,
}
impl Status {
    pub fn view(&self) -> Value {
        json!({"online":self.db_ok && self.time>=Utc::now().timestamp()-25 && self.expected==self.seen,"heartbeat":self.time,"sync":self.db_ok})
    }
}
fn count(sample: &Value, totals: &mut BTreeMap<i64, i64>) {
    if let Some(rows) = sample["stats"]["stat"].as_array() {
        for row in rows {
            let Some(name) = row["name"].as_str() else {
                continue;
            };
            let Some(id) = name
                .strip_prefix("user>>>u")
                .and_then(|v| v.split_once("@xvpn>>>traffic>>>"))
                .and_then(|(id, _)| id.parse::<i64>().ok())
            else {
                continue;
            };
            let val = row["value"]
                .as_i64()
                .or_else(|| row["value"].as_str()?.parse().ok())
                .unwrap_or_default()
                .max(0);
            *totals.entry(id).or_default() += val;
        }
    }
}
async fn tick(s: &App) -> anyhow::Result<()> {
    let mut n = sqlx::query_as::<_, Node>("select * from dev.xvpn_node where id=1")
        .fetch_one(&s.db)
        .await?;
    let mut samples = BTreeMap::new();
    for f in fs::read_dir("/status")? {
        let path = f?.path();
        if path.extension().is_none_or(|v| v != "json") {
            continue;
        }
        let Ok(stamp) = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .parse::<i64>()
        else {
            continue;
        };
        if stamp > n.watermark {
            samples.insert(stamp, path);
        }
    }
    let mut totals = BTreeMap::new();
    let mut last = n.watermark;
    let mut seen = String::new();
    for (stamp, path) in samples {
        let sample: Value = serde_json::from_slice(&fs::read(path)?)?;
        count(&sample, &mut totals);
        last = stamp;
        seen = sample["config"].as_str().unwrap_or_default().to_owned();
    }
    if last > n.watermark {
        let mut tx = s.db.begin().await?;
        let updated =
            sqlx::query("update dev.xvpn_node set watermark=$1 where id=1 and watermark=$2")
                .bind(last)
                .bind(n.watermark)
                .execute(&mut *tx)
                .await?
                .rows_affected();
        anyhow::ensure!(updated == 1, "concurrent synchronization");
        if !totals.is_empty() {
            let (ids, bytes): (Vec<_>, Vec<_>) = totals.into_iter().unzip();
            sqlx::query("update dev.xvpn_users u set used=u.used+d.bytes from unnest($1::bigint[],$2::bigint[]) d(id,bytes) where u.id=d.id").bind(ids).bind(bytes).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        n.watermark = last;
    }
    let users = sqlx::query_as::<_, User>(
        "select * from dev.xvpn_users where enabled and not admin order by id",
    )
    .fetch_all(&s.db)
    .await?;
    let mut bytes = serde_json::to_vec(&config(s, &n, &users))?;
    // Touch the lease without changing the content hash on routine ticks.
    bytes.push(b'\n');
    let fingerprint = format!("{:x}", Sha256::digest(&bytes));
    fs::write("/config/pending", &bytes)?;
    fs::rename("/config/pending", "/config/core.json")?;
    let mut state = s.status.lock().await;
    state.expected = fingerprint;
    if !seen.is_empty() {
        state.seen = seen;
        state.time = last
    }
    state.db_ok = true;
    Ok(())
}
pub async fn sync(s: App) {
    loop {
        if let Err(e) = tick(&s).await {
            s.status.lock().await.db_ok = false;
            eprintln!("sync: {e}");
        }
        tokio::select! {_=s.notify.notified()=>{},_=tokio::time::sleep(Duration::from_secs(5))=>{}}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credentials() {
        let mut u = User {
            id: 2,
            username: "alice".into(),
            admin: false,
            enabled: true,
            expires_at: None,
            used: 0,
            quota: 10,
            generation: 1,
        };
        let t = secret("key", &u, "sub");
        let p = secret("key", &u, "node");
        assert_ne!(p, t);
        u.generation += 1;
        assert_ne!(t, secret("key", &u, "sub"));
        assert_ne!(p, secret("key", &u, "node"));
        assert!(u.active());
        u.used = 10;
        assert!(!u.active());
        u.quota = 0;
        assert!(u.active());
        u.enabled = false;
        assert!(!u.active());
    }
    #[test]
    fn formats() {
        for fmt in ["clash", "stash", "mihomo", "singbox", "txt", "base64"] {
            assert!(render(fmt, "example.org", "pw", "US").is_ok())
        }
        let body = render("base64", "example.org", "pw", "US").unwrap().1;
        assert_eq!(
            STANDARD.decode(body).unwrap(),
            uri("example.org", "pw").as_bytes()
        );
    }
    #[test]
    fn samples() {
        let mut counts = BTreeMap::new();
        count(
            &json!({"stats":{"stat":[{"name":"user>>>u2@xvpn>>>traffic>>>uplink","value":"42"},{"name":"user>>>u2@xvpn>>>traffic>>>downlink","value":8}]}}),
            &mut counts,
        );
        assert_eq!(counts[&2], 50);
    }
}
