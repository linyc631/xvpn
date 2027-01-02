use super::*;
use chrono::{Datelike, Duration, TimeZone};
use std::collections::BTreeMap;

const DAYS: i64 = 14;
const RANK: usize = 8;
const WATCH: usize = 8;

#[derive(FromRow)]
struct DayRow {
    day: String,
    bytes: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccountState {
    Active,
    Disabled,
    Expired,
    Exhausted,
}

impl AccountState {
    fn key(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
            Self::Expired => "expired",
            Self::Exhausted => "exhausted",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Active => "正常",
            Self::Disabled => "已停用",
            Self::Expired => "已到期",
            Self::Exhausted => "已用尽",
        }
    }
}

fn account_state(u: &User, now: DateTime<Utc>) -> AccountState {
    if !u.enabled {
        AccountState::Disabled
    } else if u.expires_at.is_some_and(|x| x <= now) {
        AccountState::Expired
    } else if u.quota > 0 && u.used >= u.quota {
        AccountState::Exhausted
    } else {
        AccountState::Active
    }
}

fn day_start(now: DateTime<Utc>) -> DateTime<Utc> {
    let local = now.with_timezone(&stats::shanghai());
    stats::shanghai()
        .with_ymd_and_hms(local.year(), local.month(), local.day(), 0, 0, 0)
        .single()
        .expect("shanghai day")
        .with_timezone(&Utc)
}

fn day_series(
    now: DateTime<Utc>,
    started: DateTime<Utc>,
    totals: &BTreeMap<String, i64>,
) -> Vec<Value> {
    let today = day_start(now);
    (0..DAYS)
        .rev()
        .map(|ago| {
            let start = today - Duration::days(ago);
            let end = start + Duration::days(1);
            let local = start.with_timezone(&stats::shanghai());
            let key = local.format("%Y-%m-%d").to_string();
            let available = end > started;
            let current = ago == 0;
            let partial = available && (started > start || current);
            json!({
                "date": key,
                "bytes": if available { json!(totals.get(&key).copied().unwrap_or(0)) } else { Value::Null },
                "available": available,
                "partial": partial,
                "current": current,
            })
        })
        .collect()
}

async fn day_totals(s: &App, from: DateTime<Utc>) -> Result<BTreeMap<String, i64>> {
    let rows = sqlx::query_as::<_, DayRow>(
        "select to_char(hour at time zone 'Asia/Shanghai','YYYY-MM-DD') as day,
                coalesce(sum(bytes),0)::bigint as bytes
         from dev.xvpn_usage_hourly
         where hour>=$1
         group by 1 order by 1",
    )
    .bind(from)
    .fetch_all(&s.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.day, r.bytes)).collect())
}

fn user_card(u: &User, now: DateTime<Utc>) -> Value {
    let state = account_state(u, now);
    let ratio = if u.quota > 0 {
        Some((u.used as f64 / u.quota as f64).min(9.99))
    } else {
        None
    };
    json!({
        "id": u.id,
        "username": u.username,
        "enabled": u.enabled,
        "expires_at": u.expires_at,
        "quota": u.quota,
        "used": u.used,
        "state": state.key(),
        "state_label": state.label(),
        "quota_ratio": ratio,
        "unlimited": u.quota == 0,
    })
}

fn attention_items(
    users: &[User],
    now: DateTime<Utc>,
    node_enabled: bool,
    online: bool,
) -> Vec<Value> {
    let mut items = Vec::new();
    if !node_enabled {
        items.push(json!({"kind":"node","level":"warn","text":"节点已暂停，所有用户连接中断"}));
    } else if !online {
        items.push(json!({"kind":"node","level":"warn","text":"节点等待同步，最近心跳超时或配置尚未对齐"}));
    }
    for u in users {
        match account_state(u, now) {
            AccountState::Disabled => items.push(json!({
                "kind":"user","level":"muted","id":u.id,"username":u.username,
                "text": format!("{} 已停用", u.username)
            })),
            AccountState::Expired => items.push(json!({
                "kind":"user","level":"warn","id":u.id,"username":u.username,
                "text": format!("{} 已到期", u.username)
            })),
            AccountState::Exhausted => items.push(json!({
                "kind":"user","level":"bad","id":u.id,"username":u.username,
                "text": format!("{} 流量已用尽", u.username)
            })),
            AccountState::Active => {
                if let Some(exp) = u.expires_at {
                    let left = exp - now;
                    if left <= Duration::days(7) {
                        items.push(json!({
                            "kind":"user","level":"warn","id":u.id,"username":u.username,
                            "text": format!("{} 将在 7 天内到期", u.username)
                        }));
                    } else if left <= Duration::days(30) {
                        items.push(json!({
                            "kind":"user","level":"muted","id":u.id,"username":u.username,
                            "text": format!("{} 将在 30 天内到期", u.username)
                        }));
                    }
                }
                if u.quota > 0 {
                    let ratio = u.used as f64 / u.quota as f64;
                    if ratio >= 0.9 {
                        items.push(json!({
                            "kind":"user","level":"bad","id":u.id,"username":u.username,
                            "text": format!("{} 配额已用 {:.0}%", u.username, ratio * 100.0)
                        }));
                    } else if ratio >= 0.7 {
                        items.push(json!({
                            "kind":"user","level":"warn","id":u.id,"username":u.username,
                            "text": format!("{} 配额已用 {:.0}%", u.username, ratio * 100.0)
                        }));
                    }
                }
            }
        }
    }
    items
}

