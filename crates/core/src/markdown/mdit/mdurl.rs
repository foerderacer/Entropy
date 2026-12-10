//! Vorbild: mdurl 2.0 (lib/parse.mjs, format.mjs, encode.mjs, decode.mjs), punycode.js 2.3
//! (toASCII/toUnicode) und `normalizeLink`/`normalizeLinkText` aus markdown-it 14.3.2 lib/index.mjs.

use super::common::{byte_at, js_trim};

// ---------------------------------------------------------------- encode

/// `mdurl.encode.defaultChars`
pub const ENCODE_DEFAULT_CHARS: &str = ";/?:@&=+$,-_.!~*'()#";
/// `mdurl.decode.defaultChars`
pub const DECODE_DEFAULT_CHARS: &str = ";/?:@&=+$,#";

/// `mdurl.encode(string, exclude, keepEscaped = true)`
pub fn encode(s: &str, exclude: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        let code = b[i];
        if code == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            out.push_str(&s[i..i + 3]);
            i += 3;
            continue;
        }
        if code < 128 {
            let ch = code as char;
            if ch.is_ascii_alphanumeric() || exclude.as_bytes().contains(&code) {
                out.push(ch);
            } else {
                out.push_str(&format!("%{code:02X}"));
            }
            i += 1;
            continue;
        }
        // encodeURIComponent eines Nicht-ASCII-Zeichens
        let c = super::common::char_at(s, i).unwrap_or('\u{FFFD}');
        let mut buf = [0u8; 4];
        for byte in c.encode_utf8(&mut buf).bytes() {
            out.push_str(&format!("%{byte:02X}"));
        }
        i += c.len_utf8();
    }
    out
}

// ---------------------------------------------------------------- decode

fn hex2(s: &[u8], i: usize) -> Option<u32> {
    let h = std::str::from_utf8(s.get(i..i + 2)?).ok()?;
    u32::from_str_radix(h, 16).ok()
}

/// `mdurl.decode(string, exclude)`
pub fn decode(s: &str, exclude: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        // (%[a-f0-9]{2})+
        if b[i] == b'%' && i + 2 < b.len() + 0 && hex2(b, i + 1).is_some() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            let start = i;
            let mut end = i;
            while end + 2 < b.len() && b[end] == b'%' && b[end + 1].is_ascii_hexdigit() && b[end + 2].is_ascii_hexdigit() {
                end += 3;
            }
            out.push_str(&decode_seq(&s[start..end], exclude));
            i = end;
            continue;
        }
        let l = super::common::char_len_at(s, i);
        out.push_str(&s[i..i + l]);
        i += l;
    }
    out
}

fn decode_seq(seq: &str, exclude: &str) -> String {
    let s = seq.as_bytes();
    let l = s.len();
    let mut result = String::new();
    let mut i = 0;
    while i < l {
        let b1 = hex2(s, i + 1).unwrap_or(0);
        if b1 < 0x80 {
            if exclude.as_bytes().contains(&(b1 as u8)) {
                result.push_str(&format!("%{b1:02X}"));
            } else {
                result.push(b1 as u8 as char);
            }
            i += 3;
            continue;
        }
        if (b1 & 0xE0) == 0xC0 && i + 3 < l {
            let b2 = hex2(s, i + 4).unwrap_or(0);
            if (b2 & 0xC0) == 0x80 {
                let chr = ((b1 << 6) & 0x7C0) | (b2 & 0x3F);
                if chr < 0x80 {
                    result.push_str("\u{fffd}\u{fffd}");
                } else {
                    result.push(char::from_u32(chr).unwrap_or('\u{fffd}'));
                }
                i += 6;
                continue;
            }
        }
        if (b1 & 0xF0) == 0xE0 && i + 6 < l {
            let b2 = hex2(s, i + 4).unwrap_or(0);
            let b3 = hex2(s, i + 7).unwrap_or(0);
            if (b2 & 0xC0) == 0x80 && (b3 & 0xC0) == 0x80 {
                let chr = ((b1 << 12) & 0xF000) | ((b2 << 6) & 0xFC0) | (b3 & 0x3F);
                if chr < 0x800 || (0xD800..=0xDFFF).contains(&chr) {
                    result.push_str("\u{fffd}\u{fffd}\u{fffd}");
                } else {
                    result.push(char::from_u32(chr).unwrap_or('\u{fffd}'));
                }
                i += 9;
                continue;
            }
        }
        if (b1 & 0xF8) == 0xF0 && i + 9 < l {
            let b2 = hex2(s, i + 4).unwrap_or(0);
            let b3 = hex2(s, i + 7).unwrap_or(0);
            let b4 = hex2(s, i + 10).unwrap_or(0);
            if (b2 & 0xC0) == 0x80 && (b3 & 0xC0) == 0x80 && (b4 & 0xC0) == 0x80 {
                let chr = ((b1 << 18) & 0x1C0000) | ((b2 << 12) & 0x3F000) | ((b3 << 6) & 0xFC0) | (b4 & 0x3F);
                if !(0x10000..=0x10FFFF).contains(&chr) {
                    result.push_str("\u{fffd}\u{fffd}\u{fffd}\u{fffd}");
                } else {
                    result.push(char::from_u32(chr).unwrap_or('\u{fffd}'));
                }
                i += 12;
                continue;
            }
        }
        result.push('\u{fffd}');
        i += 3;
    }
    result
}

