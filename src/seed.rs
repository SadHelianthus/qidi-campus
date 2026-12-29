//! Fictional data for a self-contained, repeatable 30-day demonstration.
use crate::{ApiResult, accounts, now, orders::fee_cents, timestamp};
use chrono::{DateTime, Duration, FixedOffset};
use rand::{
    Rng, SeedableRng,
    distributions::{Distribution, WeightedIndex},
    rngs::{OsRng, StdRng},
    seq::SliceRandom,
};
use rusqlite::{Connection, params};
use std::collections::VecDeque;

const CARRIERS: [(&str, &str); 8] = [
    ("SF", "顺丰速运"),
    ("ZT", "中通快递"),
    ("YT", "圆通速递"),
    ("YD", "韵达快递"),
    ("JD", "京东物流"),
    ("ST", "申通快递"),
    ("EMS", "邮政 EMS"),
    ("JT", "极兔速递"),
];
const RECEIVED: [usize; 31] = [
    51, 95, 128, 111, 143, 102, 118, 92, 137, 115, 156, 108, 134, 97, 123, 110, 154, 99, 134, 126,
    145, 88, 104, 115, 86, 134, 108, 161, 103, 114, 128,
];
const PICKED: [usize; 31] = [
    0, 99, 112, 127, 115, 108, 121, 96, 122, 134, 112, 132, 121, 112, 138, 117, 119, 123, 122, 134,
    116, 120, 93, 104, 64, 98, 87, 128, 116, 87, 96,
];
const STUDENTS: i64 = 97;

