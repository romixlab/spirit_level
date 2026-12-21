//! `features/areas.toml`: the index's title and intro, and the areas in the order the index shows them.
//!
//! ```toml
//! title = "Scopewright features and roadmap"
//! intro = "What Scopewright does, what is broken and what is planned."
//!
//! [[area]]
//! id = "PLAT"
//! title = "Platform"
//! ```

#![expect(
    clippy::let_underscore_must_use,
    reason = "fmt::Write into a String cannot fail"
)]

use crate::valid_area;
use serde::Deserialize;
use std::fmt;
use std::fmt::Write as _;

/// One area: a folder `features/<id in lower case>/` and a section of the index
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    /// The ids' prefix: upper-case letters and digits, starting with a letter
    pub id: String,
    /// The section's heading
    pub title: String,
}

impl Area {
    /// The area's folder relative to the repo's root
    pub fn folder(&self) -> String {
        format!("{}/{}", crate::FOLDER, self.id.to_ascii_lowercase())
    }
}

/// The areas file
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Areas {
    /// The index's heading
    pub title: String,
    /// Markdown under the heading: what the tracker covers
    #[serde(default)]
    pub intro: String,
    /// The areas in the index's order
    #[serde(default, rename = "area")]
    pub areas: Vec<Area>,
}

/// Why the areas file cannot be read
#[derive(Debug)]
pub enum AreasError {
    /// Not TOML, or not the file's shape
    Toml(toml::de::Error),
    /// An area id that is not upper-case letters and digits starting with a letter
    BadArea(String),
    /// An area listed twice
    Twice(String),
}

impl fmt::Display for AreasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(e) => write!(f, "{e}"),
            Self::BadArea(a) => write!(
                f,
                "area `{a}` is not upper-case letters and digits starting with a letter"
            ),
            Self::Twice(a) => write!(f, "area `{a}` is listed twice"),
        }
    }
}

impl std::error::Error for AreasError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(e) => Some(e),
            _ => None,
        }
    }
}

impl Areas {
    /// Reads the areas file
    ///
    /// # Errors
    /// The text is not TOML of the file's shape, an area id is malformed, or an area is listed twice
    pub fn parse(text: &str) -> Result<Self, AreasError> {
        let a: Self = toml::from_str(text).map_err(AreasError::Toml)?;
        for (i, area) in a.areas.iter().enumerate() {
            if !valid_area(&area.id) {
                return Err(AreasError::BadArea(area.id.clone()));
            }
            if a.areas[..i].iter().any(|b| b.id == area.id) {
                return Err(AreasError::Twice(area.id.clone()));
            }
        }
        Ok(a)
    }

    /// The area of id `id`
    pub fn get(&self, id: &str) -> Option<&Area> {
        self.areas.iter().find(|a| a.id == id)
    }

    /// The file's text
    pub fn render(&self) -> String {
        let mut s = String::from(
            "# The index's title and intro, and the areas in the index's order. Each area's features are files in\n\
             # features/<area in lower case>/; `spl features index` writes FEATURES.md from them.\n",
        );
        let _ = writeln!(s, "title = {}", toml_str(&self.title));
        if !self.intro.is_empty() {
            let _ = writeln!(s, "intro = {}", toml_str(&self.intro));
        }
        for a in &self.areas {
            let _ = write!(
                s,
                "\n[[area]]\nid = {}\ntitle = {}\n",
                toml_str(&a.id),
                toml_str(&a.title)
            );
        }
        s
    }
}

/// A TOML string: basic, or multi-line basic when it holds line breaks
fn toml_str(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    if s.contains('\n') {
        format!("\"\"\"\n{escaped}\"\"\"")
    } else {
        format!("\"{escaped}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_reads_and_writes_back() {
        let a = Areas {
            title: "X features".to_owned(),
            intro: "What X does.\n\nMore \"quoted\".\n".to_owned(),
            areas: vec![
                Area {
                    id: "PLAT".to_owned(),
                    title: "Platform".to_owned(),
                },
                Area {
                    id: "I2C".to_owned(),
                    title: "I2C".to_owned(),
                },
            ],
        };
        assert_eq!(Areas::parse(&a.render()).unwrap(), a);
        assert_eq!(a.areas[1].folder(), "features/i2c");
    }

    #[test]
    fn bad_files_say_why() {
        let err = |t: &str| Areas::parse(t).unwrap_err().to_string();
        assert!(
            err("title = \"x\"\n[[area]]\nid = \"plat\"\ntitle = \"p\"\n").contains("area `plat`")
        );
        assert!(err("title = \"x\"\n[[area]]\nid = \"A\"\ntitle = \"p\"\n[[area]]\nid = \"A\"\ntitle = \"q\"\n").contains("twice"));
        assert!(err("title = \"x\"\nowner = 1\n").contains("owner"));
    }
}
