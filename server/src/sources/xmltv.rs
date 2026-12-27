//! Reading TV guides in the XMLTV format, piece by piece.

use crate::catalogue::entry::Programme;
use anyhow::{Context, Result};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::HashSet;
use std::io::BufRead;

/// "20261224203000 +0100". Without an offset, the time is UTC.
fn time(text: &str) -> Option<i64> {
    let text = text.trim();
    let zoned = if text.contains(' ') { text.to_owned() } else { format!("{text} +0000") };
    jiff::fmt::strtime::parse("%Y%m%d%H%M%S %z", zoned).ok()?.to_timestamp().ok().map(|t| t.as_second())
}

fn attribute(tag: &BytesStart, name: &str) -> Option<String> {
    let value = tag.try_get_attribute(name).ok()??;
    Some(value.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()?.into_owned())
}

/// The programmes of the channels in `wanted` that end after `from`. A guide
/// often covers thousands of channels nobody here has.
pub fn read(input: impl BufRead, wanted: &HashSet<String>, from: i64) -> Result<Vec<Programme>> {
    let mut reader = Reader::from_reader(input);
    let mut buffer = Vec::new();
    let mut found = Vec::new();
    let mut current: Option<Programme> = None;
    let mut text = String::new();
    loop {
        match reader.read_event_into(&mut buffer).context("the guide is damaged")? {
            Event::Start(tag) => {
                text.clear();
                if tag.name().as_ref() == "programme" {
                    current = (|| {
                        let guide = attribute(&tag, "channel").filter(|c| wanted.contains(c))?;
                        let (start, stop) = (time(&attribute(&tag, "start")?)?, time(&attribute(&tag, "stop")?)?);
                        (stop > from && stop > start).then_some(Programme {
                            guide,
                            start,
                            stop,
                            title: String::new(),
                            subtitle: None,
                            description: None,
                        })
                    })();
                }
            }
            Event::Text(t) if current.is_some() => text.push_str(&t),
            Event::CData(t) if current.is_some() => text.push_str(&t),
            Event::GeneralRef(r) if current.is_some() => match r.resolve_char_ref()? {
                Some(c) => text.push(c),
                None => text.push_str(quick_xml::escape::resolve_predefined_entity(&r).unwrap_or("")),
            },
            Event::End(tag) => {
                if let Some(p) = &mut current {
                    let value = Some(text.trim()).filter(|t| !t.is_empty()).map(str::to_owned);
                    // The first language of the guide wins.
                    match tag.name().as_ref() {
                        "title" if p.title.is_empty() => p.title = value.unwrap_or_default(),
                        "sub-title" if p.subtitle.is_none() => p.subtitle = value,
                        "desc" if p.description.is_none() => p.description = value,
                        "programme" => found.extend(current.take().filter(|p| !p.title.is_empty())),
                        _ => {}
                    }
                }
                text.clear();
            }
            Event::Eof => return Ok(found),
            _ => {}
        }
        buffer.clear();
    }
}
