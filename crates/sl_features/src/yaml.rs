//! Writing YAML scalars: plain where YAML reads them back as the same string, double-quoted otherwise.

/// `s` as a YAML scalar that reads back as `s`
pub(crate) fn scalar(s: &str) -> String {
    if plain_ok(s) {
        return s.to_owned();
    }
    quoted(s)
}

/// `s` double-quoted
fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `list` as a YAML flow sequence on one line, `[a, b]`; an entry with a flow indicator is quoted
pub(crate) fn flow_list(list: &[String]) -> String {
    let entries: Vec<String> = list
        .iter()
        .map(|s| {
            if s.contains([',', '[', ']', '{', '}']) {
                quoted(s)
            } else {
                scalar(s)
            }
        })
        .collect();
    format!("[{}]", entries.join(", "))
}

/// Whether `s` reads back as itself when written plain: not empty, no surrounding space, no indicator at its start,
/// no `: ` or ` #` inside, and not a word YAML reads as something else (a bool, null or number)
fn plain_ok(s: &str) -> bool {
    /// Characters that start a YAML indicator when first
    const LEADING: &str = "-?:,[]{}#&*!|>'\"%@`";
    let Some(first) = s.chars().next() else {
        return false;
    };
    !LEADING.contains(first)
        && s.trim() == s
        && !s.contains(": ")
        && !s.ends_with(':')
        && !s.contains(" #")
        && !s.contains(['\n', '\t', '\\', '"'])
        && !reads_as_other(s)
}

/// A plain scalar YAML 1.2's core schema reads as a bool, null or number
fn reads_as_other(s: &str) -> bool {
    matches!(
        s.to_ascii_lowercase().as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~" | ".inf" | "-.inf" | ".nan"
    ) || s.parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::scalar;
    use yaml_rust2::YamlLoader;

    #[track_caller]
    fn round_trip(s: &str) {
        let doc = YamlLoader::load_from_str(&format!("k: {}", scalar(s))).unwrap();
        assert_eq!(
            doc[0]["k"].as_str(),
            Some(s),
            "{s:?} written as {}",
            scalar(s)
        );
    }

    #[test]
    fn scalars_read_back() {
        for s in [
            "Demo deep zoom",
            "`--version` on Windows",
            "a: b",
            "ends with:",
            "# not a comment",
            "x #y",
            "\"quoted\"",
            "back\\slash",
            "yes",
            "12",
            "1.5",
            "- dash",
            "*star",
            "[x]",
            "PLAT-57",
            "",
            " lead",
        ] {
            round_trip(s);
        }
        assert_eq!(scalar("Demo deep zoom"), "Demo deep zoom");
    }
}
