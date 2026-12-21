#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Frontmatter {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Parse the simple `key: value` frontmatter between leading `---` fences.
/// Deliberately not a YAML parser: skills in the wild use plain scalars for
/// name/description, and a small auditable parser fails closed (returns
/// defaults) on anything fancier instead of guessing.
pub fn parse(text: &str) -> Frontmatter {
    // Tolerate a UTF-8 BOM; require a closing fence, otherwise the whole
    // document body would be scanned for `name:`-looking lines.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Frontmatter::default();
    }
    let mut fm = Frontmatter::default();
    let mut closed = false;
    let lines: Vec<&str> = lines.collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        i += 1;
        if line.trim() == "---" || line.trim() == "..." {
            closed = true;
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            let mut value = value.trim().to_string();
            // YAML block scalars (`description: >` folded, `|` literal):
            // collect the following indented lines instead of recording
            // the indicator itself as the description.
            if matches!(value.as_str(), ">" | "|" | ">-" | "|-" | ">+" | "|+") {
                let folded = value.starts_with('>');
                let mut parts: Vec<String> = Vec::new();
                while i < lines.len() {
                    let next = lines[i];
                    if next.trim().is_empty() {
                        i += 1;
                        continue;
                    }
                    if next.starts_with([' ', '\t']) {
                        parts.push(next.trim().to_string());
                        i += 1;
                    } else {
                        break;
                    }
                }
                value = parts.join(if folded { " " } else { "\n" });
            }
            let value = value
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string();
            if value.is_empty() {
                continue;
            }
            // First occurrence wins; later duplicates cannot override.
            // Values are length-capped so a hostile skill cannot bloat
            // the lockfile or terminal output.
            match key.trim() {
                "name" if fm.name.is_none() => fm.name = Some(value.chars().take(128).collect()),
                "description" if fm.description.is_none() => {
                    fm.description = Some(value.chars().take(1024).collect())
                }
                _ => {}
            }
        }
    }
    if closed {
        fm
    } else {
        Frontmatter::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_name_and_description() {
        let fm = parse("---\nname: demo\ndescription: \"Use when testing.\"\n---\n# Hi\n");
        assert_eq!(fm.name.as_deref(), Some("demo"));
        assert_eq!(fm.description.as_deref(), Some("Use when testing."));
    }

    #[test]
    fn no_frontmatter_is_defaults() {
        assert_eq!(parse("# Just a heading\n"), Frontmatter::default());
        assert_eq!(parse(""), Frontmatter::default());
    }

    #[test]
    fn unterminated_frontmatter_is_ignored() {
        // Without a closing fence, body lines must not be read as metadata.
        let fm = parse("---\nname: partial\n");
        assert_eq!(fm, Frontmatter::default());
    }

    #[test]
    fn duplicate_keys_first_wins_and_bom_tolerated() {
        let fm = parse("\u{feff}---\nname: first\nname: second\n---\n");
        assert_eq!(fm.name.as_deref(), Some("first"));
    }
}
