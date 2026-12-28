//! Qué hace cada canal de un aparato.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Attr {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Warm,
    Cool,
    Amber,
    Lime,
    Uv,
    Cyan,
    Magenta,
    Yellow,
    Pan,
    Tilt,
    Shutter,
    Color,
    Gobo,
    Zoom,
    Focus,
    Iris,
    Prism,
    Frost,
    Speed,
    Fog,
    Other,
}

impl Attr {
    pub const ALL: [Attr; 26] = {
        use Attr::*;
        [
            Dimmer, Red, Green, Blue, White, Warm, Cool, Amber, Lime, Uv, Cyan, Magenta, Yellow, Pan, Tilt, Shutter, Color, Gobo, Zoom, Focus, Iris, Prism, Frost, Speed,
            Fog, Other,
        ]
    };

    pub fn name(self) -> &'static str {
        match self {
            Attr::Dimmer => "Intensidad",
            Attr::Red => "Rojo",
            Attr::Green => "Verde",
            Attr::Blue => "Azul",
            Attr::White => "Blanco",
            Attr::Warm => "Blanco cálido",
            Attr::Cool => "Blanco frío",
            Attr::Amber => "Ámbar",
            Attr::Lime => "Lima",
            Attr::Uv => "Ultravioleta",
            Attr::Cyan => "Cian",
            Attr::Magenta => "Magenta",
            Attr::Yellow => "Amarillo",
            Attr::Pan => "Giro (pan)",
            Attr::Tilt => "Inclinación (tilt)",
            Attr::Shutter => "Shutter / strobe",
            Attr::Color => "Rueda de color",
            Attr::Gobo => "Gobo",
            Attr::Zoom => "Zoom",
            Attr::Focus => "Foco",
            Attr::Iris => "Iris",
            Attr::Prism => "Prisma",
            Attr::Frost => "Difusor",
            Attr::Speed => "Velocidad",
            Attr::Fog => "Humo",
            Attr::Other => "Otro",
        }
    }

    /// Da luz por sí mismo: sin canal de intensidad, se atenúa él.
    pub fn emits(self) -> bool {
        matches!(self, Attr::Red | Attr::Green | Attr::Blue | Attr::White | Attr::Warm | Attr::Cool | Attr::Amber | Attr::Lime | Attr::Uv)
    }

    pub fn is_color(self) -> bool {
        self.emits() || matches!(self, Attr::Cyan | Attr::Magenta | Attr::Yellow)
    }

    /// No tiene sentido a medio camino: entre dos gobos se verían todos los de en medio.
    pub fn snaps(self) -> bool {
        matches!(self, Attr::Shutter | Attr::Color | Attr::Gobo | Attr::Prism | Attr::Speed | Attr::Other)
    }
}

/// Así empiezan los nombres de los tramos del obturador que lo abren y lo cierran.
pub const OPEN: &str = "Abierto";
pub const CLOSED: &str = "Cerrado";

