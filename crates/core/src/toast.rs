//! What a notification says and shows, taken from its original text (XML).

/// The words in it, one entry for each piece of text that is not empty.
pub fn lines(xml: &str) -> Vec<String> {
    let mut out = vec![];
    // Buttons and fields come after the visible part.
    let mut rest = &xml[..xml.find("</visual").unwrap_or(xml.len())];
    while let Some(i) = rest.find("<text") {
        rest = &rest[i + 5..];
        let Some(end) = end_of_tag(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        if tag.ends_with('/') || !tag.is_empty() && !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(n) = after.find("</text") else { break };
        let words = match after[..n].trim().strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")) {
            Some(t) => t.trim().to_string(),
            None => plain(&after[..n]).trim().to_string(),
        };
        rest = &after[n..];
        if !words.is_empty() {
            // However a file ends its lines, XML has only one way.
            out.push(words.replace("\r\n", "\n"));
        }
    }
    out
}
/// A `>` inside of quotes does not end a tag.
fn end_of_tag(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
        None
    })
}

/// A picture shown beside the words, usually whoever wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: String,
    pub round: bool,
}

/// The picture that stands in for the app's icon, if it is a file on this PC.
pub fn face(xml: &str) -> Option<Face> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..rest.find('>')?];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            let path = file(&attr(tag, "src")?)?;
            return Some(Face { path, round: attr(tag, "hint-crop").is_some_and(|c| c.eq_ignore_ascii_case("circle")) });
        }
    }
    None
}

/// Where a click on it leads, if that is an address anybody can open. Everything else in `launch` is
/// for the program that sent it.
pub fn link(xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<toast")? + 6..];
    let tag = &rest[..end_of_tag(rest)?];
    if !tag.starts_with(char::is_whitespace) || !attr(tag, "activationType")?.eq_ignore_ascii_case("protocol") {
        return None;
    }
    attr(tag, "launch").filter(|l| is_link(l))
}
/// `ms-settings:…` or `https://…`, but no file and nothing that starts a program by its path.
fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    // One letter is a drive.
    let named = scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named && !["file", "shell"].iter().any(|n| scheme.eq_ignore_ascii_case(n))
}

