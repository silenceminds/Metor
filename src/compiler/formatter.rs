// src/compiler/formatter.rs
//! Canonical formatter for Metor (.mtr) source files.
//! Normalizes indentation, brace spacing, and trailing whitespace while preserving strings/comments.

pub fn format_source(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 64);
    let mut indent: usize = 0;
    let mut prev_blank = false;

    for raw_line in input.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if !prev_blank && !out.is_empty() {
                out.push('\n');
                prev_blank = true;
            }
            continue;
        }
        prev_blank = false;

        // Dedent before a leading closing brace
        if trimmed.starts_with('}') && indent > 0 {
            indent -= 1;
        }

        for _ in 0..indent {
            out.push_str("    ");
        }
        out.push_str(trimmed);
        out.push('\n');

        // Count net brace change outside string literals and line comments
        let (opens, closes) = count_braces_outside_strings(trimmed);
        let leading_close = usize::from(trimmed.starts_with('}'));
        if opens > closes.saturating_sub(leading_close) {
            indent += opens - closes.saturating_sub(leading_close);
        } else {
            indent = indent.saturating_sub(closes.saturating_sub(leading_close) - opens);
        }
    }

    out
}

fn count_braces_outside_strings(line: &str) -> (usize, usize) {
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut in_str = false;
    let mut escape = false;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            break;
        } else if c == '"' {
            in_str = true;
        } else if c == '{' {
            opens += 1;
        } else if c == '}' {
            closes += 1;
        }
        i += 1;
    }
    (opens, closes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_indented_component() {
        let ugly = "component A {\npub fn hi(): str {\nreturn \"x}\"\n}\n}\n";
        let pretty = format_source(ugly);
        assert!(pretty.contains("    pub fn hi(): str {\n        return \"x}\"\n    }\n"));
    }
}
