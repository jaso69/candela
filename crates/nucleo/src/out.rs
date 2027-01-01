//! Manda cada universo por donde se haya dicho, y busca nodos Art-Net.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use anyhow::Result;
use socket2::{Domain, Protocol, SockRef, Socket, Type};

use crate::idioma::tr;
use crate::show::{Output, Show, Way};
use crate::t;
use crate::usb::Usb;
use crate::wire::{self, Node};

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Status {
    #[default]
    Off,
    Good,
    Bad(String),
}

/// Una tarjeta de red de este ordenador.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub name: String,
    pub ip: Ipv4Addr,
    pub broadcast: Ipv4Addr,
}

/// Las tarjetas de verdad primero: las de contenedores y máquinas virtuales no llevan a ningún foco.
pub fn cards() -> Vec<Card> {
    let mut all: Vec<Card> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match &i.addr {
            if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() => Some(Card { ip: a.ip, broadcast: a.broadcast.unwrap_or(Ipv4Addr::BROADCAST), name: i.name }),
            _ => None,
        })
        .collect();
    let inner = |c: &Card| ["docker", "br-", "veth", "virbr", "vnet", "tailscale", "podman", "tun", "wg"].iter().any(|p| c.name.starts_with(p));
    all.sort_by_key(|c| (inner(c), c.name.clone()));
    all
}

/// La que se ha elegido o, si no, la que lleva fuera; sin ninguna, la primera.
pub fn card(chosen: Option<Ipv4Addr>) -> Option<Card> {
    let all = cards();
    if chosen.is_some() {
        return all.into_iter().find(|c| Some(c.ip) == chosen);
    }
    // Conectar un UDP no manda nada: solo pregunta al sistema por dónde iría.
    let way_out = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.connect("192.0.2.1:9")?;
        s.local_addr()
    });
    let ip = way_out.ok().map(|a| a.ip());
    all.iter().find(|c| Some(IpAddr::V4(c.ip)) == ip).or(all.first()).cloned()
}

fn socket(port: u16) -> Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_broadcast(true)?;
    s.set_nonblocking(true)?;
    s.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
    Ok(s.into())
}

/// Un identificador que no cambia de un día a otro, como pide sACN.
fn identity() -> [u8; 16] {
    use std::hash::{Hash, Hasher};
    let machine = std::fs::read_to_string("/etc/machine-id").unwrap_or_else(|_| std::process::id().to_string());
    let half = |salt: u8| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ("candela", salt, &machine).hash(&mut h);
        h.finish().to_be_bytes()
    };
    let mut id = [0; 16];
    id[..8].copy_from_slice(&half(0));
    id[8..].copy_from_slice(&half(1));
    id[6] = id[6] & 0x0f | 0x40;
    id[8] = id[8] & 0x3f | 0x80;
    id
}

pub struct Outs {
    socket: Option<UdpSocket>,
    card: Option<Card>,
    looked: Option<Instant>,
    configured: (Vec<Output>, Option<Ipv4Addr>),
    usb: Vec<Option<Usb>>,
    pub status: Vec<Status>,
    seq: u8,
    cid: [u8; 16],
    pub nodes: Vec<Node>,
}

impl Default for Outs {
    fn default() -> Outs {
        Outs { socket: None, card: None, looked: None, configured: Default::default(), usb: vec![], status: vec![], seq: 0, cid: identity(), nodes: vec![] }
    }
}

impl Outs {
    fn configure(&mut self, show: &Show) {
        if self.configured.0 != show.outputs || self.configured.1 != show.interface {
            let old = std::mem::replace(&mut self.configured, (show.outputs.clone(), show.interface));
            for o in old.0.iter().filter(|o| !show.outputs.contains(o)) {
                self.end(o);
            }
            let mut before: Vec<_> = old.0.into_iter().zip(std::mem::take(&mut self.usb)).collect();
            // Las que siguen igual no se cortan.
            self.usb = show.outputs.iter().map(|o| before.iter_mut().find(|b| b.0 == *o).and_then(|b| b.1.take())).collect();
            // Fuera las otras antes de abrir ninguna: puede ser el mismo puerto.
            drop(before);
            self.status = vec![Status::Off; show.outputs.len()];
            for (i, o) in show.outputs.iter().enumerate().filter(|(_, o)| o.on) {
                let (port, pro) = match &o.way {
                    Way::UsbPro { port } => (port, true),
                    Way::OpenDmx { port } => (port, false),
                    _ => continue,
                };
                match self.usb[i] {
                    Some(_) => self.status[i] = Status::Good,
                    None => self.usb[i] = Some(Usb::start(port, pro)),
                }
            }
            self.looked = None;
        }
        // La red puede no estar todavía al arrancar, o cambiar de dirección.
        if self.looked.is_none_or(|l| l.elapsed() > Duration::from_secs(3)) {
            self.looked = Some(Instant::now());
            self.card = card(show.interface);
        }
    }

