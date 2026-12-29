//! Paged view with the same permission predicates for totals and rows.
//! Only constant fragments form the statement. All user data is bound.
use super::{Api, ApiResult, Connection, Error, User, Value, json, list, params};
use axum::{Json, extract::Query};
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    tab: String,
    site: i64,
    page: i64,
    size: i64,
    q: String,
    driver: i64,
}

pub async fn snapshot(api: Api, Query(f): Query<Filter>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| view(db, u, f)).await
}

struct Section<'a> {
    db: &'a Connection,
    user: &'a User,
    site: i64,
    search: &'a str,
    size: i64,
    offset: i64,
    total: i64,
    paged: bool,
}

impl Section<'_> {
    fn rows(&mut self, columns: &str, source: &str, order: &str) -> ApiResult<Vec<Value>> {
        let u = self.user;
        // Arguments 1–4 are shared by all sections. Search is parameter 5.
        if self.paged {
            let count = format!("SELECT count(*) {source}");
            self.total = self.db.query_row(
                &count,
                params![u.role, u.site, u.id, self.site, self.search],
                |r| r.get(0),
            )?;
        }
        let sql =
            format!("SELECT json_object({columns}) {source} ORDER BY {order} LIMIT ?6 OFFSET ?7");
        list(
            self.db,
            &sql,
            params![
                u.role,
                u.site,
                u.id,
                self.site,
                self.search,
                self.size,
                self.offset
            ],
        )
    }
}

