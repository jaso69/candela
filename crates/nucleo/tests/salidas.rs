//! De punta a punta, contra el nodo simulado y contra un puerto serie de mentira.

use std::io::Read;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use candela_nucleo::out::Status;
use candela_nucleo::{Motor, Output, Show, Way, profile};
use candela_sim::Node;

fn wait(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(start.elapsed() < Duration::from_secs(5), "no llega: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn show(ways: Vec<Way>) -> (Show, u32) {
    let mut s = Show::default();
    let id = s.add(Arc::new(profile::generic()[0].clone()), "A", 1, 1, 7)[0];
    s.outputs = ways.into_iter().map(|way| Output { on: true, universe: 1, way }).collect();
    (s, id)
}

#[test]
fn network() {
    let ip = Ipv4Addr::new(127, 0, 0, 3);
    let node = Node::start(ip).unwrap();
    let (s, id) = show(vec![Way::ArtNet { to: Some(ip), universe: 0x0102 }, Way::Sacn { to: Some(ip), universe: 9, priority: 100 }]);
    let (m, running) = Motor::start(s, vec![ip]);
    m.live(|l, _| l.manual.set(id, 0, 1.0));
    for key in [("Art-Net", 0x0102), ("sACN", 9)] {
        wait(key.0, || node.seen().universes.get(&key).is_some_and(|d| d.len() == 512 && d[6] == 255 && d[5] == 0));
    }
    assert_eq!(m.view().status, [Status::Good, Status::Good]);
    m.search();
    wait("el nodo", || m.view().nodes.iter().any(|n| n.ip == ip && n.name == "Nodo simulado" && n.universes == [0, 1, 2, 3]));
    // El ritmo: cerca de 40 por segundo en cada una.
    let before = node.seen().packets;
    std::thread::sleep(Duration::from_secs(1));
    let rate = node.seen().packets - before;
    assert!((60..=84).contains(&rate), "{rate}");
    drop(running);
    wait("la despedida", || node.seen().ended.contains(&9));
}

fn serial() -> (std::fs::File, String) {
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap().into_string().unwrap();
    (master.into(), name)
}

#[test]
fn usb() {
    let ((mut pro, pro_port), (mut open, open_port)) = (serial(), serial());
    let (s, id) = show(vec![Way::UsbPro { port: pro_port }, Way::OpenDmx { port: open_port }, Way::UsbPro { port: "/dev/no-existe".into() }]);
    let (m, _running) = Motor::start(s, vec![]);
    m.live(|l, _| l.manual.set(id, 0, 1.0));
    let mut packet = [0; 518];
    wait("USB Pro", || {
        pro.read_exact(&mut packet).unwrap();
        packet[..5] == [0x7e, 6, 1, 2, 0] && packet[517] == 0xe7 && packet[11] == 255
    });
    let mut packet = [0; 513];
    wait("Open DMX", || {
        open.read_exact(&mut packet).unwrap();
        packet[0] == 0 && packet[7] == 255
    });
    wait("el aviso", || m.view().status[2] == Status::Bad("no está enchufada".into()));
    assert_eq!(m.view().status[..2], [Status::Good, Status::Good]);
}
