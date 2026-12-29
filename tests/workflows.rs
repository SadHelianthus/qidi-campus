//! Exercise the real router and temporary SQLite databases, with an isolated cookie per client.
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

struct Station {
    dir: TempDir,
    app: Router,
}
impl Station {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let app = qidi::app(dir.path().join("demo.db"), true).unwrap();
        Self { dir, app }
    }

    fn visitor(&self) -> Client {
        Client {
            app: self.app.clone(),
            cookie: String::new(),
        }
    }

    async fn login(&self, username: &str) -> Client {
        let mut client = self.visitor();
        client
            .identify(
                "/session",
                json!({
                    "username": username,
                    "password": format!("{username}123"),
                }),
            )
            .await;
        client
    }
}

struct Client {
    app: Router,
    cookie: String,
}
impl Client {
    async fn send(&self, method: &str, path: &str, data: Value) -> (u16, Value, String) {
        let req = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(header::HOST, "127.0.0.1:8787")
            .header(header::ORIGIN, "http://127.0.0.1:8787")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie)
            .body(if data.is_null() {
                Body::empty()
            } else {
                Body::from(data.to_string())
            })
            .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status().as_u16();
        let cookie = res
            .headers()
            .get(header::SET_COOKIE)
            .map(|s| s.to_str().unwrap().split(';').next().unwrap().to_owned())
            .unwrap_or_default();
        let bytes = to_bytes(res.into_body(), 4_000_000).await.unwrap();
        let payload: Value = serde_json::from_slice(&bytes).unwrap();
        if status >= 400 {
            assert!(payload["error"].is_string(), "{method} {path}: {payload}");
        }
        (status, payload, cookie)
    }

    async fn identify(&mut self, path: &str, input: Value) -> Value {
        let (status, value, cookie) = self.send("POST", path, input).await;
        assert_eq!(
            status,
            if path == "/session" { 200 } else { 201 },
            "{value}"
        );
        assert!(!cookie.is_empty());
        self.cookie = cookie;
        value["user"].clone()
    }

    async fn expect(&self, method: &str, path: &str, data: Value, status: u16) -> Value {
        let (actual, value, _) = self.send(method, path, data).await;
        assert_eq!(actual, status, "{method} {path}: {value}");
        value
    }

    async fn get(&self, path: &str) -> Value {
        self.expect("GET", path, Value::Null, 200).await
    }

    async fn patch(&self, path: &str, body: Value, status: u16) -> Value {
        self.expect("PATCH", path, body, status).await
    }
}

#[tokio::test]
async fn registration_roles_credentials_and_account_state() {
    let station = Station::new();
    let mut client = station.visitor();
    assert_eq!(
        client.get("/session").await,
        json!({"demo":true,"user":null})
    );
    client.expect("GET", "/users", Value::Null, 401).await;
    let registration = json!({"username":"test_user","name":"演示学生","password":"abcde-12345","phone":"17000000211","role":"admin"});
    let user = client.identify("/register", registration.clone()).await;
    assert_eq!(user["role"], "student");
    assert!(user.get("password").is_none());
    client.expect("POST", "/register", registration, 409).await;
    client.expect("GET", "/users", Value::Null, 403).await;
    assert_eq!(client.get("/parcels").await, json!([]));
    assert_eq!(client.get("/orders").await, json!([]));
    let mut other = station.visitor();
    let old = json!({"username":"test_user","password":"abcde-12345"});
    other.identify("/session", old.clone()).await;
    client
        .patch("/profile", json!({"email":"missing-dot@bad"}), 400)
        .await;
    let updated = client
        .patch(
            "/profile",
            json!({"dorm":"竹苑一栋 207","role":"admin"}),
            200,
        )
        .await;
    assert_eq!(updated["role"], "student");
    client
        .patch(
            "/password",
            json!({"oldPassword":"abcde-12345","newPassword":"new-password"}),
            200,
        )
        .await;
    assert_eq!(client.get("/session").await["user"], updated);
    assert!(other.get("/session").await["user"].is_null());
    other.expect("POST", "/session", old, 401).await;
    let admin = station.login("admin").await;
    let path = format!("/users/{}", user["id"]);
    admin.patch("/users/1", json!({"enabled":false}), 403).await;
    admin.patch(&path, json!({"enabled":false}), 200).await;
    assert!(client.get("/session").await["user"].is_null());
    let new = json!({"username":"test_user","password":"new-password"});
    client.expect("POST", "/session", new.clone(), 403).await;
    admin.patch(&path, json!({"enabled":true}), 200).await;
    assert_eq!(client.identify("/session", new).await, updated);
    client.expect("DELETE", "/session", Value::Null, 200).await;
    client.expect("GET", "/dashboard", Value::Null, 401).await;
}

fn parcel() -> Value {
    json!({"tracking":"test-909090","carrier":"顺丰速运","recipientId":2,"shelf":"a-02"})
}

#[tokio::test]
async fn atomic_pickup_and_statistics() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let before = admin.get("/dashboard").await;
    student.expect("POST", "/parcels", parcel(), 403).await;
    let stored = admin.expect("POST", "/parcels", parcel(), 201).await;
    assert_eq!(stored["status"], "stored");
    assert_eq!(stored["shelf"], "A-02");
    assert_eq!(stored.get("pickupCode"), Some(&Value::Null));
    let owned = &student.get("/parcels").await[0];
    let code = owned["pickupCode"].as_str().unwrap();
    assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()));
    assert_eq!(owned["id"], stored["id"]);
    admin.expect("POST", "/parcels", parcel(), 409).await;
    let path = format!("/parcels/{}", stored["id"]);
    admin
        .patch(&path, json!({"status":"picked","pickupCode":"000000"}), 400)
        .await;
    let pickup = json!({"status":"picked","pickupCode":code});
    student.patch(&path, pickup.clone(), 403).await;
    let (a, b) = tokio::join!(
        admin.send("PATCH", &path, pickup.clone()),
        admin.send("PATCH", &path, pickup)
    );
    let (ok, err) = if a.0 == 200 { (a, b) } else { (b, a) };
    assert_eq!((ok.0, err.0), (200, 409));
    assert!(ok.1["pickupCode"].is_null());
    assert_eq!(ok.1["status"], "picked");
    admin.expect("DELETE", &path, Value::Null, 409).await;
    let after = admin.get("/dashboard").await;
    for key in ["receivedToday", "pickedToday"] {
        assert_eq!(
            after["stats"][key],
            before["stats"][key].as_i64().unwrap() + 1
        );
    }
    assert_eq!(after["stats"]["awaiting"], before["stats"]["awaiting"]);
}

