//! `candela-sim`: enseña en el terminal lo que le llega al nodo de mentira.

use std::fmt::Write;
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    let node = candela_sim::Node::start(candela_sim::IP)?;
    let mut before = 0;
    loop {
        let s = node.seen();
        let mut out = format!("\x1b[2J\x1b[HNodo simulado en {}: {} paquetes por segundo (Ctrl+C para salir)\n", candela_sim::IP, (s.packets - before) * 5);
        before = s.packets;
        for ((protocol, universe), data) in &s.universes {
            let used = data.iter().rposition(|v| *v > 0).map_or(0, |i| i + 1).div_ceil(32).max(1);
            writeln!(out, "\n{protocol}, universo {universe}")?;
            for (i, row) in data.chunks(32).take(used).enumerate() {
                write!(out, "{:>4} ", i * 32 + 1)?;
                row.iter().try_for_each(|v| write!(out, "{}", [' ', '░', '▒', '▓', '█'][(*v as usize).div_ceil(64)]))?;
                writeln!(out, "  {}", row.iter().map(|v| format!("{v:>3}")).collect::<Vec<_>>().join(" "))?;
            }
        }
        print!("{out}");
        std::io::Write::flush(&mut std::io::stdout())?;
        std::thread::sleep(Duration::from_millis(200));
    }
}
