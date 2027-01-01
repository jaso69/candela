//! Importa aparatos de la Open Fixture Library (https://open-fixture-library.org), en su
//! formato propio: un fichero JSON con un aparato y todos sus modos.

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::idioma::tr;
use crate::profile::{Attr, CLOSED, Cap, Channel, OPEN, Profile};
use crate::t;

/// Un perfil por modo, y los modos que no se han podido leer.
pub fn read(text: &str, maker: &str) -> Result<(Vec<Profile>, Vec<String>)> {
    let v = unfold(serde_json::from_str(text).context(tr("no es un fichero JSON", "not a JSON file"))?);
    let model = v["name"].as_str().context(tr("no es un equipo de la Open Fixture Library", "not an Open Fixture Library fixture"))?;
    let modes = v["modes"].as_array().context(tr("no es un equipo de la Open Fixture Library: no tiene modos", "not an Open Fixture Library fixture: it has no modes"))?;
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
        bail!(t!("no se puede leer ninguno de sus modos ({})", "none of its modes can be read ({})", bad.join("; ")));
    }
    Ok((good, bad))
}

/// Los canales que se repiten en cada píxel, escritos uno a uno con los demás.
fn unfold(mut v: Value) -> Value {
    let Some(templates) = v["templateChannels"].as_object().cloned() else { return v };
    let mut new = Vec::new();
    for key in pixels(&v, "eachPixelXYZ").into_iter().chain(pixels(&v, "eachPixelGroup")) {
        for (name, c) in &templates {
            let text = c.to_string().replace("$pixelKey", &key);
            new.push((name.replace("$pixelKey", &key), serde_json::from_str(&text).unwrap_or(Value::Null)));
        }
    }
    if !v["availableChannels"].is_object() {
        v["availableChannels"] = serde_json::json!({});
    }
    for (name, c) in new {
        v["availableChannels"][name] = c;
    }
    v
}

/// Los nombres de los píxeles, en ese orden.
fn pixels(v: &Value, order: &str) -> Vec<String> {
    let m = &v["matrix"];
    if order == "eachPixelGroup" {
        return m["pixelGroups"].as_object().map(|g| g.keys().cloned().collect()).unwrap_or_default();
    }
    // Dónde está cada uno: x, y, z.
    let mut all: Vec<([usize; 3], String)> = Vec::new();
    if let Some(zs) = m["pixelKeys"].as_array() {
        for (z, ys) in zs.iter().enumerate() {
            for (y, xs) in ys.as_array().into_iter().flatten().enumerate() {
                for (x, key) in xs.as_array().into_iter().flatten().enumerate() {
                    all.extend(key.as_str().map(|k| ([x, y, z], k.to_owned())));
                }
            }
        }
    } else if let Some(n) = m["pixelCount"].as_array() {
        let n: Vec<usize> = n.iter().map(|n| n.as_u64().unwrap_or(1).clamp(1, 512) as usize).collect();
        let [nx, ny, nz] = n[..] else { return vec![] };
        if nx * ny * nz > 512 {
            return vec![];
        }
        for (z, y, x) in (0..nz).flat_map(|z| (0..ny).flat_map(move |y| (0..nx).map(move |x| (z, y, x)))) {
            let used: Vec<String> = [(nx, x), (ny, y), (nz, z)].iter().filter(|(n, _)| *n > 1).map(|(_, i)| (i + 1).to_string()).collect();
            let key = match used.len() {
                0 => "1".into(),
                1 => used[0].clone(),
                2 => format!("({})", used.join(", ")),
                _ => format!("({}, {}, {})", x + 1, y + 1, z + 1),
            };
            all.push(([x, y, z], key));
        }
    }
    match order.strip_prefix("eachPixel") {
        Some("ABC") => all.sort_by_cached_key(|(_, k)| natural(k)),
        Some(axes) if axes.len() == 3 => all.sort_by_key(|(at, _)| {
            // El primero que se nombra es el que corre más deprisa.
            let mut by: Vec<usize> = axes.bytes().map(|a| at[(a.wrapping_sub(b'X') as usize).min(2)]).collect();
            by.reverse();
            by
        }),
        _ => return vec![],
    }
    all.into_iter().map(|(_, k)| k).collect()
}

/// Para que el 10 vaya detrás del 9.
fn natural(s: &str) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    let mut digits = false;
    for c in s.to_lowercase().chars() {
        match (c.to_digit(10), out.last_mut()) {
            (Some(d), Some(last)) if digits => last.0 = last.0.saturating_mul(10).saturating_add(d as u64),
            (Some(d), _) => out.push((d as u64, String::new())),
            (None, Some(last)) if !digits => last.1.push(c),
            (None, _) => out.push((u64::MAX, c.into())),
        }
        digits = c.is_ascii_digit();
    }
    out
}

