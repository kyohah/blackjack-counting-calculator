// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Process memory usage helper (used for memory-reduction measurement).
//!
//! On Linux reads `VmRSS` from `/proc/self/status` (no extra dependencies,
//! verified on WSL2). Returns `None` on other platforms.

/// Current process RSS (resident set size) in KiB.
///
/// `None` outside Linux. Each call re-reads `/proc/self/status`, so don't
/// call in tight loops — once-per-second progress logging is fine.
#[must_use]
pub fn rss_kb() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
                return Some(kb);
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Format RSS as a human-readable string like `"1.23 GiB"`. Returns
/// `"n/a"` for `None`.
#[must_use]
// `kb` is a process RSS (u64). Cast to f64 for human-readable formatting;
// values beyond 2^52 (= 4 PB RSS) won't occur in practice, so precision
// loss is acceptable.
#[allow(clippy::cast_precision_loss)]
pub fn format_rss(kb: Option<u64>) -> String {
    match kb {
        Some(kb) if kb >= 1024 * 1024 => format!("{:.2} GiB", kb as f64 / (1024.0 * 1024.0)),
        Some(kb) if kb >= 1024 => format!("{:.2} MiB", kb as f64 / 1024.0),
        Some(kb) => format!("{kb} KiB"),
        None => "n/a".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn rss_kb_returns_some_on_linux() {
        let rss = rss_kb();
        assert!(rss.is_some(), "failed to read RSS");
        assert!(rss.unwrap() > 0, "RSS should not be zero");
    }

    #[test]
    fn format_rss_none_is_na() {
        assert_eq!(format_rss(None), "n/a");
    }

    #[test]
    fn format_rss_kb_range() {
        assert_eq!(format_rss(Some(512)), "512 KiB");
    }

    #[test]
    fn format_rss_mib_range() {
        assert_eq!(format_rss(Some(2048)), "2.00 MiB");
    }

    #[test]
    fn format_rss_gib_range() {
        assert_eq!(format_rss(Some(2 * 1024 * 1024)), "2.00 GiB");
    }
}