pub async fn overview(State(s): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    current(&s, &h, true).await?;
    let now = Utc::now();
    let started = stats::started_at(&s).await?;
    let node = sqlx::query_as::<_, Node>("select * from dev.xvpn_node where id=1")
        .fetch_one(&s.db)
        .await?;
    let status = s.status.lock().await.view();
    let online = status["online"].as_bool().unwrap_or(false);
    let (users, logs) = tokio::try_join!(
        sqlx::query_as::<_, User>("select * from dev.xvpn_users where not admin order by id desc")
            .fetch_all(&s.db),
        sqlx::query_as::<_, Audit>("select * from dev.xvpn_audit order by id desc limit 12")
            .fetch_all(&s.db)
    )?;
    let traffic = stats::all_users(&s).await?;
    let today = day_start(now);
    let from = today - Duration::days(DAYS - 1);
    let days = day_series(now, started, &day_totals(&s, from).await?);

    let mut counts = json!({
        "total": users.len(),
        "active": 0,
        "disabled": 0,
        "expired": 0,
        "exhausted": 0,
        "unlimited": 0,
        "limited": 0,
        "expiring_7d": 0,
        "expiring_30d": 0,
        "quota_high": 0,
    });
    let mut lifetime_used: i64 = 0;
    let mut quota_watch: Vec<(f64, Value)> = Vec::new();
    let mut expiry_watch: Vec<(DateTime<Utc>, Value)> = Vec::new();
    for u in &users {
        lifetime_used += u.used;
        match account_state(u, now) {
            AccountState::Active => counts["active"] = json!(counts["active"].as_i64().unwrap() + 1),
            AccountState::Disabled => {
                counts["disabled"] = json!(counts["disabled"].as_i64().unwrap() + 1)
            }
            AccountState::Expired => {
                counts["expired"] = json!(counts["expired"].as_i64().unwrap() + 1)
            }
            AccountState::Exhausted => {
                counts["exhausted"] = json!(counts["exhausted"].as_i64().unwrap() + 1)
            }
        }
        if u.quota == 0 {
            counts["unlimited"] = json!(counts["unlimited"].as_i64().unwrap() + 1);
        } else {
            counts["limited"] = json!(counts["limited"].as_i64().unwrap() + 1);
            let ratio = u.used as f64 / u.quota as f64;
            if ratio >= 0.7 {
                counts["quota_high"] = json!(counts["quota_high"].as_i64().unwrap() + 1);
            }
            quota_watch.push((ratio, user_card(u, now)));
        }
        if let Some(exp) = u.expires_at {
            if exp <= now + Duration::days(30) {
                if exp > now && exp <= now + Duration::days(7) {
                    counts["expiring_7d"] = json!(counts["expiring_7d"].as_i64().unwrap() + 1);
                }
                if exp > now {
                    counts["expiring_30d"] = json!(counts["expiring_30d"].as_i64().unwrap() + 1);
                }
                expiry_watch.push((exp, user_card(u, now)));
            }
        }
    }
    quota_watch.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    expiry_watch.sort_by_key(|x| x.0);

    let ranked = traffic["users"].as_array().cloned().unwrap_or_default();
    let mut by_today = ranked.clone();
    by_today.sort_by(|a, b| {
        b["today_bytes"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["today_bytes"].as_i64().unwrap_or(0))
    });
    let attention = attention_items(&users, now, node.enabled, online);
    let local = now.with_timezone(&stats::shanghai());

    Ok(Json(json!({
        "generated_at": now,
        "timezone": stats::TZ_NAME,
        "clock": local.format("%Y-%m-%d %H:%M:%S").to_string(),
        "node": { "label": node.label, "enabled": node.enabled },
        "status": status,
        "users": counts,
        "lifetime_used": lifetime_used,
        "traffic": {
            "started_at": traffic["started_at"],
            "current_month": traffic["current_month"],
            "months": traffic["months"],
            "today": traffic["today"],
            "days": days,
            "removed_month_bytes": traffic["removed_month_bytes"],
            "removed_today_bytes": traffic["removed_today_bytes"],
        },
        "top_month": ranked.into_iter().take(RANK).collect::<Vec<_>>(),
        "top_today": by_today.into_iter().take(RANK).collect::<Vec<_>>(),
        "quota_watch": quota_watch.into_iter().take(WATCH).map(|x| x.1).collect::<Vec<_>>(),
        "expiry_watch": expiry_watch.into_iter().take(WATCH).map(|x| x.1).collect::<Vec<_>>(),
        "attention": attention,
        "attention_count": attention.iter().filter(|x| x["level"] != "muted").count(),
        "logs": logs,
        "notes": [
            "小时和月份按 Asia/Shanghai 划分。采集开始前的月份、日期和小时无法还原，不会用累计用量估算。",
            "累计用量是当前账号 used 合计。清零用量会降低该合计，但不会删除小时统计。删除账号后，其已记录小时用量仍计入全部用户流量。",
            "系统只有一台节点，没有实时带宽、连接数或主机资源采样。",
        ],
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(enabled: bool, expires: Option<i64>, quota: i64, used: i64) -> User {
        User {
            id: 2,
            username: "alice".into(),
            admin: false,
            enabled,
            expires_at: expires.and_then(|t| DateTime::from_timestamp(t, 0)),
            quota,
            used,
            generation: 1,
            smart_routing: true,
            note: String::new(),
        }
    }

    #[test]
    fn classifies_account_states() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        assert_eq!(account_state(&user(true, None, 0, 9), now), AccountState::Active);
        assert_eq!(
            account_state(&user(false, None, 0, 0), now),
            AccountState::Disabled
        );
        assert_eq!(
            account_state(&user(true, Some(1_799_999_999), 0, 0), now),
            AccountState::Expired
        );
        assert_eq!(
            account_state(&user(true, None, 10, 10), now),
            AccountState::Exhausted
        );
        assert_eq!(
            account_state(&user(true, Some(1_800_000_100), 10, 3), now),
            AccountState::Active
        );
        // Disabled takes precedence over expiry and quota.
        assert_eq!(
            account_state(&user(false, Some(1), 10, 10), now),
            AccountState::Disabled
        );
    }

    #[test]
    fn day_series_marks_unrestorable_and_partial_days() {
        // 2026-12-31 16:00:00 UTC == 2027-01-01 00:00:00 Asia/Shanghai
        let new_year = 1_798_732_800;
        let started = DateTime::from_timestamp(new_year + 3 * 3600, 0).unwrap();
        let now = DateTime::from_timestamp(new_year + 10 * 3600, 0).unwrap();
        let mut totals = BTreeMap::new();
        totals.insert("2027-01-01".into(), 42);
        let series = day_series(now, started, &totals);
        assert_eq!(series.len(), 14);
        assert_eq!(series[0]["date"], "2026-12-19");
        assert_eq!(series[0]["available"], false);
        assert_eq!(series[0]["bytes"], Value::Null);
        assert_eq!(series[13]["date"], "2027-01-01");
        assert_eq!(series[13]["available"], true);
        assert_eq!(series[13]["partial"], true);
        assert_eq!(series[13]["current"], true);
        assert_eq!(series[13]["bytes"], 42);
        assert_eq!(series[12]["date"], "2026-12-31");
        assert_eq!(series[12]["available"], false);
    }

    #[test]
    fn attention_includes_node_and_quota() {
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let users = vec![user(true, None, 100, 95), user(true, None, 0, 1)];
        let items = attention_items(&users, now, true, false);
        assert!(items.iter().any(|x| x["kind"] == "node"));
        assert!(items.iter().any(|x| x["text"].as_str().unwrap().contains("配额已用")));
        let paused = attention_items(&[], now, false, false);
        assert_eq!(paused[0]["text"], "节点已暂停，所有用户连接中断");
    }
}
