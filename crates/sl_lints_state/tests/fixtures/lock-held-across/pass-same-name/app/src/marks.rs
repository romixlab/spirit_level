//! Marks on a line

/// A mark
pub struct Mark(pub u8);

impl Mark {
    /// The mark's span
    pub fn marked(&self) -> u8 {
        self.0
    }
}

/// The span a mark held
pub fn held(m: &Mark) -> u8 {
    m.0
}

/// A call without a path is this module's function
pub fn write(m: &Mark) -> std::io::Result<()> {
    let span = held(m);
    std::fs::write("span", [span])
}