// ---------------------------------------------------------------- parse / format

#[derive(Default, Debug, Clone)]
pub struct Url {
    pub protocol: Option<String>,
    pub slashes: bool,
    pub auth: Option<String>,
    pub port: Option<String>,
    pub hostname: Option<String>,
    pub hash: Option<String>,
    pub search: Option<String>,
    pub pathname: Option<String>,
}

const NON_HOST_CHARS: &[u8] = &[
    b'%', b'/', b'?', b';', b'#', b'\'', b'{', b'}', b'|', b'\\', b'^', b'`', b'<', b'>', b'"', b'`', b' ', b'\r',
    b'\n', b'\t',
];
const HOST_ENDING_CHARS: &[u8] = &[b'/', b'?', b'#'];

fn is_hostless(p: &str) -> bool {
    matches!(p, "javascript" | "javascript:")
}
fn is_slashed(p: &str) -> bool {
    matches!(p, "http" | "https" | "ftp" | "gopher" | "file" | "http:" | "https:" | "ftp:" | "gopher:" | "file:")
}

fn is_host_part_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '-')
}

/// `^[+a-z0-9A-Z_-]{0,63}$`
fn host_part_ok(part: &str) -> bool {
    part.encode_utf16().count() <= 63 && part.chars().all(is_host_part_char)
}

fn is_js_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `simplePathPattern = /^(\/\/?(?!\/)[^\?\s]*)(\?[^\s]*)?$/`
fn simple_path(rest: &str) -> Option<(String, Option<String>)> {
    let b = rest.as_bytes();
    if b.first() != Some(&b'/') {
        return None;
    }
    let mut i = 1;
    if b.get(1) == Some(&b'/') {
        i = 2;
    }
    if b.get(i) == Some(&b'/') {
        return None;
    }
    let mut chars = rest[i..].char_indices();
    let mut path_end = rest.len();
    let mut search: Option<String> = None;
    while let Some((j, c)) = chars.next() {
        if super::common::is_js_space(c) {
            return None;
        }
        if c == '?' {
            path_end = i + j;
            let s = &rest[i + j..];
            if s.chars().any(super::common::is_js_space) {
                return None;
            }
            search = Some(s.to_string());
            break;
        }
    }
    Some((rest[..path_end].to_string(), search.filter(|s| !s.is_empty())))
}

