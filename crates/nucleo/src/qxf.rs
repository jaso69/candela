//! Lee aparatos de Q Light Controller Plus (https://www.qlcplus.org): ficheros .qxf, uno por
//! aparato con todos sus modos.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use roxmltree::{Document, Node, ParsingOptions};

use crate::idioma::tr;
use crate::ofl::{hex, only_one_dimmer, open};
use crate::profile::{Attr, CLOSED, Cap, Channel, OPEN, Profile};

/// Un canal, y si es la parte fina de otro.
type Read = (Channel, bool);

pub fn read(text: &str) -> Result<Vec<Profile>> {
    let doc = Document::parse_with_options(text, ParsingOptions { allow_dtd: true, ..Default::default() }).context(tr("no es un fichero de QLC+", "not a QLC+ file"))?;
    let root = doc.root_element();
    let text = |name: &str| child(root, name).and_then(|n| n.text()).map(str::trim).unwrap_or_default();
    let (maker, model) = (text("Manufacturer"), text("Model"));
    if root.tag_name().name() != "FixtureDefinition" || model.is_empty() {
        bail!(tr("no es un equipo de QLC+", "not a QLC+ fixture"));
    }
    let smoke = matches!(text("Type"), "Smoke" | "Hazer");
    let all: HashMap<&str, Read> = children(root, "Channel").filter_map(|c| Some((c.attribute("Name")?, channel(c, smoke)))).collect();
    let mut out = Vec::new();
    for m in children(root, "Mode") {
        let mut keys: Vec<(usize, &str)> = children(m, "Channel").filter_map(|c| Some((c.attribute("Number")?.parse().ok()?, c.text()?))).collect();
        keys.sort_by_key(|k| k.0);
        // Con un hueco en la numeración, los siguientes irían corridos.
        if keys.is_empty() || keys.iter().enumerate().any(|(i, k)| i != k.0) {
            continue;
        }
        let read: Vec<Read> = keys.iter().map(|(_, k)| all.get(k).cloned().unwrap_or_else(|| (Channel::named(k, Attr::Other, 0), false))).collect();
        out.push(Profile { maker: maker.into(), model: model.into(), mode: m.attribute("Name").unwrap_or("Modo").trim().into(), channels: join(read) });
    }
    if out.is_empty() {
        bail!(tr("no tiene ningún modo que se pueda leer", "it has no mode that can be read"));
    }
    Ok(out)
}

fn children<'a, 'i: 'a>(n: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.tag_name().name() == name)
}

fn child<'a, 'i: 'a>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.tag_name().name() == name)
}

/// Cada fino con su canal: el de justo antes o, si no, el primero de su clase que esté sin pareja.
fn join(read: Vec<Read>) -> Vec<Channel> {
    let fine: Vec<bool> = read.iter().map(|r| r.1).collect();
    let mut out: Vec<Channel> = read.into_iter().map(|r| r.0).collect();
    let mut taken = vec![false; out.len()];
    for i in (0..out.len()).filter(|i| fine[*i]) {
        let free = |j: &usize| !fine[*j] && !taken[*j] && out[*j].attr == out[i].attr;
        let coarse = i.checked_sub(1).filter(free).or_else(|| (0..out.len()).find(free)).filter(|_| out[i].attr != Attr::Other);
        out[i].caps.clear();
        out[i].range = None;
        out[i].default = 0;
        match coarse {
            Some(j) => {
                taken[j] = true;
                out[i].fine_of = Some(j as u16);
            }
            None => out[i].attr = Attr::Other,
        }
    }
    only_one_dimmer(&mut out);
    out
}