#[tokio::test]
async fn recipient_correction_invalidates_old_code_and_inbox_item() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let list = student.get("/parcels").await;
    let pending = list
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["status"] == "pending")
        .unwrap();
    let path = format!("/parcels/{}", pending["id"]);
    assert!(pending["pickupCode"].is_null());
    admin
        .patch(&path, json!({"status":"picked","pickupCode":"123456"}), 409)
        .await;
    let stored = admin
        .patch(&path, json!({"status":"stored","shelf":"B02-12"}), 200)
        .await;
    assert!(stored["pickupCode"].is_null());
    let code = student.get(&path).await["pickupCode"].clone();
    assert!(code.is_string());
    let fixed = admin
        .patch(&path, json!({"recipientId":3,"shelf":"C-01"}), 200)
        .await;
    assert!(fixed["pickupCode"].is_null());
    student.expect("GET", &path, Value::Null, 404).await;
    admin
        .expect("POST", "/parcels/lookup", json!({"pickupCode":code}), 404)
        .await;
    assert_eq!(fixed["shelf"], "C-01");
    let list = student.get("/parcels").await;
    assert!(
        list.as_array()
            .unwrap()
            .iter()
            .all(|p| p["id"] != pending["id"])
    );
    let inbox = student.get("/messages").await;
    assert!(
        inbox
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["kind"] != "parcel" || m["targetId"] != pending["id"])
    );
    admin.expect("DELETE", &path, Value::Null, 200).await;
    admin.expect("DELETE", &path, Value::Null, 404).await;
}

fn order() -> Value {
    json!({"recipient":"寄件测试","phone":"17000000100","address":"杭州市西湖区灵溪路","carrier":"圆通速递","weight":1.25,"fee":0})
}

#[tokio::test]
async fn ship_only_after_payment_and_prevent_duplicate_payment() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let mut other = station.visitor();
    other.identify("/register", json!({"username":"someone","name":"另一位","password":"pass5678","phone":"17000000212"})).await;
    admin.expect("POST", "/orders", order(), 403).await;
    let created = student.expect("POST", "/orders", order(), 201).await;
    assert_eq!(created["fee"], 13.0);
    assert_eq!(created["paymentStatus"], "unpaid");
    let path = format!("/orders/{}", created["id"]);
    let pay = format!("{path}/pay");
    assert_eq!(admin.get("/messages").await[0]["targetId"], created["id"]);
    other.expect("POST", &pay, json!({}), 404).await;
    other.patch(&path, json!({"status":"cancelled"}), 404).await;
    admin.patch(&path, json!({"status":"shipped"}), 409).await;
    student
        .patch(&path, json!({"status":"accepted"}), 403)
        .await;
    admin.patch(&path, json!({"status":"accepted"}), 200).await;
    student
        .patch(&path, json!({"status":"cancelled"}), 409)
        .await;
    admin.patch(&path, json!({"status":"shipped"}), 409).await;
    let (a, b) = tokio::join!(
        student.send("POST", &pay, json!({})),
        student.send("POST", &pay, json!({}))
    );
    let mut statuses = [a.0, b.0];
    statuses.sort();
    assert_eq!(statuses, [200, 409]);
    let shipped = admin.patch(&path, json!({"status":"shipped"}), 200).await;
    assert_eq!(shipped["paymentStatus"], "paid");
    assert_eq!(student.get("/orders").await[0], shipped);
    admin.patch(&path, json!({"status":"cancelled"}), 409).await;
}

#[tokio::test]
async fn refund_removes_fee_from_net_revenue() {
    let station = Station::new();
    let student = station.login("student").await;
    let before = student.get("/dashboard").await["stats"]["revenueToday"]
        .as_f64()
        .unwrap();
    let created = student.expect("POST", "/orders", order(), 201).await;
    let path = format!("/orders/{}", created["id"]);
    let pay = format!("{path}/pay");
    student.expect("POST", &pay, json!({}), 200).await;
    assert_eq!(
        student.get("/dashboard").await["stats"]["revenueToday"],
        before + 13.0
    );
    let cancelled = student
        .patch(&path, json!({"status":"cancelled"}), 200)
        .await;
    assert_eq!(cancelled["paymentStatus"], "refunded");
    assert_eq!(
        student.get("/dashboard").await["stats"]["revenueToday"],
        before
    );
    student.expect("POST", &pay, json!({}), 409).await;
}

#[tokio::test]
async fn announcements_read_state_and_restart() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let mut student = station.login("student").await;
    let mut notice = json!({"title":"周末安排","body":"周日提前关门","category":"schedule"});
    student
        .expect("POST", "/notices", notice.clone(), 403)
        .await;
    let created = admin.expect("POST", "/notices", notice.clone(), 201).await;
    let path = format!("/notices/{}", created["id"]);
    let inbox = student.get("/messages").await;
    assert_eq!(inbox[0]["targetId"], created["id"]);
    let message = format!("/messages/{}", inbox[0]["id"]);
    admin.patch(&message, json!({}), 404).await;
    student.patch(&message, json!({}), 200).await;
    let db = station.dir.path().join("demo.db");
    assert!(qidi::app(db.clone(), false).is_err());
    student.app = qidi::app(db, true).unwrap();
    assert_eq!(student.get("/messages").await[0]["read"], true);
    assert_eq!(student.get("/notices").await[0], created);
    notice["title"] = json!("周末安排调整");
    let edited = admin.patch(&path, notice, 200).await;
    assert_eq!(student.get("/messages").await[0]["title"], edited["title"]);
    student.patch("/messages", json!({}), 200).await;
    assert!(
        student
            .get("/messages")
            .await
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["read"] == true)
    );
    student.expect("DELETE", &path, Value::Null, 403).await;
    admin.expect("DELETE", &path, Value::Null, 200).await;
    assert_ne!(student.get("/notices").await[0]["id"], created["id"]);
}

#[tokio::test]
async fn date_ranges_and_role_scoped_totals() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let standard = admin.get("/dashboard").await;
    assert_eq!(standard["trend"].as_array().unwrap().len(), 7);
    for days in [14, 30] {
        let range = admin.get(&format!("/dashboard?days={days}")).await;
        let trend = range["trend"].as_array().unwrap();
        assert_eq!(days, trend.len());
        assert_eq!(standard["stats"], range["stats"]);
        assert_eq!(standard["trend"].as_array().unwrap(), &trend[days - 7..]);
        let total: i64 = trend.iter().map(|v| v["received"].as_i64().unwrap()).sum();
        let grouped: i64 = range["carriers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["count"].as_i64().unwrap())
            .sum();
        assert_eq!(total, grouped);
    }
    admin
        .expect("GET", "/dashboard?days=90", Value::Null, 400)
        .await;
    let scoped = student.get("/dashboard").await;
    assert!(
        scoped["recent"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["recipientId"] == 2)
    );
    assert!(
        scoped["stats"]["awaiting"].as_i64().unwrap()
            < standard["stats"]["awaiting"].as_i64().unwrap()
    );
}