/// `mdurl.parse(url, slashesDenoteHost)`
pub fn parse(url: &str, slashes_denote_host: bool) -> Url {
    let mut u = Url::default();
    let mut rest: String = js_trim(url).to_string();

    if !slashes_denote_host && !url.contains('#') {
        if let Some((path, search)) = simple_path(&rest) {
            u.pathname = Some(path);
            if search.is_some() {
                u.search = search;
            }
            return u;
        }
    }

    // ^([a-z0-9.+-]+:)  (i)
    let mut proto: Option<String> = None;
    let mut lower_proto = String::new();
    {
        let b = rest.as_bytes();
        let mut j = 0;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || matches!(b[j], b'.' | b'+' | b'-')) {
            j += 1;
        }
        if j > 0 && b.get(j) == Some(&b':') {
            let p = rest[..=j].to_string();
            lower_proto = p.to_lowercase();
            u.protocol = Some(p.clone());
            rest = rest[j + 1..].to_string();
            proto = Some(p);
        }
    }

    // /^\/\/[^@\/]+@[^@\/]+/
    let auth_like = {
        let b = rest.as_bytes();
        if b.starts_with(b"//") {
            let mut j = 2;
            while j < b.len() && b[j] != b'@' && b[j] != b'/' {
                j += 1;
            }
            j > 2 && b.get(j) == Some(&b'@') && b.get(j + 1).is_some_and(|c| *c != b'@' && *c != b'/')
        } else {
            false
        }
    };
    let mut slashes = false;
    if slashes_denote_host || proto.is_some() || auth_like {
        slashes = rest.starts_with("//");
        if slashes && !(proto.as_deref().is_some_and(is_hostless)) {
            rest = rest[2..].to_string();
            u.slashes = true;
        }
    }

    let proto_hostless = proto.as_deref().is_some_and(is_hostless);
    let proto_slashed = proto.as_deref().is_some_and(is_slashed);
    if !proto_hostless && (slashes || (proto.is_some() && !proto_slashed)) {
        let mut host_end: Option<usize> = None;
        for c in HOST_ENDING_CHARS {
            if let Some(hec) = rest.bytes().position(|x| x == *c) {
                if host_end.is_none_or(|h| hec < h) {
                    host_end = Some(hec);
                }
            }
        }
        let at_sign = match host_end {
            None => rest.rfind('@'),
            Some(he) => rest[..(he + 1).min(rest.len())].rfind('@'),
        };
        if let Some(at) = at_sign {
            u.auth = Some(rest[..at].to_string());
            rest = rest[at + 1..].to_string();
        }
        let mut host_end: Option<usize> = None;
        for c in NON_HOST_CHARS {
            if let Some(hec) = rest.bytes().position(|x| x == *c) {
                if host_end.is_none_or(|h| hec < h) {
                    host_end = Some(hec);
                }
            }
        }
        let mut host_end = host_end.unwrap_or(rest.len());
        if host_end > 0 && rest.as_bytes()[host_end - 1] == b':' {
            host_end -= 1;
        }
        let host = rest[..host_end].to_string();
        rest = rest[host_end..].to_string();
        parse_host(&mut u, &host);
        let mut hostname = u.hostname.clone().unwrap_or_default();
        let ipv6 = hostname.starts_with('[') && hostname.ends_with(']');
        if !ipv6 {
            let hostparts: Vec<String> = hostname.split('.').map(str::to_string).collect();
            for (i, part) in hostparts.iter().enumerate() {
                if part.is_empty() {
                    continue;
                }
                if !host_part_ok(part) {
                    let mut newpart = String::new();
                    for c in part.chars() {
                        if (c as u32) > 127 {
                            for _ in 0..c.len_utf16() {
                                newpart.push('x');
                            }
                        } else {
                            newpart.push(c);
                        }
                    }
                    if !host_part_ok(&newpart) {
                        let mut valid_parts: Vec<String> = hostparts[..i].to_vec();
                        let mut not_host: Vec<String> = hostparts[i + 1..].to_vec();
                        // ^([+a-z0-9A-Z_-]{0,63})(.*)$
                        let mut cut = 0;
                        let mut n16 = 0;
                        for (j, c) in part.char_indices() {
                            if !is_host_part_char(c) || n16 >= 63 {
                                cut = j;
                                break;
                            }
                            n16 += 1;
                            cut = j + c.len_utf8();
                        }
                        let tail = &part[cut..];
                        if !tail.chars().any(is_js_line_terminator) {
                            valid_parts.push(part[..cut].to_string());
                            not_host.insert(0, tail.to_string());
                        }
                        if !not_host.is_empty() {
                            rest = not_host.join(".") + &rest;
                        }
                        hostname = valid_parts.join(".");
                        break;
                    }
                }
            }
        }
        if hostname.encode_utf16().count() > 255 {
            hostname = String::new();
        }
        if ipv6 {
            hostname = hostname[1..hostname.len() - 1].to_string();
        }
        u.hostname = Some(hostname);
    }

    if let Some(hash) = rest.find('#') {
        u.hash = Some(rest[hash..].to_string());
        rest.truncate(hash);
    }
    if let Some(qm) = rest.find('?') {
        u.search = Some(rest[qm..].to_string());
        rest.truncate(qm);
    }
    if !rest.is_empty() {
        u.pathname = Some(rest);
    }
    if is_slashed(&lower_proto) && u.hostname.as_deref().is_some_and(|h| !h.is_empty()) && u.pathname.is_none() {
        u.pathname = Some(String::new());
    }
    u
}

fn parse_host(u: &mut Url, host: &str) {
    let mut host = host.to_string();
    // /:[0-9]*$/
    let b = host.as_bytes();
    let mut j = b.len();
    while j > 0 && b[j - 1].is_ascii_digit() {
        j -= 1;
    }
    if j > 0 && b[j - 1] == b':' {
        let port = host[j - 1..].to_string();
        if port != ":" {
            u.port = Some(port[1..].to_string());
        }
        host.truncate(j - 1);
    }
    if !host.is_empty() {
        u.hostname = Some(host);
    }
}