/// Los canales de un modo, con los de los píxeles en su sitio.
fn flat(v: &Value, keys: &[Value]) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for k in keys {
        if k["insert"] != "matrixChannels" {
            out.push(k.clone());
            continue;
        }
        let keys = match &k["repeatFor"] {
            Value::String(order) => pixels(v, order),
            Value::Array(some) => some.iter().filter_map(|k| k.as_str().map(str::to_owned)).collect(),
            _ => vec![],
        };
        let templates = k["templateChannels"].as_array().map(Vec::as_slice).unwrap_or_default();
        let one = |t: &Value, key: &String| t.as_str().map_or(Value::Null, |t| t.replace("$pixelKey", key).into());
        if keys.is_empty() || templates.is_empty() {
            bail!(tr("no se sabe cómo reparte los píxeles", "unknown pixel layout"));
        }
        match k["channelOrder"].as_str() {
            Some("perChannel") => templates.iter().for_each(|t| out.extend(keys.iter().map(|k| one(t, k)))),
            _ => keys.iter().for_each(|k| out.extend(templates.iter().map(|t| one(t, k)))),
        }
    }
    Ok(out)
}

/// Un canal que cambia de función según otro: el que es cuando ese otro está en reposo.
fn switched<'a>(available: &'a serde_json::Map<String, Value>, alias: &str) -> Option<(&'a str, &'a Value)> {
    let to = available.values().find_map(|c| {
        let caps = c["capabilities"].as_array()?;
        let rest = c["defaultValue"].as_u64().unwrap_or(0);
        let has = |c: &&Value| c["switchChannels"][alias].is_string();
        let now = |c: &&Value| c["dmxRange"][0].as_u64() <= Some(rest) && c["dmxRange"][1].as_u64() >= Some(rest);
        caps.iter().filter(has).find(now).or_else(|| caps.iter().find(has))?["switchChannels"][alias].as_str()
    })?;
    available.get_key_value(to).map(|(k, c)| (k.as_str(), c))
}

fn channels(v: &Value, mode: &Value) -> Result<Vec<Channel>> {
    let keys = &flat(v, mode["channels"].as_array().context(tr("sin canales", "no channels"))?)?;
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
            _ => bail!(tr("tiene canales que no se saben leer", "it has channels that cannot be read")),
        };
        if let Some((name, c)) = available.and_then(|a| a.get(key).map(|c| (key, c)).or_else(|| switched(a, key))) {
            out.push(channel(v, name, c));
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
            out.push(Channel::named(key, Attr::Other, 0));
        }
    }
    only_one_dimmer(&mut out);
    Ok(out)
}

/// La intensidad es una. Si hay más y una es la general, las otras se quedan a tope. Sin general
/// (por zonas), se dejan: van todas a una.
pub(crate) fn only_one_dimmer(channels: &mut [Channel]) {
    let dimmers: Vec<usize> = (0..channels.len()).filter(|i| channels[*i].attr == Attr::Dimmer && channels[*i].fine_of.is_none()).collect();
    if dimmers.len() < 2 {
        return;
    }
    let named = |words: &[&str]| dimmers.iter().copied().filter(|i| words.contains(&channels[*i].name.to_lowercase().as_str())).collect::<Vec<_>>();
    let master = dimmers.iter().copied().filter(|i| ["master", "general", "total", "global"].iter().any(|w| channels[*i].name.to_lowercase().contains(w))).collect::<Vec<_>>();
    // Dos que se llamen igual no son uno general.
    let found = [master, named(&["dimmer", "intensity"])].into_iter().find(|f| !f.is_empty());
    let Some(&[keep]) = found.as_deref() else { return };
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

pub(crate) fn open(caps: &[Cap]) -> Option<u8> {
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

pub(crate) fn hex(s: &str) -> Option<[u8; 3]> {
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
    fn by_pixels() {
        let text = r#"{"name":"X","matrix":{"pixelCount":[11,1,1]},"templateChannels":{
            "Red $pixelKey":{"fineChannelAliases":["Red $pixelKey fine"],"capability":{"type":"ColorIntensity","color":"Red"}},
            "Blue $pixelKey":{"capability":{"type":"ColorIntensity","color":"Blue"}}},
            "modes":[{"name":"1","channels":[null,{"insert":"matrixChannels","repeatFor":"eachPixelABC","channelOrder":"perPixel","templateChannels":["Red $pixelKey","Red $pixelKey fine","Blue $pixelKey"]}]}]}"#;
        let (all, bad) = read(text, "").unwrap();
        let c = &all[0].channels;
        assert!(bad.is_empty() && c.len() == 34);
        assert_eq!((c[4].name.as_str(), c[5].fine_of, c[33].name.as_str(), c[33].attr), ("Red 2", Some(4), "Blue 11", Attr::Blue));
        let square = serde_json::json!({"matrix": {"pixelKeys": [[["a", "b"], ["c", null]]]}});
        assert_eq!((pixels(&square, "eachPixelXYZ"), pixels(&square, "eachPixelYXZ")), (vec!["a".into(), "b".into(), "c".into()], vec!["a".into(), "c".into(), "b".into()]));
    }

    #[test]
    fn dimmers_without_a_master() {
        let dimmer = |n: &str| Channel::named(n, Attr::Dimmer, 0);
        let mut zones = vec![dimmer("Dimmer 1"), dimmer("Dimmer 2")];
        only_one_dimmer(&mut zones);
        assert!(zones.iter().all(|c| c.attr == Attr::Dimmer));
        let mut with = vec![dimmer("Dimmer 1"), dimmer("Master Dimmer")];
        only_one_dimmer(&mut with);
        assert_eq!((with[0].attr, with[0].default, with[1].attr), (Attr::Other, 255, Attr::Dimmer));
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
