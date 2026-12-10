//! Vorbild: linkify-it 5.0.2 (index.mjs, lib/re.mjs) mit den Standardoptionen, wie markdown-it 14
//! sie benutzt (`fuzzyLink: true, fuzzyEmail: true, fuzzyIP: false`, Standard-Schemas und -TLDs).
//!
//! Die Regex-Quellen sind 1:1 uebernommen; Unterschiede der Regex-Dialekte werden ersetzt:
//! JS `.` -> `[^\n\r  ]`, `\d` -> `[0-9]`, uc.micro `Any/Cc/Z/P` -> Unicode-Klassen.

use fancy_regex::Regex;
use std::sync::OnceLock;

/// Treffer (`Match`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub schema: String,
    pub index: usize,
    pub last_index: usize,
    pub raw: String,
    pub text: String,
    pub url: String,
}

struct Re {
    http: Regex,
    no_http: Regex,
    mailto: Regex,
    email_fuzzy: Regex,
    link_no_ip_fuzzy: Regex,
    host_fuzzy_test: Regex,
    schema_test: Regex,
    schema_at_start: Regex,
    pretest: Regex,
}

const DOT: &str = r"[^\n\r\x{2028}\x{2029}]";

fn re() -> &'static Re {
    static RE: OnceLock<Re> = OnceLock::new();
    RE.get_or_init(build)
}

fn build() -> Re {
    let src_any = r"[\s\S]";
    let src_cc = r"[\x00-\x1F\x7F-\x9F]";
    let src_z = r"\p{Z}";
    let src_p = r"\p{P}";
    let src_zpcc = format!("{src_z}|{src_p}|{src_cc}");
    let src_zcc = format!("{src_z}|{src_cc}");
    let text_separators = "[><\u{ff5c}]";
    let src_pseudo_letter = format!("(?:(?!{text_separators}|{src_zpcc}){src_any})");
    let src_auth = format!("(?:(?:(?!{src_zcc}|[@/\\[\\]()]){DOT}){{1,50}}@)?");
    let src_port = r"(?::(?:6(?:[0-4][0-9]{3}|5(?:[0-4][0-9]{2}|5(?:[0-2][0-9]|3[0-5])))|[1-5]?[0-9]{1,4}))?";
    let src_host_terminator =
        format!("(?=$|{text_separators}|{src_zpcc})(?!-|_|:[0-9]|\\.-|\\.(?!$|{src_zpcc}))");
    let src_path = format!(
        "(?:[/?#](?:(?!{zcc}|{ts}|[()\\[\\]{{}}.,\"'?!\\-;]){DOT}|\\[(?:(?!{zcc}|\\]){DOT})*\\]|\\((?:(?!{zcc}|[)]){DOT})*\\)|\\{{(?:(?!{zcc}|[}}]){DOT})*\\}}|\"(?:(?!{zcc}|[\"]){DOT})+\"|'(?:(?!{zcc}|[']){DOT})+'|'(?={pl}|[-])|\\.{{2,}}[a-zA-Z0-9%/&]|\\.(?!{zcc}|[.]|$)|\\-+|,(?!{zcc}|$)|;(?!{zcc}|$)|!+(?!{zcc}|[!]|$)|\\?(?!{zcc}|[?]|$))+|/)?",
        zcc = src_zcc,
        ts = text_separators,
        pl = src_pseudo_letter,
    );
    let src_email_name = r#"[\-;:&=+$,.a-zA-Z0-9_][\-;:&=+$,".a-zA-Z0-9_]{0,63}"#;
    let src_xn = r"xn--[a-z0-9\-]{1,59}";
    let src_domain_root = format!("(?:{src_xn}|{src_pseudo_letter}{{1,63}})");
    let src_domain = format!(
        "(?:{src_xn}|(?:{pl})|(?:{pl}(?:-|{pl}){{0,61}}{pl}))",
        pl = src_pseudo_letter
    );
    let src_host = format!("(?:(?:(?:{src_domain})\\.)*{src_domain})");
    let tlds_2ch = "a[cdefgilmnoqrstuwxz]|b[abdefghijmnorstvwyz]|c[acdfghiklmnoruvwxyz]|d[ejkmoz]|e[cegrstu]|f[ijkmor]|g[abdefghilmnpqrstuwy]|h[kmnrtu]|i[delmnoqrst]|j[emop]|k[eghimnprwyz]|l[abcikrstuvy]|m[acdeghklmnopqrstuvwxyz]|n[acefgilopruz]|om|p[aefghklmnrstwy]|qa|r[eosuw]|s[abcdeghijklmnortuvxyz]|t[cdfghjklmnortvwz]|u[agksyz]|v[aceginu]|w[fs]|y[et]|z[amw]";
    let src_tlds = format!("biz|com|edu|gov|net|org|pro|web|xxx|aero|asia|coop|info|museum|name|shop|рф|{tlds_2ch}|{src_xn}");
    let src_ip4 = r"(?:(25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\.){3}(25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)";
    let tpl_host_fuzzy = format!("(?:{src_ip4}|(?:(?:(?:{src_domain})\\.)+(?:{src_tlds})))");
    let _ = tpl_host_fuzzy;
    let host_no_ip_fuzzy = format!("(?:(?:(?:{src_domain})\\.)+(?:{src_tlds}))");
    let src_host_strict = format!("{src_host}{src_host_terminator}");
    let tpl_host_fuzzy_strict = format!("(?:{src_ip4}|(?:(?:(?:{src_domain})\\.)+(?:{src_tlds}))){src_host_terminator}");
    let src_host_port_strict = format!("{src_host}{src_port}{src_host_terminator}");
    let host_port_no_ip_fuzzy_strict = format!("{host_no_ip_fuzzy}{src_port}{src_host_terminator}");
    let host_fuzzy_test = format!("localhost|www\\.|\\.[0-9]{{1,3}}\\.|(?:\\.(?:{src_tlds})(?:{src_zpcc}|>|$))");
    let email_fuzzy = format!("(^|{text_separators}|\"|\\(|{src_zcc})({src_email_name}@{tpl_host_fuzzy_strict})");
    let link_no_ip_fuzzy = format!(
        "(^|(?![.:/\\-_@])(?:[$+<=>^`|\u{ff5c}]|{src_zpcc}))((?![$+<=>^`|\u{ff5c}]){host_port_no_ip_fuzzy_strict}{src_path})"
    );
    let slist = "http:|https:|ftp:|//|mailto:";
    let schema_search = format!("(^|(?!_)(?:[><\u{ff5c}]|{src_zpcc}))({slist})");
    let mk = |s: &str| Regex::new(&format!("(?i){s}")).unwrap_or_else(|e| panic!("linkify regex: {e}"));
    Re {
        http: mk(&format!("^//{src_auth}{src_host_port_strict}{src_path}")),
        no_http: mk(&format!(
            "^{src_auth}(?:localhost|(?:(?:{src_domain})\\.)+{src_domain_root}){src_port}{src_host_terminator}{src_path}"
        )),
        mailto: mk(&format!("^{src_email_name}@{src_host_strict}")),
        email_fuzzy: mk(&email_fuzzy),
        link_no_ip_fuzzy: mk(&link_no_ip_fuzzy),
        host_fuzzy_test: mk(&host_fuzzy_test),
        schema_test: mk(&schema_search),
        schema_at_start: mk(&format!("^{schema_search}")),
        pretest: mk(&format!("({schema_search})|({host_fuzzy_test})|@")),
    }
}

