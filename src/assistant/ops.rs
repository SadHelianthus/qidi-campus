//! Aggregate-only answers. Qwen may choose a view, never a station, SQL or an action.
use super::{
    ApiResult, Connection, Duration, Error, Value, enabled, generate, json, now, params,
    resolve_station, timestamp,
};
use chrono::Timelike;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    Brief,
    Load,
    Stock,
    Cases,
    Transfer,
    Smart,
}

pub(super) fn recognize(q: &str) -> Option<View> {
    let has = |words: &[&str]| words.iter().any(|s| q.contains(s));
    if has(&[
        "催取",
        "催领",
        "提醒",
        "公告",
        "我的",
        "代取",
        "运单",
        "取件码",
        "学号",
        "账号",
        "帐号",
        "周报",
    ]) {
        return None;
    }
    let sites = has(&[
        "全校",
        "所有站",
        "各站",
        "全站",
        "站点",
        "驿站",
        "各个站",
        "分站",
        "哪个站",
        "各校区",
    ]);
    if has(&["调拨", "调出", "调入", "转仓", "调仓"]) {
        Some(View::Transfer)
    } else if has(&["异常", "破损", "丢失", "错领"])
        && (sites
            || has(&[
                "分析", "原因", "类型", "类别", "分布", "统计", "对比", "未结", "排行",
            ]))
    {
        Some(View::Cases)
    } else if has(&[
        "排班",
        "最忙",
        "繁忙",
        "忙碌",
        "人手",
        "安排人员",
        "安排值班",
        "安排员工",
        "工作量",
        "负荷",
        "忙不过来",
        "负载",
        "吞吐量",
        "业务量",
    ]) {
        Some(View::Load)
    } else if has(&[
        "库存",
        "在库",
        "容量",
        "库位",
        "仓储",
        "占用率",
        "仓位",
        "使用率",
    ]) && (sites
        || has(&[
            "对比",
            "比较",
            "排行",
            "分析",
            "排名",
            "图表",
            "占用率",
            "使用率",
            "分布",
            "压力",
            "预警",
        ]))
    {
        Some(View::Stock)
    } else if has(&[
        "运营简报",
        "每日简报",
        "今日简报",
        "业务简报",
        "简报",
        "运营概况",
        "运营总览",
        "运营情况",
        "运营概览",
    ]) || (sites && has(&["日报", "业务情况", "经营", "今日运营", "今天运营"]))
    {
        Some(View::Brief)
    } else if has(&[
        "综合研判",
        "综合分析",
        "重点关注",
        "优先处理",
        "运营建议",
        "运营诊断",
        "千问解读",
        "优先关注",
    ]) {
        Some(View::Smart)
    } else {
        None
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Site {
    id: i64,
    name: String,
    capacity: i64,
    used: i64,
    waiting: i64,
    staff: i64,
    cases: i64,
    received: i64,
    picked: i64,
    handled: i64,
    incoming: i64,
    late: i64,
    #[serde(skip)]
    available: i64,
    #[serde(skip)]
    outgoing: i64,
}
impl Site {
    fn projected(&self) -> i64 {
        self.used + self.incoming - self.outgoing
    }
    fn pressure(&self) -> f64 {
        self.projected() as f64 / self.capacity.max(1) as f64
    }
    fn rate(&self) -> f64 {
        self.used as f64 / self.capacity.max(1) as f64
    }
    // Include promised deliveries to this station. Don't treat outbound parcels as free slots yet.
    fn room(&self) -> i64 {
        (self.capacity * 78 / 100 - self.used - self.incoming).max(0)
    }
}
pub(super) struct Report {
    view: View,
    rows: Vec<Site>,
    scope: Option<(i64, String)>,
    day: String,
    at: String,
    peak: Option<(i64, i64, i64)>,
    causes: Vec<(String, i64)>,
    draft: Option<Value>,
    request: Option<i64>,
}

fn requested_count(q: &str) -> ApiResult<Option<i64>> {
    let Some((before, _)) = q.split_once("件") else {
        return Ok(None);
    };
    let digits = before
        .trim_end()
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or_default();
    if digits.is_empty() {
        if before.trim_end().ends_with([
            '一', '二', '三', '四', '五', '六', '七', '八', '九', '十', '百', '千', '万', '两',
            '零',
        ]) {
            return Err(Error::bad("请用数字注明调拨数量，例如 5 件。"));
        }
        return Ok(None);
    }
    let n = digits
        .parse::<i64>()
        .ok()
        .filter(|n| (1..=5000).contains(n));
    if n.is_none()
        || before
            .trim_end()
            .trim_end_matches(digits)
            .ends_with(['.', '-', '负'])
    {
        return Err(Error::bad("调拨数量应为 1 至 5000 的正整数。"));
    }
    Ok(n)
}

pub(super) fn read(db: &Connection, view: View, q: &str, prior: &str) -> ApiResult<Report> {
    let time = now();
    let day = time.date_naive().to_string();
    let minute = time.hour() * 60 + time.minute();
    let cleaned = q
        .replace("哪个分站", "哪个站点")
        .replace("所有分站", "所有站点");
    let q = cleaned.as_str();
    let (source, dest) = if view == View::Transfer {
        if let Some((left, right)) = [
            "调拨至",
            "调拨到",
            "转到",
            "调往",
            "调入到",
            "转至",
            "→",
            "调到",
            "送到",
            "调给",
            "调入",
        ]
        .into_iter()
        .find_map(|s| q.split_once(s))
        .or_else(|| q.split_once("件到"))
        .or_else(|| q.split_once("件至"))
        .or_else(|| q.split_once("向"))
        {
            let target = resolve_station(db, right, "")?
                .ok_or_else(|| Error::bad("请明确接收站全名，例如调拨到菜鸟驿站。"))?;
            let origin = resolve_station(db, left, prior)?
                .ok_or_else(|| Error::bad("请明确发出站全名或在下方选站。"))?;
            if origin.0 == target.0 {
                return Err(Error::bad("请指定两个不同的站点。"));
            }
            (Some(origin), Some(target.0))
        } else {
            (resolve_station(db, q, prior)?, None)
        }
    } else {
        (resolve_station(db, q, prior)?, None)
    };
    let id = source.as_ref().map(|s| s.0);
    let request = if view == View::Transfer {
        requested_count(q)?
    } else {
        None
    };
    // One grouped snapshot for all sites. No recipient, phone, notes or tracking numbers leave SQLite.
    let mut all=db.prepare_cached(
        "WITH flow AS (
         SELECT site,sum(kind='received') received,sum(kind='picked') picked,count(*) handled
         FROM station_flow WHERE at>=?1 AND at<=?2 GROUP BY site
        ), stock AS (
          SELECT p.site_id site,count(*) used,sum(p.received_at<?3) late,
             sum(NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL)
              AND NOT EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved')
              AND NOT EXISTS(SELECT 1 FROM visit_items vi JOIN visits v ON vi.visit=v.id WHERE vi.parcel=p.id
                  AND v.day>=?1 AND v.stage IN ('booked','called','waiting'))) available
          FROM parcels p WHERE p.status='stored' GROUP BY p.site_id
        )
        SELECT s.id,s.campus||' · '||s.name,CASE WHEN s.id=1 THEN (SELECT count(*)*18 FROM rack_map) ELSE s.capacity END,
          coalesce(t.used,0),coalesce(t.late,0),coalesce(t.available,0),
          coalesce(f.received,0),coalesce(f.picked,0),coalesce(f.handled,0),
          (SELECT count(*) FROM incidents i JOIN parcels p ON p.id=i.parcel_id WHERE p.site_id=s.id AND i.stage!='resolved'),
          (SELECT count(*) FROM visits v JOIN visit_sites vs ON v.id=vs.visit WHERE vs.site=s.id AND v.day=?1 AND v.stage IN ('waiting','called')),
          (SELECT count(DISTINCT sh.employee) FROM shifts sh JOIN users u ON sh.employee=u.id WHERE sh.site=s.id AND day=?1 AND start<=?4 AND end>?4 AND u.enabled),
          (SELECT count(*) FROM jobs WHERE dest=s.id AND kind='transfer' AND finished IS NULL),
          (SELECT count(*) FROM jobs WHERE site=s.id AND kind='transfer' AND finished IS NULL)
        FROM sites s LEFT JOIN stock t ON t.site=s.id LEFT JOIN flow f ON f.site=s.id
        WHERE ?5 IS NULL OR s.id=?5 ORDER BY s.id"
    )?.query_map(params![day,timestamp(time),timestamp(time-Duration::hours(72)),minute,if view==View::Transfer {None}else{id}],|r|Ok(Site{
        id:r.get(0)?,name:r.get(1)?,capacity:r.get(2)?,used:r.get(3)?,late:r.get(4)?,available:r.get(5)?,
        received:r.get(6)?,picked:r.get(7)?,handled:r.get(8)?,cases:r.get(9)?,waiting:r.get(10)?,staff:r.get(11)?,incoming:r.get(12)?,outgoing:r.get(13)?,
    }))?.collect::<rusqlite::Result<Vec<_>>>()?;
    if all.is_empty() {
        return Err(Error::missing());
    }
    all.sort_by_key(|r| std::cmp::Reverse((r.handled, r.waiting)));
    let mut peak = None;
    if matches!(view, View::Smart | View::Load) {
        // Same person picking up several pieces within one hour counts as one visitor.
        use rusqlite::OptionalExtension;
        peak=db.query_row(
            "WITH hourly AS (
            SELECT p.site_id site,substr(p.picked_at,1,10) day,cast(substr(p.picked_at,12,2) AS INTEGER) h,count(DISTINCT recipient_id) n
            FROM parcels p WHERE p.site_id=?1 AND picked_at>=?2 AND picked_at<?3
            AND NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND kind='delivery' AND stage='done')
            GROUP BY 1,2,3)
            SELECT h,sum(n),count(*) FROM hourly GROUP BY h ORDER BY sum(n) DESC,h LIMIT 1",
            params![all[0].id,(time.date_naive()-Duration::days(7)).to_string(),day],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))
        ).optional()?;
    }
    let causes = if matches!(view, View::Cases | View::Smart) {
        db.prepare_cached("SELECT CASE WHEN i.kind IN ('破损','丢失','错领','拒收','退回') THEN i.kind ELSE '其他' END,count(*)
          FROM incidents i JOIN parcels p ON p.id=i.parcel_id WHERE i.stage!='resolved' AND (?1 IS NULL OR p.site_id=?1)
          GROUP BY 1 ORDER BY 2 DESC,1")?.query_map([id],|r|Ok((r.get(0)?,r.get(1)?)))?.collect::<rusqlite::Result<Vec<(String,i64)>>>()?
    } else {
        vec![]
    };
    let draft = if view == View::Transfer {
        all.sort_by(|a, b| b.pressure().total_cmp(&a.pressure()));
        let from = id.unwrap_or(all[0].id);
        let a = all
            .iter()
            .find(|s| s.id == from)
            .ok_or_else(Error::missing)?;
        let to = all
            .iter()
            .filter(|s| s.id != from && dest.is_none_or(|target| s.id == target))
            .max_by_key(|s| (s.room(), -s.waiting));
        let target = request.unwrap_or_else(|| {
            if a.pressure() >= 0.85 {
                (a.projected() - a.capacity * 78 / 100).max(0)
            } else {
                0
            }
        });
        let proposal=to.and_then(|b|{
            let count=target.min(a.available).min(b.room());
            (count>0).then(||json!({"from":a.id,"to":b.id,"source":a.name,"destination":b.name,"count":count,
                "sourceUsed":a.used,"sourceCapacity":a.capacity,"targetUsed":b.used,"targetCapacity":b.capacity,
                "reserved":b.incoming,"eligible":a.available,"headroom":b.room(),"requested":target}))
        });
        // A scoped question should not show unrequested inventory details for other sites.
        if id.is_some() {
            all.retain(|s| s.id == from)
        }
        proposal
    } else {
        None
    };
    Ok(Report {
        view,
        rows: all,
        scope: source,
        day,
        at: timestamp(time),
        peak,
        causes,
        draft,
        request,
    })
}