/// `mdurl.format(url)`
pub fn format(u: &Url) -> String {
    let mut r = String::new();
    r.push_str(u.protocol.as_deref().unwrap_or(""));
    if u.slashes {
        r.push_str("//");
    }
    if let Some(a) = u.auth.as_deref().filter(|a| !a.is_empty()) {
        r.push_str(a);
        r.push('@');
    }
    let h = u.hostname.as_deref().unwrap_or("");
    if h.contains(':') {
        r.push('[');
        r.push_str(h);
        r.push(']');
    } else {
        r.push_str(h);
    }
    if let Some(p) = u.port.as_deref().filter(|p| !p.is_empty()) {
        r.push(':');
        r.push_str(p);
    }
    r.push_str(u.pathname.as_deref().unwrap_or(""));
    r.push_str(u.search.as_deref().unwrap_or(""));
    r.push_str(u.hash.as_deref().unwrap_or(""));
    r
}

// ---------------------------------------------------------------- punycode

const BASE: u32 = 36;
const T_MIN: u32 = 1;
const T_MAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
const INITIAL_N: u32 = 128;
const MAX_INT: u32 = 0x7FFF_FFFF;

fn adapt(delta: u32, num_points: u32, first_time: bool) -> u32 {
    let mut k = 0;
    let mut delta = if first_time { delta / DAMP } else { delta >> 1 };
    delta += delta / num_points;
    while delta > ((BASE - T_MIN) * T_MAX) >> 1 {
        delta /= BASE - T_MIN;
        k += BASE;
    }
    k + (BASE - T_MIN + 1) * delta / (delta + SKEW)
}

fn digit_to_basic(digit: u32) -> char {
    let c = digit + 22 + if digit < 26 { 75 } else { 0 };
    char::from_u32(c).unwrap_or('?')
}

fn basic_to_digit(cp: u32) -> u32 {
    if (0x30..0x3A).contains(&cp) {
        return 26 + (cp - 0x30);
    }
    if (0x41..0x5B).contains(&cp) {
        return cp - 0x41;
    }
    if (0x61..0x7B).contains(&cp) {
        return cp - 0x61;
    }
    BASE
}

fn puny_encode(input: &str) -> Result<String, ()> {
    let input: Vec<u32> = input.chars().map(|c| c as u32).collect();
    let mut output = String::new();
    for &c in &input {
        if c < 0x80 {
            output.push(char::from_u32(c).ok_or(())?);
        }
    }
    let basic_length = output.chars().count() as u32;
    let mut handled = basic_length;
    if basic_length > 0 {
        output.push('-');
    }
    let mut n = INITIAL_N;
    let mut delta: u32 = 0;
    let mut bias = INITIAL_BIAS;
    let input_length = input.len() as u32;
    while handled < input_length {
        let mut m = MAX_INT;
        for &c in &input {
            if c >= n && c < m {
                m = c;
            }
        }
        let hp1 = handled + 1;
        if m - n > (MAX_INT - delta) / hp1 {
            return Err(());
        }
        delta += (m - n) * hp1;
        n = m;
        for &c in &input {
            if c < n {
                delta += 1;
                if delta > MAX_INT {
                    return Err(());
                }
            }
            if c == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = if k <= bias { T_MIN } else if k >= bias + T_MAX { T_MAX } else { k - bias };
                    if q < t {
                        break;
                    }
                    let q_minus_t = q - t;
                    let base_minus_t = BASE - t;
                    output.push(digit_to_basic(t + q_minus_t % base_minus_t));
                    q = q_minus_t / base_minus_t;
                    k += BASE;
                }
                output.push(digit_to_basic(q));
                bias = adapt(delta, hp1, handled == basic_length);
                delta = 0;
                handled += 1;
            }
        }
        delta += 1;
        n += 1;
    }
    Ok(output)
}