fn view(db: &Connection, u: User, f: Filter) -> ApiResult<Value> {
    let all = f.tab.is_empty();
    let job_tab = matches!(f.tab.as_str(), "transfer" | "locker" | "delivery");
    if !all && !job_tab && !matches!(f.tab.as_str(), "stock" | "tickets" | "manifest") {
        return Err(Error::bad("未知服务栏目"));
    }
    let stock_allowed = u.permit("manage_stock").is_ok();
    let jobs_allowed = u.permit("manage_jobs").is_ok();
    let tickets_allowed = u.permit("manage_tickets").is_ok();
    if !all {
        u.permit(match f.tab.as_str() {
            "manifest" | "stock" => "manage_stock",
            "tickets" => "manage_tickets",
            _ => "manage_jobs",
        })?;
    }
    let site = f.site;
    if site < 0 || (u.site > 0 && site != 0 && site != u.site) {
        return Err(Error::forbidden());
    }
    let mut s = Section {
        db,
        user: &u,
        site,
        search: f.q.trim(),
        paged: !all,
        total: 0,
        size: if all {
            -1
        } else if f.size == 0 {
            20
        } else {
            f.size.clamp(1, 100)
        },
        offset: 0,
    };
    if !all {
        s.offset = f.page.clamp(1, 10_000_000).saturating_sub(1) * s.size;
    }
    let sites=list(db,"SELECT json_object('id',id,'campus',campus,'name',name,'capacity',
          CASE WHEN id=1 THEN (SELECT count(*)*18 FROM rack_map) ELSE capacity END,
          'used',CASE WHEN ?1 OR ?2=id THEN (SELECT count(*) FROM parcels p WHERE p.site_id=sites.id AND status='stored') END)
          FROM sites ORDER BY id",params![u.role=="admin",u.site])?;
    let mut result =
        json!({"sites":sites,"packages":[],"jobs":[],"tickets":[],"manifests":[],"counts":{}});
    if u.role == "student" && matches!(f.tab.as_str(), "stock" | "delivery") {
        result["windows"] = json!(super::dispatch::windows());
    }
    let packages = "FROM parcels p WHERE p.status='stored'
        AND (?1='admin' OR (?1='manager' AND p.site_id=?2) OR p.recipient_id=?3)
        AND (?4=0 OR p.site_id=?4)";
    let jobs = "FROM jobs j JOIN parcels p ON j.parcel=p.id LEFT JOIN delivery d ON d.job=j.id
        WHERE (?1='admin' OR (?1='manager' AND ?2 IN (j.site,j.dest))
        OR (?1='student' AND p.recipient_id=?3)
        OR (?1='driver' AND j.site=?2 AND j.kind='delivery' AND (j.driver=?3 OR j.stage='waiting')))
        AND (?4=0 OR ?4 IN (j.site,j.dest))";
    let manifests = "FROM manifests m JOIN users u ON m.sender=u.id
        WHERE (?1='admin' OR (?1='manager' AND m.site=?2) OR m.sender=?3) AND (?4=0 OR m.site=?4)";
    let tickets = "FROM tickets t JOIN users u ON t.owner=u.id
        WHERE (?1='admin' OR (?1='manager' AND t.site=?2) OR t.owner=?3) AND (?4=0 OR t.site=?4)";
    if !all {
        let count = |section: &str| -> ApiResult<i64> {
            Ok(db.query_row(
                &format!("SELECT count(*) {section}"),
                params![u.role, u.site, u.id, site],
                |r| r.get(0),
            )?)
        };
        if stock_allowed && u.role == "student" {
            result["counts"]["stock"] = json!(count(packages)?);
        }
        if stock_allowed && matches!(u.role.as_str(), "admin" | "manager" | "courier") {
            result["counts"]["manifest"] =
                json!(count(&format!("{manifests} AND m.stage='sent'"))?);
        }
        if tickets_allowed && !matches!(u.role.as_str(), "courier" | "driver") {
            result["counts"]["tickets"] = json!(count(&format!("{tickets} AND t.stage!='done'"))?);
        }
        if jobs_allowed && u.role != "courier" {
            let sql =
                format!("SELECT j.kind,count(*) {jobs} AND j.finished IS NULL GROUP BY j.kind");
            let mut stmt = db.prepare(&sql)?;
            let mut rows = stmt.query(params![u.role, u.site, u.id, site])?;
            while let Some(row) = rows.next()? {
                result["counts"][row.get::<_, String>(0)?] = json!(row.get::<_, i64>(1)?);
            }
        }
    }
    if stock_allowed && (all || f.tab == "stock") {
        let src = format!(
            "{packages} AND (?5='' OR instr(upper(p.tracking),upper(?5)) OR instr(upper(p.shelf),upper(?5)) OR instr(upper(p.carrier),upper(?5)))"
        );
        result["packages"] = Value::Array(s.rows(
            "'id',p.id,'site',p.site_id,'tracking',tracking,'shelf',shelf,'carrier',carrier,
         'service',(SELECT kind FROM jobs WHERE parcel=p.id AND finished IS NULL),
         'blocked',EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved')
              OR EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL)",
            &src,
            "p.id DESC",
        )?);
    }
    if jobs_allowed && (all || job_tab) {
        let kind = match f.tab.as_str() {
            "delivery" => " AND j.kind='delivery'",
            "locker" => " AND j.kind='locker'",
            "transfer" => " AND j.kind='transfer'",
            _ => "",
        };
        let src = format!(
            "{jobs} {kind} AND (?5='' OR instr(upper(p.tracking),upper(?5)) OR
            ((?1!='driver' OR j.driver=?3) AND instr(upper(j.address),upper(?5))) OR
            instr(upper((SELECT name FROM users WHERE id=j.driver)),upper(?5)))"
        );
        result["jobs"]=Value::Array(s.rows(
        "'id',j.id,'kind',j.kind,'parcel',j.parcel,'site',j.site,'dest',j.dest,'stage',j.stage,'driver',j.driver,
        'courier',(SELECT name FROM users WHERE id=j.driver),'tracking',p.tracking,'shelf',CASE WHEN ?1='driver' AND j.driver IS NULL THEN '' ELSE p.shelf END,'at',j.at,
        'finished',j.finished,'door',j.door,'window',coalesce(d.window,'尽快送达'),'rating',d.rating,
        'reason',CASE WHEN ?1='driver' AND j.driver IS NULL THEN '' ELSE coalesce(d.reason,'') END,
        'address',CASE WHEN ?1='driver' AND j.driver IS NULL THEN '' ELSE j.address END,
        'building',CASE WHEN ?1='driver' AND j.driver IS NULL THEN '' ELSE coalesce(d.building,'') END,
        'token',CASE WHEN ?1 IN ('admin','manager') AND j.finished IS NULL THEN j.token END",
        &src,"j.finished IS NOT NULL,j.id DESC")?);
        if f.tab == "delivery" && matches!(u.role.as_str(), "admin" | "driver" | "manager") {
            let own = if u.site > 0 { u.site } else { site };
            let driver = if u.role == "driver" {
                u.id
            } else {
                result["waiting"]=json!(db.query_row("SELECT count(*) FROM jobs WHERE site=? AND kind='delivery' AND stage='waiting' AND finished IS NULL",[own],|r|r.get::<_,i64>(0))?);
                // Include the full trip of the selected courier, even if only
                // part of it is visible on the current page.
                let drivers = list(
                    db,
                    "SELECT json_object('id',j.driver,'name',u.name,'count',count(*))
                  FROM jobs j JOIN users u ON u.id=j.driver WHERE site=? AND kind='delivery'
                  AND stage='onway' AND finished IS NULL GROUP BY j.driver ORDER BY j.driver",
                    [own],
                )?;
                let selected = drivers
                    .iter()
                    .find(|item| item["id"] == f.driver)
                    .or(drivers.first())
                    .and_then(|item| item["id"].as_i64())
                    .unwrap_or(0);
                result["drivers"] = Value::Array(drivers);
                selected
            };
            result["driver"] = json!(driver);
            result["route"]=Value::Array(list(db,
            "SELECT json_object('id',j.id,'address',j.address,'building',coalesce(d.building,''),'window',coalesce(d.window,'尽快送达'),
             'tracking',p.tracking,'shelf',p.shelf) FROM jobs j JOIN parcels p ON p.id=j.parcel LEFT JOIN delivery d ON d.job=j.id
             WHERE j.site=? AND j.driver=? AND j.kind='delivery' AND j.stage='onway' AND j.finished IS NULL ORDER BY j.id",params![own,driver])?);
        }
        if f.tab == "locker" && matches!(u.role.as_str(), "admin" | "manager") {
            let own = if u.role == "manager" { u.site } else { site };
            result["doors"] = Value::Array(list(
                db,
                "SELECT json_object('id',j.id,'door',j.door,'kind',j.kind,'stage',j.stage,'site',j.site,'token',j.token,'tracking',p.tracking,'parcel',j.parcel)
              FROM jobs j JOIN parcels p ON p.id=j.parcel WHERE j.site=? AND j.kind='locker' AND j.finished IS NULL",
                [own],
            )?);
        }
    }
    if stock_allowed && (all || f.tab == "manifest") {
        result["manifests"]=Value::Array(s.rows(
        "'id',m.id,'site',m.site,'name',u.name,'items',json(m.items),'stage',m.stage,'at',m.at,'result',m.result",
        &format!("{manifests} AND (?5='' OR instr(upper(m.items),upper(?5)) OR instr(u.name,?5) OR cast(m.id AS TEXT)=?5)"),"m.stage!='sent',m.id DESC")?);
    }
    if tickets_allowed && (all || f.tab == "tickets") {
        let src = tickets.replace(
            "WHERE (?1",
            "LEFT JOIN ticket_links l ON l.ticket=t.id LEFT JOIN parcels p ON p.id=l.parcel
             LEFT JOIN incidents i ON i.id=l.incident WHERE (?1",
        );
        result["tickets"] = Value::Array(s.rows(
            "'id',t.id,'site',t.site,'kind',t.kind,'body',t.body,'name',u.name,'stage',t.stage,
             'reply',t.reply,'rating',t.rating,'at',t.at,'updated',t.updated,'parcel',l.parcel,
             'tracking',p.tracking,'incident',i.id,'caseStage',i.stage,'status',p.status,'sameSite',p.site_id=t.site,
             'frozen',EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved'),
             'service',EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL)",
            &format!("{src} AND (?5='' OR instr(upper(p.tracking),upper(?5)) OR instr(t.body,?5)
                OR instr(t.kind,?5) OR instr(u.name,?5) OR cast(t.id AS TEXT)=?5)"),
            "t.updated DESC,t.id DESC",
        )?);
    }
    result["total"] = json!(s.total);
    Ok(result)
}
