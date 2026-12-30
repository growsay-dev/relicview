//! Links out of the app: where to report a bug, and ways to support RelicView.

use relicview_core::update::InstallKind;

/// The project's GitHub page.
const REPOSITORY: &str = "https://github.com/growsay-dev/relicview";

/// Every reported bug and feature request.
pub fn issues_page() -> String {
    format!("{REPOSITORY}/issues")
}

/// A new GitHub issue with its text filled in: headings to answer, and the version and
/// system, which every bug report needs. Nothing is sent until the user submits it on
/// GitHub.
pub fn new_bug_report(install_kind: &InstallKind) -> String {
    let body = format!(
        "**What happened?**\n\n\n\
         **What did you expect to happen?**\n\n\n\
         **How can it be made to happen again?**\n\n\n\
         ---\n{}\nSystem: {} {}\n",
        install_kind.version_line(),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    format!(
        "{REPOSITORY}/issues/new?labels=bug&body={}",
        percent_encode(&body)
    )
}

/// A way to support RelicView, shown in Settings.
pub struct SupportLink {
    /// The button's text, e.g. "Donate on Ko-Fi".
    pub name: &'static str,
    pub url: &'static str,
}

/// Ways to support RelicView. While this is empty, Settings doesn't show its "Support
/// RelicView" section.
pub const SUPPORT_LINKS: &[SupportLink] = &[SupportLink {
    name: "Donate on Ko-Fi",
    url: "https://ko-fi.com/growsaydev",
}];

/// Make `text` safe to put in a URL's query: every byte other than a letter, digit or
/// `-_.~` becomes `%XX`.
fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_text_is_percent_encoded() {
        assert_eq!(percent_encode("a b&c=d\né"), "a%20b%26c%3Dd%0A%C3%A9");
        assert_eq!(percent_encode("v0.5.0-x_y~"), "v0.5.0-x_y~");
    }

    #[test]
    fn a_bug_report_names_the_version() {
        let url = new_bug_report(&InstallKind::Development);
        assert!(url.starts_with("https://github.com/growsay-dev/relicview/issues/new?"));
        let version = percent_encode(&InstallKind::Development.version_line());
        assert!(url.contains(&version));
    }
}
