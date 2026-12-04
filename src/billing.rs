use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;

use crate::models::BillRate;

pub fn calculate_cost(rate: &BillRate, start: DateTime<Utc>, end: DateTime<Utc>) -> Decimal {
    let duration = end.signed_duration_since(start);
    let total_seconds = duration.num_seconds().max(0);
    let minutes_used = ((total_seconds as f64) / 60.0).ceil() as i64;
    let billable = minutes_used.max(rate.minimum_minutes as i64);
    let price_per_minute = rate.price_per_hour / Decimal::from(60);
    price_per_minute * Decimal::from(billable)
}

pub fn current_cost(rate: &BillRate, start: DateTime<Utc>) -> Decimal {
    calculate_cost(rate, start, Utc::now())
}

pub fn format_duration_secs(total_seconds: i64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let secs = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

pub fn elapsed_seconds(start: DateTime<Utc>) -> i64 {
    Utc::now().signed_duration_since(start).num_seconds().max(0)
}

pub fn format_currency(amount: Decimal) -> String {
    let rounded = amount.round_dp(2);
    format!("${rounded}")
}

pub fn default_rate() -> BillRate {
    BillRate {
        id: 0,
        name: "Estándar".into(),
        price_per_hour: Decimal::from_f64(15.0).unwrap_or(Decimal::from(15)),
        minimum_minutes: 10,
    }
}
