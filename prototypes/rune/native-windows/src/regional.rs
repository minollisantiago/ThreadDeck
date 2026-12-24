//! Format wall-clock fields already converted to the desired time zone by the caller.
use windows::{
    Win32::{Foundation::SYSTEMTIME, Globalization::*},
    core::{PCWSTR, w},
};

pub enum Style { Date, ShortTime, Time, MonthDay, WeekdayMonthDay }

pub fn format(fields: [u16; 6], style: Style) -> Option<String> {
    // Null selects the current user's locale, including regional overrides.
    render(PCWSTR::null(), fields, style)
}

fn render(locale: PCWSTR, [year, month, day, hour, minute, second]: [u16; 6], style: Style) -> Option<String> {
    let value = SYSTEMTIME {
        wYear: year, wMonth: month, wDay: day, wHour: hour, wMinute: minute, wSecond: second,
        ..Default::default()
    };
    let mut output = [0u16; 256];
    let null = PCWSTR::null();
    // SAFETY: locale is null or a static NUL-terminated string from this module.
    // All input and output buffers live through the synchronous calls. Windows
    // includes the NUL in the reported lengths and returns zero on failure.
    let count = unsafe {
        match style {
            Style::Date => GetDateFormatEx(locale, DATE_SHORTDATE, Some(&value), null, Some(&mut output), null),
            Style::Time => GetTimeFormatEx(locale, TIME_FORMAT_FLAGS(0), Some(&value), null, Some(&mut output)),
            Style::ShortTime => {
                let mut pattern = [0u16; 128];
                if GetLocaleInfoEx(locale, LOCALE_SSHORTTIME, Some(&mut pattern)) <= 1 { return None; }
                GetTimeFormatEx(locale, TIME_FORMAT_FLAGS(0), Some(&value), PCWSTR(pattern.as_ptr()), Some(&mut output))
            }
            Style::MonthDay | Style::WeekdayMonthDay => {
                let mut order = [0u16; 4];
                if GetLocaleInfoEx(locale, LOCALE_IDATE, Some(&mut order)) <= 1 { return None; }
                let pattern = match (matches!(style, Style::WeekdayMonthDay), order[0] == b'1' as u16) {
                    (true, true) => w!("ddd, d MMM"), (true, false) => w!("ddd, MMM d"),
                    (false, true) => w!("d MMM"), (false, false) => w!("MMM d"),
                };
                GetDateFormatEx(locale, ENUM_DATE_FORMATS_FLAGS(0), Some(&value), pattern, Some(&mut output), null)
            }
        }
    };
    if count <= 1 { return None; }
    String::from_utf16(&output[..count as usize - 1]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_and_date_order_follow_the_requested_locale() {
        let fields = [2026, 12, 24, 17, 5, 9];
        let us = render(w!("en-US"), fields, Style::ShortTime).unwrap();
        assert!(us.contains("5:05") && us.contains("PM"), "{us}");
        assert_eq!(render(w!("en-GB"), fields, Style::ShortTime).unwrap(), "17:05");
        assert_eq!(render(w!("en-US"), fields, Style::Date).unwrap(), "12/24/2026");
        assert_eq!(render(w!("en-GB"), fields, Style::Date).unwrap(), "24/12/2026");
        assert_eq!(render(w!("es-AR"), fields, Style::Time).unwrap(), "17:05:09");
    }
}
