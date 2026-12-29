use crate::{Api, ApiResult, Error, Input, User, field, messages, now, phone, timestamp};
use axum::{Json, extract::Path, http::StatusCode};
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    id: i64,
    number: String,
    sender: String,
    sender_phone: String,
    #[serde(skip)]
    sender_id: i64,
    recipient: String,
    phone: String,
    address: String,
    carrier: String,
    weight: f64,
    fee: f64,
    note: String,
    status: String,
    created_at: String,
    paid_at: Option<String>,
    payment_status: &'static str,
}

const SELECT: &str = "SELECT o.id,o.number,u.name,u.phone,o.sender_id,o.recipient,o.phone,o.address,o.carrier,
    o.weight,o.fee_cents,o.note,o.status,o.created_at,o.paid_at,o.refunded_at FROM orders o JOIN users u ON o.sender_id=u.id";

fn row(r: &Row<'_>) -> rusqlite::Result<Order> {
    let paid_at: Option<String> = r.get(14)?;
    let payment_status = if r.get::<_, Option<String>>(15)?.is_some() {
        "refunded"
    } else if paid_at.is_some() {
        "paid"
    } else {
        "unpaid"
    };
    Ok(Order {
        id: r.get(0)?,
        number: r.get(1)?,
        sender: r.get(2)?,
        sender_phone: r.get(3)?,
        sender_id: r.get(4)?,
        recipient: r.get(5)?,
        phone: r.get(6)?,
        address: r.get(7)?,
        carrier: r.get(8)?,
        weight: r.get(9)?,
        fee: r.get::<_, i64>(10)? as f64 / 100.0,
        note: r.get(11)?,
        status: r.get(12)?,
        created_at: r.get(13)?,
        paid_at,
        payment_status,
    })
}

fn get(db: &Connection, user: &User, id: i64) -> ApiResult<Order> {
    Ok(db.query_row(
        &format!("{SELECT} WHERE o.id=?1 AND (?2 IS NULL OR sender_id=?2)"),
        params![id, user.scope()],
        row,
    )?)
}

pub async fn list(api: Api) -> ApiResult<Json<Vec<Order>>> {
    api.authenticated(|db, user| {
        Ok(db
            .prepare(&format!(
                "{SELECT} WHERE ?1 IS NULL OR sender_id=?1 ORDER BY o.created_at DESC,o.id DESC"
            ))?
            .query_map([user.scope()], row)?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    })
    .await
}

#[derive(Deserialize)]
pub struct Draft {
    recipient: String,
    phone: String,
    address: String,
    carrier: String,
    weight: f64,
    #[serde(default)]
    note: String,
}

pub fn fee_cents(kg: f64) -> i64 {
    1000 + (kg.ceil() as i64 - 1) * 300
}

fn notify(db: &Connection, user: &User, id: i64, title: &str) -> ApiResult<Order> {
    let order = get(db, user, id)?;
    let target = if user.scope().is_some() {
        db.query_row("SELECT id FROM users WHERE role='admin' LIMIT 1", [], |r| {
            r.get::<_, i64>(0)
        })?
    } else {
        order.sender_id
    };
    messages::send(
        db,
        target,
        "order",
        id,
        title,
        &format!(
            "{} · {} · {} 寄往 {}",
            order.number, order.carrier, order.sender, order.recipient
        ),
    )?;
    Ok(order)
}

pub async fn create(api: Api, Input(o): Input<Draft>) -> ApiResult<(StatusCode, Json<Order>)> {
    let order = api
        .authenticated(move |db, user| {
            user.require_student()?;
            if !(0.01..=50.0).contains(&o.weight) {
                return Err(Error::bad("包裹重量应为 0.01–50 kg"));
            }
            let time = now();
            let number = format!("CP{}{:010X}", time.format("%y%m%d"), OsRng.gen_range(0..(1u64 << 40)));
            db.execute(
                "INSERT INTO orders(number,sender_id,recipient,phone,address,carrier,weight,fee_cents,note,
                     status,created_at)
                 VALUES(?,?,?,?,?,?,?,?,?,'pending',?)",
                params![
                    number,
                    user.id,
                    field(&o.recipient, "收件人", 2, 32)?,
                    phone(&o.phone)?,
                    field(&o.address, "收件地址", 4, 160)?,
                    field(&o.carrier, "快递公司", 2, 24)?,
                    o.weight,
                    fee_cents(o.weight),
                    field(&o.note, "备注", 0, 200)?,
                    timestamp(time)
                ],
            )?;
            notify(db, &user, db.last_insert_rowid(), "收到新的寄件申请")
        })
        .await?;
    Ok((StatusCode::CREATED, order))
}

pub async fn pay(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Order>> {
    api.authenticated(move |db, user| {
        user.require_student()?;
        let order = get(db, &user, id)?;
        if order.payment_status != "unpaid"
            || !matches!(order.status.as_str(), "pending" | "accepted")
        {
            return Err(Error::conflict("该订单无法支付，请刷新后查看"));
        }
        // Local simulation only: no monetary transaction leaves this database.
        db.execute(
            "UPDATE orders SET paid_at=? WHERE id=?",
            params![timestamp(now()), id],
        )?;
        notify(db, &user, id, "寄件运费已支付")
    })
    .await
}

#[derive(Deserialize)]
pub struct Change {
    status: String,
}

pub async fn update(
    api: Api,
    Path(id): Path<i64>,
    Input(c): Input<Change>,
) -> ApiResult<Json<Order>> {
    api.authenticated(move |db, user| {
        let order = get(db, &user, id)?;
        let student = user.scope().is_some();
        if student && c.status != "cancelled" {
            return Err(Error::forbidden());
        }
        let title = match (order.status.as_str(), c.status.as_str()) {
            ("pending", "accepted") => "驿站已接单",
            ("accepted", "shipped") if order.payment_status == "paid" => "订单已寄出",
            ("accepted", "shipped") => return Err(Error::conflict("请等待寄件人支付运费后再寄出")),
            ("pending", "cancelled") => "寄件订单已取消",
            ("accepted", "cancelled") if !student => "寄件订单已取消",
            _ => return Err(Error::conflict("当前订单状态不允许此操作")),
        };
        let refund =
            (c.status == "cancelled" && order.payment_status == "paid").then(|| timestamp(now()));
        db.execute(
            "UPDATE orders SET status=?,refunded_at=? WHERE id=?",
            params![c.status, refund, id],
        )?;
        notify(
            db,
            &user,
            id,
            if refund.is_some() {
                "寄件订单已取消并退款"
            } else {
                title
            },
        )
    })
    .await
}
