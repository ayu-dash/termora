//! Shell-related helpers (quoting/escaping for safe path insertion).

/// Quote a filesystem path for insertion into a POSIX-like shell command line.
///
/// This wraps the value in single quotes and escapes embedded single quotes using
/// the standard `'\''` sequence. The returned string is intended to be inserted as
/// text (not executed) so the shell treats it as a single argument token.
///
/// Note: newline and other control characters are preserved inside the single-quoted
/// string; callers should decide policy for such filenames at higher layers.
pub fn quote_posix_shell_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 2);
    out.push('\'');
    for ch in path.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// Join multiple paths as shell-safe, space-separated arguments for insertion.
pub fn quote_posix_shell_paths<I, S>(paths: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    paths
        .into_iter()
        .map(|p| quote_posix_shell_path(p.as_ref()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{quote_posix_shell_path, quote_posix_shell_paths};

    #[test]
    fn quotes_simple_path() {
        assert_eq!(quote_posix_shell_path("/tmp/file.txt"), "'/tmp/file.txt'");
    }

    #[test]
    fn quotes_spaces_and_special_chars() {
        assert_eq!(
            quote_posix_shell_path("/tmp/a b$`\"\\!.txt"),
            "'/tmp/a b$`\"\\!.txt'"
        );
    }

    #[test]
    fn escapes_single_quotes() {
        assert_eq!(quote_posix_shell_path("a'b"), "'a'\\''b'");
    }

    #[test]
    fn quotes_unicode() {
        assert_eq!(
            quote_posix_shell_path("/tmp/数据 文件.txt"),
            "'/tmp/数据 文件.txt'"
        );
    }

    #[test]
    fn joins_multiple_paths() {
        let joined = quote_posix_shell_paths(["/a b", "/c'd"]);
        assert_eq!(joined, "'/a b' '/c'\\''d'");
    }
}
