use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rand_core::OsRng;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use rusqlite::{Connection, params};
use std::str::FromStr;

use crate::models::*;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &str) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let db = Self { conn };
        db.create_tables()?;
        db.seed_defaults()?;
        Ok(db)
    }

    fn create_tables(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS operators (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                display_name TEXT NOT NULL,
                is_admin INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS host_groups (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS hosts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                number INTEGER NOT NULL,
                group_id INTEGER NOT NULL REFERENCES host_groups(id),
                state INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT NOT NULL UNIQUE,
                display_name TEXT NOT NULL,
                is_guest INTEGER NOT NULL DEFAULT 0,
                balance TEXT NOT NULL DEFAULT '0',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS bill_rates (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                price_per_hour TEXT NOT NULL,
                minimum_minutes INTEGER NOT NULL DEFAULT 10
            );

            CREATE TABLE IF NOT EXISTS sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER NOT NULL REFERENCES users(id),
                host_id INTEGER NOT NULL REFERENCES hosts(id),
                operator_id INTEGER NOT NULL REFERENCES operators(id),
                bill_rate_id INTEGER NOT NULL REFERENCES bill_rates(id),
                start_time TEXT NOT NULL,
                end_time TEXT,
                total_cost TEXT NOT NULL DEFAULT '0',
                state INTEGER NOT NULL DEFAULT 0,
                time_limit_minutes INTEGER
            );

            CREATE TABLE IF NOT EXISTS payments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id INTEGER REFERENCES sessions(id),
                user_id INTEGER NOT NULL REFERENCES users(id),
                amount TEXT NOT NULL,
                method TEXT NOT NULL DEFAULT 'Efectivo',
                operator_id INTEGER NOT NULL REFERENCES operators(id),
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS product_categories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS products (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                category_id INTEGER NOT NULL REFERENCES product_categories(id),
                price TEXT NOT NULL,
                stock INTEGER NOT NULL DEFAULT 0,
                is_active INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS sales (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER REFERENCES users(id),
                session_id INTEGER REFERENCES sessions(id),
                operator_id INTEGER NOT NULL REFERENCES operators(id),
                total TEXT NOT NULL DEFAULT '0',
                discount_amount TEXT NOT NULL DEFAULT '0',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS sale_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sale_id INTEGER NOT NULL REFERENCES sales(id),
                product_id INTEGER NOT NULL REFERENCES products(id),
                product_name TEXT NOT NULL,
                quantity INTEGER NOT NULL DEFAULT 1,
                unit_price TEXT NOT NULL,
                subtotal TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS discounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                discount_type INTEGER NOT NULL DEFAULT 0,
                value TEXT NOT NULL,
                min_hours INTEGER,
                is_active INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS balance_topups (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER NOT NULL REFERENCES users(id),
                amount TEXT NOT NULL,
                operator_id INTEGER NOT NULL REFERENCES operators(id),
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );"
        )?;
        Ok(())
    }

    fn seed_defaults(&self) -> Result<(), rusqlite::Error> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM operators", [], |r| r.get(0)
        )?;
        if count > 0 { return Ok(()); }

        let hash = hash_password("admin");
        self.conn.execute(
            "INSERT INTO operators (username, password_hash, display_name, is_admin) VALUES (?1, ?2, ?3, 1)",
            params!["admin", hash, "Administrador"],
        )?;

        self.conn.execute(
            "INSERT INTO bill_rates (name, price_per_hour, minimum_minutes) VALUES (?1, ?2, ?3)",
            params!["Estándar", "15", 10],
        )?;

        self.conn.execute(
            "INSERT INTO host_groups (name, sort_order) VALUES (?1, ?2)",
            params!["Zona A", 0],
        )?;
        self.conn.execute(
            "INSERT INTO host_groups (name, sort_order) VALUES (?1, ?2)",
            params!["Zona B", 1],
        )?;

        for i in 1..=6 {
            self.conn.execute(
                "INSERT INTO hosts (name, number, group_id, state) VALUES (?1, ?2, ?3, 0)",
                params![format!("PC-{i}"), i, 1],
            )?;
        }
        for i in 7..=12 {
            self.conn.execute(
                "INSERT INTO hosts (name, number, group_id, state) VALUES (?1, ?2, ?3, 0)",
                params![format!("PC-{i}"), i, 2],
            )?;
        }

        self.conn.execute(
            "INSERT INTO users (username, display_name, is_guest) VALUES ('invitado', 'Invitado', 1)",
            [],
        )?;

        // Product categories
        self.conn.execute(
            "INSERT INTO product_categories (name, sort_order) VALUES ('Bebidas', 0)", [],
        )?;
        self.conn.execute(
            "INSERT INTO product_categories (name, sort_order) VALUES ('Snacks', 1)", [],
        )?;
        self.conn.execute(
            "INSERT INTO product_categories (name, sort_order) VALUES ('Impresiones', 2)", [],
        )?;

        // Products
        for (name, cat, price, stock) in [
            ("Agua 600ml", 1, "10", 20),
            ("Refresco lata", 1, "18", 24),
            ("Jugo del Valle", 1, "15", 12),
            ("Café", 1, "12", 50),
            ("Papas Sabritas", 2, "16", 15),
            ("Galletas Marías", 2, "10", 10),
            ("Chicles", 2, "5", 30),
            ("Impresión B/N", 3, "2", 500),
            ("Impresión Color", 3, "5", 500),
            ("Copia USB", 3, "10", 100),
        ] {
            self.conn.execute(
                "INSERT INTO products (name, category_id, price, stock) VALUES (?1, ?2, ?3, ?4)",
                params![name, cat, price, stock],
            )?;
        }

        // Default discount
        self.conn.execute(
            "INSERT INTO discounts (name, discount_type, value, min_hours, is_active) VALUES ('Paquete 2hrs', 2, '25', 2, 1)",
            [],
        )?;

        Ok(())
    }

    // --- Auth ---

    pub fn authenticate(&self, username: &str, password: &str) -> Option<Operator> {
        let mut stmt = self.conn.prepare(
            "SELECT id, username, password_hash, display_name, is_admin FROM operators WHERE username = ?1"
        ).ok()?;
        let op = stmt.query_row(params![username], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, bool>(4)?,
            ))
        }).ok()?;
        if verify_password(password, &op.2) {
            Some(Operator { id: op.0, username: op.1, display_name: op.3, is_admin: op.4 })
        } else {
            None
        }
    }

    // --- Hosts ---

    pub fn get_host_groups(&self) -> Vec<HostGroup> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, sort_order FROM host_groups ORDER BY sort_order"
        ).unwrap();
        stmt.query_map([], |row| {
            Ok(HostGroup {
                id: row.get(0)?,
                name: row.get(1)?,
                sort_order: row.get(2)?,
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn get_hosts(&self) -> Vec<Host> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, number, group_id, state FROM hosts ORDER BY group_id, number"
        ).unwrap();
        stmt.query_map([], |row| {
            Ok(Host {
                id: row.get(0)?,
                name: row.get(1)?,
                number: row.get(2)?,
                group_id: row.get(3)?,
                state: HostState::from_i32(row.get(4)?),
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn set_host_state(&self, host_id: i64, state: HostState) {
        self.conn.execute(
            "UPDATE hosts SET state = ?1 WHERE id = ?2",
            params![state.to_i32(), host_id],
        ).ok();
    }

    // --- Users ---

    pub fn get_users(&self) -> Vec<User> {
        let mut stmt = self.conn.prepare(
            "SELECT id, username, display_name, is_guest, balance, created_at FROM users ORDER BY display_name"
        ).unwrap();
        stmt.query_map([], |row| {
            let bal_str: String = row.get(4)?;
            let ts: String = row.get(5)?;
            Ok(User {
                id: row.get(0)?,
                username: row.get(1)?,
                display_name: row.get(2)?,
                is_guest: row.get(3)?,
                balance: Decimal::from_str(&bal_str).unwrap_or_default(),
                created_at: ts.parse::<DateTime<Utc>>().unwrap_or_default(),
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn create_user(&self, username: &str, display_name: &str, is_guest: bool) -> Option<i64> {
        self.conn.execute(
            "INSERT INTO users (username, display_name, is_guest) VALUES (?1, ?2, ?3)",
            params![username, display_name, is_guest as i32],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    // --- Bill Rates ---

    pub fn get_bill_rates(&self) -> Vec<BillRate> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, price_per_hour, minimum_minutes FROM bill_rates"
        ).unwrap();
        stmt.query_map([], |row| {
            let price_str: String = row.get(2)?;
            Ok(BillRate {
                id: row.get(0)?,
                name: row.get(1)?,
                price_per_hour: Decimal::from_str(&price_str).unwrap_or_default(),
                minimum_minutes: row.get(3)?,
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    // --- Sessions ---

    pub fn start_session(&self, user_id: i64, host_id: i64, operator_id: i64, bill_rate_id: i64) -> Option<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO sessions (user_id, host_id, operator_id, bill_rate_id, start_time, state) VALUES (?1, ?2, ?3, ?4, ?5, 0)",
            params![user_id, host_id, operator_id, bill_rate_id, now],
        ).ok()?;
        self.set_host_state(host_id, HostState::Occupied);
        Some(self.conn.last_insert_rowid())
    }

    pub fn end_session(&self, session_id: i64, total_cost: Decimal) {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE sessions SET end_time = ?1, total_cost = ?2, state = 1 WHERE id = ?3",
            params![now, total_cost.to_string(), session_id],
        ).ok();
        if let Ok(host_id) = self.conn.query_row(
            "SELECT host_id FROM sessions WHERE id = ?1", params![session_id], |r| r.get::<_, i64>(0)
        ) {
            self.set_host_state(host_id, HostState::Free);
        }
    }

    pub fn get_active_sessions(&self) -> Vec<Session> {
        let mut stmt = self.conn.prepare(
            "SELECT id, user_id, host_id, operator_id, bill_rate_id, start_time, end_time, total_cost, state, time_limit_minutes
             FROM sessions WHERE state = 0"
        ).unwrap();
        stmt.query_map([], |row| {
            let start_str: String = row.get(5)?;
            let end_str: Option<String> = row.get(6)?;
            let cost_str: String = row.get(7)?;
            Ok(Session {
                id: row.get(0)?,
                user_id: row.get(1)?,
                host_id: row.get(2)?,
                operator_id: row.get(3)?,
                bill_rate_id: row.get(4)?,
                start_time: start_str.parse().unwrap_or_default(),
                end_time: end_str.and_then(|s| s.parse().ok()),
                total_cost: Decimal::from_str(&cost_str).unwrap_or_default(),
                state: SessionState::from_i32(row.get(8)?),
                time_limit_minutes: row.get(9)?,
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    // --- Payments ---

    pub fn record_payment(&self, session_id: Option<i64>, user_id: i64, amount: Decimal, method: &str, operator_id: i64) {
        self.conn.execute(
            "INSERT INTO payments (session_id, user_id, amount, method, operator_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![session_id, user_id, amount.to_string(), method, operator_id],
        ).ok();
    }

    // --- Products ---

    pub fn get_product_categories(&self) -> Vec<ProductCategory> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, sort_order FROM product_categories ORDER BY sort_order"
        ).unwrap();
        stmt.query_map([], |row| {
            Ok(ProductCategory { id: row.get(0)?, name: row.get(1)?, sort_order: row.get(2)? })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn get_products(&self) -> Vec<Product> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, category_id, price, stock, is_active FROM products WHERE is_active = 1 ORDER BY category_id, name"
        ).unwrap();
        stmt.query_map([], |row| {
            let p: String = row.get(3)?;
            Ok(Product {
                id: row.get(0)?,
                name: row.get(1)?,
                category_id: row.get(2)?,
                price: Decimal::from_str(&p).unwrap_or_default(),
                stock: row.get(4)?,
                is_active: row.get(5)?,
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn create_product(&self, name: &str, category_id: i64, price: Decimal, stock: i32) -> Option<i64> {
        self.conn.execute(
            "INSERT INTO products (name, category_id, price, stock) VALUES (?1, ?2, ?3, ?4)",
            params![name, category_id, price.to_string(), stock],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    pub fn update_stock(&self, product_id: i64, delta: i32) {
        self.conn.execute(
            "UPDATE products SET stock = MAX(0, stock + ?1) WHERE id = ?2",
            params![delta, product_id],
        ).ok();
    }

    // --- Sales ---

    pub fn create_sale(&self, user_id: Option<i64>, session_id: Option<i64>, operator_id: i64, items: &[CartItem], discount_amount: Decimal) -> Option<i64> {
        let total: Decimal = items.iter().map(|i| i.subtotal()).sum::<Decimal>() - discount_amount;
        let total = total.max(Decimal::ZERO);
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO sales (user_id, session_id, operator_id, total, discount_amount, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![user_id, session_id, operator_id, total.to_string(), discount_amount.to_string(), now],
        ).ok()?;
        let sale_id = self.conn.last_insert_rowid();

        for item in items {
            self.conn.execute(
                "INSERT INTO sale_items (sale_id, product_id, product_name, quantity, unit_price, subtotal) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![sale_id, item.product.id, item.product.name, item.quantity, item.product.price.to_string(), item.subtotal().to_string()],
            ).ok();
            self.update_stock(item.product.id, -item.quantity);
        }

        Some(sale_id)
    }

    // --- Discounts ---

    pub fn get_discounts(&self) -> Vec<Discount> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, discount_type, value, min_hours, is_active FROM discounts WHERE is_active = 1"
        ).unwrap();
        stmt.query_map([], |row| {
            let v: String = row.get(3)?;
            Ok(Discount {
                id: row.get(0)?,
                name: row.get(1)?,
                discount_type: DiscountType::from_i32(row.get(2)?),
                value: Decimal::from_str(&v).unwrap_or_default(),
                min_hours: row.get(4)?,
                is_active: row.get(5)?,
            })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn create_discount(&self, name: &str, dtype: DiscountType, value: Decimal, min_hours: Option<i32>) -> Option<i64> {
        self.conn.execute(
            "INSERT INTO discounts (name, discount_type, value, min_hours) VALUES (?1, ?2, ?3, ?4)",
            params![name, dtype.to_i32(), value.to_string(), min_hours],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    // --- Balance ---

    pub fn topup_balance(&self, user_id: i64, amount: Decimal, operator_id: i64) {
        self.conn.execute(
            "UPDATE users SET balance = CAST((CAST(balance AS REAL) + ?1) AS TEXT) WHERE id = ?2",
            params![amount.to_string(), user_id],
        ).ok();
        self.conn.execute(
            "INSERT INTO balance_topups (user_id, amount, operator_id) VALUES (?1, ?2, ?3)",
            params![user_id, amount.to_string(), operator_id],
        ).ok();
    }

    pub fn deduct_balance(&self, user_id: i64, amount: Decimal) -> bool {
        let result = self.conn.execute(
            "UPDATE users SET balance = CAST((CAST(balance AS REAL) - ?1) AS TEXT) WHERE id = ?2 AND CAST(balance AS REAL) >= ?1",
            params![amount.to_string(), user_id],
        );
        matches!(result, Ok(n) if n > 0)
    }

    // --- Reports ---

    pub fn get_daily_report(&self, date: &str) -> DailyReport {
        let sess_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sessions WHERE date(start_time) = ?1 AND state = 1",
            params![date], |r| r.get(0),
        ).unwrap_or(0);

        let sess_rev: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(CAST(total_cost AS REAL)), 0) FROM sessions WHERE date(start_time) = ?1 AND state = 1",
            params![date], |r| r.get(0),
        ).unwrap_or(0.0);

        let prod_sales: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(CAST(total AS REAL)), 0) FROM sales WHERE date(created_at) = ?1",
            params![date], |r| r.get(0),
        ).unwrap_or(0.0);

        let topups: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(CAST(amount AS REAL)), 0) FROM balance_topups WHERE date(created_at) = ?1",
            params![date], |r| r.get(0),
        ).unwrap_or(0.0);

        let discounts: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(CAST(discount_amount AS REAL)), 0) FROM sales WHERE date(created_at) = ?1",
            params![date], |r| r.get(0),
        ).unwrap_or(0.0);

        DailyReport {
            total_sessions: sess_count,
            total_session_revenue: Decimal::from_f64(sess_rev).unwrap_or_default(),
            total_product_sales: Decimal::from_f64(prod_sales).unwrap_or_default(),
            total_top_ups: Decimal::from_f64(topups).unwrap_or_default(),
            total_revenue: Decimal::from_f64(sess_rev + prod_sales).unwrap_or_default(),
            total_discounts: Decimal::from_f64(discounts).unwrap_or_default(),
        }
    }

    pub fn get_shift_total(&self, operator_id: i64) -> Decimal {
        let result: String = self.conn.query_row(
            "SELECT COALESCE(SUM(CAST(amount AS REAL)), 0) FROM payments WHERE operator_id = ?1 AND date(created_at) = date('now')",
            params![operator_id],
            |r| r.get(0),
        ).unwrap_or_default();
        Decimal::from_f64(result.parse::<f64>().unwrap_or(0.0)).unwrap_or_default()
    }

    // --- Password ---

    pub fn change_password(&self, operator_id: i64, new_password: &str) -> bool {
        let hash = hash_password(new_password);
        self.conn.execute(
            "UPDATE operators SET password_hash = ?1 WHERE id = ?2",
            params![hash, operator_id],
        ).map(|n| n > 0).unwrap_or(false)
    }

    // --- Operators CRUD ---

    pub fn get_operators(&self) -> Vec<Operator> {
        let mut stmt = self.conn.prepare(
            "SELECT id, username, display_name, is_admin FROM operators ORDER BY id"
        ).unwrap();
        stmt.query_map([], |row| {
            Ok(Operator { id: row.get(0)?, username: row.get(1)?, display_name: row.get(2)?, is_admin: row.get(3)? })
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    pub fn create_operator(&self, username: &str, password: &str, display_name: &str, is_admin: bool) -> Option<i64> {
        let hash = hash_password(password);
        self.conn.execute(
            "INSERT INTO operators (username, password_hash, display_name, is_admin) VALUES (?1, ?2, ?3, ?4)",
            params![username, hash, display_name, is_admin as i32],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    pub fn delete_operator(&self, operator_id: i64) -> bool {
        self.conn.execute("DELETE FROM operators WHERE id = ?1 AND is_admin = 0", [operator_id])
            .map(|n| n > 0).unwrap_or(false)
    }

    // --- Bill Rates CRUD ---

    pub fn create_bill_rate(&self, name: &str, price_per_hour: Decimal, minimum_minutes: i32) -> Option<i64> {
        self.conn.execute(
            "INSERT INTO bill_rates (name, price_per_hour, minimum_minutes) VALUES (?1, ?2, ?3)",
            params![name, price_per_hour.to_string(), minimum_minutes],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    pub fn update_bill_rate(&self, id: i64, name: &str, price_per_hour: Decimal, minimum_minutes: i32) -> bool {
        self.conn.execute(
            "UPDATE bill_rates SET name = ?1, price_per_hour = ?2, minimum_minutes = ?3 WHERE id = ?4",
            params![name, price_per_hour.to_string(), minimum_minutes, id],
        ).map(|n| n > 0).unwrap_or(false)
    }

    pub fn delete_bill_rate(&self, id: i64) -> bool {
        self.conn.execute("DELETE FROM bill_rates WHERE id = ?1", [id])
            .map(|n| n > 0).unwrap_or(false)
    }

    // --- Products CRUD ---

    pub fn update_product(&self, id: i64, name: &str, price: Decimal, stock: i32) -> bool {
        self.conn.execute(
            "UPDATE products SET name = ?1, price = ?2, stock = ?3 WHERE id = ?4",
            params![name, price.to_string(), stock, id],
        ).map(|n| n > 0).unwrap_or(false)
    }

    pub fn delete_product(&self, id: i64) -> bool {
        self.conn.execute("UPDATE products SET is_active = 0 WHERE id = ?1", [id])
            .map(|n| n > 0).unwrap_or(false)
    }

    // --- Host Groups / Hosts CRUD ---

    pub fn create_host_group(&self, name: &str) -> Option<i64> {
        let max_order: i32 = self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) FROM host_groups", [], |r| r.get(0)
        ).unwrap_or(0);
        self.conn.execute(
            "INSERT INTO host_groups (name, sort_order) VALUES (?1, ?2)",
            params![name, max_order + 1],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    pub fn create_host(&self, name: &str, group_id: i64) -> Option<i64> {
        let max_num: i32 = self.conn.query_row(
            "SELECT COALESCE(MAX(number), 0) FROM hosts", [], |r| r.get(0)
        ).unwrap_or(0);
        self.conn.execute(
            "INSERT INTO hosts (name, number, group_id, state) VALUES (?1, ?2, ?3, 0)",
            params![name, max_num + 1, group_id],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    pub fn delete_host(&self, id: i64) -> bool {
        self.conn.execute("DELETE FROM hosts WHERE id=?1", [id]).map(|n| n > 0).unwrap_or(false)
    }

    // --- Sessions with time limit ---

    pub fn start_session_with_limit(&self, user_id: i64, host_id: i64, operator_id: i64, bill_rate_id: i64, time_limit: Option<i32>) -> Option<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO sessions (user_id, host_id, operator_id, bill_rate_id, start_time, state, time_limit_minutes) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            params![user_id, host_id, operator_id, bill_rate_id, now, time_limit],
        ).ok()?;
        self.set_host_state(host_id, HostState::Occupied);
        Some(self.conn.last_insert_rowid())
    }

    // --- Session History ---

    pub fn get_session_history(&self, date: &str, limit: i64) -> Vec<(i64, String, String, String, String, String, String)> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, h.name, u.display_name, b.name, s.start_time, COALESCE(s.end_time,''), s.total_cost
             FROM sessions s
             JOIN hosts h ON s.host_id=h.id
             JOIN users u ON s.user_id=u.id
             JOIN bill_rates b ON s.bill_rate_id=b.id
             WHERE date(s.start_time) = ?1 AND s.state = 1
             ORDER BY s.start_time DESC
             LIMIT ?2"
        ).unwrap();
        stmt.query_map(params![date, limit], |row| {
            Ok((
                row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?,
                row.get(4)?, row.get(5)?, row.get(6)?,
            ))
        }).unwrap().filter_map(|r| r.ok()).collect()
    }

    // --- Product Categories CRUD ---

    pub fn create_product_category(&self, name: &str) -> Option<i64> {
        let max_order: i32 = self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order), -1) FROM product_categories", [], |r| r.get(0)
        ).unwrap_or(0);
        self.conn.execute(
            "INSERT INTO product_categories (name, sort_order) VALUES (?1, ?2)",
            params![name, max_order + 1],
        ).ok()?;
        Some(self.conn.last_insert_rowid())
    }

    // --- Web Auth ---

    pub fn authenticate_web(&self, username: &str, password: &str) -> Option<Operator> {
        self.authenticate(username, password)
    }
}

fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2.hash_password(password.as_bytes(), &salt)
        .expect("hash failed")
        .to_string()
}

fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = argon2::password_hash::PasswordHash::new(hash);
    match parsed {
        Ok(h) => Argon2::default().verify_password(password.as_bytes(), &h).is_ok(),
        Err(_) => false,
    }
}

pub fn backup_database(db_path: &str) {
    let src = std::path::Path::new(db_path);
    if !src.exists() { return; }
    let backup_dir = src.parent().unwrap_or(std::path::Path::new(".")).join("backups");
    std::fs::create_dir_all(&backup_dir).ok();
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let dest = backup_dir.join(format!("cybercafe_{ts}.db"));
    if std::fs::copy(src, &dest).is_ok() {
        tracing::info!("Backup creado: {}", dest.display());
        cleanup_old_backups(&backup_dir, 10);
    }
}

fn cleanup_old_backups(dir: &std::path::Path, keep: usize) {
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "db"))
        .collect();
    files.sort_by_key(|e| std::cmp::Reverse(e.path()));
    for old in files.into_iter().skip(keep) {
        std::fs::remove_file(old.path()).ok();
    }
}

pub fn start_backup_thread(db_path: String) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
            backup_database(&db_path);
        }
    });
}
