//! Rentang tanggal WIB dari ?period=today|7d|30d|month|last_month|year|all|custom&from=&to=
use crate::error::{ApiResult, AppError};
use chrono::{DateTime, Datelike, Days, FixedOffset, Months, NaiveDate, Utc};
use serde::Deserialize;

pub fn wib(at: DateTime<Utc>) -> DateTime<FixedOffset> {
    at.with_timezone(&FixedOffset::east_opt(7 * 3600).expect("WIB"))
}
pub fn today() -> NaiveDate {
    wib(Utc::now()).date_naive()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PeriodQuery {
    #[serde(default)]
    pub period: String,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

/// Kedua ujung ikut dihitung. None = tanpa batas ("semua").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).expect("tanggal 1")
}

impl PeriodQuery {
    pub fn range(&self) -> ApiResult<Range> {
        self.range_at(today())
    }

    pub fn range_at(&self, now: NaiveDate) -> ApiResult<Range> {
        let days = |n: u64| (now - Days::new(n - 1), now);
        let (from, to) = match self.period.as_str() {
            "today" => (now, now),
            "7d" => days(7),
            "30d" => days(30),
            "" | "month" => (first_of_month(now), now),
            "last_month" => (first_of_month(now) - Months::new(1), first_of_month(now) - Days::new(1)),
            "year" => (NaiveDate::from_ymd_opt(now.year(), 1, 1).expect("1 Januari"), now),
            "all" => return Ok(Range { from: None, to: None }),
            "custom" => match (self.from, self.to) {
                (Some(a), Some(b)) => (a.min(b), a.max(b)),
                _ => return Err(AppError::bad("Isi tanggal mulai dan tanggal akhir.")),
            },
            _ => return Err(AppError::bad("Periode tidak dikenal.")),
        };
        // Batas wajar supaya grafik dan perhitungan tanggal tidak meledak.
        if from.year() < 2000 || to.year() > 2100 {
            return Err(AppError::bad("Tanggal di luar jangkauan."));
        }
        Ok(Range { from: Some(from), to: Some(to) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    #[test]
    fn rentang_periode() {
        let at = |p: &str| PeriodQuery { period: p.into(), ..Default::default() }.range_at(d("2026-03-31")).unwrap();
        assert_eq!(at("7d"), Range { from: Some(d("2026-03-25")), to: Some(d("2026-03-31")) });
        assert_eq!(at("month"), Range { from: Some(d("2026-03-01")), to: Some(d("2026-03-31")) });
        assert_eq!(at("last_month"), Range { from: Some(d("2026-02-01")), to: Some(d("2026-02-28")) });
        assert_eq!(at("all"), Range { from: None, to: None });
        let q = PeriodQuery { period: "custom".into(), from: Some(d("2026-03-09")), to: Some(d("2026-03-01")) };
        assert_eq!(q.range().unwrap().from, Some(d("2026-03-01")));
        assert!(PeriodQuery { period: "kemarin dulu".into(), ..Default::default() }.range().is_err());
    }
}
