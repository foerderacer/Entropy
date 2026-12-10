//! Kleiner XML-Baum auf Basis von quick-xml (Hilfsmittel fuer xlsx/ods; kein Vorbild im Original).

use quick_xml::events::Event;
use quick_xml::Reader;
use quick_xml::XmlVersion;

#[derive(Debug, Default, Clone)]
pub struct El {
    /// Name ohne Namensraum-Praefix
    pub name: String,
    /// Attribute (Name ohne Praefix, ausser `xmlns`), Werte entschluesselt
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone)]
pub enum Node {
    El(El),
    Text(String),
}

impl El {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.children.iter().filter_map(|n| if let Node::El(e) = n { Some(e) } else { None })
    }
    pub fn child(&self, name: &str) -> Option<&El> {
        self.els().find(|e| e.name == name)
    }
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.els().filter(move |e| e.name == name)
    }
    /// Gesamter Text (rekursiv).
    pub fn text(&self) -> String {
        let mut s = String::new();
        fn walk(e: &El, s: &mut String) {
            for n in &e.children {
                match n {
                    Node::Text(t) => s.push_str(t),
                    Node::El(c) => walk(c, s),
                }
            }
        }
        walk(self, &mut s);
        s
    }
}

fn local(s: &str) -> String {
    match s.rfind(':') {
        Some(i) => s[i + 1..].to_string(),
        None => s.to_string(),
    }
}

fn start_el(e: &quick_xml::events::BytesStart) -> El {
    let mut el = El { name: local(e.name().as_ref()), ..Default::default() };
    for a in e.attributes().with_checks(false).flatten() {
        let k = local(a.key.as_ref());
        let v = a.normalized_value(XmlVersion::Implicit1_0).map(|c| c.to_string()).unwrap_or_else(|_| a.value.to_string());
        el.attrs.push((k, v));
    }
    el
}

/// Liest ein XML-Dokument und liefert das Wurzelelement.
pub fn parse(xml: &str) -> Result<El, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<El> = vec![El::default()];
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => stack.push(start_el(&e)),
            Ok(Event::Empty(e)) => {
                let el = start_el(&e);
                stack.last_mut().unwrap().children.push(Node::El(el));
            }
            Ok(Event::End(_)) => {
                let el = stack.pop().ok_or("XML: unerwartetes Ende")?;
                match stack.last_mut() {
                    Some(p) => p.children.push(Node::El(el)),
                    None => return Err("XML: unerwartetes Ende".into()),
                }
            }
            Ok(Event::Text(t)) => {
                let s = t.xml_content(XmlVersion::Implicit1_0).to_string();
                stack.last_mut().unwrap().children.push(Node::Text(s));
            }
            Ok(Event::GeneralRef(r)) => {
                let s = match r.resolve_char_ref() {
                    Ok(Some(c)) => c.to_string(),
                    _ => quick_xml::escape::unescape(&format!("&{};", &*r)).map(|c| c.to_string()).unwrap_or_default(),
                };
                stack.last_mut().unwrap().children.push(Node::Text(s));
            }
            Ok(Event::CData(t)) => stack.last_mut().unwrap().children.push(Node::Text(t.to_string())),
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("XML: {e}")),
        }
    }
    let root = stack.pop().ok_or("XML: leer")?;
    let first = root.els().next().cloned();
    first.ok_or_else(|| "XML: kein Wurzelelement".into())
}

/// Text fuer XML maskieren.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c => o.push(c),
        }
    }
    o
}
