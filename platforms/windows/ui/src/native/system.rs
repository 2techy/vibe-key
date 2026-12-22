//! Small Windows system adapters used by presentation effects.

use windows::Win32::{
    Foundation::FILETIME, Foundation::SYSTEMTIME, System::Time::FileTimeToSystemTime,
    System::Time::SystemTimeToTzSpecificLocalTime,
};

const WINDOWS_EPOCH_OFFSET_SECONDS: u64 = 11_644_473_600;
const TICKS_PER_SECOND: u64 = 10_000_000;

/// Formats a Unix timestamp in the current Windows timezone.
pub(crate) fn format_local_timestamp(timestamp: u64) -> Option<String> {
    let ticks = timestamp
        .checked_add(WINDOWS_EPOCH_OFFSET_SECONDS)?
        .checked_mul(TICKS_PER_SECOND)?;
    let file_time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&file_time, &mut utc).is_err()
            || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err()
        {
            return None;
        }
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_timestamp_formats_without_panicking() {
        assert!(format_local_timestamp(1_700_000_000).is_some());
    }
}