#[tokio::test]
async fn pending_parcels_only_count_after_shelving() {
    let station = Station::new();
    let admin = station.login("admin").await;
    assert!(admin.cookie.starts_with("qidi_session="));
    let stock = admin.get("/dashboard").await["stats"]["awaiting"]
        .as_i64()
        .unwrap();
    let mut draft = parcel();
    draft.as_object_mut().unwrap().remove("shelf");
    admin.expect("POST", "/parcels", draft.clone(), 400).await;
    draft["status"] = json!("pending");
    let pending = admin.expect("POST", "/parcels", draft, 201).await;
    assert_eq!(pending["status"], "pending");
    assert!(pending["pickupCode"].is_null());
    assert!(pending["receivedAt"].is_null());
    assert_eq!(admin.get("/dashboard").await["stats"]["awaiting"], stock);
    let path = format!("/parcels/{}", pending["id"]);
    let stored = admin
        .patch(&path, json!({"status":"stored","shelf":"A01-04"}), 200)
        .await;
    assert_eq!(stored["status"], "stored");
    assert!(stored["pickupCode"].is_null());
    assert!(!stored["receivedAt"].is_null());
    assert_eq!(
        admin.get("/dashboard").await["stats"]["awaiting"],
        stock + 1
    );
}

#[tokio::test]
async fn codes_are_only_returned_to_recipients_and_lookup_does_not_mark_picked() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let stored = admin.expect("POST", "/parcels", parcel(), 201).await;
    let path = format!("/parcels/{}", stored["id"]);
    let own = student.get(&path).await;
    let code = own["pickupCode"].as_str().unwrap();
    let lookup = json!({"pickupCode":code});
    let endpoint = "/parcels/lookup";
    assert_eq!(admin.get(&path).await, stored);
    assert_eq!(student.get("/dashboard").await["recent"][0], own);
    assert_eq!(admin.get("/dashboard").await["recent"][0], stored);
    assert!(
        admin
            .get("/parcels")
            .await
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("pickupCode") == Some(&Value::Null))
    );
    assert_eq!(admin.get("/parcels/search").await["items"][0], stored);
    assert_eq!(student.get("/parcels/search").await["items"][0], own);
    student.expect("POST", endpoint, lookup.clone(), 403).await;
    admin
        .expect("POST", endpoint, json!({"pickupCode":"123"}), 400)
        .await;
    admin
        .expect("POST", endpoint, json!({"pickupCode":"000000"}), 404)
        .await;
    assert_eq!(
        admin.expect("POST", endpoint, lookup.clone(), 200).await,
        stored
    );
    assert_eq!(student.get(&path).await, own);
    let edited = admin.patch(&path, json!({"shelf":"B-06"}), 200).await;
    assert_eq!(edited["pickupCode"], Value::Null);
    assert_eq!(student.get(&path).await["pickupCode"], code);
    admin
        .patch(&path, json!({"status":"picked","pickupCode":code}), 200)
        .await;
    admin.expect("POST", endpoint, lookup, 404).await;
    assert_eq!(student.get(&path).await["pickupCode"], Value::Null);
}

#[tokio::test]
async fn paged_parcel_search_normalizes_values_and_scopes_filters() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    for client in [&admin, &student] {
        let all = client.get("/parcels").await;
        let first = client.get("/parcels/search").await;
        let list = all.as_array().unwrap();
        assert_eq!(first["total"], list.len());
        assert_eq!(first["items"].as_array().unwrap(), &list[..10]);
        let second = client
            .get("/parcels/search?page=2&size=3&status=&carrier=&filter=&q=")
            .await;
        assert_eq!(second["items"].as_array().unwrap(), &list[3..6]);
        let stats = &client.get("/dashboard").await["stats"];
        for (filter, metric) in [
            ("status=stored", "awaiting"),
            ("filter=received", "receivedToday"),
            ("filter=collected", "pickedToday"),
            ("filter=overdue", "overdue"),
        ] {
            let data = client.get(&format!("/parcels/search?{filter}")).await;
            assert_eq!(data["total"], stats[metric]);
        }
    }
    let stored = admin.expect("POST", "/parcels", parcel(), 201).await;
    for q in [
        "Te-St+9-09090",
        "A+0-2",
        "17000000002",
        "%E9%99%88",
        "%E9%A1%BA%E4%B8%B0",
    ] {
        let data=admin.get(&format!("/parcels/search?q={q}&status=stored&filter=received&carrier=%E9%A1%BA%E4%B8%B0%E9%80%9F%E8%BF%90")).await;
        assert_eq!(data["items"][0], stored, "q={q}");
    }
    for q in [
        "q=test90&status=picked",
        "q=%25",
        "q=test909090&filter=collected",
    ] {
        let data = admin.get(&format!("/parcels/search?{q}")).await;
        assert_eq!(data, json!({"items":[],"total":0}));
    }
    for q in [
        "size=101",
        "size=0",
        "page=0",
        "page=z",
        "status=bad",
        "filter=bad",
    ] {
        admin
            .expect("GET", &format!("/parcels/search?{q}"), Value::Null, 400)
            .await;
    }
}

#[tokio::test]
async fn warehouse_batch_is_atomic_and_allocates_distinct_slots() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    for path in ["/warehouse", "/live", "/changes", "/audit"] {
        student.expect("GET", path, Value::Null, 403).await;
    }
    let before = admin.get("/warehouse").await;
    let mut a = parcel();
    a["shelf"] = json!("auto:L");
    let mut b = a.clone();
    b["tracking"] = json!("TEST-909091");
    student.expect("POST", "/batch", json!([a]), 403).await;
    admin.expect("POST", "/batch", json!([a, a]), 409).await;
    assert_eq!(admin.get("/warehouse").await, before);
    assert_eq!(admin.get("/audit?q=TEST-909090").await["total"], 0);
    let rows = admin.expect("POST", "/batch", json!([a, b]), 200).await;
    assert_eq!(rows[0]["shelf"], before["recommended"]["L"]);
    assert!(rows[0]["shelf"].as_str().unwrap().starts_with('E'));
    assert_ne!(rows[0]["shelf"], rows[1]["shelf"]);
    let after = admin.get("/warehouse").await;
    assert_eq!(
        after["parcels"].as_array().unwrap().len(),
        before["parcels"].as_array().unwrap().len() + 2
    );
    let live = admin.get("/live").await;
    assert_eq!(live["heat"].as_array().unwrap().len(), 7);
    assert_eq!(
        live["inbound"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_i64().unwrap())
            .sum::<i64>(),
        admin.get("/dashboard").await["stats"]["receivedToday"]
    );
}

