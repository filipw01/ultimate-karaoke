//! A phone's browser for the log, from what it calls itself. Not the whole text: that names the phone's model.

/// "iPhone Safari 18 (iOS 18.2)", "Android Chrome 140".
pub(crate) fn name(agent: &str) -> String {
    let after = |mark: &str| agent.split_once(mark).map(|(_, rest)| rest);
    let system = [("iPhone", "iPhone"), ("iPad", "iPad"), ("Android", "Android"), ("Windows", "Windows")]
        .into_iter()
        .chain([("Mac OS X", "Mac"), ("Linux", "Linux")])
        .find(|(mark, _)| agent.contains(mark))
        .map_or("a device", |(_, name)| name);
    // Each names the ones it is built on too, so the narrowest first.
    let browsers = [
        ("SamsungBrowser/", "Samsung Internet"),
        ("EdgiOS/", "Edge"),
        ("EdgA/", "Edge"),
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("CriOS/", "Chrome"),
        ("FxiOS/", "Firefox"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Version/", "Safari"),
    ];
    let digits = |text: &str| text.chars().take_while(char::is_ascii_digit).collect::<String>();
    let browser = browsers
        .into_iter()
        .find_map(|(mark, name)| Some(format!("{name} {}", digits(after(mark)?))))
        .unwrap_or_else(|| "another browser".into());
    let ios = after(" OS ").filter(|_| matches!(system, "iPhone" | "iPad")).map(|rest| {
        let version: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '_').collect();
        format!(" (iOS {})", version.replace('_', "."))
    });
    format!("{system} {browser}{}", ios.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn the_log_says_which_browser_but_not_which_phone() {
        let iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) \
                      Version/18.2 Mobile/15E148 Safari/604.1";
        assert_eq!(name(iphone), "iPhone Safari 18 (iOS 18.2)");
        let android = "Mozilla/5.0 (Linux; Android 15; SM-S928B) AppleWebKit/537.36 (KHTML, like Gecko) \
                       SamsungBrowser/27.0 Chrome/125.0.0.0 Mobile Safari/537.36";
        assert_eq!(name(android), "Android Samsung Internet 27");
        let chrome =
            "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
        assert_eq!(name(chrome), "Android Chrome 140");
        assert_eq!(name(""), "a device another browser");
    }
}
