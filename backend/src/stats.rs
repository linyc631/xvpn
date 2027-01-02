use super::*;
use chrono::{Datelike, Duration, FixedOffset, TimeZone, Timelike};
use sqlx::{Postgres, Transaction};
use std::collections::BTreeMap;

/// China Standard Time. The rest of the app stores timestamptz in UTC and has no
/// other month/day convention, so stats boundaries use Asia/Shanghai (UTC+8, no DST).
pub const TZ_NAME: &str = "Asia/Shanghai";
const MONTHS: i32 = 12;

pub fn shanghai() -> FixedOffset {
    FixedOffset::east_opt(8 * 3600).expect("UTC+8")
}

pub fn hour_start(ts: i64) -> DateTime<Utc> {
    let local = DateTime::from_timestamp(ts, 0)
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
        .with_timezone(&shanghai());
    shanghai()
        .with_ymd_and_hms(local.year(), local.month(), local.day(), local.hour(), 0, 0)
        .single()
        .expect("shanghai hour")
        .with_timezone(&Utc)
}

pub(crate) fn month_start(year: i32, month: u32) -> DateTime<Utc> {
    shanghai()
        .with_ymd_and_hms(year, month, 1, 0, 0, 0)
        .single()
        .expect("shanghai month")
        .with_timezone(&Utc)
}

pub(crate) fn next_month(year: i32, month: u32) -> (i32, u32) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

fn prev_month(year: i32, month: u32) -> (i32, u32) {
    if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

fn month_key(year: i32, month: u32) -> String {
    format!("{year:04}-{month:02}")
}

pub async fn add_hourly(
    tx: &mut Transaction<'_, Postgres>,
    hourly: &BTreeMap<(i64, DateTime<Utc>), i64>,
) -> sqlx::Result<()> {
    if hourly.is_empty() {
        return Ok(());
    }
    let mut ids = Vec::with_capacity(hourly.len());
    let mut hours = Vec::with_capacity(hourly.len());
    let mut bytes = Vec::with_capacity(hourly.len());
    for ((id, hour), n) in hourly {
        if *n <= 0 {
            continue;
        }
        ids.push(*id);
        hours.push(*hour);
        bytes.push(*n);
    }
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "insert into dev.xvpn_usage_hourly(uid,hour,bytes)
         select * from unnest($1::bigint[],$2::timestamptz[],$3::bigint[]) as d(uid,hour,bytes)
         on conflict (uid,hour) do update set bytes = dev.xvpn_usage_hourly.bytes + excluded.bytes",
    )
    .bind(ids)
    .bind(hours)
    .bind(bytes)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(FromRow)]
struct MonthRow {
    month: String,
    bytes: i64,
}
#[derive(FromRow)]
struct HourRow {
    hour: i32,
    bytes: i64,
}
#[derive(FromRow)]
struct UserMonth {
    id: i64,
    username: String,
    month_bytes: i64,
    today_bytes: i64,
}

pub(crate) async fn started_at(s: &App) -> Result<DateTime<Utc>> {
    Ok(
        sqlx::query_scalar("select started_at from dev.xvpn_usage_meta where id=1")
            .fetch_one(&s.db)
            .await?,
    )
}

pub(crate) async fn month_totals(s: &App, uid: Option<i64>) -> Result<BTreeMap<String, i64>> {
    let rows = sqlx::query_as::<_, MonthRow>(
        "select to_char(hour at time zone 'Asia/Shanghai','YYYY-MM') as month,
                coalesce(sum(bytes),0)::bigint as bytes
         from dev.xvpn_usage_hourly
         where ($1::bigint is null or uid=$1)
         group by 1 order by 1",
    )
    .bind(uid)
    .fetch_all(&s.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.month, r.bytes)).collect())
}