fn puny_decode(input: &str) -> Result<String, ()> {
    let inp: Vec<u32> = input.encode_utf16().map(u32::from).collect();
    let mut output: Vec<u32> = Vec::new();
    let mut i: u32 = 0;
    let mut n = INITIAL_N;
    let mut bias = INITIAL_BIAS;
    let basic = inp.iter().rposition(|c| *c == u32::from(b'-')).unwrap_or(0);
    for &c in &inp[..basic] {
        if c >= 0x80 {
            return Err(());
        }
        output.push(c);
    }
    let mut index = if basic > 0 { basic + 1 } else { 0 };
    while index < inp.len() {
        let oldi = i;
        let mut w: u32 = 1;
        let mut k = BASE;
        loop {
            if index >= inp.len() {
                return Err(());
            }
            let digit = basic_to_digit(inp[index]);
            index += 1;
            if digit >= BASE {
                return Err(());
            }
            if digit > (MAX_INT - i) / w {
                return Err(());
            }
            i += digit * w;
            let t = if k <= bias { T_MIN } else if k >= bias + T_MAX { T_MAX } else { k - bias };
            if digit < t {
                break;
            }
            let base_minus_t = BASE - t;
            if w > MAX_INT / base_minus_t {
                return Err(());
            }
            w *= base_minus_t;
            k += BASE;
        }
        let out = output.len() as u32 + 1;
        bias = adapt(i - oldi, out, oldi == 0);
        if i / out > MAX_INT - n {
            return Err(());
        }
        n += i / out;
        i %= out;
        output.insert(i as usize, n);
        i += 1;
    }
    output.into_iter().map(|c| char::from_u32(c).ok_or(())).collect()
}

fn map_domain(domain: &str, f: impl Fn(&str) -> Result<String, ()>) -> Result<String, ()> {
    let parts: Vec<&str> = domain.split('@').collect();
    let mut result = String::new();
    let mut domain = domain.to_string();
    if parts.len() > 1 {
        result = format!("{}@", parts[0]);
        domain = parts[1].to_string();
    }
    let domain: String =
        domain.chars().map(|c| if matches!(c, '\u{2E}' | '\u{3002}' | '\u{FF0E}' | '\u{FF61}') { '.' } else { c }).collect();
    let mut enc = Vec::new();
    for label in domain.split('.') {
        enc.push(f(label)?);
    }
    Ok(result + &enc.join("."))
}

/// `punycode.toASCII`
pub fn to_ascii(input: &str) -> Result<String, ()> {
    map_domain(input, |s| if s.chars().any(|c| (c as u32) > 0x7F) { Ok(format!("xn--{}", puny_encode(s)?)) } else { Ok(s.to_string()) })
}

/// `punycode.toUnicode`
pub fn to_unicode(input: &str) -> Result<String, ()> {
    map_domain(input, |s| if s.starts_with("xn--") { puny_decode(&s[4..].to_lowercase()) } else { Ok(s.to_string()) })
}

// ---------------------------------------------------------------- markdown-it

const RECODE_HOSTNAME_FOR: &[&str] = &["http:", "https:", "mailto:"];

fn recode(u: &Url) -> bool {
    u.hostname.as_deref().is_some_and(|h| !h.is_empty())
        && u.protocol.as_deref().is_none_or(|p| p.is_empty() || RECODE_HOSTNAME_FOR.contains(&p))
}

/// markdown-it `normalizeLink`
pub fn normalize_link(url: &str) -> String {
    let mut parsed = parse(url, true);
    if recode(&parsed) {
        if let Ok(h) = to_ascii(parsed.hostname.as_deref().unwrap_or("")) {
            parsed.hostname = Some(h);
        }
    }
    encode(&format(&parsed), ENCODE_DEFAULT_CHARS)
}

/// markdown-it `normalizeLinkText`
pub fn normalize_link_text(url: &str) -> String {
    let mut parsed = parse(url, true);
    if recode(&parsed) {
        if let Ok(h) = to_unicode(parsed.hostname.as_deref().unwrap_or("")) {
            parsed.hostname = Some(h);
        }
    }
    decode(&format(&parsed), &format!("{DECODE_DEFAULT_CHARS}%"))
}

#[allow(dead_code)]
fn _unused(s: &str) -> u32 {
    byte_at(s, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punycode_rundreise() {
        assert_eq!(to_ascii("münchen.de").unwrap(), "xn--mnchen-3ya.de");
        assert_eq!(to_unicode("xn--mnchen-3ya.de").unwrap(), "münchen.de");
    }

    #[test]
    fn links_normalisieren() {
        assert_eq!(normalize_link("my file.png"), "my%20file.png");
        assert_eq!(normalize_link("http://münchen.de/ä?x=1#y"), "http://xn--mnchen-3ya.de/%C3%A4?x=1#y");
        assert_eq!(normalize_link_text("http://xn--mnchen-3ya.de/%C3%A4"), "http://münchen.de/ä");
        assert_eq!(normalize_link("file:///a/b.png"), "file:///a/b.png");
        assert_eq!(normalize_link("%41b"), "%41b");
    }
}
