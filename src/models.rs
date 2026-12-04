use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostState {
    Free,
    Occupied,
    Offline,
}

impl HostState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Free => "Libre",
            Self::Occupied => "Ocupado",
            Self::Offline => "Apagado",
        }
    }

    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Free,
            1 => Self::Occupied,
            _ => Self::Offline,
        }
    }

    pub fn to_i32(self) -> i32 {
        match self {
            Self::Free => 0,
            Self::Occupied => 1,
            Self::Offline => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionState {
    Active,
    Completed,
    Cancelled,
}

impl SessionState {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Active,
            1 => Self::Completed,
            _ => Self::Cancelled,
        }
    }

    pub fn to_i32(self) -> i32 {
        match self {
            Self::Active => 0,
            Self::Completed => 1,
            Self::Cancelled => 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operator {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostGroup {
    pub id: i64,
    pub name: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Host {
    pub id: i64,
    pub name: String,
    pub number: i32,
    pub group_id: i64,
    pub state: HostState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub is_guest: bool,
    pub balance: Decimal,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillRate {
    pub id: i64,
    pub name: String,
    pub price_per_hour: Decimal,
    pub minimum_minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: i64,
    pub user_id: i64,
    pub host_id: i64,
    pub operator_id: i64,
    pub bill_rate_id: i64,
    pub start_time: DateTime<Utc>,
    pub end_time: Option<DateTime<Utc>>,
    pub total_cost: Decimal,
    pub state: SessionState,
    pub time_limit_minutes: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub id: i64,
    pub session_id: Option<i64>,
    pub user_id: i64,
    pub amount: Decimal,
    pub method: String,
    pub operator_id: i64,
    pub created_at: DateTime<Utc>,
}

// --- Phase 2: Products / POS ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductCategory {
    pub id: i64,
    pub name: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub category_id: i64,
    pub price: Decimal,
    pub stock: i32,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sale {
    pub id: i64,
    pub user_id: Option<i64>,
    pub session_id: Option<i64>,
    pub operator_id: i64,
    pub total: Decimal,
    pub discount_amount: Decimal,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaleItem {
    pub id: i64,
    pub sale_id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub subtotal: Decimal,
}

// --- Phase 2: Discounts ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscountType {
    Percentage,
    FixedAmount,
    HourPackage,
}

impl DiscountType {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Percentage,
            1 => Self::FixedAmount,
            _ => Self::HourPackage,
        }
    }

    pub fn to_i32(self) -> i32 {
        match self {
            Self::Percentage => 0,
            Self::FixedAmount => 1,
            Self::HourPackage => 2,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Percentage => "Porcentaje",
            Self::FixedAmount => "Monto fijo",
            Self::HourPackage => "Paquete de horas",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Discount {
    pub id: i64,
    pub name: String,
    pub discount_type: DiscountType,
    pub value: Decimal,
    pub min_hours: Option<i32>,
    pub is_active: bool,
}

// --- Phase 2: Cart (in-memory, not persisted) ---

#[derive(Debug, Clone)]
pub struct CartItem {
    pub product: Product,
    pub quantity: i32,
}

impl CartItem {
    pub fn subtotal(&self) -> Decimal {
        self.product.price * Decimal::from(self.quantity)
    }
}

// --- Phase 2: Report row ---

#[derive(Debug, Clone)]
pub struct DailyReport {
    pub total_sessions: i64,
    pub total_session_revenue: Decimal,
    pub total_product_sales: Decimal,
    pub total_top_ups: Decimal,
    pub total_revenue: Decimal,
    pub total_discounts: Decimal,
}
