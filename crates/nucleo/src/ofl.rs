//! Importa aparatos de la Open Fixture Library (https://open-fixture-library.org), en su
//! formato propio: un fichero JSON con un aparato y todos sus modos.

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::profile::{Attr, CLOSED, Cap, Channel, OPEN, Profile};

/// Un perfil por modo, y los modos que no se han podido leer.
pub fn read(text: &str, maker: &str) -> Result<(Vec<Profile>, Vec<String>)> {
    let v: Value = serde_json::from_str(text).context("no es un fichero JSON")?;
    let model = v["name"].as_str().context("no es un aparato de la Open Fixture Library")?;
    let modes = v["modes"].as_array().context("no es un aparato de la Open Fixture Library: no tiene modos")?;
    // La marca es la carpeta en la que está: dentro no la dice, salvo en las descargas.
    let maker = v["manufacturer"]["name"].as_str().or(v["manufacturerKey"].as_str()).unwrap_or(maker);
    let (mut good, mut bad) = (Vec::new(), Vec::new());
    for m in modes {
        let mode = m["shortName"].as_str().or(m["name"].as_str()).unwrap_or("Modo");
        match channels(&v, m) {
            Ok(channels) => good.push(Profile { maker: maker.into(), model: model.into(), mode: mode.into(), channels }),
            Err(e) => bad.push(format!("{mode}: {e:#}")),
        }
    }
    if good.is_empty() {
        bail!("no se puede leer ninguno de sus modos ({})", bad.join("; "));
    }
    Ok((good, bad))
}

fn channels(v: &Value, mode: &Value) -> Result<Vec<Channel>> {
    let keys = mode["channels"].as_array().context("sin canales")?;
    let available = v["availableChannels"].as_object();
    let aliases = |k: &str| -> Option<(String, usize)> {
        available?.iter().find_map(|(name, c)| c["fineChannelAliases"].as_array()?.iter().position(|a| a == k).map(|i| (name.clone(), i)))
    };
    let mut out: Vec<Channel> = Vec::new();
    for k in keys {
        let key = match k {
            Value::Null => {
                out.push(Channel::named("Sin uso", Attr::Other, 0));
                continue;
            }
            Value::String(k) => k.as_str(),
            _ => bail!("reparte los canales por píxeles, y eso no se sabe leer todavía"),
        };
        if let Some(c) = available.and_then(|a| a.get(key)) {
            out.push(channel(v, key, c));
        } else if let Some((coarse, nth)) = aliases(key) {
            let at = keys.iter().position(|k| *k == coarse.as_str());
            let mut c = match at {
                Some(_) => channel(v, key, &v["availableChannels"][&coarse]),
                None => Channel::named(key, Attr::Other, 0),
            };
            c.name = key.into();
            c.caps.clear();
            c.range = None;
            // De 24 bits, el tercero se queda quieto a cero.
            c.fine_of = at.filter(|_| nth == 0).map(|i| i as u16);
            if c.fine_of.is_none() {
                c.attr = Attr::Other;
                c.default = 0;
            }
            out.push(c);
        } else {
            // Canales que cambian de función según otro: se dejan a mano.
            out.push(Channel::named(key, Attr::Other, 0));
        }
    }
    only_one_dimmer(&mut out);
    Ok(out)
}

/// La intensidad es una. Si hay más (por zonas, o un general), las otras se quedan a tope.
fn only_one_dimmer(channels: &mut [Channel]) {
    let dimmers: Vec<usize> = (0..channels.len()).filter(|i| channels[*i].attr == Attr::Dimmer && channels[*i].fine_of.is_none()).collect();
    if dimmers.len() < 2 {
        return;
    }
    let general = |i: &usize| {
        let c = &channels[*i];
        let name = c.name.to_lowercase();
        (c.range.is_some(), !(name.contains("master") || name == "dimmer" || name == "intensity"))
    };
    let keep = *dimmers.iter().min_by_key(|i| general(i)).unwrap_or(&dimmers[0]);
    for i in dimmers.into_iter().filter(|i| *i != keep) {
        let open = open(&channels[i].caps);
        let c = &mut channels[i];
        c.attr = if open.is_some() { Attr::Shutter } else { Attr::Other };
        c.default = open.or(c.range.map(|r| r.1)).unwrap_or(255);
        c.range = None;
        for f in channels.iter_mut().filter(|c| c.fine_of == Some(i as u16)) {
            f.attr = Attr::Other;
        }
    }
}

