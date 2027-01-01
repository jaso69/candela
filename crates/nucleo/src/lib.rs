//! Todo lo de Candela menos la ventana: qué aparatos hay, qué escenas, qué vale cada canal
//! en cada momento y por dónde sale.

pub mod idioma;
pub mod library;
pub mod live;
pub mod motor;
pub mod ofl;
pub mod out;
pub mod profile;
pub mod qxf;
pub mod show;
pub mod store;
pub mod usb;
pub mod wire;

pub use live::Live;
pub use motor::{Motor, View};
pub use profile::{Attr, Cap, Channel, Profile};
pub use show::{Cue, Effect, Fixture, Group, Id, Kind, Look, Output, Scene, Show, Way};
