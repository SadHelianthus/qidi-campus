//! One-time extension of the built-in single-station demo. Run in the same
//! transaction as schema setup, after the shelf and parcel triggers exist.
use crate::{ApiResult, accounts, messages, now, parcels, timestamp};
use chrono::Duration;
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, params};

pub fn initialize(db: &Connection) -> ApiResult<()> {
    // Only explicit mappings identify demo locations and accounts. An operator
    // can create a station with any ID or name without inheriting either.
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS hbeu_sites(
          site INTEGER PRIMARY KEY REFERENCES sites(id),
          anchor INTEGER UNIQUE NOT NULL CHECK(anchor BETWEEN 1 AND 6)
        ) STRICT;
        CREATE TABLE IF NOT EXISTS hbeu_cast(
          user INTEGER PRIMARY KEY REFERENCES users(id),
          site INTEGER NOT NULL REFERENCES hbeu_sites(site),
          duty TEXT NOT NULL CHECK(duty IN ('manager','courier','driver','student')),
          UNIQUE(site,duty)
        ) STRICT;",
    )?;
    if !accounts::is_demo(db)?
        || !db.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM hbeu_sites)
                AND NOT EXISTS(SELECT 1 FROM sites WHERE id<>1)
                AND EXISTS(SELECT 1 FROM sites WHERE id=1 AND campus IN ('东区','东校区') AND name='校园驿站')",
            [],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Ok(());
    }

    db.execute(
        "UPDATE sites SET campus='东区',name='东苑驿站' WHERE id=1",
        [],
    )?;
    db.execute("INSERT INTO hbeu_sites(site,anchor) VALUES(1,1)", [])?;
    employees(db, 1, ["顾青禾", "赵清越", "徐明川"])?;

    // Use only the original fixture identities as background recipients. Avoid
    // the public student login, registered users and edited contacts.
    let classmates = db
        .prepare(
            "SELECT id FROM users WHERE id BETWEEN 3 AND 98 AND enabled AND role='student'
           AND username=printf('2026%04d',id) AND email=username||'@campus.example'
           AND phone=printf('1700000%04d',id)
           AND NOT EXISTS(SELECT 1 FROM staff WHERE user=users.id) ORDER BY id",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;

    for (site, campus, name, capacity, used, staff, student, dorm) in [
        (
            2,
            "同大",
            "邮政韵达联合站",
            72,
            55,
            ["李云舟", "孟知夏", "方庭安"],
            "江晚晴",
            "同大公寓 4 栋 302",
        ),
        (
            3,
            "西区",
            "菜鸟驿站",
            90,
            55,
            ["周启明", "赵思宁", "罗望舒"],
            "蒋天乐",
            "西区宿舍 2 栋 411",
        ),
        (
            4,
            "同大",
            "京东快递",
            54,
            23,
            ["姚静宜", "林嘉树", "陈远帆"],
            "张星野",
            "同大南 3 栋 201",
        ),
        (
            5,
            "同大",
            "顺丰速运",
            54,
            19,
            ["宋晴", "冯一航", "蔡明哲"],
            "汪沐秋",
            "西区宿舍 1 栋 303",
        ),
        (
            6,
            "西区",
            "申通拼多多驿站",
            54,
            48,
            ["吴文澜", "章清源", "钱小满"],
            "王景初",
            "西区宿舍 4 栋 506",
        ),
    ] {
        db.execute(
            "INSERT INTO sites(id,campus,name,capacity) VALUES(?,?,?,?)",
            params![site, campus, name, capacity],
        )?;
        db.execute(
            "INSERT INTO hbeu_sites(site,anchor) VALUES(?,?)",
            [site, site],
        )?;
        employees(db, site, staff)?;
        let owner = account(db, site, "student", student, dorm)?;
        stock(db, site, owner, capacity, used, &classmates)?;
    }
    Ok(())
}

