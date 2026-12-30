//! 线程行时间格式化（t3code 行首右侧时间）。

/// 把 ISO 时间 `"2026-12-27T20:34:11.247Z"` 转成线程行右侧时间；
/// `timestamp_format` 支持 `locale` / `24-hour` / `12-hour`。
pub fn format_thread_timestamp(iso: &str, timestamp_format: &str) -> String {
    let Some(stamp) = iso.get(5..16) else {
        return String::new();
    };
    let date = &stamp[..5];
    let hour: u32 = stamp[6..8].parse().unwrap_or(0);
    let minute = &stamp[9..11];
    if timestamp_format == "12-hour" {
        let display_hour = match hour % 12 {
            0 => 12,
            h => h,
        };
        let suffix = if hour < 12 { "AM" } else { "PM" };
        format!("{date} {display_hour}:{minute} {suffix}")
    } else {
        format!("{date} {hour:02}:{minute}")
    }
}

/// 解析 ISO 8601 时间戳为 Unix epoch 毫秒（UTC），对齐 `Date.parse` 对服务端 UTC 串的行为。
///
/// 支持 `YYYY-MM-DDTHH:MM:SS` + 可选小数秒 + `Z` 或 `±HH:MM` 时区；无法解析返回 `None`。
pub fn parse_iso_ms(iso: &str) -> Option<i64> {
    let date = iso.get(..10)?;
    let time = iso.get(11..19)?;
    if iso.as_bytes().get(10) != Some(&b'T') && iso.as_bytes().get(10) != Some(&b't') {
        return None;
    }
    if !date.as_bytes().iter().enumerate().all(|(i, b)| match i {
        4 | 7 => *b == b'-',
        _ => b.is_ascii_digit(),
    }) || !time.as_bytes().iter().enumerate().all(|(i, b)| match i {
        2 | 5 => *b == b':',
        _ => b.is_ascii_digit(),
    }) {
        return None;
    }
    let y = date[0..4].parse::<i64>().ok()?;
    let mo = date[5..7].parse::<u32>().ok()?;
    let d = date[8..10].parse::<u32>().ok()?;
    let h = time[0..2].parse::<u32>().ok()?;
    let mi = time[3..5].parse::<u32>().ok()?;
    let s = time[6..8].parse::<u32>().ok()?;
    let mut rest = iso.get(19..)?;
    let mut millis = 0i64;
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        let taken = digits.min(3);
        let mut scaled = 0i64;
        for b in frac.as_bytes().iter().take(taken) {
            scaled = scaled * 10 + i64::from(b - b'0');
        }
        if taken < 3 {
            scaled *= 10i64.pow((3 - taken) as u32);
        }
        millis = scaled;
        rest = &frac[digits..];
    }
    let offset_secs: i64 = if rest.is_empty() || rest == "Z" || rest == "z" {
        0
    } else {
        let sign = rest.strip_prefix('+').or_else(|| rest.strip_prefix('-'))?;
        let negative = rest.starts_with('-');
        let (hh, mm) = match (sign.get(..2), sign.get(3..5), sign.get(2..3)) {
            (Some(hh), Some(mm), Some(":")) => (hh.parse::<i64>().ok()?, mm.parse::<i64>().ok()?),
            _ => return None,
        };
        let value = hh * 3600 + mm * 60;
        if negative { -value } else { value }
    };
    let base = civil_to_epoch_ms(y, mo, d, h, mi, s)? + millis;
    Some(base - offset_secs * 1_000)
}

/// t3code `packages/client-runtime/src/relativeTime.ts` 的 `formatCompactRelativeTime`：
/// 线程行右侧紧凑标签 `now` / `5m` / `3h` / `2d`，无法解析时返回空串。
pub fn format_compact_relative_time(iso: &str, now_ms: u64) -> String {
    let Some(stamp_ms) = parse_iso_ms(iso) else {
        return String::new();
    };
    let elapsed_ms = now_ms.saturating_sub(stamp_ms as u64);
    let minutes = elapsed_ms / 60_000;
    if minutes < 1 {
        "now".to_owned()
    } else if minutes < 60 {
        format!("{minutes}m")
    } else {
        let hours = minutes / 60;
        if hours < 24 {
            format!("{hours}h")
        } else {
            format!("{}d", hours / 24)
        }
    }
}

///  civil date → Unix epoch ms（UTC），不依赖 chrono。
fn civil_to_epoch_ms(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Option<i64> {
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    let days_before_year = |year: i64| -> i64 {
        let y = year - 1;
        y * 365 + y / 4 - y / 100 + y / 400
    };
    let leap = |year: i64| -> bool { year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) };
    let days_in_month = [
        31,
        if leap(y) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if d > days_in_month[(mo - 1) as usize] {
        return None;
    }
    let mut days = days_before_year(y) + i64::from(d - 1);
    for m in 1..mo {
        days += i64::from(days_in_month[(m - 1) as usize]);
    }
    let secs = days * 86_400 + i64::from(h) * 3_600 + i64::from(mi) * 60 + i64::from(s);
    Some(secs * 1_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_relative_time_matches_upstream_units() {
        let now = civil_to_epoch_ms(2026, 12, 30, 12, 0, 0).unwrap() as u64;
        assert_eq!(
            format_compact_relative_time("2026-12-30T11:59:30.000Z", now),
            "now"
        );
        assert_eq!(
            format_compact_relative_time("2026-12-30T11:27:00.000Z", now),
            "33m"
        );
        assert_eq!(
            format_compact_relative_time("2026-12-30T09:00:00.000Z", now),
            "3h"
        );
        assert_eq!(
            format_compact_relative_time("2026-12-28T12:00:00.000Z", now),
            "2d"
        );
        assert_eq!(format_compact_relative_time("bad", now), "");
    }

    #[test]
    fn parse_iso_ms_handles_fraction_and_offsets() {
        let utc = parse_iso_ms("2026-12-30T12:00:00.000Z").unwrap();
        assert_eq!(parse_iso_ms("2026-12-30T12:00:00Z"), Some(utc));
        assert_eq!(parse_iso_ms("2026-12-30T12:00:00.5Z"), Some(utc + 500));
        assert_eq!(parse_iso_ms("2026-12-30T20:00:00+08:00"), Some(utc));
        assert_eq!(parse_iso_ms("2026-12-30T04:00:00-08:00"), Some(utc));
        assert_eq!(parse_iso_ms("bad"), None);
        assert_eq!(parse_iso_ms("2026-12-30T25:00:00Z"), None);
    }

    #[test]
    fn thread_timestamp_follows_display_preference() {
        let iso = "2026-12-27T20:34:11.247Z";
        assert_eq!(format_thread_timestamp(iso, "locale"), "12-27 20:34");
        assert_eq!(format_thread_timestamp(iso, "24-hour"), "12-27 20:34");
        assert_eq!(format_thread_timestamp(iso, "12-hour"), "12-27 8:34 PM");
        assert_eq!(
            format_thread_timestamp("2026-12-27T00:05:00.000Z", "12-hour"),
            "12-27 12:05 AM"
        );
        assert_eq!(format_thread_timestamp("bad", "locale"), "");
    }
}