fn is_match(re: &Regex, text: &str) -> bool {
    re.is_match(text).unwrap_or(false)
}

/// Laenge des Treffers von `re` am Anfang von `tail` (0 = keiner)
fn match_len(re: &Regex, tail: &str) -> usize {
    match re.find(tail) {
        Ok(Some(m)) => m.end(),
        _ => 0,
    }
}

/// `testSchemaAt`/`validate`
fn test_schema_at(text: &str, schema: &str, pos: usize) -> usize {
    let r = re();
    let tail = &text[pos..];
    match schema.to_lowercase().as_str() {
        "http:" | "https:" | "ftp:" => match_len(&r.http, tail),
        "//" => {
            let n = match_len(&r.no_http, tail);
            if n > 0 {
                let b = text.as_bytes();
                if pos >= 3 && (b[pos - 3] == b':' || b[pos - 3] == b'/') {
                    return 0;
                }
            }
            n
        }
        "mailto:" => match_len(&r.mailto, tail),
        _ => 0,
    }
}

fn normalize(m: &mut Match) {
    if m.schema.is_empty() {
        m.url = format!("http://{}", m.url);
    }
    if m.schema == "mailto:" && !m.url.to_lowercase().starts_with("mailto:") {
        m.url = format!("mailto:{}", m.url);
    }
}

fn make_match(text: &str, schema: &str, index: usize, last_index: usize) -> Match {
    let raw = text[index..last_index].to_string();
    let mut m = Match {
        schema: schema.to_lowercase(),
        index,
        last_index,
        raw: raw.clone(),
        text: raw.clone(),
        url: raw,
    };
    normalize(&mut m);
    m
}