fn account(db: &Connection, site: i64, duty: &str, name: &str, dorm: &str) -> ApiResult<i64> {
    // No shared or published password. Each login must be provisioned explicitly.
    let locked = accounts::hash(&format!("{:032x}", OsRng.r#gen::<u128>()))?;
    let base = format!("hbeu{site}_{duty}");
    let mut username = base.clone();
    let mut suffix = 1;
    let phone = if duty == "student" {
        format!("17000008{site:03}")
    } else {
        String::new()
    };
    // A pre-existing username must never be repurposed as a demo account.
    while db.execute(
        "INSERT INTO users(username,password_hash,name,role,phone,email,dorm)
         VALUES(?,?,?,'student',?,?,?) ON CONFLICT(username) DO NOTHING",
        params![
            username,
            locked,
            name,
            phone,
            format!("{username}@campus.example"),
            dorm
        ],
    )? == 0
    {
        suffix += 1;
        username = format!("{base}_{suffix}");
    }
    let user = db.last_insert_rowid();
    db.execute(
        "INSERT INTO hbeu_cast(user,site,duty) VALUES(?,?,?)",
        params![user, site, duty],
    )?;
    Ok(user)
}

fn employees(db: &Connection, site: i64, names: [&str; 3]) -> ApiResult<()> {
    for (name, duty) in names.into_iter().zip(["manager", "courier", "driver"]) {
        let user = account(db, site, duty, name, "")?;
        db.execute(
            "INSERT INTO staff(user,site,duty) VALUES(?,?,?)",
            params![user, site, duty],
        )?;
        // A first driver shift would enable mandatory scheduling for the whole
        // site, including existing drivers. Leave that choice to the operator.
        if duty != "driver" {
            let (start, end) = if duty == "manager" {
                (510, 1020)
            } else {
                (720, 1200)
            };
            for offset in 0..7 {
                let day = (now().date_naive() + Duration::days(offset)).to_string();
                db.execute(
                    "INSERT INTO shifts(employee,site,day,start,end) VALUES(?,?,?,?,?)",
                    params![user, site, day, start, end],
                )?;
            }
        }
    }
    Ok(())
}

fn stock(
    db: &Connection,
    site: i64,
    owner: i64,
    capacity: i64,
    used: i64,
    classmates: &[i64],
) -> ApiResult<()> {
    let batch = OsRng.r#gen::<u32>();
    let mut recipients = classmates
        .iter()
        .copied()
        .cycle()
        .skip((site * 17) as usize);
    let mut insert = db.prepare(
        "INSERT INTO parcels(tracking,carrier,recipient_id,shelf,pickup_code,status,received_at,site_id)
         VALUES(?,?,?,?,?,'stored',?,?)",
    )?;
    for i in 0..used {
        let carrier = match site {
            2 => ["邮政 EMS", "韵达快递"][i as usize % 2],
            3 => ["中通快递", "圆通速递", "极兔速递"][i as usize % 3],
            4 => "京东物流",
            5 => "顺丰速运",
            _ => "申通快递",
        };
        let recipient = if i == 0 {
            owner
        } else {
            recipients.next().unwrap_or(owner)
        };
        let tracking = format!("HB{batch:08X}{site}{i:03}");
        // Spread stock across the real branch racks, keeping large and small
        // slots available even at the busiest station.
        let shelf = format!("S{site}-{:03}", 1 + i * capacity / used);
        let at = timestamp(now() - Duration::minutes(15 + i * 17 + site));
        insert.execute(params![
            tracking,
            carrier,
            recipient,
            shelf,
            parcels::pickup_code(db)?,
            at,
            site
        ])?;
        let parcel = db.last_insert_rowid();
        db.execute(
            "INSERT INTO messages(user_id,title,body,kind,target_id,created_at)
             SELECT ?,'包裹已入库',name||' · '||?||' · '||?,'parcel',?,? FROM sites WHERE id=?",
            params![recipient, tracking, shelf, parcel, at, site],
        )?;
        if i == 0 && (site == 2 || site == 5) {
            job(db, site, owner, parcel, &tracking)?;
        }
    }
    Ok(())
}

fn job(db: &Connection, site: i64, owner: i64, parcel: i64, tracking: &str) -> ApiResult<()> {
    let at = timestamp(now());
    let (title, detail) = if site == 2 {
        db.execute(
            "INSERT INTO jobs(parcel,site,kind,address,stage,at)
                    SELECT ?,?,'delivery',dorm,'waiting',? FROM users WHERE id=?",
            params![parcel, site, at, owner],
        )?;
        db.execute(
            "INSERT INTO delivery(job,building) VALUES(?,'同大公寓4栋')",
            [db.last_insert_rowid()],
        )?;
        ("已申请上门配送", "尽快送达 · 等待配送员接单")
    } else {
        db.execute(
            "INSERT INTO jobs(parcel,site,dest,kind,stage,at) VALUES(?,?,3,'transfer','moving',?)",
            params![parcel, site, at],
        )?;
        ("跨站调拨中", "同大 · 顺丰速运 → 西区 · 菜鸟驿站")
    };
    db.execute(
        "INSERT INTO milestones(parcel,title,detail,at) VALUES(?,?,?,?)",
        params![parcel, title, detail, at],
    )?;
    messages::send(
        db,
        owner,
        "parcel",
        parcel,
        title,
        &format!("{tracking} · {detail}"),
    )
}

#[cfg(test)]
mod tests {
    use crate::{Api, Input, connect, initialize, network};
    use rusqlite::{Connection, TransactionBehavior};
    use serde_json::json;

    fn count(db: &Connection, sql: &str) -> i64 {
        db.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn only_default_demos_upgrade_and_existing_accounts_are_never_claimed() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("legacy.db");
        initialize(&path, false, Some("test-private-1234")).unwrap();
        let db = connect(&path).unwrap();
        initialize(&path, true, None).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM hbeu_sites"), 0);
        db.execute_batch(
            "UPDATE station SET demo=1;
             UPDATE sites SET campus='东校区',name='自建站';
             INSERT INTO users(username,password_hash,name,role,phone,email,dorm)
             VALUES ('HBEU2_DRIVER','preserved','测试','student','','','历史地址');
             INSERT INTO sessions VALUES ('test',2,unixepoch()+3600);
             INSERT INTO parcels(tracking,carrier,recipient_id,shelf,status)
             VALUES('ORIGINAL-1','测试',2,'','pending');",
        )
        .unwrap();
        initialize(&path, true, None).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM hbeu_sites"), 0);
        db.execute_batch(
            "UPDATE sites SET name='校园驿站';
             INSERT INTO sites VALUES(2,'同大','京东快递',12);",
        )
        .unwrap();
        initialize(&path, true, None).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM hbeu_sites"), 0);
        db.execute_batch(
            "DELETE FROM branch_racks WHERE site=2;
             DELETE FROM branch_hours WHERE site=2;
             DELETE FROM sites WHERE id=2;",
        )
        .unwrap();
        initialize(&path, true, None).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM hbeu_sites"), 6);
        assert_eq!(count(&db,"SELECT count(*) FROM users u JOIN sessions s ON s.user_id=u.id
            JOIN parcels p ON p.recipient_id=u.id WHERE s.token_hash='test' AND u.password_hash='preserved'
            AND u.dorm='历史地址' AND p.tracking='ORIGINAL-1' AND NOT EXISTS(SELECT 1 FROM hbeu_cast WHERE user=u.id)"),1);
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM hbeu_cast c JOIN users u ON u.id=c.user
            WHERE c.site=2 AND c.duty='driver' AND u.username='hbeu2_driver_2'"
            ),
            1
        );
    }

    #[tokio::test]
    async fn demo_work_is_actionable_scoped_and_not_recreated_on_restart() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("fresh.db");
        initialize(&path, true, None).unwrap();
        let db = connect(&path).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM hbeu_cast"), 23);
        assert_eq!(count(&db, "SELECT count(*) FROM staff"), 18);
        assert_eq!(
            count(&db, "SELECT count(*) FROM inventory_bins WHERE site<>1"),
            200
        );
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM parcels WHERE site_id<>1 AND recipient_id=2"
            ),
            0
        );
        db.execute_batch("INSERT INTO sessions SELECT username,id,unixepoch()+120 FROM users")
            .unwrap();
        let run = |login: &str, body| {
            network::command(
                Api {
                    topic: "network",
                    path: path.clone(),
                    token_hash: login.into(),
                    behavior: TransactionBehavior::Immediate,
                },
                Input(serde_json::from_value(body).unwrap()),
            )
        };
        let moving = count(
            &db,
            "SELECT id FROM jobs WHERE stage='moving' AND site=5 AND dest=3",
        );
        let waiting = count(&db, "SELECT id FROM jobs WHERE stage='waiting' AND site=2");
        let confirm = json!({"action":"confirm","id":moving});
        assert!(run("hbeu4_manager", confirm.clone()).await.is_err());
        assert!(run("hbeu3_manager", confirm).await.is_ok());
        assert!(
            run("admin", json!({"action":"dispatch","site":2}))
                .await
                .is_ok()
        );
        let arrive = json!({"action":"arrive","id":waiting});
        assert!(run("hbeu1_driver", arrive.clone()).await.is_err());
        assert!(run("hbeu2_driver", arrive).await.is_ok());
        let sign = json!({"action":"sign","id":waiting});
        assert!(run("student", sign.clone()).await.is_err());
        assert!(run("hbeu2_student", sign).await.is_ok());
        initialize(&path, true, None).unwrap();
        assert_eq!(
            count(&db, "SELECT count(*) FROM jobs WHERE stage='done'"),
            2
        );
        assert_eq!(
            count(&db, "SELECT count(*) FROM jobs WHERE finished IS NULL"),
            0
        );
        assert_eq!(
            count(&db, "SELECT count(*) FROM pragma_foreign_key_check"),
            0
        );
    }
}
