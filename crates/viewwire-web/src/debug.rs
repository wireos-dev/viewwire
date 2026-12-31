//! The debug overlay: a translucent box in the page's corner, outside the
//! scene, that says which build of the display runs, which renderer draws and why, whether HDR is shown and
//! why not, the drawing area, how many frames are drawn each second, and
//! how many bytes go between display and app each second, and the
//! round-trip time to the app.

use std::cell::Cell;

use viewwire_display::RoundTrip;

/// How often the overlay is updated, in milliseconds.
const UPDATE_MS: f64 = 1000.0;

/// What the overlay shows.
pub struct DebugInfo {
    /// The display's build, as `scripts/build-web.sh` names it.
    pub build: &'static str,
    /// The API that draws, such as "WebGPU".
    pub api: &'static str,
    /// Why WebGPU does not draw, if it does not.
    pub fallback_reason: Option<String>,
    /// Whether colors brighter than SDR white are shown, and if not, why.
    pub hdr: Result<(), &'static str>,
    /// Size of the drawing area in logical pixels.
    pub logical_size: (f32, f32),
    /// Device pixels per logical pixel.
    pub scale: f64,
    /// Frames drawn in the last second; 0 while nothing changes.
    pub frames_per_second: u32,
    /// Bytes per second from the app.
    pub download: u64,
    /// Bytes per second to the app.
    pub upload: u64,
    /// The round-trip time to the app, if it answers pings.
    pub round_trip: Option<RoundTrip>,
}

impl DebugInfo {
    pub fn text(&self) -> String {
        let mut lines = vec![
            format!("Build: {}", short_build(self.build)),
            format!("Renderer: {}", self.api),
        ];
        if let Some(reason) = &self.fallback_reason {
            lines.push(format!("Not WebGPU: {reason}"));
        }
        lines.push(match self.hdr {
            Ok(()) => "HDR: on".to_owned(),
            Err(reason) => format!("HDR: off ({reason})"),
        });
        let (width, height) = self.logical_size;
        lines.push(format!("Viewport: {width}x{height} at {}x", self.scale));
        lines.push(format!("Drawn: {} frames/s", self.frames_per_second));
        lines.push(format!("Download: {}/s", format_bytes(self.download)));
        lines.push(format!("Upload: {}/s", format_bytes(self.upload)));
        lines.push(match self.round_trip {
            Some(trip) => format!(
                "RTT: {} (median {})",
                format_ms(trip.latest),
                format_ms(trip.median)
            ),
            None => "RTT: \u{2014}".to_owned(),
        });
        lines.join("\n")
    }
}

/// Builds whose ID is at most this long are shown whole.
const SHORT_BUILD: usize = 20;

