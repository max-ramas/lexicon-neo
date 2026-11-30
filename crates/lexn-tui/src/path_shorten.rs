//! Status-bar path shortening so chrome statuses stay visible.

/// Shorten `path` to at most `max_chars` display columns (Unicode chars).
/// Prefers keeping the filename; elides from the left with a leading `…`.
pub fn shorten_path(path: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max_chars {
        return path.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    // Keep tail (filename-heavy); drop head.
    let keep = max_chars - 1;
    let tail: String = chars[chars.len().saturating_sub(keep)..].iter().collect();
    format!("…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_unchanged() {
        assert_eq!(shorten_path("a/b.md", 20), "a/b.md");
    }

    #[test]
    fn long_keeps_tail() {
        let p = "/Users/ramas/dev/rms-switcher/deep/nested/README.md";
        let s = shorten_path(p, 24);
        assert!(s.starts_with('…'));
        assert!(s.ends_with("README.md"));
        assert!(s.chars().count() <= 24);
    }
}
