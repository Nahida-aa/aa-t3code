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

#[cfg(test)]
mod tests {
    use super::*;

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
