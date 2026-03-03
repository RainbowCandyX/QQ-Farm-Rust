use std::sync::atomic::{AtomicI64, Ordering};

/// Server-client time offset in milliseconds
static TIME_OFFSET_MS: AtomicI64 = AtomicI64::new(0);

/// Sync local time with server time
pub fn sync_server_time(server_time_ms: i64) {
    let local_ms = chrono::Utc::now().timestamp_millis();
    let offset = server_time_ms - local_ms;
    TIME_OFFSET_MS.store(offset, Ordering::Relaxed);
}

/// Get current server time in seconds
pub fn server_time_sec() -> i64 {
    let local_ms = chrono::Utc::now().timestamp_millis();
    let offset = TIME_OFFSET_MS.load(Ordering::Relaxed);
    (local_ms + offset) / 1000
}

/// Get current server time in milliseconds
#[allow(dead_code)]
pub fn server_time_ms() -> i64 {
    let local_ms = chrono::Utc::now().timestamp_millis();
    let offset = TIME_OFFSET_MS.load(Ordering::Relaxed);
    local_ms + offset
}

/// Check if it's a new day in UTC+8 timezone compared to the given timestamp
#[allow(dead_code)]
pub fn is_new_day_utc8(last_timestamp_sec: i64) -> bool {
    let now = server_time_sec();
    let utc8_offset = 8 * 3600;

    let last_day = (last_timestamp_sec + utc8_offset) / 86400;
    let cur_day = (now + utc8_offset) / 86400;

    cur_day > last_day
}

/// Get current hour and minute in UTC+8
pub fn current_time_utc8() -> (u32, u32) {
    use chrono::{FixedOffset, Utc};
    let utc8 = FixedOffset::east_opt(8 * 3600).unwrap();
    let now = Utc::now().with_timezone(&utc8);
    (now.hour(), now.minute())
}

use chrono::Timelike;

/// Check if current time is within quiet hours
pub fn is_in_quiet_hours(start: &str, end: &str) -> bool {
    let parse_hm = |s: &str| -> Option<(u32, u32)> {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() == 2 {
            Some((parts[0].parse().ok()?, parts[1].parse().ok()?))
        } else {
            None
        }
    };

    let Some((sh, sm)) = parse_hm(start) else {
        return false;
    };
    let Some((eh, em)) = parse_hm(end) else {
        return false;
    };

    let (ch, cm) = current_time_utc8();
    let start_min = sh * 60 + sm;
    let end_min = eh * 60 + em;
    let cur_min = ch * 60 + cm;

    if start_min <= end_min {
        // Same day range: e.g., 08:00 - 18:00
        cur_min >= start_min && cur_min < end_min
    } else {
        // Cross midnight: e.g., 23:00 - 07:00
        cur_min >= start_min || cur_min < end_min
    }
}

/// Format seconds into human-readable duration
#[allow(dead_code)]
pub fn format_duration(secs: i64) -> String {
    if secs < 0 {
        return "已到期".to_string();
    }
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}小时{minutes}分{seconds}秒")
    } else if minutes > 0 {
        format!("{minutes}分{seconds}秒")
    } else {
        format!("{seconds}秒")
    }
}