#[tokio::test]
async fn pickup_grants_are_scoped_expiring_revocable_and_single_use() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let mut other = station.visitor();
    other.identify("/register",json!({"username":"different","name":"其他学生","password":"password987","phone":"17000007770"})).await;
    let id = admin.expect("POST", "/parcels", parcel(), 201).await["id"].clone();
    let path = format!("/passes/{id}");
    let d = json!({"holder":"代取同学"});
    other.expect("POST", &path, d.clone(), 404).await;
    admin.expect("POST", &path, d.clone(), 403).await;
    let old = student.expect("POST", &path, d.clone(), 200).await;
    other.expect("DELETE", &path, Value::Null, 404).await;
    student.expect("DELETE", &path, Value::Null, 200).await;
    admin.expect("POST", "/verify", old, 409).await;
    let expired = student.expect("POST", &path, json!({}), 200).await;
    rusqlite::Connection::open(station.dir.path().join("demo.db"))
        .unwrap()
        .execute("UPDATE passes SET expires=0", [])
        .unwrap();
    admin.expect("POST", "/verify", expired, 409).await;
    let self_pickup = student.expect("POST", &path, json!({}), 200).await;
    let grant = student.expect("POST", &path, d, 200).await;
    student.expect("POST", "/verify", grant.clone(), 403).await;
    let preview = admin.expect("POST", "/verify", grant.clone(), 200).await;
    assert_eq!(preview["holder"], "代取同学");
    assert_eq!(preview["parcel"]["status"], "stored");
    let token = &grant["token"];
    admin
        .expect("POST", "/verify", json!({"token":token,"confirm":-1}), 400)
        .await;
    let confirm = json!({"token":token,"confirm":id});
    let (a, b) = tokio::join!(
        admin.send("POST", "/verify", confirm.clone()),
        admin.send("POST", "/verify", confirm)
    );
    let mut statuses = [a.0, b.0];
    statuses.sort();
    assert_eq!(statuses, [200, 409]);
    admin.expect("POST", "/verify", self_pickup, 409).await;
    let audit = admin.get("/audit?q=TEST-909090").await.to_string();
    assert!(audit.contains("核验代取"));
    assert!(!audit.contains(token.as_str().unwrap()));
}

#[tokio::test]
async fn incident_freezes_pickup_and_closure_preserves_statistics() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let before = admin.get("/dashboard").await;
    let id = admin.expect("POST", "/parcels", parcel(), 201).await["id"].clone();
    let code = student.get(&format!("/parcels/{id}")).await["pickupCode"].clone();
    let grant = student
        .expect("POST", &format!("/passes/{id}"), json!({}), 200)
        .await;
    let report = json!({"parcelId":id,"kind":"退回","note":"地址错误"});
    let case = student
        .expect("POST", "/incidents", report.clone(), 200)
        .await;
    let frozen = student.get(&format!("/parcels/{id}")).await;
    assert_eq!(frozen["blocked"], true);
    assert!(frozen["pickupCode"].is_null());
    admin.expect("POST", "/incidents", report, 409).await;
    admin.expect("POST", "/verify", grant, 409).await;
    admin
        .expect("POST", "/parcels/lookup", json!({"pickupCode":code}), 409)
        .await;
    admin
        .patch(
            &format!("/parcels/{id}"),
            json!({"status":"picked","pickupCode":code}),
            409,
        )
        .await;
    let path = format!("/incidents/{}", case["id"]);
    let accept = json!({"stage":"handling","note":"已联系快递员"});
    let close = json!({"stage":"resolved","outcome":"退回快递","note":"完成退件"});
    student.patch(&path, accept.clone(), 403).await;
    admin.patch(&path, close.clone(), 409).await;
    admin.patch(&path, accept, 200).await;
    admin.patch(&path, close.clone(), 200).await;
    admin.patch(&path, close, 409).await;
    assert_eq!(student.get("/incidents").await[0]["status"], "closed");
    let after = admin.get("/dashboard").await;
    for key in ["awaiting", "pickedToday", "awaitingChange"] {
        assert_eq!(after["stats"][key], before["stats"][key]);
    }
    assert_eq!(
        after["trend"].as_array().unwrap().last().unwrap()["closed"],
        1
    );
}

#[tokio::test]
async fn assistant_uses_personal_scope_and_order_pricing() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let mut row = parcel();
    row["recipientId"] = json!(3);
    admin.expect("POST", "/parcels", row, 201).await;
    let question = json!({"question":"TEST-909090 放在哪里？"});
    let answer = student.expect("POST", "/assistant", question, 200).await;
    assert!(answer["answer"].as_str().unwrap().contains("未找到"));
    assert!(!answer.to_string().contains("A-02"));
    let fee = student
        .expect(
            "POST",
            "/assistant",
            json!({"question":"寄 3.5 公斤多少钱？"}),
            200,
        )
        .await;
    assert!(fee["answer"].as_str().unwrap().contains("19 元"));
}

#[tokio::test]
async fn reservation_is_atomic_and_final_pickup_releases_ticket() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let first = admin.expect("POST", "/parcels", parcel(), 201).await;
    let mut another = parcel();
    another["tracking"] = json!("OTHER-909090");
    another["shelf"] = json!("A-03");
    let second = admin.expect("POST", "/parcels", another, 201).await;
    let today = student.get("/queue").await["today"].clone();
    let tomorrow = (chrono::Utc::now() + chrono::Duration::hours(32))
        .date_naive()
        .to_string();
    let ids = json!([first["id"], second["id"]]);
    let booking = json!({"parcels":ids,"day":tomorrow,"slot":510});
    let (a, b) = tokio::join!(
        student.send("POST", "/queue", booking.clone()),
        student.send("POST", "/queue", booking)
    );
    let mut results = [a.0, b.0];
    results.sort();
    assert_eq!(results, [200, 409]);
    let list = admin.get(&format!("/queue?day={tomorrow}")).await;
    assert_eq!(list["slots"][0]["count"], 1);
    let ticket = format!("/queue/{}", list["tickets"][0]["id"]);
    student
        .patch(&ticket, json!({"action":"checkin"}), 409)
        .await;
    student
        .patch(&ticket, json!({"action":"cancel"}), 200)
        .await;
    student
        .expect(
            "POST",
            "/queue",
            json!({"day":today,"parcels":[first["id"],first["id"]]}),
            400,
        )
        .await;
    let walk = student
        .expect("POST", "/queue", json!({"day":today,"parcels":ids}), 200)
        .await;
    let ticket = format!("/queue/{}", walk["id"]);
    student.patch(&ticket, json!({"action":"call"}), 403).await;
    admin.patch(&ticket, json!({"action":"call"}), 200).await;
    admin.patch(&ticket, json!({"action":"call"}), 409).await;
    let parcels = student.get("/parcels").await;
    for (i, id) in ids.as_array().unwrap().iter().enumerate() {
        let owned = parcels
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == *id)
            .unwrap();
        admin
            .patch(
                &format!("/parcels/{id}"),
                json!({"status":"picked","pickupCode":owned["pickupCode"]}),
                200,
            )
            .await;
        let active = student.get("/queue").await;
        if i == 0 {
            assert_eq!(active["tickets"][0]["parcels"].as_array().unwrap().len(), 1);
            assert_eq!(active["tickets"][0]["stage"], "called");
        } else {
            assert_eq!(active["tickets"], json!([]));
            assert!(active["serving"].is_null());
        }
    }
}