fn open(caps: &[Cap]) -> Option<u8> {
    caps.iter().find(|c| c.name.starts_with(OPEN)).map(|c| (c.middle() * 255.0).round() as u8)
}

fn channel(v: &Value, key: &str, c: &Value) -> Channel {
    let one = std::slice::from_ref(&c["capability"]);
    let list = c["capabilities"].as_array().map(Vec::as_slice).unwrap_or(one);
    let wide = c["defaultValue"].as_u64().is_some_and(|d| d > 255);
    let default = match &c["defaultValue"] {
        Value::String(s) => s.trim_end_matches('%').parse::<f32>().ok().map(|p| (p * 2.55).round().clamp(0.0, 255.0) as u8),
        Value::Number(n) => n.as_u64().map(|n| if wide { (n >> 8).min(255) as u8 } else { n as u8 }),
        _ => None,
    };
    let caps: Vec<Cap> = if list.len() < 2 { Vec::new() } else { list.iter().filter_map(|c| cap(v, key, c)).collect() };
    let mut range = None;
    let mut attr = list.iter().map(|c| attr(key, c)).find(|a| *a != Attr::Other).unwrap_or(Attr::Other);
    // Intensidad y estrobo en el mismo canal: manda la intensidad, en su tramo.
    if let Some(i) = list.iter().find(|c| c["type"] == "Intensity") {
        attr = Attr::Dimmer;
        let ends = (i["dmxRange"][0].as_u64(), i["dmxRange"][1].as_u64());
        let dark = |v: &Value| v.as_str().is_some_and(|s| s == "off" || s == "0%" || s == "dark");
        range = match ends {
            (Some(a), Some(b)) if a < 256 && b < 256 => Some((a as u8, b as u8)),
            _ => None,
        };
        if dark(&i["brightnessEnd"]) {
            let (a, b) = range.unwrap_or((0, 255));
            range = Some((b, a));
        }
        range = range.filter(|r| *r != (0, 255));
    }
    let default = match attr {
        Attr::Shutter => open(&caps).or(default),
        _ => default,
    };
    let default = default.unwrap_or(if matches!(attr, Attr::Pan | Attr::Tilt) { 128 } else { 0 });
    Channel { name: c["name"].as_str().unwrap_or(key).into(), attr, fine_of: None, default, range, caps }
}

fn attr(key: &str, c: &Value) -> Attr {
    let wheel = || c["wheel"].as_str().unwrap_or(key).to_lowercase();
    match c["type"].as_str().unwrap_or_default() {
        "Intensity" => Attr::Dimmer,
        "ColorIntensity" => match c["color"].as_str().unwrap_or_default() {
            "Red" => Attr::Red,
            "Green" => Attr::Green,
            "Blue" => Attr::Blue,
            "White" => Attr::White,
            "Warm White" => Attr::Warm,
            "Cold White" => Attr::Cool,
            "Amber" => Attr::Amber,
            "Lime" => Attr::Lime,
            "UV" => Attr::Uv,
            "Cyan" => Attr::Cyan,
            "Magenta" => Attr::Magenta,
            "Yellow" => Attr::Yellow,
            _ => Attr::Other,
        },
        "Pan" => Attr::Pan,
        "Tilt" => Attr::Tilt,
        "ShutterStrobe" | "StrobeSpeed" => Attr::Shutter,
        "ColorPreset" => Attr::Color,
        "WheelSlot" | "WheelShake" if wheel().contains("gobo") => Attr::Gobo,
        "WheelSlot" if wheel().contains("col") => Attr::Color,
        "Zoom" => Attr::Zoom,
        "Focus" => Attr::Focus,
        "Iris" => Attr::Iris,
        "Prism" => Attr::Prism,
        "Frost" => Attr::Frost,
        "PanTiltSpeed" => Attr::Speed,
        "Fog" | "FogOutput" => Attr::Fog,
        _ => Attr::Other,
    }
}