fn channel(c: Node, smoke: bool) -> Read {
    let name = c.attribute("Name").unwrap_or_default().trim();
    let low = name.to_lowercase();
    let preset = c.attribute("Preset").unwrap_or_default();
    let group = child(c, "Group");
    let kind = group.and_then(|g| g.text()).unwrap_or_default().trim();
    let color = child(c, "Colour").and_then(|c| c.text()).unwrap_or_default().trim();
    let fine = preset.ends_with("Fine") || group.and_then(|g| g.attribute("Byte")) == Some("1");
    let mut attr = if preset.is_empty() { by_group(kind, color, &low) } else { by_preset(preset.trim_end_matches("Fine")) };
    if matches!(attr, Attr::Dimmer | Attr::White) {
        if low.contains("warm") {
            attr = Attr::Warm;
        } else if low.contains("cool white") || low.contains("cold white") {
            attr = Attr::Cool;
        }
    }
    // En una máquina de humo, la intensidad es el humo: un blackout la para.
    if smoke && (attr == Attr::Dimmer || attr == Attr::Other && ["fog", "haze", "smoke", "output", "volume"].iter().any(|w| low.contains(w))) && !low.contains("fan") {
        attr = Attr::Fog;
    }
    let list: Vec<Node> = children(c, "Capability").collect();
    let caps: Vec<Cap> = list.iter().filter_map(|c| cap(*c, attr)).collect();
    let range = if attr == Attr::Dimmer { range(&caps) } else { None };
    let caps = if caps.len() < 2 { vec![] } else { with_an_opening(attr, caps) };
    let own = c.attribute("Default").and_then(|d| d.parse::<u8>().ok());
    let default = match attr {
        Attr::Shutter => open(&caps).or(own),
        _ => own,
    };
    let default = default.unwrap_or(if matches!(attr, Attr::Pan | Attr::Tilt) { 128 } else { 0 });
    (Channel { name: name.into(), attr, fine_of: None, default, range, caps }, fine)
}

fn by_preset(p: &str) -> Attr {
    match p {
        "IntensityMasterDimmer" | "IntensityDimmer" => Attr::Dimmer,
        "IntensityRed" => Attr::Red,
        "IntensityGreen" => Attr::Green,
        "IntensityBlue" => Attr::Blue,
        "IntensityWhite" => Attr::White,
        "IntensityAmber" => Attr::Amber,
        "IntensityLime" => Attr::Lime,
        "IntensityUV" => Attr::Uv,
        "IntensityCyan" => Attr::Cyan,
        "IntensityMagenta" => Attr::Magenta,
        "IntensityYellow" => Attr::Yellow,
        "PositionPan" => Attr::Pan,
        "PositionTilt" => Attr::Tilt,
        "ColorMacro" | "ColorWheel" => Attr::Color,
        "GoboWheel" => Attr::Gobo,
        "ShutterStrobeSlowFast" | "ShutterStrobeFastSlow" => Attr::Shutter,
        "ShutterIrisMinToMax" | "ShutterIrisMaxToMin" | "ShutterIris" => Attr::Iris,
        "BeamFocusNearFar" | "BeamFocusFarNear" | "BeamFocus" => Attr::Focus,
        "BeamZoomSmallBig" | "BeamZoomBigSmall" | "BeamZoom" => Attr::Zoom,
        p if p.starts_with("SpeedPan") || p.starts_with("SpeedTilt") => Attr::Speed,
        _ => Attr::Other,
    }
}

fn by_group(group: &str, color: &str, name: &str) -> Attr {
    let has = |w: &str| name.contains(w);
    match group {
        "Intensity" => match color {
            "Red" => Attr::Red,
            "Green" => Attr::Green,
            "Blue" => Attr::Blue,
            "White" => Attr::White,
            "Amber" => Attr::Amber,
            "Lime" => Attr::Lime,
            "UV" => Attr::Uv,
            "Cyan" => Attr::Cyan,
            "Magenta" => Attr::Magenta,
            "Yellow" => Attr::Yellow,
            // Los programas y la velocidad vienen a veces como intensidad.
            _ if has("speed") || has("macro") || has("program") || has("strobe") && !has("dim") => Attr::Other,
            _ => Attr::Dimmer,
        },
        "Pan" => Attr::Pan,
        "Tilt" => Attr::Tilt,
        "Shutter" if has("iris") => Attr::Iris,
        "Shutter" => Attr::Shutter,
        "Colour" => Attr::Color,
        "Gobo" if !has("rot") && !has("index") && !has("speed") => Attr::Gobo,
        "Prism" if !has("rot") && !has("index") && !has("speed") => Attr::Prism,
        "Speed" if has("pan") || has("tilt") || has("p/t") || has("mov") => Attr::Speed,
        "Beam" | "Effect" => match () {
            _ if has("zoom") => Attr::Zoom,
            _ if has("focus") => Attr::Focus,
            _ if has("iris") => Attr::Iris,
            _ if has("frost") => Attr::Frost,
            _ if has("prism") && !has("rot") => Attr::Prism,
            _ => Attr::Other,
        },
        _ => Attr::Other,
    }
}

