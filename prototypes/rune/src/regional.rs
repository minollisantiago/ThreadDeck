//! Display formatting only. Convert instants to the intended local or schedule
//! zone before formatting; the platform must not apply a second UTC offset.
use chrono::{DateTime, Local, NaiveDateTime};

#[cfg(windows)]
use threaddeck_native_windows::regional::Style;
#[cfg(not(windows))]
enum Style { Date, ShortTime, Time, MonthDay, WeekdayMonthDay }

fn part(at: NaiveDateTime, style: Style) -> String {
    let fallback = match style {
        Style::Date => "%Y-%m-%d", Style::ShortTime => "%H:%M", Style::Time => "%H:%M:%S",
        Style::MonthDay => "%b %-d", Style::WeekdayMonthDay => "%a, %b %-d",
    };
    #[cfg(windows)] {
        use chrono::{Datelike, Timelike};
        if let Ok(year) = u16::try_from(at.year()) {
            let fields = [year, at.month() as u16, at.day() as u16, at.hour() as u16, at.minute() as u16, at.second() as u16];
            if let Some(text) = threaddeck_native_windows::regional::format(fields, style) { return text; }
        }
    }
    at.format(fallback).to_string()
}

pub fn short_time(at: NaiveDateTime) -> String { part(at, Style::ShortTime) }
pub fn date_time(at: NaiveDateTime) -> String {
    format!("{}, {}", part(at, Style::Date), part(at, Style::Time))
}
pub fn schedule(at: NaiveDateTime, weekday: bool) -> String {
    let day = part(at, if weekday { Style::WeekdayMonthDay } else { Style::MonthDay });
    format!("{day}, {}", short_time(at))
}
fn local_ms(ms: u64) -> Option<NaiveDateTime> {
    let at = DateTime::from_timestamp_millis(i64::try_from(ms).ok()?)?.with_timezone(&Local);
    at.naive_utc().checked_add_offset(*at.offset())
}
pub fn time_ms(ms: u64) -> Option<String> {
    local_ms(ms).map(|at| part(at, Style::Time))
}
pub fn date_ms(ms: u64, time: bool) -> String {
    local_ms(ms).map(|at| if time { date_time(at) } else { part(at, Style::Date) })
        .unwrap_or_else(|| format!("Time unavailable ({ms})"))
}
