// The model never gets a connection, SQL, credentials, or permission to act.
// Build a bounded role-scoped snapshot, release the SQLite transaction, then infer locally.
use crate::{Api, ApiResult, Input, field, now, orders::fee_cents, timestamp};
use crate::{Error, messages, operations};
use axum::{Json, body::Body, response::Response};
use std::convert::Infallible;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
mod ops;
mod outlook;
type Output = mpsc::Sender<Result<String, Infallible>>;
use chrono::Duration;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, process::Stdio};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::Semaphore,
};

const ENGINE: &str = "local-ai/engine/llama-completion";
const MODEL: &str = "local-ai/model.gguf";
static SLOT: Semaphore = Semaphore::const_new(1);
pub(crate) fn busy() -> bool {
    SLOT.available_permits() == 0
}
pub(crate) fn enabled() -> bool {
    Path::new(ENGINE).is_file() && Path::new(MODEL).is_file()
}
pub async fn info(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, u| {
        if !matches!(u.role.as_str(), "admin" | "student") {
            return Err(Error::forbidden());
        }
        let sites = db
            .prepare("SELECT id,campus||' · '||name FROM sites ORDER BY id")?
            .query_map([], |row| {
                Ok(json!({"id":row.get::<_,i64>(0)?,"name":row.get::<_,String>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"available":enabled(),"voice":crate::vision::voice_available(),"sites":sites}))
    })
    .await
}
#[derive(Deserialize)]
pub struct Question {
    question: String,
    #[serde(default)]
    previous: String,
    thread: Option<String>,
    filter: Option<String>,
    site: Option<i64>,
}
fn weight(q: &str) -> Option<f64> {
    for unit in ["公斤", "千克", "kg", "克", "斤"] {
        if let Some((left, _)) = q.split_once(unit) {
            let n = left
                .trim_end()
                .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
                .next()?
                .parse::<f64>()
                .ok()?;
            let kg = match unit {
                "克" => n / 1000.,
                "斤" => n / 2.,
                _ => n,
            };
            return Some(kg);
        }
    }
    None
}
struct Snapshot {
    inventory: String,
    today: String,
    week: String,
    peak: String,
    details: Vec<String>,
    specific: bool,
    cards: Vec<Value>,
    filtered: Option<String>,
    targets: Vec<Value>,
    graph: Vec<Value>,

    pressure: String,
}

fn company(q: &str) -> &'static str {
    [
        "顺丰", "中通", "极兔", "京东", "申通", "韵达", "邮政", "圆通",
    ]
    .into_iter()
    .find(|k| q.contains(k))
    .unwrap_or("")
}
fn tracking(q: &str) -> &str {
    q.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .find(|s| (6..=32).contains(&s.len()) && s.chars().any(|c| c.is_ascii_digit()))
        .unwrap_or("")
}
// A campus with multiple stations is never silently widened to all students.
fn resolve_station(db: &Connection, q: &str, prior: &str) -> ApiResult<Option<(i64, String)>> {
    let sites = db
        .prepare("SELECT id,campus,name FROM sites ORDER BY id")?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for source in [q, prior] {
        if source.is_empty() {
            continue;
        }
        if [
            "全校",
            "全部站点",
            "所有站点",
            "全站",
            "所有校区",
            "全部校区",
        ]
        .iter()
        .any(|w| source.contains(w))
        {
            return Ok(None);
        }
        let by_id = source.split_once("站点#").and_then(|(_, s)| {
            s.split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse::<i64>()
                .ok()
        });
        let has_campus = sites.iter().any(|(_, campus, _)| source.contains(campus));
        let has_name = sites.iter().any(|(_, _, name)| source.contains(name));
        if (!has_campus && source.contains("校区")) || (by_id.is_none() && source.contains("站点#"))
        {
            return Err(Error::bad("没有匹配的校区，请核对校区和站点全名。"));
        }
        if !has_campus && !has_name && by_id.is_none() {
            if [
                "东站", "南站", "西站", "北站", "门站", "区站", "苑站", "楼站", "园站", "分站",
            ]
            .iter()
            .any(|name| source.contains(name))
            {
                return Err(Error::bad("没有匹配的站点，请从下拉菜单选择站点。"));
            }
            continue;
        }
        let mut matches = sites.iter().filter(|(id, campus, name)| {
            by_id.is_none_or(|n| n == *id)
                && (!has_campus || source.contains(campus))
                && (!has_name || source.contains(name))
        });
        let Some((id, campus, name)) = matches.next() else {
            return Err(Error::bad("校区与站点不匹配，请指定一个站点。"));
        };
        if matches.next().is_some() {
            return Err(Error::bad("匹配了多个站点，请同时写明校区和站点名称。"));
        }
        return Ok(Some((*id, format!("{campus} · {name}"))));
    }
    Ok(None)
}

