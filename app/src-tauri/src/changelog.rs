//! The release notes shipped with this build (CHANGELOG.md, Keep a Changelog format).

pub const TEXT: &str = include_str!("../../../CHANGELOG.md");

/// The body of the `## [version]` section, without its heading.
pub fn section(version: &str) -> Option<String> {
    section_in(TEXT, version)
}

pub fn section_in(text: &str, version: &str) -> Option<String> {
    let v = version.trim_start_matches('v');
    let mut out: Option<Vec<&str>> = None;
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            if out.is_some() {
                break;
            }
            let name = h.trim().trim_start_matches('[').split([']', ' ']).next().unwrap_or("").trim_start_matches('v');
            if name == v {
                out = Some(Vec::new());
            }
            continue;
        }
        if let Some(o) = out.as_mut() {
            o.push(line);
        }
    }
    out.map(|l| l.join("\n").trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_version_section() {
        let t = "# Changelog\n\n## [Unreleased]\n\n- wip\n\n## [1.2.0] - 2027-01-01\n\n### Added\n- a\n\n## [1.1.0]\n- b\n";
        assert_eq!(section_in(t, "1.2.0").unwrap(), "### Added\n- a");
        assert_eq!(section_in(t, "v1.1.0").unwrap(), "- b");
        assert!(section_in(t, "9.9.9").is_none());
    }

    #[test]
    fn the_shipped_changelog_describes_this_version() {
        assert!(section(env!("CARGO_PKG_VERSION")).is_some(), "CHANGELOG.md needs a section for {}", env!("CARGO_PKG_VERSION"));
    }
}