fn cap(c: Node, attr: Attr) -> Option<Cap> {
    let at = |a: &str| c.attribute(a).and_then(|v| v.trim().parse::<u8>().ok());
    let (from, to) = (at("Min")?, at("Max")?);
    if from > to {
        return None;
    }
    let text = c.text().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let preset = c.attribute("Preset").unwrap_or_default();
    let color = c.attribute("Res1").or(c.attribute("Color")).and_then(hex);
    let state = match preset {
        "ShutterOpen" => Some(OPEN),
        "ShutterClose" => Some(CLOSED),
        "" if attr == Attr::Shutter => by_words(&text.to_lowercase()),
        _ => None,
    };
    let name = match state {
        Some(s) if text.is_empty() => s.into(),
        Some(s) => format!("{s}: {text}"),
        None if text.is_empty() => format!("{from} a {to}"),
        None => text,
    };
    Some(Cap { from, to, name, color })
}

/// Los ficheros viejos solo lo dicen con palabras.
fn by_words(text: &str) -> Option<&'static str> {
    let has = |w: &str| text.contains(w);
    if has("close") && !has("open") || has("blackout") || has("black out") || has("light off") || has("led off") || has("leds off") {
        Some(CLOSED)
    } else if (has("open") || has("light on") || has("led on") || has("leds on")) && !has("close") && !has("strob") && !has("puls") {
        Some(OPEN)
    } else {
        None
    }
}

/// Si ningún tramo dice que abre, vale el que dice que no hace nada.
fn with_an_opening(attr: Attr, mut caps: Vec<Cap>) -> Vec<Cap> {
    if attr == Attr::Shutter && open(&caps).is_none() {
        let idle = |n: &str| ["no func", "no strobe", "no effect", "strobe off", "no flash", "nothing"].iter().any(|w| n.contains(w));
        if let Some(c) = caps.iter_mut().find(|c| idle(&c.name.to_lowercase())) {
            c.name = format!("{OPEN}: {}", c.name);
        }
    }
    caps
}

/// Con estrobo y más cosas en el mismo canal, el tramo que atenúa: el más ancho que no sea otra cosa.
fn range(caps: &[Cap]) -> Option<(u8, u8)> {
    let words = |c: &Cap| c.name.to_lowercase();
    let other = |c: &&Cap| ["strob", "puls", "sound", "random", "macro", "auto", "open", "close"].iter().all(|w| !words(c).contains(w));
    let c = caps.iter().filter(other).max_by_key(|c| c.to - c.from)?;
    let down = words(c).split_once("100").is_some_and(|(before, after)| !before.contains('0') && after.contains('0')) || words(c).contains("bright to dark");
    let ends = if down { (c.to, c.from) } else { (c.from, c.to) };
    (ends != (0, 255)).then_some(ends)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_head() {
        let all = read(include_str!("../tests/qxf/Elation-Fuze-Wash-Z350.qxf")).unwrap();
        let p = &all[0];
        assert_eq!((p.maker.as_str(), p.model.as_str(), p.problem()), ("Elation", "Fuze Wash Z350", None));
        let pan = p.find(Attr::Pan).unwrap();
        assert!(p.channels.iter().any(|c| c.fine_of == Some(pan as u16)) && p.mixes_color());
        let shutter = &p.channels[p.find(Attr::Shutter).unwrap()];
        assert!((32..=63).contains(&shutter.default) && p.closed().is_some());
    }

    #[test]
    fn old_files() {
        let text = r#"<FixtureDefinition><Manufacturer>M</Manufacturer><Model>X</Model><Type>Scanner</Type>
            <Channel Name="Dim"><Group Byte="0">Intensity</Group><Capability Min="0" Max="189">Dimmer 100 - 0%</Capability><Capability Min="190" Max="255">Strobe</Capability></Channel>
            <Channel Name="Lamp"><Group Byte="0">Shutter</Group><Capability Min="0" Max="9">Closed</Capability><Capability Min="10" Max="255">Open</Capability></Channel>
            <Channel Name="B"><Group Byte="0">Intensity</Group><Colour>Blue</Colour></Channel>
            <Channel Name="B2"><Group Byte="1">Intensity</Group><Colour>Blue</Colour></Channel>
            <Mode Name="1"><Channel Number="1">Lamp</Channel><Channel Number="0">Dim</Channel><Channel Number="2">B</Channel><Channel Number="3">B2</Channel></Mode>
            <Mode Name="2"><Channel Number="1">Lamp</Channel></Mode></FixtureDefinition>"#;
        let all = read(text).unwrap();
        let c = &all[0].channels;
        assert_eq!((all.len(), c[0].range, c[1].default, c[3].fine_of), (1, Some((189, 0)), 132, Some(2)));
        assert!(read("<a/>").is_err() && read("no").is_err());
    }
}