#[tokio::test]
async fn layout_conflicts_rollback_and_stock_check_deduplicates_scans() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let old = admin.get("/warehouse").await;
    let mut racks = old["racks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["position"].is_number())
        .cloned()
        .collect::<Vec<_>>();
    let occupied = racks
        .iter()
        .position(|r| r["used"].as_i64().unwrap() > 0)
        .unwrap();
    let rack = racks.remove(occupied);
    admin
        .patch("/layout", json!({"rev":old["rev"],"racks":racks}), 409)
        .await;
    assert_eq!(old, admin.get("/warehouse").await);
    racks.push(rack.clone());
    let pos = racks[0]["position"].clone();
    racks[0]["position"] = racks[1]["position"].clone();
    racks[1]["position"] = pos;
    let edit = json!({"rev":old["rev"],"racks":racks});
    student.patch("/layout", edit.clone(), 403).await;
    admin.patch("/layout", edit.clone(), 200).await;
    admin.patch("/layout", edit, 409).await;
    let scans = json!({"rack":rack["code"],"scans":["extra-909090","EXTRA-909090"]});
    student.expect("POST", "/checks", scans.clone(), 403).await;
    let report = admin.expect("POST", "/checks", scans, 200).await;
    assert_eq!(report["actual"], 1);
    assert_eq!(report["extra"], json!(["EXTRA-909090"]));
    assert_eq!(report["expected"], rack["used"]);
    assert_eq!(
        report["missing"].as_array().unwrap().len() as u64,
        rack["used"].as_u64().unwrap()
    );
    assert_eq!(admin.get("/checks").await[0]["rack"], rack["code"]);
    student.expect("GET", "/checks", Value::Null, 403).await;
    student.expect("POST", "/ocr", json!({}), 403).await;
}

#[tokio::test]
async fn private_chat_history_and_revalidated_reminders() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let proposal=admin.expect("POST","/assistant",json!({"question":"给这些包裹拟定催取提醒","previous":"找出超期顺丰快递","thread":"abc"}),200).await;
    let targets = proposal["targets"].as_array().unwrap();
    assert!(!targets.is_empty());
    assert!(
        targets
            .iter()
            .all(|r| r["carrier"].as_str().unwrap().contains("顺丰"))
    );
    let tracking = targets[0]["tracking"].as_str().unwrap();
    let single = admin
        .expect(
            "POST",
            "/assistant",
            json!({"question":"给这一单催取提醒","previous":"所有顺丰","filter":tracking}),
            200,
        )
        .await;
    assert_eq!(single["targets"], json!([targets[0]]));
    assert_eq!(student.get("/assistant/history").await, json!([]));
    student
        .expect("DELETE", "/assistant/history/abc", Value::Null, 200)
        .await;
    let history = admin.get("/assistant/history").await;
    assert_eq!(history[0]["messages"][0]["historic"], true);
    assert_eq!(history[0]["messages"][0]["targets"], json!([]));
    let request = json!({"body":"请尽快到站领取","targets":[targets[0]]});
    student
        .expect("POST", "/assistant/reminders", request.clone(), 403)
        .await;
    let mut stale = request.clone();
    stale["targets"]
        .as_array_mut()
        .unwrap()
        .push(targets[0].clone());
    stale["targets"][1]["shelf"] = json!("WRONG");
    admin
        .expect("POST", "/assistant/reminders", stale, 409)
        .await;
    admin
        .expect("POST", "/assistant/reminders", request.clone(), 200)
        .await;
    admin
        .expect("POST", "/assistant/reminders", request, 409)
        .await;
    admin
        .expect("DELETE", "/assistant/history/abc", Value::Null, 200)
        .await;
    assert_eq!(admin.get("/assistant/history").await, json!([]));
}

impl Client {
    async fn act(&self, req: Value, status: u16) -> Value {
        self.expect("POST", "/network", req, status).await["id"].clone()
    }
    async fn hire(&self, role: &str, site: i64) {
        self.act(json!({"action":"staff","kind":role,"name":"职员甲","username":role,"password":format!("{role}123"),"site":site}),200).await;
    }
}
#[tokio::test]
async fn branch_handoff_roles_transfers_and_ticket() {
    let station = Station::new();
    let a = station.login("admin").await;
    let s = station.login("student").await;
    let branch = json!({"action":"site","body":"西校区","name":"新站","capacity":2});
    s.act(branch.clone(), 403).await;
    let site = a.act(branch, 200).await.as_i64().unwrap();
    assert!(site > 6);
    a.hire("manager", site).await;
    a.hire("courier", site).await;
    let m = station.login("manager").await;
    let c = station.login("courier").await;
    assert_eq!(m.get("/session").await["user"]["siteName"], "西校区 · 新站");
    let source = s.get("/network").await["packages"][0]["id"].clone();
    for client in [&m, &c] {
        client.expect("GET", "/system", Value::Null, 403).await;
        client.expect("GET", "/warehouse", Value::Null, 403).await;
        client
            .expect("GET", &format!("/trace/{source}"), Value::Null, 404)
            .await;
        assert_eq!(client.get("/network").await["packages"], json!([]));
    }
    let entry = json!({"tracking":"STHH11001","carrier":"顺丰","username":"student"});
    let bad = json!({"tracking":"STHH11002","carrier":"顺丰","username":"missing"});
    c.act(json!({"action":"manifest","site":1,"items":[entry]}), 403)
        .await;
    let failed = c
        .act(
            json!({"action":"manifest","site":site,"items":[entry,bad]}),
            200,
        )
        .await;
    m.act(json!({"action":"receive","id":failed}), 400).await;
    assert_eq!(m.get("/network").await["packages"], json!([]));
    m.act(
        json!({"action":"reject","id":failed,"body":"账号错误"}),
        200,
    )
    .await;
    let mid = c
        .act(
            json!({"action":"manifest","site":site,"items":[entry]}),
            200,
        )
        .await;
    c.act(json!({"action":"receive","id":mid}), 403).await;
    m.act(json!({"action":"receive","id":mid}), 200).await;
    m.act(json!({"action":"receive","id":mid}), 409).await;
    assert_eq!(
        m.get("/network").await["packages"][0]["shelf"],
        format!("S{site}-001")
    );
    let incoming = m.get("/network").await["packages"][0]["id"].clone();
    let events = s.get(&format!("/trace/{incoming}")).await;
    assert_eq!(events.as_array().unwrap().len(), 2);
    assert_eq!(events[0]["title"], "入库");
    assert_eq!(events[1]["title"], "快递员交接");
    let transfer = json!({"action":"transfer","id":source,"dest":site});
    m.act(transfer.clone(), 403).await;
    let jid = a.act(transfer, 200).await;
    s.act(json!({"action":"confirm","id":jid}), 403).await;
    m.act(json!({"action":"confirm","id":jid}), 200).await;
    let parcel = s.get(&format!("/parcels/{source}")).await;
    assert_eq!(parcel["siteId"], site);
    assert_eq!(parcel["shelf"], format!("S{site}-002"));
    let code = parcel["pickupCode"].clone();
    assert!(code.is_string());
    m.act(json!({"action":"pickup","site":site,"body":code}), 200)
        .await;
    m.act(json!({"action":"pickup","site":site,"body":code}), 404)
        .await;
    let trace = s.get(&format!("/trace/{source}")).await;
    assert!(trace.to_string().contains("调拨已接收"));
    let t = s
        .act(
            json!({"action":"ticket","site":site,"kind":"丢件申诉","body":"请核查丢件"}),
            200,
        )
        .await;
    c.act(json!({"action":"reply","id":t,"body":"正在核查"}), 403)
        .await;
    m.act(json!({"action":"reply","id":t,"body":"正在核查"}), 200)
        .await;
    s.act(json!({"action":"rate","id":t,"rating":5}), 409).await;
    m.act(json!({"action":"resolve","id":t,"body":"已找到"}), 200)
        .await;
    s.act(json!({"action":"rate","id":t,"rating":5}), 200).await;
    s.act(json!({"action":"rate","id":t,"rating":1}), 409).await;
    assert_eq!(s.get("/network").await["tickets"][0]["rating"], 5);
    assert_eq!(s.get("/messages").await[0]["kind"], "ticket");
}