impl Report {
    // Qwen only sees a numeric summary and may select one of three fixed report views.
    // The server builds all text and links afresh using the selected view.
    pub(super) async fn answer(mut self, q: String) -> Value {
        let sum = |f: fn(&Site) -> i64| self.rows.iter().map(f).sum::<i64>();
        let used = sum(|r| r.used);
        let capacity = sum(|r| r.capacity);
        let received = sum(|r| r.received);
        let picked = sum(|r| r.picked);
        let handled = sum(|r| r.handled);
        let waiting = sum(|r| r.waiting);
        let staff = sum(|r| r.staff);
        let cases = sum(|r| r.cases);
        let late = sum(|r| r.late);
        let alerts = self.rows.iter().filter(|s| s.rate() >= 0.85).count();
        let mut model = false;
        let smart = self.view == View::Smart;
        if smart {
            let default = if waiting >= 5 {
                View::Load
            } else if alerts > 0 {
                View::Stock
            } else if cases > 0 {
                View::Cases
            } else {
                View::Load
            };
            let prompt = format!(
                "<|im_start|>system\n从校园驿站当班数据选择最需要先查看的面板。只输出面板名。优先疏解排队，其次关注货位，再排查有记录的异常。<|im_end|>\n<|im_start|>user\n等待人数 {waiting}，排班在岗 {staff}，使用率达85%的站点 {alerts}，未结异常 {cases}。<|im_end|>\n<|im_start|>assistant\n"
            );
            let choice = if enabled() {
                generate(prompt, Some(r#"root ::= "排班" | "库存" | "异常""#), None).await
            } else {
                None
            };
            self.view = match choice.as_deref() {
                Some("排班") => {
                    model = true;
                    View::Load
                }
                Some("库存") if alerts > 0 => {
                    model = true;
                    View::Stock
                }
                Some("异常") if cases > 0 => {
                    model = true;
                    View::Cases
                }
                _ => default,
            };
        }
        let mut facts = vec![format!(
            "{} · 北京时间，按提问时的本机业务数据汇总。",
            self.day
        )];
        if smart {
            facts.push(
                if model {
                    "本地千问根据匿名汇总选择观察角度，指标和建议由系统按记录计算。"
                } else {
                    "已按排队、容量预警和未结异常依次检查，使用本机规则选择观察角度。"
                }
                .into(),
            );
        }
        if self.view == View::Stock {
            self.rows.sort_by(|a, b| b.rate().total_cmp(&a.rate()));
        } else if self.view == View::Cases {
            self.rows.sort_by_key(|s| std::cmp::Reverse(s.cases));
        }
        let lead = &self.rows[0];
        let name = &lead.name;
        let scope = self.scope.as_ref().map_or("全校", |s| s.1.as_str());
        let mut lines = Vec::new();
        let (intent, metric) = match self.view {
            View::Load | View::Brief => {
                facts.push("今日业务量按首次入库、签收、调入、调出和异常出库次数相加。同一笔调拨在两端各产生一次操作。排队含已叫号，排班人数不代表已打卡。".into());
                if self.view == View::Brief {
                    lines.push(format!("{scope}今日入库 {received} 件，签收 {picked} 件。当前在库 {used} / {capacity} 件，其中超过 72 小时的有 {late} 件。"));
                    lines.push(format!(
                        "目前排队 {waiting} 人，按班次在岗 {staff} 人，未结异常 {cases} 件。{}",
                        if alerts > 0 {
                            format!("{alerts} 个站点达到容量预警线，建议先核对空位和到站计划。")
                        } else {
                            "各站货位使用率均低于 85%。".into()
                        }
                    ));
                    ("运营简报", "handled")
                } else {
                    let tied = self
                        .rows
                        .iter()
                        .filter(|s| s.handled == lead.handled)
                        .count();
                    let prefix = if self.rows.len() == 1 {
                        String::new()
                    } else if handled == 0 {
                        "今日各站尚无出入库记录。".into()
                    } else if tied > 1 {
                        format!("有 {tied} 站并列最高。")
                    } else {
                        "今日业务量最高的是".into()
                    };
                    lines.push(format!(
                        "{prefix}{name}，共 {} 次操作，当前排队 {} 人，按班次在岗 {} 人。",
                        lead.handled, lead.waiting, lead.staff
                    ));
                    let action = if lead.waiting >= 5 || lead.waiting > 0 && lead.staff == 0 {
                        "建议先核对现场值班，增开一个取件窗口。"
                    } else {
                        "建议在高峰前核对取件窗口与理货岗位的覆盖情况。"
                    };
                    let tip=match self.peak {
                        Some((h,n,days))=>format!("近七个完整日的到站高峰在 {h:02}:00–{:02}:00，{days} 天有记录，共 {n} 人次。{action}",h+1),
                        None if lead.waiting>0=> format!("近七个完整日没有本站到站取件记录。{action}"),
                        None=>"近七个完整日没有本站到站取件记录，暂不推断高峰。请根据预约和现场队列安排值班。".into(),
                    };
                    lines.push(tip);
                    facts.push("按今日操作次数排序，并列时排队更多的站在前。高峰按本站每天每小时去重到站人数累加，剔除宿舍配送签收。".into());
                    ("站点负荷与排班", "handled")
                }
            }
            View::Stock => {
                lines.push(format!(
                    "{scope}在库 {used} / {capacity} 件，{alerts} 站达到 85% 容量预警线。"
                ));
                lines.push(format!(
                    "{name}的使用率为 {:.1}%，可用 {} 个货位，有 {} 件在途调入。{}",
                    lead.rate() * 100.,
                    (lead.capacity - lead.used).max(0),
                    lead.incoming,
                    if alerts > 0 {
                        "建议先确认在途到货和现场空位，再评估调拨。"
                    } else {
                        "建议按正常频率核对库存。"
                    }
                ));
                facts.push(
                    "按使用率从高到低排列。调拨待接收件仍占发出站货位，接收后才计入目标站库存。"
                        .into(),
                );
                ("库存对比", "used")
            }
            View::Cases => {
                lines.push(format!("{scope}现有 {cases} 件未结包裹异常。"));
                if let Some((kind, count)) = self.causes.first() {
                    let tip = match kind.as_str() {
                        "破损" => "先核对入库验收和交接记录。",
                        "错领" | "丢失" => "先核对取件核验记录和货架盘点结果。",
                        "拒收" | "退回" => "先核对退件交接进度。",
                        _ => "建议逐件查看异常中心的处理进度。",
                    };
                    lines.push(format!("按登记类别统计，{kind}有 {count} 件。{tip}"));
                } else {
                    lines.push("暂无可供归类的记录。".into())
                }
                facts.push("只统计尚未结案的包裹异常，按登记类别归类。未核实实际原因，不使用自由文本备注。".into());
                ("异常分析", "cases")
            }
            View::Transfer => {
                let message = if let Some(d) = &self.draft {
                    format!(
                        "{} → {}，建议先核对 {} 件。{}请确认承运合作、包裹尺寸和取件便利性，再到发出站逐件选择并确认。",
                        d["source"].as_str().unwrap_or_default(),
                        d["destination"].as_str().unwrap_or_default(),
                        d["count"],
                        if d["requested"] != d["count"] {
                            "已按可选件数和接收余量下调。"
                        } else {
                            ""
                        }
                    )
                } else if self.request.is_none() && lead.pressure() < 0.85 {
                    format!("{name}计入在途调拨后未达到 85% 预警线，暂无需建议调出。")
                } else {
                    "目前没有满足条件的调拨组合，请检查可选包裹及接收站余量。".into()
                };
                lines.push(message);
                lines.push("仅生成测算草案，未创建调拨单。".into());
                facts.push("按在库加在途调入减在途调出估算压力，默认选择预计使用率最高且达到 85% 的站，目标为 78%。指定件数时按指定量测算。".into());
                facts.push("剔除异常、已有服务、预约和排队中的包裹。优先选 78% 目标线以下余量最多的接收站，预扣在途调入。此处只测算容量，距离与品牌限制请在调度实验室核对。".into());
                ("调拨草案", "used")
            }
            View::Smart => unreachable!(),
        };
        let site = self.scope.as_ref().map(|s| s.0);
        let focus = lead.id;
        json!({"question":q,"filter":site.map(|id|format!("站点#{id}")).unwrap_or_default(),"site":site,"station":scope,
            "cards":[],"targets":[],"graph":[],"intent":intent,"answer":lines.join("\n\n"),"generated":false,"facts":facts,"at":self.at,
            "ops":{"metric":metric,"focus":focus,"model":model,"rows":self.rows,"causes":self.causes,"draft":self.draft}})
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Question, ask, history};
    use super::*;
    use crate::{Api, Input};
    use axum::http::StatusCode;

    #[tokio::test]
    async fn operations_answers_are_scoped_aggregates_and_never_perform_transfers() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("ops.sqlite3");
        crate::initialize(&path, true, None).unwrap();
        let db = crate::connect(&path).unwrap();
        db.execute_batch("INSERT INTO sessions VALUES ('a',1,unixepoch()+180),('s',2,unixepoch()+180);
           INSERT INTO sessions SELECT 'm',user,unixepoch()+180 FROM staff WHERE site=6 AND duty='manager';
           INSERT INTO incidents(parcel_id,creator,kind,note,created_at,updated_at)
           SELECT id,1,'破损','sensitive-free-text','2026-01-01','2026-01-01' FROM parcels WHERE site_id=6 LIMIT 1;").unwrap();
        let api = |key: &str| Api {
            path: path.clone(),
            topic: "assistant",
            token_hash: key.to_owned(),
            behavior: rusqlite::TransactionBehavior::Immediate,
        };
        let query = |key: &str, q: &str, site| {
            ask(
                api(key),
                Input(Question {
                    question: q.into(),
                    previous: String::new(),
                    thread: Some("demo".into()),
                    filter: None,
                    site,
                }),
            )
        };
        for key in ["m", "s"] {
            assert_eq!(
                query(key, "分析全校库存", None).await.unwrap_err().0,
                StatusCode::FORBIDDEN
            );
            assert!(history(api(key)).await.unwrap().0.is_empty());
        }
        let all = query("a", "生成全校运营简报", Some(3)).await.unwrap().0;
        assert_eq!(all["ops"]["rows"].as_array().unwrap().len(), 6);
        assert_eq!(all["cards"], json!([]));
        assert_eq!(all["targets"], json!([]));
        assert!(!all.to_string().contains("tracking"));
        let one = query("a", "生成本站运营简报", Some(6)).await.unwrap().0;
        assert_eq!(one["ops"]["rows"].as_array().unwrap().len(), 1);
        assert_eq!(one["ops"]["rows"][0]["used"], 48);
        let staffing = query("a", "今天哪个驿站最忙，该如何安排人员？", None)
            .await
            .unwrap()
            .0;
        assert_eq!(staffing["intent"], "站点负荷与排班");
        assert_eq!(staffing["ops"]["metric"], "handled");
        let cases = query("a", "分析未结异常原因", Some(6)).await.unwrap().0;
        assert_eq!(cases["ops"]["causes"], json!([["破损", 1]]));
        assert!(!cases.to_string().contains("sensitive-free-text"));
        let chart = query("a", "对比库存和库位使用率", None).await.unwrap().0;
        assert_eq!(chart["ops"]["focus"], 6);
        let job_count = || {
            db.query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        let jobs = job_count();
        let plan = query("a", "根据容量预警生成调拨草案", None)
            .await
            .unwrap()
            .0;
        assert_eq!(plan["ops"]["draft"]["from"], 6);
        assert_eq!(plan["ops"]["draft"]["count"], 6);
        assert_eq!(plan["ops"]["draft"]["eligible"], 47);
        let explicit = query("a", "从申通拼多多驿站调拨 26 件到菜鸟驿站", None)
            .await
            .unwrap()
            .0;
        assert_eq!(explicit["ops"]["draft"]["to"], 3);
        assert_eq!(explicit["ops"]["draft"]["reserved"], 1);
        assert_eq!(explicit["ops"]["draft"]["count"], 14);
        assert_eq!(explicit["ops"]["draft"]["requested"], 26);
        assert!(
            query("a", "从申通拼多多驿站调拨到申通拼多多驿站", None)
                .await
                .is_err()
        );
        assert!(
            query("a", "从申通拼多多驿站调拨到不存在的网点", None)
                .await
                .is_err()
        );
        assert!(query("a", "调拨 -1 件", Some(2)).await.is_err());
        assert!(query("a", "生成本站调拨草案", Some(3)).await.unwrap().0["ops"]["draft"].is_null());
        assert_eq!(jobs, job_count());
        assert!(
            !history(api("a")).await.unwrap().0[0]["messages"]
                .to_string()
                .contains("sensitive-free-text")
        );
    }
}
