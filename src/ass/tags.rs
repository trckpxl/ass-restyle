//! Insertion of ASS override tags into event text.
//!
//! The reference implementation blindly prepends a new `{\...}` block at
//! the very start of the text. This module reproduces that behavior:
//! the block is never placed inside an existing block, and later tags in
//! the text still win over the prepended ones, which preserves the
//! original visuals of the line.

/// Prepends an override block (`\i1`, `\an7`, ...) at the start of the
/// event text, exactly like the reference does.
pub fn prepend_tags(text: &str, tags: &str) -> String {
    if tags.is_empty() {
        return text.to_string();
    }
    format!("{{{tags}}}{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepends_block() {
        assert_eq!(prepend_tags("hello", r"\i1"), r"{\i1}hello");
    }

    #[test]
    fn prepends_before_existing_blocks() {
        assert_eq!(
            prepend_tags(r"{\an7\fad(1,2)}hi", r"\i1"),
            r"{\i1}{\an7\fad(1,2)}hi"
        );
    }

    #[test]
    fn empty_tags_are_a_no_op() {
        assert_eq!(prepend_tags("hi", ""), "hi");
    }

    #[test]
    fn keeps_backslash_n_and_commas() {
        assert_eq!(prepend_tags(r"a\Nb, c", r"\an8"), r"{\an8}a\Nb, c");
    }
}