#[tokio::test]
async fn delivery_locker_and_conflicting_collection() {
    let station = Station::new();
    let a = station.login("admin").await;
    let s = station.login("student").await;
    a.hire("driver", 1).await;
    let d = station.login("driver").await;
    let parcels = s.get("/network").await["packages"].clone();
    let p = &parcels[0]["id"];
    let l = &parcels[1]["id"];
    let j = s
        .act(json!({"action":"delivery","id":p,"body":"梅苑 202"}), 200)
        .await;
    a.act(json!({"action":"locker","id":p}), 409).await;
    s.expect("POST", &format!("/passes/{p}"), json!({}), 409)
        .await;
    assert!(s.get(&format!("/parcels/{p}")).await["pickupCode"].is_null());
    assert_eq!(d.get("/network").await["jobs"][0]["address"], "");
    let claim = json!({"action":"accept","id":j});
    let (first, second) = tokio::join!(
        d.send("POST", "/network", claim.clone()),
        d.send("POST", "/network", claim)
    );
    assert!(matches!((first.0, second.0), (200, 409) | (409, 200)));
    assert_eq!(d.get("/network").await["jobs"][0]["address"], "梅苑 202");
    s.act(json!({"action":"sign","id":j}), 409).await;
    d.act(json!({"action":"arrive","id":j}), 200).await;
    d.act(json!({"action":"sign","id":j}), 403).await;
    s.act(json!({"action":"sign","id":j}), 200).await;
    s.act(json!({"action":"sign","id":j}), 404).await;
    let lock = a.act(json!({"action":"locker","id":l}), 200).await;
    let token = a.get("/network").await["jobs"][0]["token"].clone();
    assert!(s.get("/network").await["jobs"][0]["token"].is_null());
    s.act(json!({"action":"open","id":lock,"body":"wrong"}), 400)
        .await;
    s.act(json!({"action":"open","id":lock,"body":token}), 200)
        .await;
    s.act(json!({"action":"open","id":lock,"body":token}), 409)
        .await;
    s.act(json!({"action":"collect","id":lock}), 200).await;
    assert_eq!(s.get(&format!("/parcels/{l}")).await["status"], "picked");
}

