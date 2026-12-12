pub fn progress(done: u32) -> String {
    format!("{}%", done)
}

pub fn uptime(hours: u32) -> String {
    format!("up {hours}h")
}