/// Alle Treffer eines globalen Regex: (Startindex, Laenge Gruppe 1, Ende, Gruppe 2)
fn global(re: &Regex, text: &str) -> Vec<(usize, usize, usize, String)> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos <= text.len() {
        let Ok(Some(c)) = re.captures_from_pos(text, pos) else { break };
        let m0 = c.get(0).expect("Gruppe 0");
        let g1 = c.get(1).map_or(0, |g| g.end() - g.start());
        let g2 = c.get(2).map_or(String::new(), |g| g.as_str().to_string());
        out.push((m0.start(), g1, m0.end(), g2));
        pos = if m0.end() > m0.start() { m0.end() } else { m0.end() + 1 };
        while pos < text.len() && !text.is_char_boundary(pos) {
            pos += 1;
        }
    }
    out
}

/// `pretest`
pub fn pretest(text: &str) -> bool {
    is_match(&re().pretest, text)
}

/// `test`
pub fn test(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let r = re();
    if is_match(&r.schema_test, text) {
        for (_, _, end, schema) in global(&r.schema_test, text) {
            if test_schema_at(text, &schema, end) > 0 {
                return true;
            }
        }
    }
    if is_match(&r.host_fuzzy_test, text) && is_match(&r.link_no_ip_fuzzy, text) {
        return true;
    }
    if text.contains('@') && is_match(&r.email_fuzzy, text) {
        return true;
    }
    false
}

/// `match`: alle Links im Text (leer statt `null`)
pub fn match_all(text: &str) -> Vec<Match> {
    let mut result = Vec::new();
    if text.is_empty() {
        return result;
    }
    let r = re();
    struct Cand {
        schema: String,
        index: usize,
        last_index: usize,
    }
    let mut schemed = Vec::new();
    if is_match(&r.schema_test, text) {
        for (start, g1, end, schema) in global(&r.schema_test, text) {
            let len = test_schema_at(text, &schema, end);
            if len > 0 {
                schemed.push(Cand { schema, index: start + g1, last_index: end + len });
            }
        }
    }
    let fuzzy_link: Vec<Cand> = global(&r.link_no_ip_fuzzy, text)
        .into_iter()
        .map(|(s, g1, e, _)| Cand { schema: String::new(), index: s + g1, last_index: e })
        .collect();
    let fuzzy_email: Vec<Cand> = global(&r.email_fuzzy, text)
        .into_iter()
        .map(|(s, g1, e, _)| Cand { schema: "mailto:".to_string(), index: s + g1, last_index: e })
        .collect();
    let lists = [&schemed, &fuzzy_email, &fuzzy_link];
    let mut idx = [0usize; 3];
    let mut last_index = 0;
    loop {
        // choose(choose(a, b), c)
        let choose = |a: Option<usize>, b: Option<usize>| -> Option<usize> {
            match (a, b) {
                (None, x) | (x, None) => x,
                (Some(a), Some(b)) => {
                    let ca = &lists[a][idx[a]];
                    let cb = &lists[b][idx[b]];
                    if ca.index != cb.index {
                        Some(if ca.index < cb.index { a } else { b })
                    } else {
                        Some(if ca.last_index >= cb.last_index { a } else { b })
                    }
                }
            }
        };
        let avail = |k: usize| if idx[k] < lists[k].len() { Some(k) } else { None };
        let Some(k) = choose(choose(avail(0), avail(1)), avail(2)) else { break };
        let c = &lists[k][idx[k]];
        idx[k] += 1;
        if c.index < last_index {
            continue;
        }
        result.push(make_match(text, &c.schema, c.index, c.last_index));
        last_index = c.last_index;
    }
    result
}

/// `matchAtStart`
pub fn match_at_start(text: &str) -> Option<Match> {
    if text.is_empty() {
        return None;
    }
    let c = re().schema_at_start.captures(text).ok().flatten()?;
    let m0 = c.get(0)?;
    let g1 = c.get(1).map_or(0, |g| g.end() - g.start());
    let schema = c.get(2)?.as_str().to_string();
    let len = test_schema_at(text, &schema, m0.end());
    if len == 0 {
        return None;
    }
    Some(make_match(text, &schema, m0.start() + g1, m0.end() + len))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn findet_links() {
        let m = match_all("siehe www.example.com und https://a.de/x?y=1.");
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].url, "http://www.example.com");
        assert_eq!(m[1].url, "https://a.de/x?y=1");
        let e = match_all("mail an a.b@example.org bitte");
        assert_eq!(e[0].url, "mailto:a.b@example.org");
        assert!(test("example.com"));
        assert!(!test("foo bar"));
        assert!(pretest("x@y"));
        assert_eq!(match_at_start("http://a.de rest").unwrap().url, "http://a.de");
    }
}
