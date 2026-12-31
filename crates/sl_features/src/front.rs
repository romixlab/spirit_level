//! The front matter of a Markdown file: the YAML between a `---` line at its top and the next one.

/// The front matter's text and the body's text; None when the file does not start with a `---` line, or no later
/// line closes it
pub fn split(text: &str) -> Option<(&str, &str)> {
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((&rest[..at], &rest[at + line.len()..]));
        }
        at += line.len();
    }
    None
}

/// The 1-based line of a file whose top-level front matter key is `key`; None when the front matter has none
pub fn line_of(text: &str, key: &str) -> Option<u32> {
    let (front, _) = split(text)?;
    let at = front
        .lines()
        .position(|l| l.strip_prefix(key).is_some_and(|r| r.starts_with(':')))?;
    // the opening `---` is line 1
    u32::try_from(at + 2).ok()
}

/// The 1-based line of a file whose front matter key `key` stands in the block of the top-level key `block`; None
/// when there is no such block, or it has no such key
pub fn line_in(text: &str, block: &str, key: &str) -> Option<u32> {
    let start = line_of(text, block)?;
    let (front, _) = split(text)?;
    let after = usize::try_from(start).ok()? - 1;
    let at = front
        .lines()
        .skip(after)
        .take_while(|l| l.is_empty() || l.starts_with([' ', '#']))
        .position(|l| {
            l.trim_start()
                .strip_prefix(key)
                .is_some_and(|r| r.starts_with(':'))
        })?;
    u32::try_from(at).ok().map(|n| start + 1 + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "---\nid: A-1\nagents:\n  area: can\n  can: Send.\nlast: x\n---\n\nid: body\n";

    #[test]
    fn front_and_body() {
        assert_eq!(split("---\na: 1\n---\nb\n"), Some(("a: 1\n", "b\n")));
        assert_eq!(split("---\r\na: 1\r\n---\r\nb"), Some(("a: 1\r\n", "b")));
        assert_eq!(split("a: 1\n---\n"), None);
        assert_eq!(split("---\na: 1\n"), None);
    }

    #[test]
    fn lines_of_keys() {
        assert_eq!(line_of(FILE, "id"), Some(2));
        assert_eq!(line_of(FILE, "agents"), Some(3));
        assert_eq!(line_of(FILE, "can"), None);
        assert_eq!(line_in(FILE, "agents", "can"), Some(5));
        assert_eq!(line_in(FILE, "agents", "last"), None);
        assert_eq!(line_in(FILE, "none", "can"), None);
    }
}
