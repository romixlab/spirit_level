use core::fmt;
use core::time::Duration;

pub struct Run {
    pub name: String,
    pub items: usize,
    pub took: Duration,
}

impl fmt::Display for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // a plural ending, a possessive, counts, a share and an escaped brace are no units
        write!(f, "{}s: {}'s {} items {}% {{}} ms", self.name, self.name, self.items, 5)?;
        // a typed value prints its own unit
        write!(f, " in {:?}", self.took)?;
        write!(f, " {}-bit min {} max", 32, 1)
    }
}

pub fn strip_unit(s: &str) -> &str {
    s.strip_suffix("ms").unwrap_or(s)
}

pub fn parse_count(s: &str) -> Option<u32> {
    s.trim().parse().ok()
}

pub fn joined() -> String {
    format!("{}{}", 5, "ms")
}

#[cfg(test)]
mod tests {
    #[test]
    fn prints() {
        assert_eq!(format!("{} ms", 5), "5 ms");
    }
}
