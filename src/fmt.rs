//! Numbers and times as they are written in Spanish.
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

pub fn decimals(v: f64) -> usize {
    match v.abs() { v if v >= 10.0 => 2, v if v >= 1.0 => 4, v if v >= 0.01 => 5, v if v >= 0.001 => 6, _ => 8 }
}
/// 45.088,80 and, as in Spanish, 1483,83 without the dot
pub fn number(v: f64, dec: usize) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let s = format!("{:.*}", dec, v.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && int.len() > 4 && (int.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    let neg = v < 0.0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b));
    format!("{}{out}{}{frac}", if neg { "−" } else { "" }, if frac.is_empty() { "" } else { "," })
}
pub fn price(v: f64) -> String {
    number(v, decimals(v))
}
pub fn compact(v: f64) -> String {
    let (d, u) = match v.abs() { a if a >= 1e9 => (1e9, " mM"), a if a >= 1e6 => (1e6, " M"), a if a >= 1e3 => (1e3, " k"), _ => (1.0, "") };
    let x = v / d;
    number(x, if x.abs() >= 100.0 { 0 } else if x.abs() >= 10.0 { 1 } else { 2 }) + u
}
const MONTHS: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
pub fn local(ms: i64) -> DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now)
}
pub fn year(ms: i64) -> i64 { local(ms).year() as i64 }
/// For the time axis: the hour, or the day where one begins, or the year
pub fn axis_time(ms: i64, iv: i64) -> String {
    let t = local(ms);
    if iv >= 86_400_000 {
        if t.month() == 1 && t.day() <= 7 { return t.year().to_string(); }
        return format!("{} {}", t.day(), MONTHS[t.month0() as usize]);
    }
    if t.hour() == 0 && t.minute() == 0 { format!("{} {}", t.day(), MONTHS[t.month0() as usize]) } else { format!("{:02}:{:02}", t.hour(), t.minute()) }
}
pub fn full_time(ms: i64, iv: i64) -> String {
    let t = local(ms);
    let d = format!("{} {}", t.day(), MONTHS[t.month0() as usize]);
    if iv >= 86_400_000 { format!("{d} {}", t.year()) } else { format!("{d} {:02}:{:02}", t.hour(), t.minute()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spanish() {
        assert_eq!(price(45088.8), "45.088,80");
        assert_eq!(price(1483.83), "1483,83");
        assert_eq!(price(0.003869), "0,003869");
        assert_eq!(number(-0.001, 2), "0,00");
        assert_eq!(number(-1234567.0, 0), "−1.234.567");
        assert_eq!(compact(2_340_000.0), "2,34 M");
        assert_eq!(price(f64::NAN), "—");
    }
}