/// Un tramo de un canal con su nombre: un gobo, un color de la rueda.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Cap {
    pub from: u8,
    pub to: u8,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl Cap {
    pub fn middle(&self) -> f32 {
        ((self.from as u16 + self.to as u16) / 2) as f32 / 255.0
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Channel {
    pub name: String,
    pub attr: Attr,
    /// Es la parte fina (los 8 bits bajos) de ese otro canal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fine_of: Option<u16>,
    #[serde(default)]
    pub default: u8,
    /// Lo que va de apagado a tope, si no es el canal entero. Puede ir al revés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<(u8, u8)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caps: Vec<Cap>,
}

impl Channel {
    pub fn new(attr: Attr) -> Channel {
        let default = if matches!(attr, Attr::Pan | Attr::Tilt) { 128 } else { 0 };
        Channel { name: attr.name().into(), attr, fine_of: None, default, range: None, caps: Vec::new() }
    }

    pub fn named(name: &str, attr: Attr, default: u8) -> Channel {
        Channel { name: name.into(), default, ..Channel::new(attr) }
    }

    fn fine(of: u16, attr: Attr) -> Channel {
        Channel { name: format!("{} fino", attr.name()), fine_of: Some(of), ..Channel::new(attr) }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Profile {
    pub maker: String,
    pub model: String,
    pub mode: String,
    pub channels: Vec<Channel>,
}

impl Profile {
    pub fn name(&self) -> String {
        [&self.maker, &self.model, &self.mode].into_iter().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join(" · ")
    }

    pub fn size(&self) -> String {
        if self.channels.len() == 1 { "1 canal".into() } else { format!("{} canales", self.channels.len()) }
    }

    pub fn find(&self, attr: Attr) -> Option<usize> {
        self.channels.iter().position(|c| c.attr == attr && c.fine_of.is_none())
    }

    pub fn has(&self, attr: Attr) -> bool {
        self.find(attr).is_some()
    }

    pub fn mixes_color(&self) -> bool {
        (self.has(Attr::Red) && self.has(Attr::Green) && self.has(Attr::Blue)) || (self.has(Attr::Cyan) && self.has(Attr::Magenta) && self.has(Attr::Yellow))
    }

    /// Con qué se cierra el obturador, si se sabe: canal y valor.
    pub fn closed(&self) -> Option<(usize, f32)> {
        let i = self.find(Attr::Shutter)?;
        Some((i, self.channels[i].caps.iter().find(|c| c.name.starts_with(CLOSED))?.middle()))
    }

    /// Sin canal de intensidad, pero con color que atenuar o un obturador que cerrar: se le da
    /// una de mentira. Sin ella, un blackout no lo apagaría.
    pub fn virtual_dimmer(&self) -> bool {
        !self.has(Attr::Dimmer) && (self.channels.iter().any(|c| c.attr.emits()) || self.closed().is_some())
    }

    /// Dónde está su intensidad. La de mentira va detrás del último canal.
    pub fn level(&self) -> Option<usize> {
        self.find(Attr::Dimmer).or_else(|| self.virtual_dimmer().then_some(self.channels.len()))
    }

    /// Lo que vale un canal que nadie ha tocado. Los de color, en blanco: basta subir la
    /// intensidad para que haya luz.
    pub fn default(&self, i: usize) -> f32 {
        let Some(c) = self.channels.get(i) else { return 0.0 };
        match c.attr {
            Attr::Dimmer => 0.0,
            Attr::Red | Attr::Green | Attr::Blue | Attr::White | Attr::Warm | Attr::Cool => 1.0,
            Attr::Amber | Attr::Lime | Attr::Uv => (!self.has(Attr::Red) && !self.has(Attr::White)) as u8 as f32,
            _ => c.default as f32 / 255.0,
        }
    }

    pub fn problem(&self) -> Option<&'static str> {
        if self.model.trim().is_empty() {
            Some("Falta el modelo")
        } else if self.channels.is_empty() {
            Some("No tiene canales")
        } else if self.channels.len() > 512 {
            Some("Tiene más de 512 canales")
        } else if self.channels.iter().enumerate().any(|(i, c)| c.fine_of.is_some_and(|f| f as usize == i || self.channels.get(f as usize).is_none_or(|c| c.fine_of.is_some()))) {
            Some("Hay un canal fino sin su canal principal")
        } else {
            None
        }
    }
}

/// Los de siempre, sin marca. Lo demás se importa o se escribe.
pub fn generic() -> Vec<Profile> {
    use Attr::*;
    let make = |model: &str, attrs: &[Attr]| Profile { maker: "Genérico".into(), model: model.into(), mode: String::new(), channels: attrs.iter().map(|a| Channel::new(*a)).collect() };
    let mut all = vec![
        make("Dimmer", &[Dimmer]),
        make("RGB", &[Red, Green, Blue]),
        make("RGBW", &[Red, Green, Blue, White]),
        make("RGBA", &[Red, Green, Blue, Amber]),
        make("RGBWA+UV", &[Red, Green, Blue, White, Amber, Uv]),
        make("Dimmer + RGB", &[Dimmer, Red, Green, Blue]),
        make("Dimmer + RGBW", &[Dimmer, Red, Green, Blue, White]),
        make("Dimmer + RGB + strobe", &[Dimmer, Red, Green, Blue, Shutter]),
        make("Blanco variable", &[Warm, Cool]),
        make("Dimmer + blanco variable", &[Dimmer, Warm, Cool]),
        make("Strobe", &[Shutter, Dimmer]),
        make("Máquina de humo", &[Fog]),
    ];
    let moving = |model: &str, rest: &[Attr]| {
        let mut channels = vec![Channel::new(Pan), Channel::fine(0, Pan), Channel::new(Tilt), Channel::fine(2, Tilt)];
        channels.extend(rest.iter().map(|a| Channel::new(*a)));
        Profile { maker: "Genérico".into(), model: model.into(), mode: String::new(), channels }
    };
    all.push(moving("Cabeza móvil wash", &[Dimmer, Shutter, Red, Green, Blue, White, Zoom]));
    all.push(moving("Cabeza móvil spot", &[Dimmer, Shutter, Color, Gobo, Prism, Focus]));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generics_are_sound() {
        for p in generic() {
            assert_eq!(p.problem(), None, "{}", p.name());
        }
    }

    #[test]
    fn dimmers() {
        let all = generic();
        let get = |m: &str| all.iter().find(|p| p.model == m).unwrap();
        assert_eq!(get("RGB").level(), Some(3));
        assert_eq!(get("Dimmer + RGB").level(), Some(0));
        assert_eq!(get("Máquina de humo").level(), None);
        assert_eq!((get("RGBA").default(0), get("RGBA").default(3)), (1.0, 0.0));
    }
}