// Only administrators can narrow a parcel lookup to a different account.
// A saved filter contains the stable numeric id, never an ambiguous display name.
fn recipient(db: &Connection, q: &str, prior: &str) -> ApiResult<Option<(i64, String, String)>> {
    let account = ["学号", "账号", "帐号"]
        .iter()
        .find_map(|word| q.split_once(word))
        .map(|(_, tail)| {
            tail.trim_start_matches(['是', '为', '：', ':', ' '])
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
                .next()
                .unwrap_or_default()
        });
    let id = |text: &str| {
        text.split_once("学生#").and_then(|(_, s)| {
            s.split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse::<i64>()
                .ok()
        })
    };
    let marker = id(q);
    let mut stmt=db.prepare(
        "SELECT id,name,username FROM users WHERE role='student' AND id NOT IN (SELECT user FROM staff)
         AND CASE WHEN ?1 IS NOT NULL THEN id=?1 WHEN ?2 IS NOT NULL THEN username=?2
                  ELSE length(name)>=2 AND instr(?3,name)>0 END ORDER BY length(name) DESC LIMIT 2")?;
    let find = |stmt: &mut rusqlite::Statement<'_>, uid: Option<i64>| {
        stmt.query_map(params![uid, account, q], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
    };
    let mut matches = find(&mut stmt, marker)?;
    let named_recipient = ["给", "提醒", "通知"]
        .iter()
        .filter_map(|prefix| q.split_once(prefix).map(|(_, tail)| tail))
        .any(|tail| {
            ["同学", "来取件", "来领取", "的超期", "催取", "取件", "领取"]
                .iter()
                .any(|suffix| {
                    tail.split_once(suffix).is_some_and(|(who, _)| {
                        let who = who.trim();
                        (2..=4).contains(&who.chars().count())
                            && company(who).is_empty()
                            && ![
                                "这", "那", "所有", "全部", "超期", "学生", "同学", "滞留", "他们",
                                "人员", "驿站", "校区", "站", "包裹", "快递", "需要", "可以",
                                "及时", "尽快", "批量", "上面", "刚才", "一单", "一下", "大家",
                            ]
                            .iter()
                            .any(|w| who.contains(w))
                    })
                })
        });
    if matches.is_empty()
        && (named_recipient
            || marker.is_some()
            || account.is_some()
            || q.contains("学生#")
            || q.contains("同学的")
            || q.contains("收件人是"))
    {
        return Err(Error::bad(
            "未找到这位学生，请核对姓名或用「学号」加账号查询。",
        ));
    }
    if matches.is_empty()
        && !q.contains("所有学生")
        && !q.contains("全部学生")
        && let Some(uid) = id(prior)
    {
        matches = find(&mut stmt, Some(uid))?;
        if matches.is_empty() {
            return Err(Error::bad("学生账号已变化，请重新指定。"));
        }
    }
    if matches.len() > 1 {
        return Err(Error::bad("匹配了多位学生，请用「学号」加账号指定一位。"));
    }
    Ok(matches.pop())
}

fn records(
    db: &Connection,
    scope: Option<i64>,
    q: &str,
    site: Option<i64>,
    admin: bool,
) -> ApiResult<Snapshot> {
    let time = now();
    let today = time.date_naive().to_string();
    let end = (time.date_naive() + Duration::days(1)).to_string();
    let week = (time.date_naive() - Duration::days(6)).to_string();
    let old = timestamp(time - Duration::hours(72));
    let (stored, late, arrived, picked, received7, picked7): (i64, i64, i64, i64, i64, i64) = db
        .query_row(
            "SELECT count(*) FILTER(WHERE status='stored'),
                count(*) FILTER(WHERE status='stored' AND received_at<?2),
                count(*) FILTER(WHERE received_at>=?3 AND received_at<?5),
                count(*) FILTER(WHERE picked_at>=?3 AND picked_at<?5),
                count(*) FILTER(WHERE received_at>=?4 AND received_at<?5),
                count(*) FILTER(WHERE picked_at>=?4 AND picked_at<?5)
         FROM parcels WHERE (?1 IS NULL OR recipient_id=?1) AND (?6 IS NULL OR site_id=?6)",
            params![scope, old, today, week, end, site],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )?;
    let (orders,pending,orders7,net):(i64,i64,i64,i64)=db.query_row(
        "SELECT count(*) FILTER(WHERE created_at>=?2 AND created_at<?4),
                count(*) FILTER(WHERE status='pending'),
                count(*) FILTER(WHERE created_at>=?3 AND created_at<?4),
                coalesce(sum(fee_cents) FILTER(WHERE paid_at>=?3 AND paid_at<?4 AND refunded_at IS NULL),0)
         FROM orders WHERE ?1 IS NULL OR sender_id=?1",
        params![scope,today,week,end],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))
    )?;
    let tickets: i64 = db.query_row(
        "SELECT count(*) FROM incidents i JOIN parcels p ON p.id=i.parcel_id
         WHERE stage!='resolved' AND (?1 IS NULL OR recipient_id=?1) AND (?2 IS NULL OR site_id=?2)",
        params![scope,site],
        |r| r.get(0),
    )?;
    let peak: Option<(String, i64)> = db
        .query_row(
            "SELECT substr(picked_at,12,2),count(*) FROM parcels
         WHERE picked_at>=?1 AND picked_at<?3 AND (?2 IS NULL OR recipient_id=?2) AND (?4 IS NULL OR site_id=?4)
         GROUP BY 1 ORDER BY 2 DESC,1 LIMIT 1",
            params![week, scope, end,site],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let number = tracking(q).to_ascii_uppercase();
    let find = number.as_str();
    let specific = !find.is_empty();
    let overdue = ["超过", "超期", "三天", "滞留", "3天", "72小时", "72 小时"]
        .iter()
        .any(|word| q.contains(word));
    let carrier = company(q);
    let mut details = Vec::new();
    let mut cards = Vec::new();
    let mut targets = Vec::new();
    let mut filtered = None;
    {
        let mut stmt=db.prepare(
        "SELECT p.id,p.tracking,p.shelf,p.carrier,p.status,p.received_at,p.recipient_id,
           EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved'),
           rc.id IS NOT NULL AND (rc.last_sent IS NULL OR rc.last_sent<?6),
           (SELECT kind FROM jobs WHERE parcel=p.id AND finished IS NULL),p.site_id,
            (SELECT campus||' · '||name FROM sites WHERE id=p.site_id),
            rc.name,rc.username,EXISTS(SELECT 1 FROM sent_alerts WHERE owner=p.recipient_id AND kind='late' AND object=p.id AND day=?6)
         FROM parcels p LEFT JOIN reminder_candidates rc ON rc.id=p.id AND ?8 AND p.received_at<?4
         WHERE (?1 IS NULL OR p.recipient_id=?1) AND (?7 IS NULL OR p.site_id=?7)
           AND ((?2!='' AND p.tracking=?2) OR (?2='' AND status='stored'
           AND (?3=0 OR p.received_at<?4) AND instr(carrier,?5)>0))
         ORDER BY p.received_at DESC,p.id DESC")?;
        let mut rows = stmt.query(params![
            scope, find, overdue, old, carrier, today, site, admin
        ])?;
        let mut n = 0;
        while let Some(r) = rows.next()? {
            n += 1;
            let (id, no, shelf, c, status, received, owner, blocked, eligible): (
                i64,
                String,
                String,
                String,
                String,
                Option<String>,
                i64,
                bool,
                bool,
            ) = (
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            );
            let late = received.as_ref().is_some_and(|t| t < &old) && status == "stored";
            let job: Option<String> = r.get(9)?;
            let site_id: i64 = r.get(10)?;
            let station: String = r.get(11)?;
            if admin && late && eligible && targets.len() < 50 {
                targets
                    .push(json!({"id":id,"tracking":no,"owner":owner,"name":r.get::<_,String>(12)?,"username":r.get::<_,String>(13)?,"automatic":r.get::<_,bool>(14)?,"site":site_id,"station":station,"carrier":c,"shelf":shelf}));
            }
            if n <= 8 {
                let desc = match status.as_str() {
                    "stored" if blocked => "异常处理中",
                    "stored" if job.is_some() => match job.as_deref() {
                        Some("delivery") => "上门配送中",
                        Some("locker") => "智能柜待取",
                        _ => "调拨中",
                    },
                    "stored" => "待取",
                    "picked" => "已取",
                    "pending" => "待入库",
                    _ => "异常出库",
                };
                cards.push(json!({"id":id,"tracking":no,"carrier":c,"shelf":shelf,"status":desc,"site":site_id,"station":station,"stored":status=="stored","late":late}));
                if specific || scope.is_some() || site.is_some() || overdue || !carrier.is_empty() {
                    details.push(format!("{c} {no} · {station} · {desc} {shelf}"))
                }
            }
        }
        if specific && n == 0 {
            details.push("你的可见范围内未找到该运单。".into());
        }
        if !specific && (!carrier.is_empty() || site.is_some() || overdue) {
            let condition = if overdue {
                "超过 72 小时未取"
            } else {
                "待取"
            };
            filtered = Some(format!("{carrier}有 {n} 件包裹{condition}。"));
        }
    }
    // One bounded query for the graph, with receipt attribution fixed at intake.
    let first = time.date_naive() - Duration::days(13);
    let mut graph = Vec::new();
    let mut prior_net = 0;
    let mut inbound7 = 0;
    let mut statement = db.prepare(
        "SELECT substr(f.at,1,10),sum(f.kind='received'),sum(f.kind='picked')
         FROM station_flow f JOIN parcels p ON p.id=f.parcel
         WHERE f.at>=?1 AND f.at<?2 AND f.kind IN ('received','picked')
            AND (?3 IS NULL OR f.site=?3) AND (?4 IS NULL OR p.recipient_id=?4)
         GROUP BY 1",
    )?;
    let counts = statement
        .query_map(params![first.to_string(), end, site, scope], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?),
            ))
        })?
        .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;
    for i in 0..14 {
        let day = (first + Duration::days(i)).to_string();
        let (inbound, outbound) = counts.get(&day).copied().unwrap_or_default();
        if i < 7 {
            prior_net += inbound - outbound
        } else {
            inbound7 += inbound;
            graph.push(
                json!({"label":day[5..].replace('-',"/"),"received":inbound,"picked":outbound}),
            );
        }
    }
    let (arrived, received7) = if site.is_some() {
        (counts.get(&today).copied().unwrap_or_default().0, inbound7)
    } else {
        (arrived, received7)
    };
    let net_in = received7 - picked7;
    let pressure = format!(
        "近七天入库 {received7} 件，取走 {picked7} 件，相差 {net_in} 件。前七天差额为 {prior_net} 件。差额不含退回、丢失等异常出库，不能单独用来判断积压原因。"
    );
    Ok(Snapshot {
        inventory: format!(
            "当前有 {stored} 件待取，其中 {late} 件超过 72 小时。未结异常 {tickets} 件。"
        ),
        today: if site.is_some() {
            format!("今天（{today}）入库 {arrived} 件，签收 {picked} 件。")
        } else {
            format!(
                "今天（{today}）入库 {arrived} 件，取件 {picked} 件，新寄件 {orders} 单。当前待接单 {pending} 单。"
            )
        },
        week: if site.is_some() {
            format!("近 7 天（{week} 至 {today}）入库 {received7} 件，签收 {picked7} 件。")
        } else {
            format!(
                "近 7 天（{week} 至 {today}）入库 {received7} 件，取件 {picked7} 件，寄件 {orders7} 单，模拟支付净额 {} 元。",
                net / 100
            )
        },
        peak: match peak {
            Some((hour, n)) => format!("近 7 天取件最高峰在 {hour}:00–{hour}:59，合计 {n} 件。"),
            None => "近七天暂无取件记录。".into(),
        },
        details,
        specific,
        cards,
        filtered,
        targets,
        graph,

        pressure,
    })
}