    fn net(&mut self) -> Result<&UdpSocket> {
        if self.socket.is_none() {
            // En el puerto de Art-Net, que es a donde contestan los nodos. Ocupado, se manda igual.
            self.socket = Some(socket(wire::ARTNET).or_else(|_| socket(0))?);
        }
        self.socket.as_ref().ok_or_else(|| anyhow::anyhow!(tr("sin red", "no network")))
    }

    fn send_net(&mut self, way: &Way, data: &[u8; 512], end: bool) -> Result<()> {
        let (seq, cid, card) = (self.seq, self.cid, self.card.clone());
        let there = || card.clone().ok_or_else(|| anyhow::anyhow!(tr("no hay red, o falta la tarjeta elegida", "no network, or the chosen card is missing")));
        let (packet, to) = match way {
            Way::ArtNet { to, universe } => {
                let ip = match to {
                    Some(ip) => *ip,
                    None => there()?.broadcast,
                };
                (wire::art_dmx(*universe, seq.max(1), data), SocketAddrV4::new(ip, wire::ARTNET))
            }
            Way::Sacn { to, universe, priority } => {
                let ip = match to {
                    Some(ip) => *ip,
                    None => {
                        let card = there()?;
                        SockRef::from(self.net()?).set_multicast_if_v4(&card.ip)?;
                        wire::sacn_group(*universe)
                    }
                };
                (wire::sacn(wire::Sacn { cid: &cid, universe: *universe, priority: *priority, seq, end }, data), SocketAddrV4::new(ip, wire::SACN))
            }
            _ => return Ok(()),
        };
        match self.net()?.send_to(&packet, to) {
            // Lleno: se pierde este, y detrás viene otro. Y si el otro no escucha, ya escuchará.
            Err(e) if !matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::ConnectionRefused) => Err(match e.kind() {
                ErrorKind::NetworkUnreachable | ErrorKind::HostUnreachable => anyhow::anyhow!(t!("no se llega a {}", "{} cannot be reached", to.ip())),
                _ => e.into(),
            }),
            _ => Ok(()),
        }
    }

    fn end(&mut self, o: &Output) {
        if let (true, Way::Sacn { .. }) = (o.on, &o.way) {
            for _ in 0..3 {
                let _ = self.send_net(&o.way, &[0; 512], true);
                self.seq = self.seq.wrapping_add(1);
            }
        }
    }

    pub fn send(&mut self, show: &Show, universes: &BTreeMap<u16, [u8; 512]>) {
        self.configure(show);
        self.seq = self.seq.wrapping_add(1);
        for (i, o) in show.outputs.iter().enumerate().filter(|(_, o)| o.on) {
            let Some(data) = universes.get(&o.universe) else { continue };
            if let Some(usb) = &self.usb[i] {
                usb.send(data);
                if let Some(news) = usb.news() {
                    self.status[i] = news.map_or(Status::Good, Status::Bad);
                }
                continue;
            }
            self.status[i] = match self.send_net(&o.way, data, false) {
                Ok(()) => Status::Good,
                Err(e) => Status::Bad(format!("{e:#}")),
            };
        }
        self.listen();
    }

    /// Pregunta quién hay. Las respuestas van llegando.
    pub fn search(&mut self, extra: &[Ipv4Addr]) -> Result<()> {
        self.nodes.clear();
        let card = self.card.clone().map(|c| c.broadcast);
        let mut sent = Err(anyhow::anyhow!(tr("no hay red, o falta la tarjeta elegida", "no network, or the chosen card is missing")));
        for ip in card.into_iter().chain(extra.iter().copied()) {
            let one = self.net()?.send_to(&wire::art_poll(), (ip, wire::ARTNET));
            if sent.is_err() {
                sent = one.map(|_| ()).map_err(Into::into);
            }
        }
        sent
    }

    fn listen(&mut self) {
        let Some(s) = &self.socket else { return };
        let mut buffer = [0; 1024];
        // También llega lo que manden otros a todos: con un tope, para no quedarse aquí.
        for _ in 0..200 {
            match s.recv_from(&mut buffer) {
                Ok((n, from)) => {
                    let IpAddr::V4(ip) = from.ip() else { continue };
                    let Some(node) = wire::read_poll_reply(&buffer[..n], ip) else { continue };
                    let room = self.nodes.len() < 200;
                    match self.nodes.iter_mut().find(|n| n.ip == node.ip && n.name == node.name) {
                        // Los de más de cuatro puertos contestan varias veces.
                        Some(known) => {
                            known.universes.extend(node.universes);
                            known.universes.sort();
                            known.universes.dedup();
                        }
                        None if room => self.nodes.push(node),
                        None => {}
                    }
                }
                Err(e) if e.kind() == ErrorKind::ConnectionRefused => {}
                Err(_) => return,
            }
        }
    }
}

impl Drop for Outs {
    fn drop(&mut self) {
        for o in std::mem::take(&mut self.configured.0) {
            self.end(&o);
        }
    }
}
