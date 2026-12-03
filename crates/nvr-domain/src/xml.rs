//! Lectura mínima de XML compartida por el descubrimiento y ONVIF.

use quick_xml::events::Event;
use quick_xml::reader::Reader;

/// El texto no es XML bien formado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmlError;

/// Pares (nombre local, texto) de cada elemento con texto, en orden de aparición.
pub fn element_texts(xml: &str) -> Result<Vec<(String, String)>, XmlError> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<String> = Vec::new();
    let mut texts = Vec::new();
    loop {
        match reader.read_event().map_err(|_| XmlError)? {
            Event::Start(e) => {
                stack.push(String::from_utf8_lossy(e.local_name().as_ref()).into_owned())
            }
            Event::End(_) => {
                stack.pop();
            }
            Event::Text(t) => {
                let text = t.unescape().map_err(|_| XmlError)?;
                if let Some(name) = stack.last() {
                    texts.push((name.clone(), text.into_owned()));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(texts)
}

/// Primer texto del elemento con ese nombre local.
pub fn first_text<'a>(texts: &'a [(String, String)], name: &str) -> Option<&'a str> {
    texts
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, text)| text.as_str())
}