pub(crate) async fn hour_totals(
    s: &App,
    uid: Option<i64>,
    day_start: DateTime<Utc>,
    day_end: DateTime<Utc>,
) -> Result<BTreeMap<i32, i64>> {
    let rows = sqlx::query_as::<_, HourRow>(
        "select extract(hour from hour at time zone 'Asia/Shanghai')::int as hour,
                coalesce(sum(bytes),0)::bigint as bytes
         from dev.xvpn_usage_hourly
         where hour>=$1 and hour<$2 and ($3::bigint is null or uid=$3)
         group by 1 order by 1",
    )
    .bind(day_start)
    .bind(day_end)
    .bind(uid)
    .fetch_all(&s.db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.hour, r.bytes)).collect())
}

pub(crate) fn month_series(
    now: DateTime<Utc>,
    started: DateTime<Utc>,
    totals: &BTreeMap<String, i64>,
) -> Vec<Value> {
    let local = now.with_timezone(&shanghai());
    let mut year = local.year();
    let mut month = local.month();
    let mut keys = Vec::with_capacity(MONTHS as usize);
    for _ in 0..MONTHS {
        keys.push((year, month));
        (year, month) = prev_month(year, month);
    }
    keys.reverse();
    keys.into_iter()
        .map(|(year, month)| {
            let start = month_start(year, month);
            let (ny, nm) = next_month(year, month);
            let end = month_start(ny, nm);
            let key = month_key(year, month);
            let available = end > started;
            let current = start <= now && now < end;
            let partial = available && (started > start || current);
            json!({
                "month": key,
                "bytes": if available { json!(totals.get(&key).copied().unwrap_or(0)) } else { Value::Null },
                "available": available,
                "partial": partial,
                "current": current,
            })
        })
        .collect()
}

pub(crate) fn hour_series(
    now: DateTime<Utc>,
    started: DateTime<Utc>,
    day_start: DateTime<Utc>,
    totals: &BTreeMap<i32, i64>,
) -> Vec<Value> {
    (0..24)
        .map(|hour| {
            let start = day_start + Duration::hours(hour as i64);
            let end = start + Duration::hours(1);
            let future = start > now;
            let available = !future && end > started;
            let partial = available && started > start;
            json!({
                "hour": hour,
                "bytes": if available { json!(totals.get(&hour).copied().unwrap_or(0)) } else { Value::Null },
                "available": available,
                "partial": partial,
                "future": future,
            })
        })
        .collect()
}

async fn payload(s: &App, uid: Option<i64>, username: Option<String>) -> Result<Json<Value>> {
    let now = Utc::now();
    let started = started_at(s).await?;
    let local = now.with_timezone(&shanghai());
    let day_start = shanghai()
        .with_ymd_and_hms(local.year(), local.month(), local.day(), 0, 0, 0)
        .single()
        .expect("shanghai day")
        .with_timezone(&Utc);
    let day_end = day_start + Duration::days(1);
    let months = month_totals(s, uid).await?;
    let hours = hour_totals(s, uid, day_start, day_end).await?;
    let series = month_series(now, started, &months);
    let current = series
        .iter()
        .rev()
        .find(|m| m["current"] == true)
        .cloned()
        .unwrap_or(Value::Null);
    let today_bytes: i64 = hours.values().copied().sum();
    let today_available = day_end > started;
    let mut body = json!({
        "timezone": TZ_NAME,
        "granularity": "hour",
        "started_at": started,
        "scope": match (uid, username) {
            (Some(id), Some(name)) => json!({"kind":"user","id":id,"username":name}),
            _ => json!({"kind":"all"}),
        },
        "current_month": current,
        "months": series,
        "today": {
            "date": local.format("%Y-%m-%d").to_string(),
            "bytes": if today_available { json!(today_bytes) } else { Value::Null },
            "available": today_available,
            "partial": today_available && started > day_start,
            "hours": hour_series(now, started, day_start, &hours),
        },
    });
    if uid.is_none() {
        let month_from = month_start(local.year(), local.month());
        let (ny, nm) = next_month(local.year(), local.month());
        let month_to = month_start(ny, nm);
        let users = sqlx::query_as::<_, UserMonth>(
            "select u.id, u.username,
                    coalesce(sum(h.bytes) filter (where h.hour>=$1 and h.hour<$2),0)::bigint as month_bytes,
                    coalesce(sum(h.bytes) filter (where h.hour>=$3 and h.hour<$4),0)::bigint as today_bytes
             from dev.xvpn_users u
             left join dev.xvpn_usage_hourly h on h.uid=u.id
             where not u.admin
             group by u.id, u.username
             order by month_bytes desc, u.id desc",
        )
        .bind(month_from)
        .bind(month_to)
        .bind(day_start)
        .bind(day_end)
        .fetch_all(&s.db)
        .await?;
        let listed_month: i64 = users.iter().map(|u| u.month_bytes).sum();
        let listed_today: i64 = users.iter().map(|u| u.today_bytes).sum();
        let month_all = current["bytes"].as_i64().unwrap_or(0);
        body["users"] = json!(
            users
                .into_iter()
                .map(|u| json!({
                    "id": u.id,
                    "username": u.username,
                    "month_bytes": u.month_bytes,
                    "today_bytes": u.today_bytes,
                }))
                .collect::<Vec<_>>()
        );
        body["removed_month_bytes"] = json!((month_all - listed_month).max(0));
        body["removed_today_bytes"] = json!((today_bytes - listed_today).max(0));
    }
    Ok(Json(body))
}