fn users(db: &Connection) -> ApiResult<()> {
    accounts::create_admin(db, "admin123", "林晓雨")?;
    db.execute(
        "UPDATE users SET phone='17000000001',email='admin@campus.example' WHERE id=1",
        [],
    )?;
    let student = accounts::hash("student123")?;
    let others = accounts::hash(&format!("{:032x}", OsRng.r#gen::<u128>()))?;
    let surnames = [
        "周", "许", "李", "沈", "林", "唐", "陈", "何", "陆", "苏", "方", "江",
    ];
    let first = ["知远", "清和", "悦", "可欣", "明轩", "思源", "雨桐", "景宁"];
    let areas = [
        ("同大公寓", 12),
        ("同大南", 10),
        ("东区宿舍", 6),
        ("西区宿舍", 4),
        ("三里公寓", 4),
    ];
    let mut insert = db.prepare(
        "INSERT INTO users(username,password_hash,name,role,phone,email,dorm)
         VALUES(?,?,?,'student',?,?,?)",
    )?;
    for id in 2..=STUDENTS + 1 {
        let (username, password, name, dorm) = if id == 2 {
            (
                "student".into(),
                &student,
                "陈思远".into(),
                "同大公寓 3 栋 412".into(),
            )
        } else {
            let offset = (id - 3) as usize;
            let name = format!(
                "{}{}",
                surnames[offset % 12],
                first[(offset + offset / 12) % 8]
            );
            let (area, count) = areas[offset % areas.len()];
            let dorm = format!(
                "{area} {} 栋 {}{:02}",
                (offset / areas.len()) % count + 1,
                offset % 6 + 1,
                offset % 24 + 1
            );
            (format!("2026{id:04}"), &others, name, dorm)
        };
        insert.execute(params![
            username,
            password,
            name,
            format!("1700000{id:04}"),
            format!("{username}@campus.example"),
            dorm
        ])?;
    }
    Ok(())
}

type Time = DateTime<FixedOffset>;

// For an early-morning first launch, use the elapsed part of the date instead of future timestamps.
fn event_time(now: Time, age: i64, position: usize, total: usize) -> Time {
    let day = now - Duration::days(age);
    let at = |hour, minute| {
        day.date_naive()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
            .and_local_timezone(*day.offset())
            .unwrap()
    };
    let end = at(19, 40).min(now);
    let start = if end <= at(8, 30) {
        at(0, 0)
    } else {
        at(8, 30)
    };
    start + (end - start) * (position + 1) as i32 / (total + 1) as i32
}

fn parcels(db: &Connection, now: Time, rng: &mut StdRng) -> ApiResult<()> {
    let companies = WeightedIndex::new([31, 23, 15, 11, 9, 6, 3, 2]).unwrap();
    let mut queue = VecDeque::new();
    let mut insert = db.prepare(
        "INSERT INTO parcels(tracking,carrier,recipient_id,shelf,pickup_code,status,received_at)
         VALUES(?,?,?,?,?,'stored',?)",
    )?;
    let mut collect = db.prepare(
        "UPDATE parcels SET status='picked',pickup_code=NULL,picked_at=max(received_at,?)
         WHERE id=?",
    )?;
    for (day, count) in RECEIVED.into_iter().enumerate() {
        let age = 30 - day as i64;
        for pos in 0..count {
            let time = event_time(now, age, pos, count);
            let recent = count - 1 - pos;
            let (company, recipient) = if age == 0 && recent < 5 {
                ([0, 1, 4, 2, 3][recent], [2, 3, 6, 9, 13][recent])
            } else {
                (companies.sample(rng), rng.gen_range(3..=STUDENTS + 1))
            };
            let (prefix, carrier) = CARRIERS[company];
            let tracking = format!("{prefix}{}{:05}", time.format("%y%m%d"), pos + 1);
            let shelf = format!(
                "{}{:02}-{:02}",
                rng.gen_range(b'A'..=b'E') as char,
                rng.gen_range(1..=6),
                rng.gen_range(1..=18)
            );
            let recipient = if (age > 1 && age % 3 == 0 && pos == 4) || (age == 0 && pos == 70) {
                2
            } else {
                recipient
            };
            let code = (310001 + day * 300 + pos).to_string();
            insert.execute(params![
                tracking,
                carrier,
                recipient,
                shelf,
                code,
                timestamp(time)
            ])?;
            // Hold back a few parcels for the overdue view.
            if !(age == 5 && pos < 12) {
                queue.push_back(db.last_insert_rowid());
            }
        }
        for pos in 0..PICKED[day] {
            let id = if age == 0 && pos >= PICKED[day] - 2 {
                queue.remove(queue.len() - 2).unwrap()
            } else {
                queue.pop_front().unwrap()
            };
            collect.execute(params![
                timestamp(event_time(now, age, pos, PICKED[day])),
                id
            ])?;
        }
    }
    for (i, (prefix, carrier)) in CARRIERS.iter().enumerate() {
        let tracking = format!("{prefix}{}8{i:04}", now.format("%y%m%d"));
        db.execute(
            "INSERT INTO parcels(tracking,carrier,recipient_id,shelf,status)
             VALUES(?,?,?,'','pending')",
            params![tracking, carrier, 2 + i],
        )?;
    }
    db.execute(
        "INSERT INTO messages(user_id,title,body,kind,target_id,created_at)
        SELECT recipient_id,'包裹已入库',carrier||' · '||tracking||' 已放置于 '||shelf||' 货架，请凭取件码领取。','parcel',id,received_at
        FROM parcels WHERE status='stored'",
        [],
    )?;
    Ok(())
}

fn orders(db: &Connection, now: Time, rng: &mut StdRng) -> ApiResult<()> {
    let recipients = ["陈彤", "梁老师", "周佳怡", "韩冰", "程雨晴", "顾舟"];
    let addresses = [
        "浙江省杭州市西湖区灵溪路 28 号",
        "上海市杨浦区映虹路 16 号",
        "江苏省南京市栖霞区文泽路 20 号",
        "北京市海淀区同和路 8 号",
        "广东省广州市番禺区星桥路 12 号",
    ];
    let mut insert = db.prepare(
        "INSERT INTO orders(number,sender_id,recipient,phone,address,carrier,weight,fee_cents,note,
             status,created_at,paid_at,refunded_at)
        VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )?;
    for age in (0..30).rev() {
        let count = match age {
            0 => 20,
            1 => 24,
            _ => rng.gen_range(9..28),
        };
        for pos in 0..count {
            let time = timestamp(event_time(now, age, pos, count));
            let number = format!(
                "CP{}{:05}",
                (now - Duration::days(age)).format("%y%m%d"),
                pos + 1
            );
            let (status, paid) = match (age, count - pos) {
                (0, 1) => ("pending", false),
                (0, 2..=5) => ("pending", true),
                (0, 6..=8) => ("accepted", true),
                (_, 10) => ("cancelled", true),
                _ => ("shipped", true),
            };
            let sender = if age == 0 && matches!(count - pos, 1 | 6 | 9 | 10) {
                2
            } else {
                rng.gen_range(3..=STUDENTS + 1)
            };
            let kg = *[0.4, 0.7, 1.0, 1.5, 2.0, 2.8, 3.5].choose(rng).unwrap();
            let note = ["书籍", "衣物", "", "", "请注意易碎物品"]
                .choose(rng)
                .unwrap();
            insert.execute(params![
                number,
                sender,
                recipients.choose(rng).unwrap(),
                format!("17000009{pos:03}"),
                addresses.choose(rng).unwrap(),
                CARRIERS.choose(rng).unwrap().1,
                kg,
                fee_cents(kg),
                note,
                status,
                time,
                paid.then_some(&time),
                (status == "cancelled").then_some(&time)
            ])?;
        }
    }
    db.execute(
        "INSERT INTO messages(user_id,title,body,kind,target_id,created_at)
        SELECT 1,'收到新的寄件申请',number||' · '||carrier||' · 寄往 '||recipient,'order',id,created_at
        FROM orders WHERE status='pending'",
        [],
    )?;
    Ok(())
}

pub fn populate(db: &Connection) -> ApiResult<()> {
    let now = now();
    let mut rng = StdRng::seed_from_u64(202612);
    users(db)?;
    parcels(db, now, &mut rng)?;
    orders(db, now, &mut rng)?;
    for (age, category, title, body) in [
        (
            6,
            "general",
            "取件码查询方式",
            "登录学生账号后，可在「我的包裹」查看待取件和对应的取件码。请妥善保管取件码。",
        ),
        (
            4,
            "service",
            "寄件包装材料领取须知",
            "驿站服务台提供小号纸箱和基础包装材料。请在提交寄件订单后到站领取。",
        ),
        (
            2,
            "general",
            "大件包裹请从东门领取",
            "东门设有大件包裹专用货架。请出示取件码，由值班同学协助搬取。",
        ),
        (
            0,
            "schedule",
            "周末营业时间调整通知",
            "本周六、周日驿站营业时间调整为 10:00–18:00。寄件请在 17:30 前到站。",
        ),
    ] {
        let time = timestamp(event_time(now, age, 0, 4));
        db.execute(
            "INSERT INTO notices(title,body,category,created_at) VALUES(?,?,?,?)",
            params![title, body, category, time],
        )?;
        db.execute(
            "INSERT INTO messages(user_id,title,body,kind,target_id,created_at,read)
            SELECT id,?,?,'notice',?,?,? FROM users WHERE role='student'",
            params![title, body, db.last_insert_rowid(), time, age > 0],
        )?;
    }
    Ok(())
}
