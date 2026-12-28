//! Un nodo de mentira: contesta como uno de Art-Net y escucha también sACN. Vive en una
//! dirección propia de este ordenador, así que no sale nada a la red.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use socket2::{Domain, Socket, Type};

pub const IP: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
const NAME: &[u8] = b"Nodo simulado";

#[derive(Default, Clone)]
pub struct Seen {
    /// Por protocolo y universo.
    pub universes: BTreeMap<(&'static str, u16), Vec<u8>>,
    pub packets: u64,
    /// Los flujos sACN que se han despedido.
    pub ended: Vec<u16>,
}

pub struct Node {
    seen: Arc<Mutex<Seen>>,
}

fn bind(ip: Ipv4Addr, port: u16) -> Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
    s.set_reuse_address(true)?;
    s.bind(&SocketAddrV4::new(ip, port).into())?;
    Ok(s.into())
}

impl Node {
    pub fn start(ip: Ipv4Addr) -> Result<Node> {
        let seen = Arc::new(Mutex::new(Seen::default()));
        for (port, read) in [(6454, art as fn(&UdpSocket, SocketAddr, &[u8], &mut Seen)), (5568, sacn)] {
            let (socket, seen) = (bind(ip, port)?, seen.clone());
            std::thread::spawn(move || {
                let mut b = [0; 1500];
                loop {
                    match socket.recv_from(&mut b) {
                        Ok((n, from)) => read(&socket, from, &b[..n], &mut seen.lock().unwrap()),
                        Err(_) => std::thread::sleep(Duration::from_millis(100)),
                    }
                }
            });
        }
        Ok(Node { seen })
    }

    pub fn seen(&self) -> Seen {
        self.seen.lock().unwrap().clone()
    }
}

/// Escrito aparte de lo que manda Candela, a partir de la norma: si se equivocan, que no sea en lo mismo.
fn art(socket: &UdpSocket, from: SocketAddr, p: &[u8], seen: &mut Seen) {
    if p.len() < 12 || &p[..8] != b"Art-Net\0" {
        return;
    }
    match u16::from_le_bytes([p[8], p[9]]) {
        0x2000 => {
            let mut r = [0u8; 239];
            r[..8].copy_from_slice(b"Art-Net\0");
            r[8..10].copy_from_slice(&0x2100u16.to_le_bytes());
            r[14..16].copy_from_slice(&6454u16.to_le_bytes());
            r[26..26 + NAME.len()].copy_from_slice(NAME);
            r[173] = 4;
            for i in 0..4 {
                r[174 + i] = 0x80;
                r[190 + i] = i as u8;
            }
            let _ = socket.send_to(&r, from);
        }
        0x5000 if p.len() >= 18 => {
            let length = u16::from_be_bytes([p[16], p[17]]) as usize;
            if let Some(data) = p.get(18..18 + length) {
                seen.packets += 1;
                seen.universes.insert(("Art-Net", u16::from_le_bytes([p[14], p[15]])), data.to_vec());
            }
        }
        _ => {}
    }
}

fn sacn(_: &UdpSocket, _: SocketAddr, p: &[u8], seen: &mut Seen) {
    let ok = p.len() == 638 && &p[4..13] == b"ASC-E1.17" && p[21] == 4 && p[43] == 2 && p[117] == 2 && p[125] == 0;
    if !ok {
        return;
    }
    let universe = u16::from_be_bytes([p[113], p[114]]);
    if p[112] & 0x40 != 0 {
        seen.ended.push(universe);
        seen.universes.remove(&("sACN", universe));
        return;
    }
    seen.packets += 1;
    seen.universes.insert(("sACN", universe), p[126..].to_vec());
}