fn cap(v: &Value, key: &str, c: &Value) -> Option<Cap> {
    let (from, to) = (c["dmxRange"][0].as_u64()?, c["dmxRange"][1].as_u64()?);
    if to > 255 || from > to {
        return None;
    }
    let mut color = None;
    let mut name = c["comment"].as_str().map(str::to_owned);
    match c["type"].as_str().unwrap_or_default() {
        "WheelSlot" => {
            let wheel = c["wheel"].as_str().unwrap_or(key);
            // Un número y medio es entre dos: el nombre, el del primero.
            if let Some(n) = c["slotNumber"].as_f64() {
                let slot = &v["wheels"][wheel]["slots"][(n as usize).saturating_sub(1)];
                color = slot["colors"][0].as_str().and_then(hex);
                let slot = slot["name"].as_str().map(str::to_owned).unwrap_or_else(|| if slot["type"] == "Open" { OPEN.into() } else { format!("{wheel} {n}") });
                name.get_or_insert(if n.fract() > 0.0 { format!("{slot} ½") } else { slot });
            }
        }
        "ShutterStrobe" => {
            let effect = match c["shutterEffect"].as_str().unwrap_or_default() {
                "Open" => OPEN,
                "Closed" => CLOSED,
                "Strobe" => "Strobe",
                "Pulse" | "RampUp" | "RampDown" | "RampUpDown" => "Pulso",
                _ => "Efecto",
            };
            // El nombre empieza siempre por lo que es: por él se encuentra el tramo abierto.
            name = Some(match name {
                Some(n) => format!("{effect}: {n}"),
                None => effect.into(),
            });
        }
        "Intensity" => {
            name.get_or_insert("Intensidad".into());
        }
        "ColorPreset" => color = c["colors"][0].as_str().and_then(hex),
        "NoFunction" => {
            name.get_or_insert("Nada".into());
        }
        _ => {}
    }
    let name = name.or_else(|| c["effectName"].as_str().or(c["type"].as_str()).map(str::to_owned))?;
    Some(Cap { from: from as u8, to: to as u8, name, color })
}

fn hex(s: &str) -> Option<[u8; 3]> {
    let n = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    (s.len() == 7).then_some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_files() {
        for text in [include_str!("../tests/ofl/mh-x25.json"), include_str!("../tests/ofl/auro-spot-300.json"), include_str!("../tests/ofl/rgbw-fader.json")] {
            let (all, bad) = read(text, "Marca").unwrap();
            assert!(bad.is_empty(), "{bad:?}");
            for p in all {
                assert_eq!(p.problem(), None, "{}", p.name());
                assert!(p.level().is_some(), "{}", p.name());
            }
        }
    }

    #[test]
    fn moving_head() {
        let (all, _) = read(include_str!("../tests/ofl/mh-x25.json"), "Stairville").unwrap();
        let p = all.iter().max_by_key(|p| p.channels.len()).unwrap();
        let (pan, wheel) = (p.find(Attr::Pan).unwrap(), p.find(Attr::Color).unwrap());
        assert!(p.channels.iter().any(|c| c.fine_of == Some(pan as u16) && c.attr == Attr::Pan));
        assert!(p.channels[wheel].caps.iter().any(|c| c.name == "Yellow" && c.color == Some([255, 255, 0])));
        let shutter = &p.channels[p.find(Attr::Shutter).unwrap()];
        let open = shutter.caps.iter().find(|c| c.name.starts_with(OPEN)).unwrap();
        assert!((open.from..=open.to).contains(&shutter.default));
    }

    #[test]
    fn dimmer_and_strobe_together() {
        let text = r#"{"name":"X","availableChannels":{"D":{"capabilities":[
            {"dmxRange":[0,7],"type":"ShutterStrobe","shutterEffect":"Closed"},
            {"dmxRange":[8,134],"type":"Intensity","brightnessStart":"bright","brightnessEnd":"off"},
            {"dmxRange":[135,255],"type":"ShutterStrobe","shutterEffect":"Open"}]}},
            "modes":[{"name":"1","channels":["D",null]},{"name":"2","channels":[{"insert":"matrixChannels"}]}]}"#;
        let (all, bad) = read(text, "").unwrap();
        assert_eq!((all[0].channels[0].attr, all[0].channels[0].range), (Attr::Dimmer, Some((134, 8))));
        assert_eq!((all.len(), bad.len()), (1, 1));
        assert!(read("{}", "").is_err() && read("no", "").is_err());
    }
}
