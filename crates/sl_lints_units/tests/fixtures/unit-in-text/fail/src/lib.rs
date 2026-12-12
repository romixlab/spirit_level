use core::fmt;
use core::time::Duration;

pub struct Report {
    pub elapsed: u64,
    pub size: u64,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "took {} ms, {:.1} KiB", self.elapsed, self.size / 1024)
    }
}

pub fn waited(t: Duration) -> String {
    format!("waited {}ms", t.as_millis())
}

pub fn supply(volts: f32) -> String {
    format!("supply {volts:.2} V")
}

pub fn clock(hz: u32) -> String {
    format!("[{}]", format!("{} MHz/s", hz / 1_000_000))
}

pub fn parse_timeout(s: &str) -> Option<u64> {
    let v = s.strip_suffix("ms")?;
    v.trim().parse().ok()
}

pub fn parse_any(s: &str) -> Option<u64> {
    let (n, unit) = s.split_once(' ')?;
    let n: u64 = n.parse().ok()?;
    match unit {
        "s" => Some(n * 1000),
        "ms" => Some(n),
        _ => None,
    }
}
