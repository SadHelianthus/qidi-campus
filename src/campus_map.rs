//! The public geometry is shared by all roles. A single administrator publishes
//! a validated revision so that a route never sees half of an edit.
use crate::{Api, ApiResult, Error, Input, operations};
use axum::Json;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
type Point = [f64; 2];
type Vertex = (i32, i32);
#[derive(Deserialize)]
struct Base {
    roads: Vec<Vec<Point>>,
    sites: Vec<Point>,
    dorms: HashMap<String, Vec<Point>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    site: i64,
    point: Point,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Building {
    name: String,
    point: Point,
    width: u16,
    depth: u16,
    floors: u8,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    rev: i64,
    pins: Vec<Pin>,
    closed: Vec<usize>,
    roads: Vec<Vec<Point>>,
    buildings: Vec<Building>,
}
pub fn initialize(db: &Connection) -> ApiResult<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS campus_plan(id INTEGER PRIMARY KEY CHECK(id=1), rev INTEGER NOT NULL, plan TEXT NOT NULL) STRICT;")?;
    db.execute(
        "INSERT OR IGNORE INTO campus_plan VALUES(1,0,?)",
        [serde_json::to_string(&Plan::default()).map_err(Error::internal)?],
    )?;
    Ok(())
}
pub async fn read(api: Api) -> ApiResult<Json<Plan>> {
    api.authenticated(|db, _| {
        let s: String =
            db.query_row("SELECT plan FROM campus_plan WHERE id=1", [], |r| r.get(0))?;
        serde_json::from_str(&s).map_err(Error::internal)
    })
    .await
}
fn vertex([x, y]: Point) -> Vertex {
    ((x * 100.).round() as i32, (y * 100.).round() as i32)
}
fn valid([x, z]: Point) -> bool {
    x.abs() <= 940.
        && z.abs() <= 477.
        && (x * 100. - (x * 100.).round()).abs() < 1e-7
        && (z * 100. - (z * 100.).round()).abs() < 1e-7
}
fn validate(p: &Plan, ids: &HashSet<i64>) -> ApiResult<()> {
    let base: Base =
        serde_json::from_str(include_str!("../web/src/hbeu.json")).map_err(Error::internal)?;
    let unique: HashSet<_> = p.closed.iter().copied().collect();
    if unique.len() != p.closed.len()
        || unique.iter().any(|&n| n >= base.roads.len())
        || p.roads.len() > 50
        || p.buildings.len() > 60
        || p.pins.len() > ids.len()
    {
        return Err(Error::bad("地图对象数量或道路编号不正确"));
    }
    for b in &p.buildings {
        if !valid(b.point)
            || !(1..=20).contains(&b.name.chars().count())
            || b.name.trim().is_empty()
            || b.name.contains(char::is_control)
            || !(1..=14).contains(&b.floors)
            || !(6..=80).contains(&b.width)
            || !(6..=80).contains(&b.depth)
            || b.point[0].abs() + f64::from(b.width) * 0.5 > 940.
            || b.point[1].abs() + f64::from(b.depth) * 0.5 > 477.
        {
            return Err(Error::bad("请检查建筑名称、尺寸、层数及位置"));
        }
    }
    for r in &p.roads {
        if !(2..=16).contains(&r.len())
            || !r.iter().copied().all(valid)
            || r.windows(2)
                .any(|w| !(1.0..=600.).contains(&(w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1])))
        {
            return Err(Error::bad(
                "每条新路需要 2 至 16 个点，相邻点间距须在 1 至 600 米之间",
            ));
        }
    }
    let mut graph = HashMap::<Vertex, Vec<Vertex>>::new();
    for road in base
        .roads
        .iter()
        .enumerate()
        .filter(|(n, _)| !unique.contains(n))
        .map(|(_, r)| r)
        .chain(&p.roads)
    {
        for pair in road.windows(2) {
            let (a, b) = (vertex(pair[0]), vertex(pair[1]));
            graph.entry(a).or_default().push(b);
            graph.entry(b).or_default().push(a);
        }
    }
    let mut overrides = HashMap::new();
    for pin in &p.pins {
        if !ids.contains(&pin.site)
            || !valid(pin.point)
            || overrides.insert(pin.site, vertex(pin.point)).is_some()
        {
            return Err(Error::bad("站点不存在、重复或坐标无效"));
        }
    }
    let entrance = |id: i64| {
        overrides
            .get(&id)
            .copied()
            .unwrap_or_else(|| vertex(base.sites[(id as usize - 1) % base.sites.len()]))
    };
    let mut work = vec![entrance(1)];
    let mut seen = HashSet::new();
    while let Some(k) = work.pop() {
        if let Some(next) = graph.get(&k)
            && seen.insert(k)
        {
            work.extend(next)
        }
    }
    // Keep unused entrances reachable for future stations. A relocated station
    // only needs its current entrance, so its old spur may be closed.
    if seen.len() != graph.len()
        || (1..=base.sites.len() as i64)
            .chain(ids.iter().copied())
            .any(|id| !seen.contains(&entrance(id)))
        || base
            .dorms
            .values()
            .flatten()
            .any(|&a| !seen.contains(&vertex(a)))
    {
        return Err(Error::bad("发布会导致站点、宿舍或道路断开，请先连接路网"));
    }
    for (&site, &point) in &overrides {
        if ids.iter().any(|&id| id != site && point == entrance(id)) {
            return Err(Error::bad("两个站点不能使用同一入口"));
        }
    }
    Ok(())
}
pub async fn save(api: Api, Input(mut p): Input<Plan>) -> ApiResult<Json<Plan>> {
    api.authenticated(move |db, u| {
        u.require_admin()?;
        let rev: i64 = db.query_row("SELECT rev FROM campus_plan WHERE id=1", [], |r| r.get(0))?;
        if rev != p.rev {
            return Err(Error::conflict("地图已由其他窗口更新，请重新载入后编辑"));
        }
        let ids = db
            .prepare("SELECT id FROM sites")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<HashSet<i64>, _>>()?;
        validate(&p, &ids)?;
        p.rev += 1;
        db.execute(
            "UPDATE campus_plan SET rev=?1,plan=?2 WHERE id=1",
            rusqlite::params![p.rev, serde_json::to_string(&p).map_err(Error::internal)?],
        )?;
        operations::log(
            db,
            "校园",
            "发布地图",
            &format!("版本 {}", p.rev),
            &format!(
                "调整 {} 站，新增 {} 路，关闭 {} 路，新增 {} 栋",
                p.pins.len(),
                p.roads.len(),
                p.closed.len(),
                p.buildings.len()
            ),
        )?;
        Ok(p)
    })
    .await
}