#[tokio::test]
async fn restore_replaces_data_and_revokes_sessions() {
    let station = Station::new();
    let a = station.login("admin").await;
    let s = station.login("student").await;
    s.expect("POST", "/system", json!({"action":"save"}), 403)
        .await;
    let backup = a
        .expect("POST", "/system", json!({"action":"save"}), 200)
        .await;
    a.act(
        json!({"action":"site","body":"南校区","name":"临时分站","capacity":12}),
        200,
    )
    .await;
    let mut restore = json!({"action":"restore","file":backup["file"],"password":"wrong"});
    a.expect("POST", "/system", restore.clone(), 400).await;
    restore["password"] = json!("admin123");
    a.expect("POST", "/system", restore, 200).await;
    s.expect("GET", "/network", Value::Null, 401).await;
    let again = station.login("admin").await;
    assert_eq!(
        again.get("/network").await["sites"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        again.get("/system").await["files"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn message_updates_replay_only_the_owners_latest_edits_and_removals() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let initial = student.get("/messages/updates?after=0").await;
    assert_eq!(initial["reset"], true);
    assert_eq!(initial["items"], student.get("/messages").await);
    let cursor = format!("/messages/updates?after={}", initial["revision"]);
    assert_eq!(student.get(&cursor).await["items"], json!([]));
    let other = admin.get("/messages/updates?after=0").await;
    let note = json!({"title":"测试公告","body":"今晚正常开放","category":"schedule"});
    let notice = admin.expect("POST", "/notices", note, 201).await;
    let update = student.get(&cursor).await;
    assert_eq!(update["items"].as_array().unwrap().len(), 1);
    let id = &update["items"][0]["id"];
    assert_eq!(update["items"][0]["targetId"], notice["id"]);
    assert_eq!(update["reset"], false);
    student
        .patch(&format!("/messages/{id}"), json!({}), 200)
        .await;
    let changed = student.get(&cursor).await;
    assert_eq!(changed["items"].as_array().unwrap().len(), 1);
    assert_eq!(changed["items"][0]["read"], true);
    let other_updates = admin
        .get(&format!("/messages/updates?after={}", other["revision"]))
        .await;
    assert!(
        other_updates["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["id"] != *id)
    );
    admin
        .expect(
            "DELETE",
            &format!("/notices/{}", notice["id"]),
            Value::Null,
            200,
        )
        .await;
    let deleted = student.get(&cursor).await;
    assert_eq!(deleted["removed"], json!([id]));
    assert_eq!(deleted["items"], json!([]));
    assert_eq!(
        student
            .get("/messages/updates?after=9223372036854775807")
            .await["reset"],
        true
    );
}

#[tokio::test]
async fn demo_password_is_scoped_and_campus_counts_each_route_once() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let mut registered = station.visitor();
    let personal = registered.identify("/register", json!({
        "username":"hbeu3_manager_2","name":"个人账户","phone":"17000000501","password":"personal-123"
    })).await;
    let users = admin.get("/users").await;
    let manager = users
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["role"] == "manager" && u["site"] == 3 && u["demoAccount"] == true)
        .unwrap();
    let endpoint = |id: &Value| format!("/users/{id}/demo-password");
    let path = endpoint(&manager["id"]);
    let change = |old: &str, new: &str| json!({"oldPassword":old,"newPassword":new});
    let first = change("admin123", "manager-once");
    admin
        .patch(&endpoint(&personal["id"]), first.clone(), 403)
        .await;
    admin
        .patch("/users/1/demo-password", first.clone(), 403)
        .await;
    student.patch(&path, first.clone(), 403).await;
    student.expect("GET", "/campus", Value::Null, 403).await;
    admin
        .patch(&path, change("wrong-password", "manager-once"), 400)
        .await;
    let login = |password: &str| json!({"username":manager["username"],"password":password});
    let mut branch = station.visitor();
    branch
        .expect("POST", "/session", login("manager-once"), 401)
        .await;
    admin.patch(&path, first, 200).await;
    let who = branch.identify("/session", login("manager-once")).await;
    assert_eq!(who["id"], manager["id"]);
    assert_eq!(who["role"], "manager");
    assert_eq!(who["site"], 3);

    let campus = admin.get("/campus").await;
    let network = admin.get("/network").await;
    let sites = campus["sites"].as_array().unwrap();
    let sum =
        |rows: &[Value], key: &str| rows.iter().map(|r| r[key].as_u64().unwrap()).sum::<u64>();
    assert_eq!(sites.len(), 6);
    for (i, site) in sites.iter().enumerate() {
        assert_eq!(site["id"], i + 1);
        assert_eq!(site["anchor"], i + 1);
        assert_eq!(site["staff"], 3);
        assert!(site["onDuty"].as_u64().unwrap() <= 3);
        assert_eq!(site["used"], network["sites"][i]["used"]);
        assert_eq!(site["capacity"], network["sites"][i]["capacity"]);
        assert!(site.as_object().unwrap().keys().all(|k| matches!(
            k.as_str(),
            "id" | "campus"
                | "name"
                | "capacity"
                | "used"
                | "waiting"
                | "lockers"
                | "issues"
                | "delivery"
                | "transfers"
                | "incoming"
                | "outgoing"
                | "anchor"
                | "staff"
                | "onDuty"
        )));
    }
    assert_eq!(
        sum(sites, "used") as usize,
        network["packages"].as_array().unwrap().len()
    );
    assert_eq!(sum(sites, "staff"), 18);
    assert_eq!(sum(sites, "delivery"), 1);
    assert_eq!(sites[2]["transfers"], 1);
    assert_eq!(sites[4]["transfers"], 1);
    // Both endpoints report involvement. The campus tally uses grouped trips,
    // whose contract excludes identities, room numbers and parcel credentials.
    let transfer =
        json!({"kind":"transfer","site":5,"dest":3,"stage":"moving","building":"","count":1});
    let delivery = json!({"kind":"delivery","site":2,"dest":null,"stage":"waiting","building":"同大公寓4栋","count":1});
    assert_eq!(campus["trips"], json!([delivery, transfer]));
    let local = branch.get("/campus").await;
    assert_eq!(local["sites"].as_array().unwrap().len(), 1);
    assert_eq!(local["sites"][0]["anchor"], 3);
    assert_eq!(local["trips"], json!([transfer]));
    branch
        .expect("GET", "/network?tab=transfer&site=5", Value::Null, 403)
        .await;

    admin
        .patch(&path, change("admin123", "manager-twice"), 200)
        .await;
    branch.expect("GET", "/campus", Value::Null, 401).await;
    branch
        .expect("POST", "/session", login("manager-once"), 401)
        .await;
    branch.identify("/session", login("manager-twice")).await;
    assert_eq!(
        registered.get("/session").await["user"]["id"],
        personal["id"]
    );
    let job = &branch.get("/network?tab=transfer").await["jobs"][0];
    branch
        .act(json!({"action":"confirm","id":job["id"]}), 200)
        .await;
    let updated = admin.get("/campus").await;
    let current = updated["sites"].as_array().unwrap();
    assert_eq!(sum(current, "used"), sum(sites, "used"));
    assert_eq!(sum(current, "transfers"), 0);
    assert_eq!(updated["trips"], json!([delivery]));
}

#[tokio::test]
async fn campus_map_publishes_connected_admin_edits_atomically_and_survives_restart() {
    let mut station = Station::new();
    let path = "/campus-map";
    let guest = station.visitor();
    guest.expect("GET", path, Value::Null, 401).await;
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    admin.hire("manager", 1).await;
    let manager = station.login("manager").await;
    let initial = json!({"rev":0,"pins":[],"closed":[],"roads":[],"buildings":[]});
    assert_eq!(admin.get(path).await, initial);
    guest.patch(path, initial.clone(), 401).await;
    for user in [&student, &manager] {
        assert_eq!(user.get(path).await, initial);
        user.patch(path, initial.clone(), 403).await;
    }

    let base: Value = serde_json::from_str(include_str!("../web/src/hbeu.json")).unwrap();
    let entrance = json!([666.23, 228.13]);
    let mut plan = json!({
        "rev":0,
        "pins":[{"site":1,"point":entrance}],
        "closed":[],
        "roads":[[base["sites"][0],entrance]],
        "buildings":[{"name":"演示教学楼","point":[690.25,215.12],"width":28,"depth":18,"floors":4}]
    });
    let saved = admin.patch(path, plan.clone(), 200).await;
    plan["rev"] = json!(1);
    assert_eq!(saved, plan);
    assert_eq!(student.get(path).await, saved);
    admin.patch(path, initial, 409).await;

    let closed: Vec<_> = (0..base["roads"].as_array().unwrap().len()).collect();
    for (field, invalid) in [
        ("closed", json!(closed)),
        ("closed", json!([0, 0])),
        ("roads", json!([[[750.1, 317.3], [751.1, 318.2]]])),
        ("roads", json!([[entrance, entrance]])),
        ("pins", json!([{"site":1,"point":base["sites"][1]}])),
        ("pins", json!([{"site":999,"point":entrance}])),
        ("pins", json!([{"site":1,"point":[666.231,228.13]}])),
        (
            "buildings",
            json!([{"name":"越界建筑","point":[939,0],"width":18,"depth":10,"floors":2}]),
        ),
        ("unknown", json!(true)),
    ] {
        let mut bad = saved.clone();
        bad[field] = invalid;
        admin.patch(path, bad, 400).await;
    }
    assert_eq!(manager.get(path).await, saved);
    station.app = qidi::app(station.dir.path().join("demo.db"), true).unwrap();
    let reopened = station.login("admin").await;
    assert_eq!(reopened.get(path).await, saved);
    let mut next = saved;
    next["pins"] = json!([]);
    let result = reopened.patch(path, next, 200).await;
    assert_eq!(result["rev"], 2);
    assert_eq!(result["pins"], json!([]));
}

#[tokio::test]
async fn campus_map_allows_retiring_spurs_after_moving_their_entrances() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let path = "/campus-map";
    let base: Value = serde_json::from_str(include_str!("../web/src/hbeu.json")).unwrap();
    let mut plan = admin.get(path).await;

    // Road 60 is the only link from the junction to site 2's original pin.
    plan["closed"] = json!([60]);
    admin.patch(path, plan.clone(), 400).await;
    plan["pins"] = json!([{"site":2,"point":base["roads"][60][0]}]);
    plan = admin.patch(path, plan, 200).await;

    // Moving site 1 must also move the starting point of the connectivity check.
    plan["closed"] = json!([60, 25]);
    plan["pins"].as_array_mut().unwrap().push(json!({
        "site":1,"point":base["roads"][25][0]
    }));
    let saved = admin.patch(path, plan, 200).await;
    let mut detached = saved.clone();
    detached["pins"][0]["point"] = base["sites"][1].clone();
    admin.patch(path, detached, 400).await;

    // Road 11 serves future site 8. Removing road 2 strands an open road.
    for closed in [11, 2] {
        let mut disconnected = saved.clone();
        disconnected["closed"] = json!([60, 25, closed]);
        admin.patch(path, disconnected, 400).await;
    }
    assert_eq!(admin.get(path).await, saved);
}

#[tokio::test]
async fn transfer_checks_source_and_counts_pending_arrivals_against_capacity() {
    let station = Station::new();
    let admin = station.login("admin").await;
    let student = station.login("student").await;
    let dest = admin
        .act(
            json!({"action":"site","body":"西区","name":"测试单格站","capacity":1}),
            200,
        )
        .await;
    let stock = student.get("/network").await;
    let first = &stock["packages"][0]["id"];
    let second = &stock["packages"][1]["id"];
    let send = |parcel: &Value, site: i64| json!({"action":"transfer","id":parcel,"site":site,"dest":dest});
    admin.act(send(first, 2), 409).await;
    // Two decisions can race for the final slot. The winner remains at the
    // original site until receipt and the loser is still eligible for retry.
    let (a, b) = tokio::join!(
        admin.send("POST", "/network", send(first, 1)),
        admin.send("POST", "/network", send(second, 1))
    );
    let (winner, loser, job) = match (a.0, b.0) {
        (200, 409) => (first, second, &a.1["id"]),
        (409, 200) => (second, first, &b.1["id"]),
        _ => panic!("unexpected transfer responses {:?} {:?}", a.1, b.1),
    };
    let target = |snapshot: Value| {
        snapshot["sites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == dest)
            .unwrap()
            .clone()
    };
    let pending = target(admin.get("/campus").await);
    assert_eq!(pending["used"], 0);
    assert_eq!(pending["incoming"], 1);
    admin.act(json!({"action":"cancel","id":job}), 200).await;
    assert_eq!(target(admin.get("/campus").await)["incoming"], 0);
    let retry = admin.act(send(loser, 1), 200).await;
    admin.act(json!({"action":"confirm","id":retry}), 200).await;
    let full = target(admin.get("/campus").await);
    assert_eq!(full["used"], 1);
    assert_eq!(full["incoming"], 0);
    admin.act(send(winner, 1), 409).await;
    assert_eq!(
        student.get(&format!("/parcels/{winner}")).await["siteId"],
        1
    );
    assert_eq!(
        student.get(&format!("/parcels/{loser}")).await["siteId"],
        dest
    );
}

#[tokio::test]
async fn student_snapshot_and_atomic_group_pickup() {
    let station = Station::new();
    let student = station.login("student").await;
    let admin = station.login("admin").await;
    admin
        .expect("GET", "/student/activity", Value::Null, 403)
        .await;
    let data = student.get("/student/activity").await;
    assert_eq!(data["parcels"], student.get("/parcels").await);
    let ids: Vec<_> = data["parcels"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["status"] == "stored" && p["siteId"] == 1)
        .take(2)
        .map(|p| p["id"].as_i64().unwrap())
        .collect();
    assert_eq!(ids.len(), 2);
    let mut other = station.visitor();
    other.identify("/register",json!({"username":"observer","name":"另一同学","password":"pass12345","phone":"17000000212"})).await;
    other
        .expect("POST", "/student/group", json!({"ids":ids}), 409)
        .await;
    student
        .expect(
            "POST",
            "/student/group",
            json!({"ids":[ids[0],ids[0]]}),
            400,
        )
        .await;
    let day = chrono::Utc::now()
        .with_timezone(&chrono::FixedOffset::east_opt(28800).unwrap())
        .date_naive()
        .to_string();
    student
        .expect(
            "POST",
            "/queue",
            json!({"parcels":ids,"site":1,"day":day}),
            200,
        )
        .await;
    assert_eq!(
        student.get("/student/activity").await["visits"][0]["stage"],
        "waiting"
    );
    assert_eq!(other.get("/student/activity").await["visits"], json!([]));
    let token = student
        .expect("POST", "/student/group", json!({"ids":ids}), 200)
        .await["token"]
        .clone();
    admin
        .expect(
            "POST",
            "/verify/group",
            json!({"token":token,"site":2}),
            400,
        )
        .await;
    student
        .expect("POST", "/verify/group", json!({"token":token}), 403)
        .await;
    admin
        .expect(
            "POST",
            "/verify/group",
            json!({"token":token,"confirm":[ids[0]]}),
            400,
        )
        .await;
    // Refreshing one item must invalidate the whole group, with neither picked up.
    student
        .expect("POST", &format!("/passes/{}", ids[1]), json!({}), 200)
        .await;
    admin
        .expect(
            "POST",
            "/verify/group",
            json!({"token":token,"confirm":ids}),
            409,
        )
        .await;
    let token = student
        .expect("POST", "/student/group", json!({"ids":ids}), 200)
        .await["token"]
        .clone();
    // A group credential cannot be used as a single-pass confirmation.
    admin
        .expect(
            "POST",
            "/verify",
            json!({"token":token,"confirm":ids[0]}),
            409,
        )
        .await;
    let items = admin
        .expect("POST", "/verify/group", json!({"token":token}), 200)
        .await;
    assert_eq!(items["items"].as_array().unwrap().len(), 2);
    assert!(items["items"][0].get("pickupCode").is_none());
    assert!(items["items"][0].get("phone").is_none());
    assert!(items["items"][0].get("recipientId").is_none());
    let body = json!({"token":token,"confirm":ids});
    admin
        .expect("POST", "/verify/group", body.clone(), 200)
        .await;
    admin.expect("POST", "/verify/group", body, 409).await;
    let snapshot = student.get("/student/activity").await;
    assert_eq!(snapshot["visits"], json!([]));
    for id in ids {
        assert_eq!(
            student.get(&format!("/parcels/{id}")).await["status"],
            "picked"
        );
    }
}

#[tokio::test]
async fn lost_claims_visible_only_to_participants() {
    let station = Station::new();
    let owner = station.login("student").await;
    let mut claimant = station.visitor();
    claimant.identify("/register",json!({"username":"claimant","name":"同学甲","password":"pass12345","phone":"17000000212"})).await;
    let mut other = station.visitor();
    other.identify("/register",json!({"username":"observer","name":"同学乙","password":"pass12345","phone":"17000000213"})).await;
    let path = "/student/found";
    owner
        .expect(
            "POST",
            path,
            json!({"action":"publish","kind":"found","category":"纸箱","site":1}),
            200,
        )
        .await;
    let id = claimant.get(path).await["posts"][0]["id"].clone();
    for evidence in ["１２３４５６", "123456", "name@campus.example"] {
        claimant
            .expect(
                "POST",
                path,
                json!({"action":"claim","id":id,"evidence":evidence}),
                400,
            )
            .await;
    }
    let proof = json!({"action":"claim","id":id,"evidence":"蓝色胶带"});
    owner.expect("POST", path, proof.clone(), 400).await;
    claimant.expect("POST", path, proof, 200).await;
    assert_eq!(other.get(path).await["posts"][0]["claims"], json!([]));
    let claim = owner.get(path).await["posts"][0]["claims"][0].clone();
    assert_eq!(claim["evidence"], "蓝色胶带");
    let confirm = json!({"action":"confirm","id":claim["id"]});
    claimant.expect("POST", path, confirm.clone(), 404).await;
    owner.expect("POST", path, confirm.clone(), 200).await;
    owner.expect("POST", path, confirm, 404).await;
    assert_eq!(other.get(path).await["posts"], json!([]));
    assert_eq!(claimant.get(path).await["posts"][0]["status"], "resolved");
}
