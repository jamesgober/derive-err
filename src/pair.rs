//! Which define-err line this build pairs with.
//!
//! The generated code is written for one define-err line (0.11 for derive-err
//! 0.1). define-err 0.11 has no marker for generated code to name, so this
//! line reads the build's `Cargo.lock`, the nearest one above the crate being
//! compiled, and refuses any other define-err line in words. With no lock, or
//! no define-err in it, nothing is checked. From define-err 0.12 the check is
//! a marker in define-err's support module instead.

use std::path::Path;

/// The supported line, as a version prefix.
const LINE: &str = "0.11.";

/// An error message when the build's define-err is not on the supported line.
pub(crate) fn check() -> Option<String> {
    let dir = std::env::var_os("CARGO_MANIFEST_DIR")?;
    let text = Path::new(&dir)
        .ancestors()
        .find_map(|dir| std::fs::read_to_string(dir.join("Cargo.lock")).ok())?;
    let version = define_err_version(&text)?;
    if version.starts_with(LINE) {
        return None;
    }
    Some(format!(
        "derive-err 0.1 works with define-err 0.11, and this build uses define-err {version}. \
         Pair them: define-err 0.11 with derive-err 0.1, or define-err 0.12 with derive-err 0.2"
    ))
}

/// The version of the `define-err` package in a lock file's text.
fn define_err_version(text: &str) -> Option<&str> {
    let mut in_define_err = false;
    for line in text.lines().map(str::trim) {
        if line == "[[package]]" {
            in_define_err = false;
        } else if line == "name = \"define-err\"" {
            in_define_err = true;
        } else if in_define_err {
            if let Some(version) = line
                .strip_prefix("version = \"")
                .and_then(|rest| rest.strip_suffix('"'))
            {
                return Some(version);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::define_err_version;

    #[test]
    fn test_reads_the_define_err_entry_only() {
        let lock = "version = 4\n\n[[package]]\nname = \"define-err-fixture\"\nversion = \"9.9.9\"\n\n\
                    [[package]]\nname = \"define-err\"\nversion = \"0.11.0\"\nsource = \"registry\"\n";
        assert_eq!(define_err_version(lock), Some("0.11.0"));
        assert_eq!(
            define_err_version("[[package]]\nname = \"other\"\nversion = \"1.0.0\"\n"),
            None
        );
    }
}