const INTENT_GRAMMAR: &str = r#"root ::= "待取包裹" | "今日业务" | "超期件" | "费用" | "周报" | "高峰" | "公告草稿" | "咨询""#;
async fn generate(
    prompt: String,
    grammar: Option<&str>,
    stream: Option<&Output>,
) -> Option<String> {
    let _guard = SLOT.try_acquire().ok()?;
    let mut cmd = Command::new(ENGINE);
    cmd.env_remove("QIDI_ADMIN_PASSWORD");
    if let Some(grammar) = grammar {
        cmd.args(["--grammar", grammar]);
    }
    let mut child = cmd
        .args([
            "--no-conversation",
            "--no-display-prompt",
            "--no-escape",
            "--no-warmup",
            "-m",
            MODEL,
            "-n",
            if grammar.is_some() { "12" } else { "180" },
            "-c",
            "3072",
            "--temp",
            "0",
            "-f",
            "/dev/stdin",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    child
        .stdin
        .take()?
        .write_all(prompt.as_bytes())
        .await
        .ok()?;
    let reply = tokio::time::timeout(std::time::Duration::from_secs(40), async {
        let mut stdout = child.stdout.take()?;
        let mut buf = [0u8; 512];
        let mut bytes = Vec::new();
        let mut emitted = 0;
        loop {
            let n = stdout.read(&mut buf).await.ok()?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
            if let Some(out) = stream
                && let Ok(text) = std::str::from_utf8(&bytes)
            {
                let end = text.find('[').unwrap_or(text.len());
                if end > emitted {
                    send(out, json!({"delta":&text[emitted..end]})).await?;
                    emitted = end;
                }
            }
        }
        if !child.wait().await.ok()?.success() {
            return None;
        }
        Some(
            String::from_utf8_lossy(&bytes)
                .replace("[end of text]", "")
                .replace("**", "")
                .trim()
                .to_owned(),
        )
    })
    .await
    .ok()??;
    (!reply.is_empty()).then_some(reply)
}
async fn send(out: &Output, data: Value) -> Option<()> {
    out.send(Ok(format!("{data}\n"))).await.ok()
}
pub async fn stream(api: Api, Input(input): Input<Question>) -> Response {
    let (tx, rx) = mpsc::channel(32);
    tokio::spawn(async move {
        tokio::select! {
            _=tx.closed()=>{},
            result=answer(api,input,Some(&tx))=>{
                let event=match result {Ok(Json(value))=>json!({"final":value}),Err(e)=>json!({"error":e.1})};
                send(&tx,event).await;
            }
        }
    });
    Response::builder()
        .header("Content-Type", "application/x-ndjson; charset=utf-8")
        .body(Body::from_stream(ReceiverStream::new(rx)))
        .unwrap()
}
pub async fn ask(api: Api, Input(input): Input<Question>) -> ApiResult<Json<Value>> {
    answer(api, input, None).await
}
async fn answer(mut api: Api, input: Question, out: Option<&Output>) -> ApiResult<Json<Value>> {
    let q = field(&input.question, "提问", 1, 360)?
        .replace("<|", "")
        .replace("|>", "");
    let previous = field(&input.previous, "上文", 0, 720)?
        .replace("<|", "")
        .replace("|>", "");
    let follow = [
        "其中",
        "这些",
        "这个",
        "这件",
        "这批",
        "这单",
        "这一单",
        "这位",
        "这家",
        "这条",
        "这里",
        "他们",
        "它们",
        "那",
        "刚才",
        "再",
        "呢",
        "上面",
        "这几",
        "给他",
    ]
    .iter()
    .any(|f| q.contains(f));
    let remind = ["催取", "提醒", "催领", "催拿"]
        .iter()
        .any(|f| q.contains(f))
        && !q.contains("公告");
    // Preserve only the last result's filters for follow-up queries.
    // An explicit new carrier or tracking number replaces the previous selection.
    let prior = input
        .filter
        .as_deref()
        .unwrap_or_else(|| previous.lines().next_back().unwrap_or(""));
    // Account numbers and internal ids must not be mistaken for tracking numbers.
    let mut lookup = q.clone();
    for marker in ["学号", "账号", "帐号", "学生#", "站点#"] {
        if let Some((_, s)) = q.split_once(marker) {
            let value = s
                .trim_start_matches(['是', '为', '：', ':', ' '])
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
                .next()
                .unwrap_or_default();
            if !value.is_empty() {
                lookup = lookup.replacen(value, " ", 1);
            }
        }
    }
    if follow && company(&q).is_empty() && tracking(&q).is_empty() && !q.contains("全部") {
        lookup.push_str(&format!(" {} {}", company(prior), tracking(prior)));
    }
    if remind
        || (follow
            && ["超过", "72", "超期", "滞留", "三天", "3天"]
                .iter()
                .any(|w| prior.contains(w)))
    {
        lookup.push_str(" 超期");
    }
    let filtered_overdue = lookup.contains("超期");
    let mut filter = format!(
        "{} {} {}",
        company(&lookup),
        tracking(&lookup),
        if ["超过", "超期", "三天", "滞留", "3天", "72小时", "72 小时"]
            .iter()
            .any(|word| lookup.contains(word))
        {
            "超期"
        } else {
            ""
        }
    );
    let recorder = Api {
        topic: "assistant",
        path: api.path.clone(),
        token_hash: api.token_hash.clone(),
        behavior: rusqlite::TransactionBehavior::Immediate,
    };
    api.behavior = rusqlite::TransactionBehavior::Deferred;
    let contains = |options: &[&str]| options.iter().any(|s| q.contains(s));
    let forecasting = !remind
        && contains(&["客流", "明天", "预测", "预计", "未来七天", "未来7天"])
        && contains(&["客流", "取件", "人", "高峰", "领取"]);
    let report = !remind && contains(&["日报", "爆仓", "满仓", "仓库压力", "库存压力", "仓储压力"]);
    let business_hours = !remind
        && contains(&[
            "营业时间",
            "几点关门",
            "几点开门",
            "几点下班",
            "营业到",
            "营业吗",
        ]);
    let (lo, hi) = if q.contains("上午") {
        (8, 12)
    } else if q.contains("下午") {
        (12, 18)
    } else if q.contains("晚上") {
        (18, 20)
    } else {
        (0, 24)
    };
    let last = if follow {
        prior.to_owned()
    } else {
        String::new()
    };
    let current = q.clone();
    if outlook::matches(&q) {
        let scope = input.site.map(|id| format!("站点#{id}")).unwrap_or(last);
        let Json(result) = api
            .authenticated(move |db, u| {
                u.require_admin()?;
                u.permit("reports")?;
                outlook::read(db, &current, &scope)
            })
            .await?;
        return finish(recorder, input.thread, out, result).await;
    }
    if let Some(view) = ops::recognize(&q) {
        let scope = input.site.map(|id| format!("站点#{id}")).unwrap_or(last);
        let Json(report) = api
            .authenticated(move |db, u| {
                u.require_admin()?;
                u.permit("reports")?;
                ops::read(db, view, &current, &scope)
            })
            .await?;
        let result = report.answer(q).await;
        return finish(recorder, input.thread, out, result).await;
    }
    let Json((admin, snapshot, station, owner, insights, hours)) = api
        .authenticated(move |db, u| {
            if !matches!(u.role.as_str(), "admin" | "student") {
                return Err(Error::forbidden());
            }
            let admin = u.scope().is_none();
            let selected = resolve_station(
                db,
                &current,
                &input
                    .site
                    .map(|id| format!("站点#{id}"))
                    .unwrap_or_else(|| last.clone()),
            )?;
            let owner = if admin && !(report || forecasting || business_hours) {
                recipient(db, &current, &last)?
            } else {
                None
            };
            if (forecasting || report || business_hours)
                && selected.is_none()
                && ["全校", "全站", "所有站点", "全部站点"]
                    .iter()
                    .any(|s| current.contains(s))
            {
                return Err(Error::bad("请指定一个站点查看营业时间、客流或日报。"));
            }
            let station = if selected.is_none() && (forecasting || report || business_hours) {
                Some(db.query_row(
                    "SELECT id,campus||' · '||name FROM sites WHERE id=1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            } else {
                selected
            };
            let id = station.as_ref().map(|s| s.0);
            let target_site = id.unwrap_or(1);
            let forecast = if admin && (forecasting || report) {
                u.permit("reports")?;
                Some(crate::intelligence::snapshot(db, target_site, lo, hi)?)
            } else {
                None
            };
            let hours: (i64, i64) = db.query_row(
                "SELECT opens,closes FROM branch_hours WHERE site=?",
                [target_site],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Ok((
                admin,
                records(
                    db,
                    u.scope().or_else(|| owner.as_ref().map(|o| o.0)),
                    &lookup,
                    id,
                    admin,
                )?,
                station,
                owner,
                forecast,
                hours,
            ))
        })
        .await?;
    if let Some((id, _)) = &station {
        filter.push_str(&format!(" 站点#{id}"))
    }
    if let Some((id, _, _)) = &owner {
        filter.push_str(&format!(" 学生#{id}"));
    }
    let scope = station.as_ref().map(|s| s.1.as_str()).unwrap_or(if admin {
        "全站"
    } else {
        "仅当前学生本人"
    });
    let scope = owner
        .as_ref()
        .map(|(_, name, username)| format!("{scope} · {name}（{username}）"))
        .unwrap_or_else(|| scope.to_string());
    let task = format!(
        "<|im_start|>system\n判断本次问题的业务类型，只输出一个分类。查询库存、位置、运单、没领取的包裹是待取包裹。查询入库量、寄件量、已取件是今日业务。查询滞留属于超期件。其他包括使用方法和流程是咨询。分类：待取包裹、今日业务、超期件、费用、周报、高峰、公告草稿、咨询。<|im_end|>\n<|im_start|>user\n上一个问题：{previous}\n本次问题：{q}<|im_end|>\n<|im_start|>assistant\n"
    );
    // Classify only unclear queries. A model is never needed to read a report
    // or propose a reminder, and cannot trigger a send.
    let predicted;
    let intent = if remind {
        "催取方案"
    } else if forecasting {
        "客流估算"
    } else if report {
        "运营日报"
    } else if contains(&[
        "仓库压力",
        "积压",
        "库存压力",
        "仓储压力",
        "趋势",
        "图表",
        "曲线",
    ]) {
        "运营分析"
    } else if contains(&["起草", "草拟", "写一", "拟一"]) && contains(&["公告", "通知"])
    {
        "公告草稿"
    } else if weight(&q.to_lowercase()).is_some() || contains(&["运费", "多少钱", "寄费"]) {
        "费用"
    } else if business_hours {
        "营业时间"
    } else if contains(&["代取", "帮取"]) {
        "代取指引"
    } else if contains(&["高峰", "时段", "几点最多"]) {
        "高峰"
    } else if contains(&["周报", "一周", "运营报告", "周总结", "近7天", "近七天"]) {
        "周报"
    } else if contains(&["今日", "今天", "待接", "异常"])
        && contains(&["入库", "签收", "业务", "寄件", "接单", "异常"])
    {
        "今日业务"
    } else if filtered_overdue
        || contains(&["超过", "超期", "滞留", "三天", "3天", "72小时", "72 小时"])
    {
        "超期件"
    } else if contains(&[
        "待取",
        "未取",
        "没取",
        "没有领取",
        "没领",
        "放在哪",
        "在哪里",
        "货架",
        "库存",
    ]) || snapshot.specific
        || snapshot.filtered.is_some()
    {
        "待取包裹"
    } else if contains(&[
        "取件码",
        "如何",
        "怎么",
        "营业",
        "代取",
        "规则",
        "步骤",
        "你好",
    ]) {
        "咨询"
    } else if contains(&["今日", "今天", "待接", "异常"]) {
        "今日业务"
    } else {
        predicted = if enabled() {
            generate(task, Some(INTENT_GRAMMAR), None).await
        } else {
            None
        };
        predicted.as_deref().unwrap_or("咨询")
    };
    let mut generated = false;
    let mut lines = Vec::new();
    let mut facts = Vec::new();
    let mut cards = Vec::new();
    let mut targets = Vec::new();
    let mut graph = Vec::new();
    match intent {
        "催取方案" => {
            if !admin {
                lines.push("只有管理员可以发送催取提醒。".into());
            } else {
                targets = snapshot.targets;
                lines.push(format!("本批可提醒 {} 件。仅含入库超过 72 小时、可到站自取、收件人已开启提醒且今天尚未人工催取的包裹。每批最多 50 件。",targets.len()));
                if !targets.is_empty() {
                    lines.push("请核对运单和通知正文，确认后才会发送站内消息。".into())
                }
            }
        }
        "客流估算" | "运营日报" => {
            if let Some(data) = insights {
                if forecasting {
                    if let Some(n) = data["tomorrow"].as_i64() {
                        lines.push(format!(
                            "预计明天 {lo:02} 时至 {hi:02} 时，约有 {n} 名收件人到站。"
                        ));
                        if let Some(hour) = data["forecast"][0]["peak"].as_u64() {
                            lines.push(format!("明天预计高峰为 {hour:02}:00–{:02}:00。", hour + 1));
                        }
                        if let Some(points) = data["forecast"].as_array() {
                            lines.push(
                                points
                                    .iter()
                                    .filter_map(|x| {
                                        Some(format!(
                                            "{}  {} 人",
                                            &x["date"].as_str()?[5..],
                                            x["people"].as_i64()?
                                        ))
                                    })
                                    .collect::<Vec<_>>()
                                    .join("   ·   "),
                            );
                        }
                        facts.push("按收件账号去重，剔除宿舍配送。使用完整自然日，比较同星期加权与 14 日均值。实际客流受课表和假期影响。".into());
                    } else {
                        lines.push(
                            "此时段样本不足。需要至少 14 个完整自然日，且近 14 天有到站取件记录。"
                                .into(),
                        )
                    }
                } else {
                    lines.push(data["summary"].as_str().unwrap_or_default().to_string());
                    if let Some(days) = data["daysToFull"].as_i64() {
                        lines.push(if days == 0 {
                            "当前货位已满。".to_owned()
                        } else {
                            format!("按近 7 日净增估算，约 {days} 天后满仓。")
                        });
                    }
                    if let Some(actions) = data["actions"].as_array() {
                        lines.extend(
                            actions
                                .iter()
                                .filter_map(|x| x.as_str().map(str::to_string)),
                        )
                    }
                    graph = snapshot.graph;
                }
            } else {
                lines.push("运营预测仅向驿站管理员开放。".into())
            }
        }
        "运营分析" => {
            lines.push(snapshot.pressure);
            lines.push(snapshot.inventory);
            graph = snapshot.graph;
        }

        "营业时间" => lines.push(format!(
            "常规营业时间为 {:02}:{:02} 至 {:02}:{:02}。如有调整，请以驿站公告为准。",
            hours.0 / 60,
            hours.0 % 60,
            hours.1 / 60,
            hours.1 % 60
        )),
        "费用" => {
            if let Some(kg) = weight(&q.to_lowercase()) {
                if (0.01..=50.).contains(&kg) {
                    lines.push(format!(
                        "{kg} 公斤的模拟运费为 {} 元。",
                        fee_cents(kg) / 100
                    ));
                } else {
                    lines.push("可寄重量为 0.01 至 50 公斤。".into())
                }
            }

            let rule = "模拟计价为首公斤 10 元，续重每公斤 3 元，不足一公斤向上取整。";
            lines.push(rule.into());
            facts.push(format!("寄件订单计费规则 · {rule}"));
        }
        "代取指引" => {
            lines.push("在学生端打开「我的包裹」，点开待取包裹，选择「授权代取」。填写代取人姓名，生成并保存代取码，只发给本人。".into());
            lines.push("代取码 10 分钟内可用一次。工作人员扫码，核对代取人姓名后确认取件。重新生成或撤销授权会让旧码失效。".into());
        }
        "公告草稿" => {
            let request = if contains(&["及时领取", "尽快领取", "及时取件", "尽快取件"])
                && q.chars().count() <= 20
            {
                "请将下列文案润色为一段自然友好的校园驿站通知，保留原意且不添加新规定。只输出通知正文，控制在80字内。\n各位同学，收到栖递到站提醒后，请尽快到消息中标明的驿站取件，向工作人员出示取件码。如无法亲自前往，可在包裹详情中授权同学代取。谢谢配合！"
            } else {
                &q
            };
            let prompt = format!(
                "<|im_start|>system\n你负责起草校园快递驿站的简短通知。只输出一段礼貌的通知正文，不要标题和落款，仅基于已给信息作答，不引入新要求。<|im_end|>\n<|im_start|>user\n{request}<|im_end|>\n<|im_start|>assistant\n"
            );
            let draft = if enabled() {
                generate(prompt, None, out).await
            } else {
                None
            };
            generated = draft.is_some();
            lines.push(
                draft
                    .map(|s| format!("公告草稿 · 发布前请核对\n{s}"))
                    .unwrap_or_else(|| "本地模型未就绪或正忙，请稍后再试。".into()),
            );
        }
        "高峰" => {
            graph = snapshot.graph;
            facts.push(snapshot.peak);
            lines.clone_from(&facts);
        }
        "今日业务" => {
            graph = snapshot.graph;
            facts.extend([snapshot.today, snapshot.inventory]);
            lines.clone_from(&facts);
        }
        "待取包裹" | "超期件" => {
            cards = snapshot.cards;
            facts.push(snapshot.inventory.clone());
            facts.extend_from_slice(&snapshot.details);
            if !snapshot.specific {
                lines.push(snapshot.filtered.unwrap_or(snapshot.inventory));
            }
            if snapshot.details.len() == 8 {
                lines.push("以下显示最近的 8 件。".into());
            }
            lines.extend(snapshot.details);
        }
        "周报" => {
            graph = snapshot.graph;
            lines.push(format!("{scope} · 近七天业务简报"));
            facts.extend([snapshot.week, snapshot.inventory, snapshot.peak]);
            lines.extend_from_slice(&facts);
            lines.push("建议按高峰时段安排取件值班，并优先排查超期包裹和未结异常。".into());
        }
        _ => {
            let prompt = format!(
                "<|im_start|>system\n你是栖递校园快递助手。用简体中文直接回答，只提供校园快递相关建议，不得声称已执行操作。未知数据请说明不能查询。不能编造数字、人名、运单和取件码。公告只给待核实的草稿，无需署名或日期。规则：各站营业时间请查询站点服务，调整见公告。寄件首公斤10元，续重每公斤3元向上取整。学生在我的包裹详情查看动态二维码和授权代取，填写代取人姓名，保存代取码交给代取人，十分钟内使用一次。支付仅模拟。数据权限：{scope}。<|im_end|>\n<|im_start|>user\n上一问：{previous}\n本次问题：{q}<|im_end|>\n<|im_start|>assistant\n"
            );
            let reply = if enabled() {
                generate(prompt, None, out).await
            } else {
                None
            };
            generated = reply.is_some();
            lines.push(reply.unwrap_or_else(|| {
                "本地模型未就绪或正忙。你仍可查询待取包裹、费用、高峰和周报。".into()
            }))
        }
    }
    if (station.is_some() || owner.is_some()) && intent != "周报" {
        lines.insert(0, scope.to_owned())
    }
    let answer = lines.join("\n\n");
    let response = json!({"question":q,"recipient":owner.as_ref().map(|o|o.0),"station":station.as_ref().map(|s|s.1.as_str()),"site":station.as_ref().map(|s|s.0),"filter":filter.trim(),"cards":cards,"targets":targets,"graph":graph,"intent":intent,"answer":answer,"generated":generated,"facts":facts,"at":timestamp(now())});
    let stream = if generated && matches!(intent, "公告草稿" | "咨询") {
        None
    } else {
        out
    };
    finish(recorder, input.thread, stream, response).await
}

async fn finish(
    recorder: Api,
    thread: Option<String>,
    out: Option<&Output>,
    response: Value,
) -> ApiResult<Json<Value>> {
    if let Some(tx) = out {
        let answer = response["answer"].as_str().unwrap_or_default();
        let chars = answer.chars().collect::<Vec<_>>();
        for chunk in chars.chunks(12) {
            if send(tx, json!({"delta":chunk.iter().collect::<String>()}))
                .await
                .is_none()
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(14)).await;
        }
    }
    if let Some(thread) = thread {
        if thread.len() > 50
            || thread.is_empty()
            || !thread
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err(Error::bad("会话标识无效"));
        }
        let mut saved = response.clone();
        saved["targets"] = json!([]);
        let _=recorder.authenticated(move |db,u|{
            db.execute("INSERT INTO conversations(user,thread,message) VALUES(?,?,?)",params![u.id,thread,saved.to_string()])?;
            db.execute("DELETE FROM conversations WHERE user=?1 AND id NOT IN (SELECT id FROM conversations WHERE user=?1 ORDER BY id DESC LIMIT 80)",[u.id])?;
            Ok(())
        }).await?;
    }
    Ok(Json(response))
}

#[derive(Deserialize)]
pub struct Target {
    site: i64,
    id: i64,
    owner: i64,
    tracking: String,
    shelf: String,
}
#[derive(Deserialize)]
pub struct Reminders {
    targets: Vec<Target>,
    body: String,
}
pub async fn notify(api: Api, Input(request): Input<Reminders>) -> ApiResult<Json<Value>> {
    api.authenticated(move|db,u|{
        u.require_admin()?;
        let body=field(&request.body,"通知正文",4,240)?;
        let n=request.targets.len();
        if !(1..=50).contains(&n){return Err(Error::bad("每次可提醒 1 到 50 件包裹"))}
        let time=now();
        let today=time.date_naive().to_string();
        let old=timestamp(time-Duration::hours(72));
        for target in request.targets{
            operations::ensure_clear(db,target.id)?;
            let valid:bool=db.query_row(
                "SELECT EXISTS(SELECT 1 FROM reminder_candidates WHERE id=?1 AND tracking=?2 AND recipient_id=?3 AND shelf=?4
                 AND site_id=?7 AND received_at<?5 AND (last_sent IS NULL OR last_sent<?6))",
                params![target.id,target.tracking,target.owner,target.shelf,old,today,target.site],|r|r.get(0))?;
            if !valid{return Err(Error::conflict("包裹状态或提醒偏好已变化，或今天已提醒，请重新查询。本批未发送。"))}
            let station:String=db.query_row("SELECT campus||' · '||name FROM sites WHERE id=?",[target.site],|r|r.get(0))?;
            messages::send(db,target.owner,"parcel",target.id,"超期取件提醒",&format!("{} · {station} · {} · {body}",target.tracking,target.shelf))?;
            operations::log(db,"助手","发送催取提醒",&target.tracking,"管理员确认 · 站内消息")?;
        }
        Ok(json!({"sent":n}))
    }).await
}

pub async fn history(api: Api) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(|db, u| {
        let rows = db
            .prepare(
                "SELECT thread,message FROM conversations WHERE user=? ORDER BY id DESC LIMIT 80",
            )?
            .query_map([u.id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut threads: Vec<Value> = Vec::new();
        for (thread, message) in rows {
            let mut value: Value = serde_json::from_str(&message).map_err(Error::internal)?;
            value["historic"] = json!(true);
            if let Some(t) = threads.iter_mut().find(|t| t["id"] == thread) {
                t["messages"].as_array_mut().unwrap().insert(0, value);
            } else {
                threads.push(json!({"id":thread,"messages":[value]}));
            }
        }
        Ok(threads)
    })
    .await
}
pub async fn forget(
    api: Api,
    axum::extract::Path(thread): axum::extract::Path<String>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        db.execute(
            "DELETE FROM conversations WHERE user=? AND thread=?",
            params![u.id, thread],
        )?;
        Ok(json!({"ok":true}))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn preview_scope_and_new_preference_checked_again_on_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assistant.db");
        crate::initialize(&path, false, Some("demo-test-1234")).unwrap();
        let db = crate::connect(&path).unwrap();
        db.execute_batch("
            INSERT INTO sites VALUES(2,'北校区','桂园站',20),(3,'西校区','桂园站',10);
            INSERT INTO users(username,password_hash,name,role,phone,email,dorm) VALUES
              ('20260002','','张小云','student','','',''),('20260003','','王点点','student','','','');
            INSERT INTO sessions VALUES('admin',1,unixepoch()+120);
        ").unwrap();
        let api = || Api {
            path: path.clone(),
            topic: "assistant",
            token_hash: "admin".to_owned(),
            behavior: rusqlite::TransactionBehavior::Immediate,
        };
        let question = |q: &str, filter: &str| {
            ask(
                api(),
                Input(Question {
                    question: q.to_string(),
                    previous: String::new(),
                    thread: None,
                    filter: Some(filter.to_string()),
                    site: None,
                }),
            )
        };
        assert!(question("提醒桂园站超期取件", "").await.is_err());
        assert!(question("提醒未知校区的同学", "").await.is_err());
        assert!(question("提醒未知校区校园驿站的同学", "").await.is_err());
        assert!(question("提醒张三来取件", "").await.is_err());
        db.execute("INSERT INTO parcels(tracking,carrier,recipient_id,shelf,pickup_code,status,received_at,site_id) VALUES
            ('NORTH-01','顺丰',2,'S2-1','123456','stored',?1,2),
            ('NORTH-02','顺丰',3,'S2-2','123457','stored',?1,2),
            ('OTHER-03','顺丰',2,'S3-1','123458','stored',?1,3)",[timestamp(now()-Duration::days(4))]).unwrap();
        let proposal = question("给北校区桂园站学号20260002的学生催取提醒", "")
            .await
            .unwrap()
            .0;
        let list = proposal["targets"].as_array().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["tracking"], "NORTH-01");
        let follow = question("再提醒这位同学", proposal["filter"].as_str().unwrap())
            .await
            .unwrap()
            .0;
        assert_eq!(follow["targets"], proposal["targets"]);
        let named = question("请提醒北校区的张小云来取件", "").await.unwrap().0;
        assert_eq!(named["targets"], proposal["targets"]);
        let send = || {
            notify(
                api(),
                Input(
                    serde_json::from_value(json!({"body":"请凭取件码领取","targets":list}))
                        .unwrap(),
                ),
            )
        };
        db.execute("INSERT INTO muted VALUES(2,'late')", [])
            .unwrap();
        assert_eq!(
            send().await.unwrap_err().0,
            axum::http::StatusCode::CONFLICT
        );
        assert!(
            question("请提醒北校区的张小云来取件", "").await.unwrap().0["targets"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        db.execute("DELETE FROM muted WHERE owner=2", []).unwrap();
        assert_eq!(send().await.unwrap().0["sent"], 1);
        let text: String = db
            .query_row(
                "SELECT body FROM messages WHERE title='超期取件提醒' AND user_id=2",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(text.contains("北校区 · 桂园站 · S2-1"));
        assert_eq!(
            send().await.unwrap_err().0,
            axum::http::StatusCode::CONFLICT
        );
    }
}
