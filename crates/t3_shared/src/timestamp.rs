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

/// t3code `packages/client-runtime/src/relativeTime.ts` 的 `formatCompactRelativeTime`：
/// 线程行右侧紧凑标签 `now` / `5m` / `3h` / `2d`，无法解析时返回空串。
pub fn format_compact_relative_time(iso: &str, now_ms: u64) -> String {
    // 只解析 `YYYY-MM-DDTHH:MM:SS`，与上游 `Date.parse` 对 ISO UTC 串的行为一致。
    let Some(date) = iso.get(..10) else {
        return String::new();
    };
    let Some(time) = iso.get(11..19) else {
        return String::new();
    };
    if !date
        .as_bytes()
        .iter()
        .all(|b| b.is_ascii_digit() || *b == b'-')
        || !time
            .as_bytes()
            .iter()
            .all(|b| b.is_ascii_digit() || *b == b':')
    {
        return String::new();
    }
    let Some((y, mo, d)) = (|| {
        Some((
            date[0..4].parse::<i64>().ok()?,
            date[5..7].parse::<u32>().ok()?,
            date[8..10].parse::<u32>().ok()?,
        ))
    })() else {
        return String::new();
    };
    let Some((h, mi, s)) = (|| {
        Some((
            time[0..2].parse::<u32>().ok()?,
            time[3..5].parse::<u32>().ok()?,
            time[6..8].parse::<u32>().ok()?,
        ))
    })() else {
        return String::new();
    };
    let Some(stamp_ms) = civil_to_epoch_ms(y, mo, d, h, mi, s) else {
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
