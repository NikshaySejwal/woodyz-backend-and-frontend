use chrono::{Datelike, FixedOffset, NaiveDate, Utc};
use sqlx::{Postgres, Transaction};

/// Returns today's date in `Asia/Kolkata` (`UTC+05:30`) without requiring `chrono-tz`.
pub fn ist_today() -> NaiveDate {
    let ist = FixedOffset::east_opt(5 * 3600 + 30 * 60).expect("valid IST offset");
    Utc::now().with_timezone(&ist).date_naive()
}

pub fn fiscal_year_start(date: NaiveDate) -> i32 {
    if date.month() >= 4 {
        date.year()
    } else {
        date.year() - 1
    }
}

pub fn fiscal_number(prefix: &str, date: NaiveDate, seq: i64) -> String {
    let start_year = fiscal_year_start(date);
    format!(
        "{prefix}-{start_year}-{:02}-{seq:04}",
        (start_year + 1) % 100
    )
}

pub fn po_number(date: NaiveDate, seq: i64) -> String {
    format!("PO-{}-{seq:04}", date.year())
}

pub fn job_number(seq: i64) -> String {
    format!("JOB-{seq:06}")
}

/// Atomically allocates the next gap-free sequence value from `document_sequences`.
/// Callers must wrap the surrounding transaction in `retry_occ` (`SQLSTATE 40001`).
pub async fn next_sequence_value(
    tx: &mut Transaction<'_, Postgres>,
    sequence_key: &str,
) -> Result<i64, sqlx::Error> {
    let existing: Option<i64> =
        sqlx::query_scalar("SELECT next_value FROM document_sequences WHERE sequence_key = $1")
            .bind(sequence_key)
            .fetch_optional(&mut **tx)
            .await?;

    match existing {
        Some(current) => {
            sqlx::query("UPDATE document_sequences SET next_value = $2 WHERE sequence_key = $1")
                .bind(sequence_key)
                .bind(current + 1)
                .execute(&mut **tx)
                .await?;
            Ok(current)
        }
        None => {
            sqlx::query("INSERT INTO document_sequences (sequence_key, next_value) VALUES ($1, 2)")
                .bind(sequence_key)
                .execute(&mut **tx)
                .await?;
            Ok(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_indian_fiscal_po_and_job_numbers() {
        let mar = NaiveDate::from_ymd_opt(2026, 3, 31).unwrap();
        let apr = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
        assert_eq!(fiscal_number("INV", mar, 7), "INV-2025-26-0007");
        assert_eq!(fiscal_number("INV", apr, 1), "INV-2026-27-0001");
        assert_eq!(fiscal_number("EST", apr, 42), "EST-2026-27-0042");
        assert_eq!(po_number(apr, 3), "PO-2026-0003");
        assert_eq!(job_number(15), "JOB-000015");
    }
}