/// The chat of the Claude app a notification is about. The app says nothing about it in the text, but it
/// keeps the notifications of a chat together under the name of that chat.
pub fn claude(sender: &str, group: &str) -> Option<String> {
    let id = group.strip_prefix("session-")?;
    (sender.starts_with("Claude_") && is_name(id)).then(|| format!("claude://claude.ai/epitaxy/{id}"))
}
/// The chat of the Codex app. All a notification has of it is the title, and `index` is the list Codex keeps
/// of its chats, one JSON object on a line. Of several with that title it is the one that was used last.
pub fn codex(sender: &str, title: &str, index: &str) -> Option<String> {
    if !sender.starts_with("OpenAI.Codex_") || title.is_empty() {
        return None;
    }
    let chats = index.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
    let at = |v: &serde_json::Value| v["updated_at"].as_str().unwrap_or("").to_string();
    let chat = chats.filter(|v| v["thread_name"].as_str().is_some_and(|n| n.trim() == title)).max_by_key(at)?;
    chat["id"].as_str().filter(|id| is_name(id)).map(|id| format!("codex://threads/{id}"))
}
/// The Dots of the Codex app write under their own name, which is not in the list of chats. `state` is what the
/// app remembers of its window, the names of the Dots included. There is one address for all of them.
pub fn dots(sender: &str, title: &str, state: &str) -> Option<String> {
    let named = format!("\"display_name\":{}", serde_json::to_string(title).ok()?);
    (sender.starts_with("OpenAI.Codex_") && !title.is_empty() && state.contains(&named)).then(|| "codex://dots".into())
}
/// An address from the settings, where `{tag}` stands for the name the program gave its notification.
/// Programs that are web pages inside have the page in front of that name: `n#https://example.com#name`.
pub fn tagged(address: &str, tag: &str) -> Option<String> {
    let name = tag.rsplit('#').next().filter(|n| is_name(n))?;
    Some(address.replace("{tag}", name)).filter(|l| is_link(l))
}
/// Nothing that could change the meaning of an address it is put into.
fn is_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(name)?;
        at = i + name.len();
        let Some(v) = tag[at..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        if !tag[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let v = &v[1..];
        return Some(plain(&v[..v.find(q)?]));
    }
}
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        // Whatever it is instead stays as it is.
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}
/// `C:\…` or `file:///C:/…`. Whatever would have to be fetched is left alone.
fn file(src: &str) -> Option<String> {
    let p = match src.get(..5) {
        Some(f) if f.eq_ignore_ascii_case("file:") => decode(src[5..].trim_start_matches('/')),
        _ => src.to_string(),
    };
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then_some(p)
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_words() {
        let xml = &r#"<toast launch="a>b"><visual><binding template="ToastGeneric"><text hint-maxLines="1"> Ola &amp; Jan </text><text/><text></text>
            <image src="x"/><group><subgroup><text id='2' lang="a>b">1 &lt; 2 &#380;&#x142;&nbsp;</text></subgroup></group><text><![CDATA[a & b]]></text><text>c{end}d</text></binding></visual>
            <actions><input id="r" type="text"/><action content="x"/><text>no</text></actions></toast>"#
            .replace("{end}", "\r\n");
        assert_eq!(lines(xml), ["Ola & Jan", "1 < 2 żł&nbsp;", "a & b", "c\nd"]);
        for x in ["", "<text", "<text>", "<text>ą", "<texts>a</texts>", "<text a=\"", "<toast><visual/></toast>", "&", "<text>&</text"] {
            assert!(lines(x).iter().all(|l| l == "&"), "{x}");
        }
    }
    #[test]
    fn finds_who_wrote() {
        let f = |p: &str, round| Some(Face { path: p.into(), round });
        assert_eq!(face(r#"<toast><image placement="hero" src="C:\a.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\b &amp; c.png"/></toast>"#), f(r"C:\b & c.png", true));
        assert_eq!(face("<image src='file:///C%3A%5CTemp%5Cz%C4%85b.png' placement = 'appLogoOverride'/>"), f(r"C:\Temp\ząb.png", false));
        assert_eq!(face(r#"<image id="1" placement="appLogoOverride" src="C:\Temp/x"/>"#), f(r"C:\Temp\x", false));
    }
    #[test]
    fn finds_where_a_click_leads() {
        let to = |l: &str| Some(l.to_string());
        assert_eq!(link(r#"<toast activationType="protocol" launch="ms-settings:printers"><visual/></toast>"#), to("ms-settings:printers"));
        assert_eq!(link("<?xml version='1.0'?><toast launch='https://example.com/?a=1&amp;b=>' scenario='reminder' activationType = 'Protocol'/>"), to("https://example.com/?a=1&b=>"));
        for x in [
            "",
            "<toast",
            "<toast>",
            "<toasts activationType=\"protocol\" launch=\"a-b:c\"/>",
            // Only the program itself knows what this means.
            r#"<toast launch="ms-settings:printers"/>"#,
            r#"<toast activationType="foreground" launch="ms-settings:printers"/>"#,
            r#"<toast activationType="protocol"/>"#,
            // A button leads somewhere else than the notification.
            r#"<toast><actions><action activationType="protocol" launch="ms-settings:printers"/></actions></toast>"#,
            // Nothing that would start a program or open a file.
            r#"<toast activationType="protocol" launch=""/>"#,
            r#"<toast activationType="protocol" launch="calc.exe"/>"#,
            r#"<toast activationType="protocol" launch="C:\Windows\notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="\\server\a.exe"/>"#,
            r#"<toast activationType="protocol" launch="File:///C:/Windows/notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="shell:AppsFolder\x"/>"#,
            r#"<toast activationType="protocol" launch=" ms-settings:printers"/>"#,
            r#"<toast activationType="protocol" launch="1a:b"/>"#,
        ] {
            assert_eq!(link(x), None, "{x}");
        }
    }
    #[test]
    fn finds_the_chat() {
        let some = |l: &str| Some(l.to_string());
        assert_eq!(claude("Claude_x!Claude", "session-local_3af0-ad"), some("claude://claude.ai/epitaxy/local_3af0-ad"));
        for (s, g) in [("Claude_x!Claude", "session-"), ("Claude_x!Claude", "group-1"), ("Claude_x!Claude", "session-a/../b"), ("Claude_x!Claude", ""), ("Other", "session-local_1")] {
            assert_eq!(claude(s, g), None, "{s} {g}");
        }
        let index = r#"{"id":"a-1","thread_name":"Trucks","updated_at":"2026-12-02T00:00:00Z"}
            broken
            {"id":"a-2","thread_name":"Trucks","updated_at":"2026-12-03T00:00:00Z"}
            {"id":"a-3","thread_name":"Trucks","updated_at":"2026-12-01T00:00:00Z"}
            {"id":"a?b","thread_name":"Odd","updated_at":"2026-12-01T00:00:00Z"}
            {"thread_name":"None"}"#;
        assert_eq!(codex("OpenAI.Codex_x!App", "Trucks", index), some("codex://threads/a-2"));
        for t in ["", "trucks", "Odd", "None"] {
            assert_eq!(codex("OpenAI.Codex_x!App", t, index), None, "{t}");
        }
        assert_eq!(codex("Other", "Trucks", index), None);
        let state = r#"{"a":{"id":"1","display_name":"Knox \"K\"","color":"gray"},"b":{"display_name":""}}"#;
        assert_eq!(dots("OpenAI.Codex_x!App", "Knox \"K\"", state), some("codex://dots"));
        for (s, t) in [("OpenAI.Codex_x!App", "Knox"), ("OpenAI.Codex_x!App", ""), ("OpenAI.Codex_x!App", "gray"), ("Other", "Knox \"K\"")] {
            assert_eq!(dots(s, t, state), None, "{s} {t}");
        }
        assert_eq!(tagged("chat://post/{tag}", "n#https://example.com#ab1"), some("chat://post/ab1"));
        assert_eq!(tagged("chat://post/{tag}", "ab1"), some("chat://post/ab1"));
        for (a, t) in [("chat://post/{tag}", ""), ("chat://post/{tag}", "n#https://example.com#"), ("chat://post/{tag}", "a b"), (r"C:\a.exe", "ab1"), ("file:///{tag}", "ab1")] {
            assert_eq!(tagged(a, t), None, "{a} {t}");
        }
    }
    #[test]
    fn leaves_the_rest_alone() {
        for x in [
            "",
            "<image",
            "<image >",
            r#"<image src="C:\a.png"/>"#,
            r#"<image placement="appLogoOverride" src="https://example.com/a.png"/>"#,
            r#"<image placement="appLogoOverride" src="ms-appx:///a.png"/>"#,
            r#"<image placement="appLogoOverride" src="\\server\a.png"/>"#,
            r#"<image placement="appLogoOverride" xsrc="C:\a.png"/>"#,
            "<image placement=\"appLogoOverride\" src=\"ą",
        ] {
            assert_eq!(face(x), None, "{x}");
        }
    }
}
