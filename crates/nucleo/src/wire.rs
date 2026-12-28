//! Los paquetes de Art-Net y sACN (E1.31).

use std::net::Ipv4Addr;

pub const ARTNET: u16 = 6454;
pub const SACN: u16 = 5568;
const ART: &[u8; 8] = b"Art-Net\0";
const ACN: &[u8; 12] = b"ASC-E1.17\0\0\0";

/// `universe`: el de 15 bits, red y subred incluidas, desde 0.
pub fn art_dmx(universe: u16, seq: u8, data: &[u8; 512]) -> Vec<u8> {
    let mut p = ART.to_vec();
    p.extend([0x00, 0x50, 0, 14, seq, 0, universe as u8, (universe >> 8) as u8 & 0x7f, 2, 0]);
    p.extend(data);
    p
}

pub fn art_poll() -> Vec<u8> {
    let mut p = ART.to_vec();
    p.extend([0x00, 0x20, 0, 14, 0, 0]);
    p
}

/// Un nodo que ha contestado.
#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    pub ip: Ipv4Addr,
    pub name: String,
    /// Los universos que saca.
    pub universes: Vec<u16>,
}

pub fn art_poll_reply(ip: Ipv4Addr, name: &str, universe: u16, ports: u8) -> Vec<u8> {
    let mut p = vec![0; 239];
    p[..8].copy_from_slice(ART);
    p[9] = 0x21;
    p[10..14].copy_from_slice(&ip.octets());
    p[14..16].copy_from_slice(&ARTNET.to_le_bytes());
    p[18] = (universe >> 8) as u8 & 0x7f;
    p[19] = (universe >> 4) as u8 & 0x0f;
    let n = name.len().min(17);
    p[26..26 + n].copy_from_slice(&name.as_bytes()[..n]);
    p[173] = ports.min(4);
    for i in 0..ports.min(4) as usize {
        p[174 + i] = 0x80;
        p[190 + i] = (universe as u8 & 0x0f) + i as u8;
    }
    p
}

pub fn read_poll_reply(p: &[u8], from: Ipv4Addr) -> Option<Node> {
    // Algunos nodos antiguos mandan menos de los 239 octetos.
    if p.len() < 194 || &p[..8] != ART || p[8..10] != [0x00, 0x21] {
        return None;
    }
    let text = |r: std::ops::Range<usize>| String::from_utf8_lossy(p[r].split(|b| *b == 0).next().unwrap_or_default()).trim().to_owned();
    let (short, long) = (text(26..44), text(44..108));
    let high = (p[18] as u16 & 0x7f) << 8 | (p[19] as u16 & 0x0f) << 4;
    let universes = (0..p[173].min(4) as usize).filter(|i| p[174 + i] & 0x80 != 0).map(|i| high | (p[190 + i] as u16 & 0x0f)).collect();
    Some(Node { ip: from, name: if short.is_empty() { long } else { short }, universes })
}

pub struct Sacn<'a> {
    pub cid: &'a [u8; 16],
    pub universe: u16,
    pub priority: u8,
    pub seq: u8,
    /// El último: que nadie espere más.
    pub end: bool,
}

pub fn sacn(h: Sacn, data: &[u8; 512]) -> Vec<u8> {
    let mut p = Vec::with_capacity(638);
    let length = |from: u16| (0x7000 | (638 - from)).to_be_bytes();
    p.extend([0, 0x10, 0, 0]);
    p.extend(ACN);
    p.extend(length(16));
    p.extend(4u32.to_be_bytes());
    p.extend(h.cid);
    p.extend(length(38));
    p.extend(2u32.to_be_bytes());
    let mut name = [0; 64];
    name[..7].copy_from_slice(b"Candela");
    p.extend(name);
    p.extend([h.priority.min(200), 0, 0, h.seq, if h.end { 0x40 } else { 0 }]);
    p.extend(h.universe.to_be_bytes());
    p.extend(length(115));
    p.extend([0x02, 0xa1, 0, 0, 0, 1, 0x02, 0x01, 0]);
    p.extend(data);
    p
}

pub fn sacn_group(universe: u16) -> Ipv4Addr {
    let [hi, lo] = universe.to_be_bytes();
    Ipv4Addr::new(239, 255, hi, lo)
}

/// Lo que espera un Enttec DMX USB Pro.
pub fn usb_pro(data: &[u8; 512]) -> Vec<u8> {
    let mut p = vec![0x7e, 6, 0x01, 0x02, 0];
    p.extend(data);
    p.push(0xe7);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_places() {
        let mut data = [0; 512];
        (data[0], data[511]) = (1, 9);
        let a = art_dmx(0x0123, 5, &data);
        assert_eq!((a.len(), &a[12..18], a[18], a[529]), (530, &[5, 0, 0x23, 0x01, 2, 0][..], 1, 9));
        let s = sacn(Sacn { cid: &[7; 16], universe: 258, priority: 100, seq: 3, end: true }, &data);
        assert_eq!(s.len(), 638);
        assert_eq!((&s[16..18], &s[38..40], &s[115..117]), (&[0x72, 0x6e][..], &[0x72, 0x58][..], &[0x72, 0x0b][..]));
        assert_eq!((s[108], s[111], s[112], &s[113..115], s[125], s[126], s[637]), (100, 3, 0x40, &[1, 2][..], 0, 1, 9));
        assert_eq!(sacn_group(258), Ipv4Addr::new(239, 255, 1, 2));
        let u = usb_pro(&data);
        assert_eq!((u.len(), u[2] as usize | (u[3] as usize) << 8, u[517]), (518, 513, 0xe7));
    }

    #[test]
    fn nodes() {
        let ip = Ipv4Addr::new(10, 0, 0, 9);
        let node = read_poll_reply(&art_poll_reply(ip, "Nodo", 0x0112, 2), ip).unwrap();
        assert_eq!(node, Node { ip, name: "Nodo".into(), universes: vec![0x112, 0x113] });
        assert_eq!(read_poll_reply(&art_poll(), ip), None);
    }
}
