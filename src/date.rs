use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimpleDate {
    pub year: i32,
    pub month: u32, // 1..=12
    pub day: u32,   // 1..=31
}

impl SimpleDate {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self {
            year,
            month: month.clamp(1, 12),
            day: day.clamp(1, 31),
        }
    }

    /// Returns today's UTC date using Howard Hinnant's civil-from-days algorithm.
    pub fn today() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let days = secs.div_euclid(86_400);
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u32; // [0, 146096]
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
        let mp = (5 * doy + 2) / 153; // [0, 11]
        let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
        let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self::new(year, m, d)
    }

    /// Parses common DMI / ISO date strings like "03/27/2024" or "2024-03-27".
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.contains('/') {
            let parts: Vec<&str> = s.split('/').collect();
            if parts.len() == 3 {
                let m: u32 = parts[0].parse().ok()?;
                let d: u32 = parts[1].parse().ok()?;
                let y: i32 = parts[2].parse().ok()?;
                if (1980..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
                    return Some(Self::new(y, m, d));
                }
            }
        } else if s.contains('-') {
            let parts: Vec<&str> = s.split('-').collect();
            if parts.len() >= 2 {
                let y: i32 = parts[0].parse().ok()?;
                let m: u32 = parts[1].parse().ok()?;
                let d: u32 = if parts.len() >= 3 {
                    parts[2].parse().unwrap_or(1)
                } else {
                    1
                };
                if (1980..=2100).contains(&y) && (1..=12).contains(&m) {
                    return Some(Self::new(y, m, d));
                }
            }
        }
        None
    }

    pub fn add_years(self, years: i32) -> Self {
        Self::new(self.year + years, self.month, self.day)
    }

    /// Approximate total months since year 0 for fast difference math.
    pub fn total_months(self) -> i32 {
        self.year * 12 + (self.month as i32 - 1)
    }

    /// Signed months from `self` to `other` (positive if `other` is in the future).
    pub fn months_until(self, other: Self) -> i32 {
        other.total_months() - self.total_months()
    }

    pub fn format_ym(self) -> String {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun",
            "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let m_idx = (self.month.saturating_sub(1) as usize).min(11);
        format!("{} {}", MONTHS[m_idx], self.year)
    }

    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

pub fn format_months_duration(months: i32) -> String {
    let abs = months.abs();
    let years = abs / 12;
    let rem_months = abs % 12;
    match (years, rem_months) {
        (0, 0) => "< 1 month".to_string(),
        (0, m) => format!("{m}m"),
        (y, 0) => format!("{y}y"),
        (y, m) => format!("{y}y {m}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dmi_and_iso_dates() {
        assert_eq!(SimpleDate::parse("03/27/2024"), Some(SimpleDate::new(2024, 3, 27)));
        assert_eq!(SimpleDate::parse("2020-11-05"), Some(SimpleDate::new(2020, 11, 5)));
        assert_eq!(SimpleDate::parse("invalid"), None);
    }

    #[test]
    fn months_until_and_format() {
        let a = SimpleDate::new(2024, 6, 1);
        let b = SimpleDate::new(2027, 11, 1);
        assert_eq!(a.months_until(b), 41);
        assert_eq!(format_months_duration(41), "3y 5m");
    }
}
