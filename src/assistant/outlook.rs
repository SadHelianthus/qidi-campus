//! Constrained, inspectable natural-language answers from station aggregates.
//! Never print a zero for a station that lacks the required sample history.
use super::{ApiResult, Connection, Value, json, resolve_station};
pub(super) fn matches(q: &str) -> bool {
    let has = |terms: &[&str]| terms.iter().any(|x| q.contains(x));
    if has(&["我的", "取件码", "催取", "运单", "公告", "提醒", "查询包裹"]) {
        return false;
    }
    let future = has(&["明天", "明日", "预测", "预计"]);
    future
        && (has(&[
            "到货",
            "到件",
            "入库量",
            "入库多少",
            "排班",
            "几个人值班",
            "人手",
            "缺岗",
        ]) || (has(&["各站", "各个站", "所有站", "全校"]) && has(&["客流", "取件人数"])))
}
fn clock(m: &Value) -> String {
    let m = m.as_i64().unwrap_or_default();
    format!("{:02}:{:02}", m / 60, m % 60)
}
pub(super) fn read(db: &Connection, q: &str, prior: &str) -> ApiResult<Value> {
    let station = if ["各站", "各个站", "每个站", "所有站"]
        .iter()
        .any(|w| q.contains(w))
    {
        None
    } else {
        resolve_station(db, q, prior)?
    };
    let id = station.as_ref().map(|s| s.0);
    let scope = station.as_ref().map(|s| s.1.as_str()).unwrap_or("全校");
    let data = crate::intelligence::center::load(db, id)?;
    let rows = data["sites"].as_array().expect("station report");
    let mut lines = vec![format!(
        "{} · {} 预计到件与高峰人手",
        scope,
        data["tomorrow"].as_str().unwrap_or_default()
    )];
    for row in rows.iter().take(16) {
        let f = &row["forecast"];
        let peak = &f["peak"];
        let mut line = format!(
            "{} · {}　",
            row["campus"].as_str().unwrap_or_default(),
            row["name"].as_str().unwrap_or_default()
        );
        if let Some(n) = f["total"].as_i64() {
            line.push_str(&format!("全天约 {n} 件，"));
        } else {
            line.push_str("全天样本不足，");
        }
        if let Some(n) = f["afternoon"].as_i64() {
            line.push_str(&format!("下午约 {n} 件。"));
        } else {
            line.push_str("下午样本不足。");
        }
        if let Some(n) = f["people"].as_i64() {
            line.push_str(&format!("预计到站 {n} 人。"));
        }
        if peak.is_object() {
            line.push_str(&format!(
                "{}–{} 高峰建议 {} 人，已排 {} 人，缺口 {} 人。",
                clock(&peak["start"]),
                clock(&peak["end"]),
                peak["needed"],
                peak["scheduled"],
                peak["gap"]
            ));
        } else {
            line.push_str("暂无明确营业高峰，请结合预约排班。");
        }
        lines.push(line)
    }
    if rows.len() > 16 {
        lines.push("其余站点请打开智能运营查看。".into());
    }
    Ok(
        json!({"question":q,"filter":id.map(|n|format!("站点#{n}")).unwrap_or_default(),
        "station":scope,"site":id,"at":data["at"],"intent":"到件与排班预测","cards":[],"targets":[],"graph":[],
        "generated":false,"answer":lines.join("\n\n"),"facts":[
            "以北京时间计，使用截至昨日的完整记录。到件指首次入库，下午指 12–18 时。各指标至少需要 14 天历史，最近两周有对应记录。",
            "高峰按到站账号逐小时去重，排除宿舍配送。按每人次 3 分钟估算，只统计覆盖整个时段且有库存权限的启用员工，排除配送员。仅供参考，未修改排班。"]}),
    )
}