/// `build` as the overlay shows it: an ID longer than [`SHORT_BUILD`]
/// without the abbreviated commit hash that `git describe` puts after the
/// count of commits, such as `-g1a2b3c4`, which the release and that
/// count already name on `main`. The overlay stays narrow.
fn short_build(build: &str) -> String {
    if build.len() <= SHORT_BUILD {
        return build.to_owned();
    }
    let mut parts: Vec<&str> = build.split('-').collect();
    let is_hash = |part: &&str| {
        // `git describe` writes the hash as `g` and at least 4 hex
        // digits (`core.abbrev`'s least).
        part.len() > 4
            && part.starts_with('g')
            && part[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    match parts.iter().position(is_hash) {
        Some(index) if index > 0 => {
            parts[index] = "\u{2026}";
            parts.join("-")
        }
        _ => build.to_owned(),
    }
}

/// `ms` milliseconds, with one decimal below 10.
fn format_ms(ms: f64) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

/// `bytes` in B, KB, or MB (powers of 1000), with one decimal above B.
fn format_bytes(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.1} KB", bytes as f64 / 1e3),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

/// Counts the bytes of the messages between display and app, over every
/// connection, to report them per second. WebSocket framing is not counted.
#[derive(Default)]
pub struct Traffic {
    /// Bytes received and sent since the last report.
    received: Cell<u64>,
    sent: Cell<u64>,
    /// The time of the last report, in milliseconds.
    last_report: Cell<Option<f64>>,
}

impl Traffic {
    pub fn received(&self, bytes: usize) {
        self.received.set(self.received.get() + bytes as u64);
    }

    pub fn sent(&self, bytes: usize) {
        self.sent.set(self.sent.get() + bytes as u64);
    }

    /// At `now`, in milliseconds: the bytes received and sent per second
    /// since the last report, or over one update interval for the first
    /// report, starting a new count.
    pub fn report(&self, now: f64) -> (u64, u64) {
        let elapsed = match self.last_report.get() {
            Some(then) => now - then,
            None => UPDATE_MS,
        };
        self.last_report.set(Some(now));
        let rate = |count: &Cell<u64>| {
            let bytes = count.replace(0);
            if elapsed > 0.0 {
                (bytes as f64 * 1000.0 / elapsed).round() as u64
            } else {
                0
            }
        };
        (rate(&self.received), rate(&self.sent))
    }
}

/// Counts drawn frames, and says when the overlay is due for an update.
#[derive(Default)]
pub struct FrameCounter {
    frames: u32,
    since: Option<f64>,
}

impl FrameCounter {
    pub fn drawn(&mut self) {
        self.frames += 1;
    }

    /// At `now`, in milliseconds: the frames drawn per second, if a second
    /// has passed since the last report, starting a new count.
    pub fn report(&mut self, now: f64) -> Option<u32> {
        let since = *self.since.get_or_insert(now);
        let elapsed = now - since;
        if elapsed < UPDATE_MS {
            return None;
        }
        let per_second = (f64::from(self.frames) * 1000.0 / elapsed).round() as u32;
        self.frames = 0;
        self.since = Some(now);
        Some(per_second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_webgpu_is_not_used() {
        let info = DebugInfo {
            build: "v0.2.0-3-g1a2b3c4",
            api: "WebGL 2",
            fallback_reason: Some("insecure context: WebGPU needs HTTPS or localhost".into()),
            hdr: Err("WebGL cannot show HDR"),
            logical_size: (390.0, 844.0),
            scale: 3.0,
            frames_per_second: 60,
            download: 1_500,
            upload: 0,
            round_trip: Some(RoundTrip {
                latest: 42.4,
                median: 3.25,
            }),
        };
        assert_eq!(
            info.text(),
            "Build: v0.2.0-3-g1a2b3c4\n\
             Renderer: WebGL 2\n\
             Not WebGPU: insecure context: WebGPU needs HTTPS or localhost\n\
             HDR: off (WebGL cannot show HDR)\n\
             Viewport: 390x844 at 3x\n\
             Drawn: 60 frames/s\n\
             Download: 1.5 KB/s\n\
             Upload: 0 B/s\n\
             RTT: 42 ms (median 3.2 ms)"
        );
    }

    #[test]
    fn webgpu_needs_no_reason() {
        let info = DebugInfo {
            build: "v0.2.0-3-g1a2b3c4",
            api: "WebGPU",
            fallback_reason: None,
            hdr: Ok(()),
            logical_size: (1024.0, 700.0),
            scale: 2.0,
            frames_per_second: 0,
            download: 0,
            upload: 0,
            round_trip: None,
        };
        assert!(!info.text().contains("Not WebGPU"));
        // An app that does not answer pings.
        assert!(info.text().ends_with("RTT: \u{2014}"));
        assert!(info.text().contains("HDR: on"));
    }

    #[test]
    fn elides_the_hash_of_a_long_build() {
        assert_eq!(short_build("v0.2.0-3-g1a2b3c4"), "v0.2.0-3-g1a2b3c4");
        assert_eq!(
            short_build("v0.8.2-101-g43fe00f-local.111329Z"),
            "v0.8.2-101-\u{2026}-local.111329Z"
        );
        // An ID without a hash, or that is only one, is shown whole.
        assert_eq!(
            short_build("v0.8.2-local.111329Z-dirty"),
            "v0.8.2-local.111329Z-dirty"
        );
        assert_eq!(
            short_build("g43fe00f43fe00f43fe00f"),
            "g43fe00f43fe00f43fe00f"
        );
    }

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1_000), "1.0 KB");
        assert_eq!(format_bytes(2_500_000), "2.5 MB");
    }

    #[test]
    fn counts_traffic_per_second() {
        let traffic = Traffic::default();
        traffic.received(4_000);
        traffic.sent(100);
        // The first report counts over one update interval.
        assert_eq!(traffic.report(1_000.0), (4_000, 100));
        traffic.received(1_000);
        traffic.sent(50);
        assert_eq!(traffic.report(1_500.0), (2_000, 100));
        // A new count starts.
        assert_eq!(traffic.report(2_500.0), (0, 0));
    }

    #[test]
    fn counts_frames_per_second() {
        let mut counter = FrameCounter::default();
        assert_eq!(counter.report(0.0), None);
        for _ in 0..30 {
            counter.drawn();
        }
        assert_eq!(counter.report(500.0), None);
        assert_eq!(counter.report(1500.0), Some(20));
        // A new count starts.
        assert_eq!(counter.report(2000.0), None);
        assert_eq!(counter.report(2500.0), Some(0));
    }
}
