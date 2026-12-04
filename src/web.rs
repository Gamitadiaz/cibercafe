use axum::{
    Router, Json,
    extract::{Path, State},
    response::Html,
    routing::{get, post},
};
use rusqlite::Connection;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;

use crate::models::*;
use crate::billing;

type Db = Arc<Mutex<Connection>>;

pub async fn start_server(port: u16, db_path: &str) {
    let conn = Connection::open(db_path).expect("web: no se pudo abrir DB");
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;").ok();
    let db: Db = Arc::new(Mutex::new(conn));

    let app = Router::new()
        .route("/", get(index_page))
        .route("/api/status", get(api_status))
        .route("/api/hosts", get(api_hosts))
        .route("/api/sessions", get(api_sessions))
        .route("/api/products", get(api_products))
        .route("/api/users", get(api_users))
        .route("/api/report", get(api_report))
        .route("/api/session/start", post(api_start_session))
        .route("/api/session/end", post(api_end_session))
        .route("/api/sale", post(api_create_sale))
        .route("/api/topup", post(api_topup))
        .route("/api/client/{host_id}", get(api_client_status))
        .layer(CorsLayer::permissive())
        .with_state(db);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!("Web server en http://0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn index_page() -> Html<&'static str> {
    Html(include_str!("web_ui.html"))
}

// --- DTOs ---

#[derive(Serialize)]
struct StatusDto {
    active_sessions: usize,
    total_hosts: usize,
    shift_total: String,
}

#[derive(Serialize)]
struct HostDto {
    id: i64,
    name: String,
    group_name: String,
    state: String,
    state_code: i32,
    user_name: Option<String>,
    elapsed: Option<String>,
    cost: Option<String>,
}

#[derive(Serialize)]
struct SessionDto {
    id: i64,
    host_name: String,
    user_name: String,
    rate_name: String,
    elapsed: String,
    cost: String,
}

#[derive(Serialize)]
struct ProductDto {
    id: i64,
    name: String,
    category: String,
    price: String,
    stock: i32,
}

#[derive(Serialize)]
struct UserDto {
    id: i64,
    username: String,
    display_name: String,
    balance: String,
    is_guest: bool,
}

#[derive(Serialize)]
struct ReportDto {
    total_sessions: i64,
    session_revenue: String,
    product_sales: String,
    top_ups: String,
    discounts: String,
    total: String,
}

#[derive(Deserialize)]
struct StartSessionReq {
    host_id: i64,
    user_id: i64,
    rate_id: i64,
}

#[derive(Deserialize)]
struct EndSessionReq {
    host_id: i64,
}

#[derive(Deserialize)]
struct SaleReq {
    items: Vec<SaleItemReq>,
}

#[derive(Deserialize)]
struct SaleItemReq {
    product_id: i64,
    quantity: i32,
}

#[derive(Deserialize)]
struct TopupReq {
    user_id: i64,
    amount: String,
}

#[derive(Serialize)]
struct ApiResult {
    ok: bool,
    message: String,
}

// --- Handlers ---

async fn api_status(State(db): State<Db>) -> Json<StatusDto> {
    let conn = db.lock().unwrap();
    let active: i64 = conn.query_row("SELECT COUNT(*) FROM sessions WHERE state = 0", [], |r| r.get(0)).unwrap_or(0);
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM hosts", [], |r| r.get(0)).unwrap_or(0);
    let shift: f64 = conn.query_row(
        "SELECT COALESCE(SUM(CAST(amount AS REAL)),0) FROM payments WHERE date(created_at)=date('now')",
        [], |r| r.get(0)
    ).unwrap_or(0.0);
    Json(StatusDto {
        active_sessions: active as usize,
        total_hosts: total as usize,
        shift_total: billing::format_currency(Decimal::from_f64(shift).unwrap_or_default()),
    })
}

async fn api_hosts(State(db): State<Db>) -> Json<Vec<HostDto>> {
    let conn = db.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT h.id, h.name, g.name, h.state, s.user_id, s.start_time, s.bill_rate_id
         FROM hosts h JOIN host_groups g ON h.group_id=g.id
         LEFT JOIN sessions s ON s.host_id=h.id AND s.state=0
         ORDER BY g.sort_order, h.number"
    ).unwrap();
    let rows: Vec<HostDto> = stmt.query_map([], |row| {
        let state_code: i32 = row.get(3)?;
        let user_id: Option<i64> = row.get(4)?;
        let start_str: Option<String> = row.get(5)?;
        let rate_id: Option<i64> = row.get(6)?;

        let (user_name, elapsed, cost) = if let (Some(_uid), Some(st), Some(rid)) = (user_id, &start_str, rate_id) {
            let uname: String = conn.query_row("SELECT display_name FROM users WHERE id=?1", [_uid], |r| r.get(0)).unwrap_or_default();
            let start = st.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
            let el = billing::elapsed_seconds(start);

            let rate_price: String = conn.query_row("SELECT price_per_hour FROM bill_rates WHERE id=?1", [rid], |r| r.get(0)).unwrap_or_default();
            let rate_min: i32 = conn.query_row("SELECT minimum_minutes FROM bill_rates WHERE id=?1", [rid], |r| r.get(0)).unwrap_or(10);
            let rate = BillRate { id: rid, name: String::new(), price_per_hour: Decimal::from_str(&rate_price).unwrap_or_default(), minimum_minutes: rate_min };
            let c = billing::current_cost(&rate, start);

            (Some(uname), Some(billing::format_duration_secs(el)), Some(billing::format_currency(c)))
        } else {
            (None, None, None)
        };

        Ok(HostDto {
            id: row.get(0)?,
            name: row.get(1)?,
            group_name: row.get(2)?,
            state: match state_code { 0 => "Libre", 1 => "Ocupado", _ => "Apagado" }.into(),
            state_code,
            user_name, elapsed, cost,
        })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Json(rows)
}

async fn api_sessions(State(db): State<Db>) -> Json<Vec<SessionDto>> {
    let conn = db.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT s.id, h.name, u.display_name, b.name, s.start_time, b.price_per_hour, b.minimum_minutes
         FROM sessions s
         JOIN hosts h ON s.host_id=h.id
         JOIN users u ON s.user_id=u.id
         JOIN bill_rates b ON s.bill_rate_id=b.id
         WHERE s.state=0"
    ).unwrap();
    let rows = stmt.query_map([], |row| {
        let start_str: String = row.get(4)?;
        let price_str: String = row.get(5)?;
        let min_min: i32 = row.get(6)?;
        let start = start_str.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
        let rate = BillRate { id: 0, name: String::new(), price_per_hour: Decimal::from_str(&price_str).unwrap_or_default(), minimum_minutes: min_min };
        Ok(SessionDto {
            id: row.get(0)?,
            host_name: row.get(1)?,
            user_name: row.get(2)?,
            rate_name: row.get(3)?,
            elapsed: billing::format_duration_secs(billing::elapsed_seconds(start)),
            cost: billing::format_currency(billing::current_cost(&rate, start)),
        })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Json(rows)
}

async fn api_products(State(db): State<Db>) -> Json<Vec<ProductDto>> {
    let conn = db.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, c.name, p.price, p.stock FROM products p JOIN product_categories c ON p.category_id=c.id WHERE p.is_active=1 ORDER BY c.sort_order, p.name"
    ).unwrap();
    let rows = stmt.query_map([], |row| {
        let p: String = row.get(3)?;
        Ok(ProductDto { id: row.get(0)?, name: row.get(1)?, category: row.get(2)?, price: billing::format_currency(Decimal::from_str(&p).unwrap_or_default()), stock: row.get(4)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Json(rows)
}

async fn api_users(State(db): State<Db>) -> Json<Vec<UserDto>> {
    let conn = db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, username, display_name, balance, is_guest FROM users ORDER BY display_name").unwrap();
    let rows = stmt.query_map([], |row| {
        let b: String = row.get(3)?;
        Ok(UserDto { id: row.get(0)?, username: row.get(1)?, display_name: row.get(2)?, balance: billing::format_currency(Decimal::from_str(&b).unwrap_or_default()), is_guest: row.get(4)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Json(rows)
}

async fn api_report(State(db): State<Db>) -> Json<ReportDto> {
    let conn = db.lock().unwrap();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let f = |q: &str| -> f64 { conn.query_row(q, [&today], |r| r.get(0)).unwrap_or(0.0) };
    let sess_count: i64 = conn.query_row("SELECT COUNT(*) FROM sessions WHERE date(start_time)=?1 AND state=1", [&today], |r| r.get(0)).unwrap_or(0);
    let sess_rev = f("SELECT COALESCE(SUM(CAST(total_cost AS REAL)),0) FROM sessions WHERE date(start_time)=?1 AND state=1");
    let prod = f("SELECT COALESCE(SUM(CAST(total AS REAL)),0) FROM sales WHERE date(created_at)=?1");
    let tops = f("SELECT COALESCE(SUM(CAST(amount AS REAL)),0) FROM balance_topups WHERE date(created_at)=?1");
    let disc = f("SELECT COALESCE(SUM(CAST(discount_amount AS REAL)),0) FROM sales WHERE date(created_at)=?1");
    let d = |v: f64| billing::format_currency(Decimal::from_f64(v).unwrap_or_default());
    Json(ReportDto {
        total_sessions: sess_count,
        session_revenue: d(sess_rev),
        product_sales: d(prod),
        top_ups: d(tops),
        discounts: d(disc),
        total: d(sess_rev + prod),
    })
}

async fn api_start_session(State(db): State<Db>, Json(req): Json<StartSessionReq>) -> Json<ApiResult> {
    let conn = db.lock().unwrap();
    let now = chrono::Utc::now().to_rfc3339();
    let r = conn.execute(
        "INSERT INTO sessions (user_id,host_id,operator_id,bill_rate_id,start_time,state) VALUES(?1,?2,1,?3,?4,0)",
        rusqlite::params![req.user_id, req.host_id, req.rate_id, now],
    );
    if r.is_ok() {
        conn.execute("UPDATE hosts SET state=1 WHERE id=?1", [req.host_id]).ok();
        Json(ApiResult { ok: true, message: "Sesión iniciada".into() })
    } else {
        Json(ApiResult { ok: false, message: "Error al iniciar".into() })
    }
}

async fn api_end_session(State(db): State<Db>, Json(req): Json<EndSessionReq>) -> Json<ApiResult> {
    let conn = db.lock().unwrap();
    let sess = conn.query_row(
        "SELECT id, start_time, bill_rate_id FROM sessions WHERE host_id=?1 AND state=0",
        [req.host_id], |row| Ok((row.get::<_,i64>(0)?, row.get::<_,String>(1)?, row.get::<_,i64>(2)?))
    );
    let Ok((sid, st, rid)) = sess else {
        return Json(ApiResult { ok: false, message: "Sin sesión activa".into() });
    };
    let start = st.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
    let price_str: String = conn.query_row("SELECT price_per_hour FROM bill_rates WHERE id=?1", [rid], |r| r.get(0)).unwrap_or_default();
    let min_min: i32 = conn.query_row("SELECT minimum_minutes FROM bill_rates WHERE id=?1", [rid], |r| r.get(0)).unwrap_or(10);
    let rate = BillRate { id: rid, name: String::new(), price_per_hour: Decimal::from_str(&price_str).unwrap_or_default(), minimum_minutes: min_min };
    let cost = billing::current_cost(&rate, start);
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute("UPDATE sessions SET end_time=?1, total_cost=?2, state=1 WHERE id=?3", rusqlite::params![now, cost.to_string(), sid]).ok();
    conn.execute("UPDATE hosts SET state=0 WHERE id=?1", [req.host_id]).ok();
    conn.execute("INSERT INTO payments (session_id,user_id,amount,method,operator_id) SELECT ?1,user_id,?2,'Efectivo',operator_id FROM sessions WHERE id=?1",
        rusqlite::params![sid, cost.to_string()]).ok();
    Json(ApiResult { ok: true, message: format!("Cobro: {}", billing::format_currency(cost)) })
}

async fn api_create_sale(State(db): State<Db>, Json(req): Json<SaleReq>) -> Json<ApiResult> {
    let conn = db.lock().unwrap();
    let mut total = Decimal::ZERO;
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute("INSERT INTO sales (operator_id,total,discount_amount,created_at) VALUES(1,'0','0',?1)", [&now]).ok();
    let sale_id = conn.last_insert_rowid();
    for item in &req.items {
        let row = conn.query_row("SELECT name, price, stock FROM products WHERE id=?1", [item.product_id], |r| {
            Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,i32>(2)?))
        });
        if let Ok((name, price_str, _stock)) = row {
            let price = Decimal::from_str(&price_str).unwrap_or_default();
            let sub = price * Decimal::from(item.quantity);
            total += sub;
            conn.execute("INSERT INTO sale_items (sale_id,product_id,product_name,quantity,unit_price,subtotal) VALUES(?1,?2,?3,?4,?5,?6)",
                rusqlite::params![sale_id, item.product_id, name, item.quantity, price_str, sub.to_string()]).ok();
            conn.execute("UPDATE products SET stock=MAX(0,stock-?1) WHERE id=?2", rusqlite::params![item.quantity, item.product_id]).ok();
        }
    }
    conn.execute("UPDATE sales SET total=?1 WHERE id=?2", rusqlite::params![total.to_string(), sale_id]).ok();
    conn.execute("INSERT INTO payments (user_id,amount,method,operator_id) VALUES(0,?1,'Efectivo',1)", [total.to_string()]).ok();
    Json(ApiResult { ok: true, message: format!("Venta: {}", billing::format_currency(total)) })
}

async fn api_topup(State(db): State<Db>, Json(req): Json<TopupReq>) -> Json<ApiResult> {
    let amount = Decimal::from_str(&req.amount).unwrap_or_default();
    if amount <= Decimal::ZERO {
        return Json(ApiResult { ok: false, message: "Monto inválido".into() });
    }
    let conn = db.lock().unwrap();
    conn.execute("UPDATE users SET balance=CAST((CAST(balance AS REAL)+?1) AS TEXT) WHERE id=?2",
        rusqlite::params![req.amount, req.user_id]).ok();
    conn.execute("INSERT INTO balance_topups (user_id,amount,operator_id) VALUES(?1,?2,1)",
        rusqlite::params![req.user_id, req.amount]).ok();
    Json(ApiResult { ok: true, message: format!("Recarga: {}", billing::format_currency(amount)) })
}

// --- Client endpoint ---

#[derive(Serialize)]
struct ClientStatusDto {
    host_name: String,
    host_state: String,
    session: Option<ClientSessionDto>,
}

#[derive(Serialize)]
struct ClientSessionDto {
    user_name: String,
    start_time: String,
    elapsed_secs: i64,
    elapsed_fmt: String,
    cost: String,
    rate_name: String,
}

async fn api_client_status(State(db): State<Db>, Path(host_id): Path<i64>) -> Json<ClientStatusDto> {
    let conn = db.lock().unwrap();

    let host_name: String = conn
        .query_row("SELECT name FROM hosts WHERE id=?1", [host_id], |r| r.get(0))
        .unwrap_or_else(|_| format!("PC-{host_id}"));

    let state_code: i32 = conn
        .query_row("SELECT state FROM hosts WHERE id=?1", [host_id], |r| r.get(0))
        .unwrap_or(2);

    let host_state = match state_code {
        0 => "Libre",
        1 => "Ocupado",
        _ => "Apagado",
    }
    .to_string();

    let session = conn
        .query_row(
            "SELECT s.start_time, s.bill_rate_id, u.display_name, b.name, b.price_per_hour, b.minimum_minutes
             FROM sessions s
             JOIN users u ON s.user_id=u.id
             JOIN bill_rates b ON s.bill_rate_id=b.id
             WHERE s.host_id=?1 AND s.state=0",
            [host_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i32>(5)?,
                ))
            },
        )
        .ok()
        .map(|(start_str, _rid, user_name, rate_name, price_str, min_min)| {
            let start = start_str.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
            let elapsed = billing::elapsed_seconds(start);
            let rate = BillRate {
                id: 0,
                name: String::new(),
                price_per_hour: Decimal::from_str(&price_str).unwrap_or_default(),
                minimum_minutes: min_min,
            };
            let cost = billing::current_cost(&rate, start);
            ClientSessionDto {
                user_name,
                start_time: start_str,
                elapsed_secs: elapsed,
                elapsed_fmt: billing::format_duration_secs(elapsed),
                cost: billing::format_currency(cost),
                rate_name,
            }
        });

    Json(ClientStatusDto {
        host_name,
        host_state,
        session,
    })
}
