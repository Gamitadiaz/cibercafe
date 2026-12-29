use axum::{
    Router, Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Html,
    routing::{get, post},
};
use rusqlite::Connection;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use tower_http::cors::CorsLayer;

use argon2::{PasswordHasher, PasswordVerifier};
use rand_core::RngCore;

use crate::models::*;
use crate::billing;

type Db = Arc<Mutex<Connection>>;
type Tokens = Arc<Mutex<HashMap<String, i64>>>;

#[derive(Clone)]
struct AppState {
    db: Db,
    tokens: Tokens,
}

fn check_auth(tokens: &Tokens, headers: &HeaderMap) -> Result<i64, StatusCode> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let guard = tokens.lock().unwrap();
    guard.get(token).copied().ok_or(StatusCode::UNAUTHORIZED)
}

pub async fn start_server(port: u16, db_path: &str) {
    let conn = Connection::open(db_path).expect("web: no se pudo abrir DB");
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;").ok();
    // Add time_limit_minutes column if missing (migration)
    conn.execute_batch("ALTER TABLE sessions ADD COLUMN time_limit_minutes INTEGER;").ok();
    let db: Db = Arc::new(Mutex::new(conn));
    let tokens: Tokens = Arc::new(Mutex::new(HashMap::new()));
    let state = AppState { db, tokens };

    let app = Router::new()
        .route("/", get(index_page))
        .route("/api/auth/login", post(api_login))
        .route("/api/status", get(api_status))
        .route("/api/hosts", get(api_hosts))
        .route("/api/sessions", get(api_sessions))
        .route("/api/products", get(api_products))
        .route("/api/users", get(api_users))
        .route("/api/report", get(api_report))
        .route("/api/history", get(api_history))
        .route("/api/session/start", post(api_start_session))
        .route("/api/session/end", post(api_end_session))
        .route("/api/sale", post(api_create_sale))
        .route("/api/topup", post(api_topup))
        .route("/api/auth/change-password", post(api_change_password))
        .route("/api/rates", get(api_rates))
        .route("/api/rates/create", post(api_create_rate))
        .route("/api/rates/delete", post(api_delete_rate))
        .route("/api/products/create", post(api_create_product))
        .route("/api/products/delete", post(api_delete_product))
        .route("/api/operators", get(api_operators))
        .route("/api/operators/create", post(api_create_operator))
        .route("/api/zones", get(api_zones))
        .route("/api/zones/create", post(api_create_zone))
        .route("/api/hosts/create", post(api_create_host))
        .route("/api/hosts/delete", post(api_delete_host))
        .route("/api/client/{host_id}", get(api_client_status))
        .layer(CorsLayer::permissive())
        .with_state(state);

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

// --- Auth ---

#[derive(Deserialize)]
struct LoginReq {
    username: String,
    password: String,
}

#[derive(Serialize)]
struct LoginResp {
    ok: bool,
    token: Option<String>,
    display_name: Option<String>,
    message: String,
}

async fn api_login(State(state): State<AppState>, Json(req): Json<LoginReq>) -> Json<LoginResp> {
    let conn = state.db.lock().unwrap();
    let op = {
        let mut stmt = conn.prepare(
            "SELECT id, username, password_hash, display_name, is_admin FROM operators WHERE username = ?1"
        ).unwrap();
        stmt.query_row(rusqlite::params![req.username], |row| {
            Ok((row.get::<_,i64>(0)?, row.get::<_,String>(1)?, row.get::<_,String>(2)?, row.get::<_,String>(3)?, row.get::<_,bool>(4)?))
        }).ok()
    };
    if let Some((id, _user, hash, display, _admin)) = op {
        let parsed = argon2::password_hash::PasswordHash::new(&hash);
        let valid = parsed.map(|h| argon2::Argon2::default().verify_password(req.password.as_bytes(), &h).is_ok()).unwrap_or(false);
        if valid {
            let token = format!("{:x}{:x}", rand_core::OsRng.next_u64(), rand_core::OsRng.next_u64());
            state.tokens.lock().unwrap().insert(token.clone(), id);
            return Json(LoginResp { ok: true, token: Some(token), display_name: Some(display), message: "OK".into() });
        }
    }
    Json(LoginResp { ok: false, token: None, display_name: None, message: "Credenciales incorrectas".into() })
}

// --- Handlers (all require auth except client endpoint) ---

async fn api_status(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<StatusDto>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let active: i64 = conn.query_row("SELECT COUNT(*) FROM sessions WHERE state = 0", [], |r| r.get(0)).unwrap_or(0);
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM hosts", [], |r| r.get(0)).unwrap_or(0);
    let shift: f64 = conn.query_row("SELECT COALESCE(SUM(CAST(amount AS REAL)),0) FROM payments WHERE date(created_at)=date('now')", [], |r| r.get(0)).unwrap_or(0.0);
    Ok(Json(StatusDto {
        active_sessions: active as usize, total_hosts: total as usize,
        shift_total: billing::format_currency(Decimal::from_f64(shift).unwrap_or_default()),
    }))
}

async fn api_hosts(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<HostDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT h.id, h.name, g.name, h.state, s.user_id, s.start_time, s.bill_rate_id, s.time_limit_minutes
         FROM hosts h JOIN host_groups g ON h.group_id=g.id
         LEFT JOIN sessions s ON s.host_id=h.id AND s.state=0
         ORDER BY g.sort_order, h.number"
    ).unwrap();
    let rows: Vec<HostDto> = stmt.query_map([], |row| {
        let state_code: i32 = row.get(3)?;
        let user_id: Option<i64> = row.get(4)?;
        let start_str: Option<String> = row.get(5)?;
        let rate_id: Option<i64> = row.get(6)?;
        let (user_name, elapsed, cost) = if let (Some(uid), Some(st), Some(rid)) = (user_id, &start_str, rate_id) {
            let uname: String = conn.query_row("SELECT display_name FROM users WHERE id=?1", [uid], |r| r.get(0)).unwrap_or_default();
            let start = st.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
            let el = billing::elapsed_seconds(start);
            let rate_price: String = conn.query_row("SELECT price_per_hour FROM bill_rates WHERE id=?1", [rid], |r| r.get(0)).unwrap_or_default();
            let rate_min: i32 = conn.query_row("SELECT minimum_minutes FROM bill_rates WHERE id=?1", [rid], |r| r.get(0)).unwrap_or(10);
            let rate = BillRate { id: rid, name: String::new(), price_per_hour: Decimal::from_str(&rate_price).unwrap_or_default(), minimum_minutes: rate_min };
            (Some(uname), Some(billing::format_duration_secs(el)), Some(billing::format_currency(billing::current_cost(&rate, start))))
        } else { (None, None, None) };
        Ok(HostDto { id: row.get(0)?, name: row.get(1)?, group_name: row.get(2)?,
            state: match state_code { 0 => "Libre", 1 => "Ocupado", _ => "Apagado" }.into(), state_code, user_name, elapsed, cost })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

async fn api_sessions(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<SessionDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT s.id, h.name, u.display_name, b.name, s.start_time, b.price_per_hour, b.minimum_minutes
         FROM sessions s JOIN hosts h ON s.host_id=h.id JOIN users u ON s.user_id=u.id JOIN bill_rates b ON s.bill_rate_id=b.id WHERE s.state=0"
    ).unwrap();
    let rows = stmt.query_map([], |row| {
        let start_str: String = row.get(4)?;
        let price_str: String = row.get(5)?;
        let min_min: i32 = row.get(6)?;
        let start = start_str.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
        let rate = BillRate { id: 0, name: String::new(), price_per_hour: Decimal::from_str(&price_str).unwrap_or_default(), minimum_minutes: min_min };
        Ok(SessionDto { id: row.get(0)?, host_name: row.get(1)?, user_name: row.get(2)?, rate_name: row.get(3)?,
            elapsed: billing::format_duration_secs(billing::elapsed_seconds(start)), cost: billing::format_currency(billing::current_cost(&rate, start)) })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

async fn api_products(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<ProductDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT p.id, p.name, c.name, p.price, p.stock FROM products p JOIN product_categories c ON p.category_id=c.id WHERE p.is_active=1 ORDER BY c.sort_order, p.name").unwrap();
    let rows = stmt.query_map([], |row| {
        let p: String = row.get(3)?;
        Ok(ProductDto { id: row.get(0)?, name: row.get(1)?, category: row.get(2)?, price: billing::format_currency(Decimal::from_str(&p).unwrap_or_default()), stock: row.get(4)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

async fn api_users(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<UserDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, username, display_name, balance, is_guest FROM users ORDER BY display_name").unwrap();
    let rows = stmt.query_map([], |row| {
        let b: String = row.get(3)?;
        Ok(UserDto { id: row.get(0)?, username: row.get(1)?, display_name: row.get(2)?, balance: billing::format_currency(Decimal::from_str(&b).unwrap_or_default()), is_guest: row.get(4)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

async fn api_report(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<ReportDto>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let f = |q: &str| -> f64 { conn.query_row(q, [&today], |r| r.get(0)).unwrap_or(0.0) };
    let sess_count: i64 = conn.query_row("SELECT COUNT(*) FROM sessions WHERE date(start_time)=?1 AND state=1", [&today], |r| r.get(0)).unwrap_or(0);
    let sess_rev = f("SELECT COALESCE(SUM(CAST(total_cost AS REAL)),0) FROM sessions WHERE date(start_time)=?1 AND state=1");
    let prod = f("SELECT COALESCE(SUM(CAST(total AS REAL)),0) FROM sales WHERE date(created_at)=?1");
    let tops = f("SELECT COALESCE(SUM(CAST(amount AS REAL)),0) FROM balance_topups WHERE date(created_at)=?1");
    let disc = f("SELECT COALESCE(SUM(CAST(discount_amount AS REAL)),0) FROM sales WHERE date(created_at)=?1");
    let d = |v: f64| billing::format_currency(Decimal::from_f64(v).unwrap_or_default());
    Ok(Json(ReportDto { total_sessions: sess_count, session_revenue: d(sess_rev), product_sales: d(prod), top_ups: d(tops), discounts: d(disc), total: d(sess_rev + prod) }))
}

#[derive(Deserialize)]
struct HistoryQuery { date: Option<String> }

#[derive(Serialize)]
struct HistoryDto { id: i64, host: String, user: String, rate: String, start: String, end: String, cost: String }

async fn api_history(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<HistoryQuery>) -> Result<Json<Vec<HistoryDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let date = q.date.unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
    let mut stmt = conn.prepare(
        "SELECT s.id, h.name, u.display_name, b.name, s.start_time, COALESCE(s.end_time,''), s.total_cost
         FROM sessions s JOIN hosts h ON s.host_id=h.id JOIN users u ON s.user_id=u.id JOIN bill_rates b ON s.bill_rate_id=b.id
         WHERE date(s.start_time)=?1 AND s.state=1 ORDER BY s.start_time DESC LIMIT 100"
    ).unwrap();
    let rows = stmt.query_map([&date], |row| {
        Ok(HistoryDto { id: row.get(0)?, host: row.get(1)?, user: row.get(2)?, rate: row.get(3)?, start: row.get(4)?, end: row.get(5)?, cost: row.get(6)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct StartSessionReqExt { host_id: i64, user_id: i64, rate_id: i64, time_limit_minutes: Option<i32> }

async fn api_start_session(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<StartSessionReqExt>) -> Result<Json<ApiResult>, StatusCode> {
    let op_id = check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let now = chrono::Utc::now().to_rfc3339();
    let r = conn.execute(
        "INSERT INTO sessions (user_id,host_id,operator_id,bill_rate_id,start_time,state,time_limit_minutes) VALUES(?1,?2,?3,?4,?5,0,?6)",
        rusqlite::params![req.user_id, req.host_id, op_id, req.rate_id, now, req.time_limit_minutes],
    );
    if r.is_ok() {
        conn.execute("UPDATE hosts SET state=1 WHERE id=?1", [req.host_id]).ok();
        Ok(Json(ApiResult { ok: true, message: "Sesion iniciada".into() }))
    } else {
        Ok(Json(ApiResult { ok: false, message: "Error al iniciar".into() }))
    }
}

async fn api_end_session(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<EndSessionReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let sess = conn.query_row("SELECT id, start_time, bill_rate_id FROM sessions WHERE host_id=?1 AND state=0", [req.host_id],
        |row| Ok((row.get::<_,i64>(0)?, row.get::<_,String>(1)?, row.get::<_,i64>(2)?)));
    let Ok((sid, st, rid)) = sess else {
        return Ok(Json(ApiResult { ok: false, message: "Sin sesion activa".into() }));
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
    Ok(Json(ApiResult { ok: true, message: format!("Cobro: {}", billing::format_currency(cost)) }))
}

async fn api_create_sale(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<SaleReq>) -> Result<Json<ApiResult>, StatusCode> {
    let op_id = check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut total = Decimal::ZERO;
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute("INSERT INTO sales (operator_id,total,discount_amount,created_at) VALUES(?1,'0','0',?2)", rusqlite::params![op_id, now]).ok();
    let sale_id = conn.last_insert_rowid();
    for item in &req.items {
        let row = conn.query_row("SELECT name, price, stock FROM products WHERE id=?1", [item.product_id], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,i32>(2)?)));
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
    conn.execute("INSERT INTO payments (user_id,amount,method,operator_id) VALUES(0,?1,'Efectivo',?2)", rusqlite::params![total.to_string(), op_id]).ok();
    Ok(Json(ApiResult { ok: true, message: format!("Venta: {}", billing::format_currency(total)) }))
}

async fn api_topup(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<TopupReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let amount = Decimal::from_str(&req.amount).unwrap_or_default();
    if amount <= Decimal::ZERO { return Ok(Json(ApiResult { ok: false, message: "Monto invalido".into() })); }
    let conn = state.db.lock().unwrap();
    conn.execute("UPDATE users SET balance=CAST((CAST(balance AS REAL)+?1) AS TEXT) WHERE id=?2", rusqlite::params![req.amount, req.user_id]).ok();
    conn.execute("INSERT INTO balance_topups (user_id,amount,operator_id) VALUES(?1,?2,1)", rusqlite::params![req.user_id, req.amount]).ok();
    Ok(Json(ApiResult { ok: true, message: format!("Recarga: {}", billing::format_currency(amount)) }))
}

// --- Change password ---

#[derive(Deserialize)]
struct ChangePasswordReq { current: String, new_password: String }

async fn api_change_password(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<ChangePasswordReq>) -> Result<Json<ApiResult>, StatusCode> {
    let op_id = check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let hash: String = conn.query_row("SELECT password_hash FROM operators WHERE id=?1", [op_id], |r| r.get(0)).unwrap_or_default();
    let parsed = argon2::password_hash::PasswordHash::new(&hash);
    let valid = parsed.map(|h| argon2::Argon2::default().verify_password(req.current.as_bytes(), &h).is_ok()).unwrap_or(false);
    if !valid { return Ok(Json(ApiResult { ok: false, message: "Contrasena actual incorrecta".into() })); }
    let salt = argon2::password_hash::SaltString::generate(&mut rand_core::OsRng);
    let new_hash = argon2::Argon2::default().hash_password(req.new_password.as_bytes(), &salt).unwrap().to_string();
    conn.execute("UPDATE operators SET password_hash=?1 WHERE id=?2", rusqlite::params![new_hash, op_id]).ok();
    Ok(Json(ApiResult { ok: true, message: "Contrasena actualizada".into() }))
}

// --- Rates CRUD ---

#[derive(Serialize)]
struct RateDto { id: i64, name: String, price_per_hour: String, minimum_minutes: i32 }

async fn api_rates(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<RateDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, name, price_per_hour, minimum_minutes FROM bill_rates").unwrap();
    let rows = stmt.query_map([], |row| {
        Ok(RateDto { id: row.get(0)?, name: row.get(1)?, price_per_hour: row.get(2)?, minimum_minutes: row.get(3)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct CreateRateReq { name: String, price_per_hour: String, minimum_minutes: i32 }

async fn api_create_rate(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<CreateRateReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    conn.execute("INSERT INTO bill_rates (name,price_per_hour,minimum_minutes) VALUES(?1,?2,?3)", rusqlite::params![req.name, req.price_per_hour, req.minimum_minutes]).ok();
    Ok(Json(ApiResult { ok: true, message: "Tarifa creada".into() }))
}

#[derive(Deserialize)]
struct DeleteIdReq { id: i64 }

async fn api_delete_rate(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<DeleteIdReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    conn.execute("DELETE FROM bill_rates WHERE id=?1", [req.id]).ok();
    Ok(Json(ApiResult { ok: true, message: "Tarifa eliminada".into() }))
}

// --- Products CRUD ---

#[derive(Deserialize)]
struct CreateProductReq { name: String, category_id: i64, price: String, stock: i32 }

async fn api_create_product(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<CreateProductReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    conn.execute("INSERT INTO products (name,category_id,price,stock) VALUES(?1,?2,?3,?4)", rusqlite::params![req.name, req.category_id, req.price, req.stock]).ok();
    Ok(Json(ApiResult { ok: true, message: "Producto creado".into() }))
}

async fn api_delete_product(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<DeleteIdReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    conn.execute("UPDATE products SET is_active=0 WHERE id=?1", [req.id]).ok();
    Ok(Json(ApiResult { ok: true, message: "Producto eliminado".into() }))
}

// --- Operators ---

#[derive(Serialize)]
struct OperatorDto { id: i64, username: String, display_name: String, is_admin: bool }

async fn api_operators(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<OperatorDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, username, display_name, is_admin FROM operators ORDER BY id").unwrap();
    let rows = stmt.query_map([], |row| {
        Ok(OperatorDto { id: row.get(0)?, username: row.get(1)?, display_name: row.get(2)?, is_admin: row.get(3)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct CreateOperatorReq { username: String, password: String, display_name: String }

async fn api_create_operator(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<CreateOperatorReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let salt = argon2::password_hash::SaltString::generate(&mut rand_core::OsRng);
    let hash = argon2::Argon2::default().hash_password(req.password.as_bytes(), &salt).unwrap().to_string();
    conn.execute("INSERT INTO operators (username,password_hash,display_name,is_admin) VALUES(?1,?2,?3,0)", rusqlite::params![req.username, hash, req.display_name]).ok();
    Ok(Json(ApiResult { ok: true, message: "Operador creado".into() }))
}

// --- Client endpoint (NO auth required) ---

#[derive(Serialize)]
struct ClientStatusDto { host_name: String, host_state: String, session: Option<ClientSessionDto>, warning: Option<String> }

#[derive(Serialize)]
struct ClientSessionDto { user_name: String, start_time: String, elapsed_secs: i64, elapsed_fmt: String, cost: String, rate_name: String, time_limit_minutes: Option<i32>, remaining_secs: Option<i64> }

async fn api_client_status(State(state): State<AppState>, Path(host_id): Path<i64>) -> Json<ClientStatusDto> {
    let conn = state.db.lock().unwrap();
    let host_name: String = conn.query_row("SELECT name FROM hosts WHERE id=?1", [host_id], |r| r.get(0)).unwrap_or_else(|_| format!("PC-{host_id}"));
    let state_code: i32 = conn.query_row("SELECT state FROM hosts WHERE id=?1", [host_id], |r| r.get(0)).unwrap_or(2);
    let host_state = match state_code { 0 => "Libre", 1 => "Ocupado", _ => "Apagado" }.to_string();

    let sess_row = conn.query_row(
        "SELECT s.id, s.start_time, s.bill_rate_id, u.display_name, b.name, b.price_per_hour, b.minimum_minutes, s.time_limit_minutes
         FROM sessions s JOIN users u ON s.user_id=u.id JOIN bill_rates b ON s.bill_rate_id=b.id WHERE s.host_id=?1 AND s.state=0",
        [host_id], |row| Ok((row.get::<_,i64>(0)?, row.get::<_,String>(1)?, row.get::<_,i64>(2)?, row.get::<_,String>(3)?,
            row.get::<_,String>(4)?, row.get::<_,String>(5)?, row.get::<_,i32>(6)?, row.get::<_,Option<i32>>(7)?))
    ).ok();

    let mut warning = None;

    let session = sess_row.map(|(sid, start_str, rid, user_name, rate_name, price_str, min_min, time_limit)| {
        let start = start_str.parse::<chrono::DateTime<chrono::Utc>>().unwrap_or_default();
        let elapsed = billing::elapsed_seconds(start);
        let rate = BillRate { id: 0, name: String::new(), price_per_hour: Decimal::from_str(&price_str).unwrap_or_default(), minimum_minutes: min_min };

        let remaining = time_limit.map(|lim| (lim as i64) * 60 - elapsed);

        if let Some(rem) = remaining {
            if rem <= 0 {
                let cost = billing::current_cost(&rate, start);
                let now = chrono::Utc::now().to_rfc3339();
                conn.execute("UPDATE sessions SET end_time=?1, total_cost=?2, state=1 WHERE id=?3", rusqlite::params![now, cost.to_string(), sid]).ok();
                conn.execute("UPDATE hosts SET state=0 WHERE id=?1", [host_id]).ok();
                conn.execute("INSERT INTO payments (session_id,user_id,amount,method,operator_id) SELECT ?1,user_id,?2,'Efectivo',operator_id FROM sessions WHERE id=?1",
                    rusqlite::params![sid, cost.to_string()]).ok();
                warning = Some("Tiempo agotado - sesion finalizada automaticamente".into());
            } else if rem <= 300 {
                warning = Some(format!("Quedan {} minutos", rem / 60 + 1));
            }
        }

        ClientSessionDto { user_name, start_time: start_str, elapsed_secs: elapsed, elapsed_fmt: billing::format_duration_secs(elapsed),
            cost: billing::format_currency(billing::current_cost(&rate, start)), rate_name, time_limit_minutes: time_limit, remaining_secs: remaining }
    });

    if warning.as_ref().is_some_and(|w| w.contains("agotado")) {
        return Json(ClientStatusDto { host_name, host_state: "Libre".into(), session: None, warning });
    }

    Json(ClientStatusDto { host_name, host_state, session, warning })
}

// --- Zones / Hosts management ---

#[derive(Serialize)]
struct ZoneDto { id: i64, name: String, pc_count: i64 }

async fn api_zones(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<ZoneDto>>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT g.id, g.name, (SELECT COUNT(*) FROM hosts WHERE group_id=g.id) FROM host_groups g ORDER BY g.name").unwrap();
    let rows = stmt.query_map([], |row| {
        Ok(ZoneDto { id: row.get(0)?, name: row.get(1)?, pc_count: row.get(2)? })
    }).unwrap().filter_map(|r| r.ok()).collect();
    Ok(Json(rows))
}

#[derive(Deserialize)]
struct CreateZoneReq { name: String }

async fn api_create_zone(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<CreateZoneReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    conn.execute("INSERT INTO host_groups (name) VALUES(?1)", [&req.name]).ok();
    Ok(Json(ApiResult { ok: true, message: "Zona creada".into() }))
}

#[derive(Deserialize)]
struct CreateHostReq { name: String, zone_id: i64 }

async fn api_create_host(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<CreateHostReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    let max_num: i32 = conn.query_row("SELECT COALESCE(MAX(number),0) FROM hosts", [], |r| r.get(0)).unwrap_or(0);
    conn.execute("INSERT INTO hosts (name,number,group_id,state) VALUES(?1,?2,?3,0)", rusqlite::params![req.name, max_num+1, req.zone_id]).ok();
    Ok(Json(ApiResult { ok: true, message: "PC creada".into() }))
}

#[derive(Deserialize)]
struct DeleteHostReq { id: i64 }

async fn api_delete_host(State(state): State<AppState>, headers: HeaderMap, Json(req): Json<DeleteHostReq>) -> Result<Json<ApiResult>, StatusCode> {
    check_auth(&state.tokens, &headers)?;
    let conn = state.db.lock().unwrap();
    conn.execute("DELETE FROM hosts WHERE id=?1", [req.id]).ok();
    Ok(Json(ApiResult { ok: true, message: "PC eliminada".into() }))
}