pub(crate) async fn all_users(s: &App) -> Result<Value> {
    Ok(payload(s, None, None).await?.0)
}

pub async fn overview(State(s): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    current(&s, &h, true).await?;
    payload(&s, None, None).await
}

pub async fn user(State(s): State<App>, h: HeaderMap, Path(id): Path<i64>) -> Result<Json<Value>> {
    current(&s, &h, true).await?;
    let username = sqlx::query_scalar::<_, String>(
        "select username from dev.xvpn_users where id=$1 and not admin",
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await?
    .ok_or_else(missing)?;
    payload(&s, Some(id), Some(username)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shanghai_hour_and_month_boundaries() {
        // 2026-12-31 16:00:00 UTC == 2027-01-01 00:00:00 Asia/Shanghai
        let new_year = 1_798_732_800;
        assert_eq!(hour_start(new_year).timestamp(), new_year);
        assert_eq!(hour_start(new_year + 3599).timestamp(), new_year);
        assert_eq!(hour_start(new_year - 1).timestamp(), new_year - 3600);
        let started = DateTime::from_timestamp(new_year + 1800, 0).unwrap();
        let now = DateTime::from_timestamp(new_year + 10 * 3600, 0).unwrap();
        let mut totals = BTreeMap::new();
        totals.insert("2027-01".into(), 42);
        let months = month_series(now, started, &totals);
        assert_eq!(months.len(), 12);
        assert_eq!(months[0]["month"], "2026-02");
        assert_eq!(months[11]["month"], "2027-01");
        assert_eq!(months[10]["available"], false);
        assert_eq!(months[10]["bytes"], Value::Null);
        assert_eq!(months[11]["available"], true);
        assert_eq!(months[11]["partial"], true);
        assert_eq!(months[11]["bytes"], 42);
        let day = hour_start(new_year);
        let mut hours = BTreeMap::new();
        hours.insert(0, 7);
        hours.insert(9, 3);
        let series = hour_series(now, started, day, &hours);
        assert_eq!(series[0]["available"], true);
        assert_eq!(series[0]["partial"], true);
        assert_eq!(series[0]["bytes"], 7);
        assert_eq!(series[9]["bytes"], 3);
        assert_eq!(series[10]["future"], false);
        assert_eq!(series[10]["available"], true);
        assert_eq!(series[11]["future"], true);
        assert_eq!(series[11]["bytes"], Value::Null);
    }
}
