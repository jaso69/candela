//! Interfaces USB. Cada una con su hilo: escribir en ellas se espera a que el cable trague.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use anyhow::{Context, Result};
use rustix::termios::{self, ControlModes, OptionalActions};

use crate::idioma::tr;
use crate::wire;

/// Los puertos que hay: la ruta que no cambia al enchufarlo en otro sitio, y un nombre legible.
pub fn ports() -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    let mut known = Vec::new();
    for e in std::fs::read_dir("/dev/serial/by-id").into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        known.extend(e.path().canonicalize());
        all.push((e.path().to_string_lossy().into_owned(), name.trim_start_matches("usb-").replace('_', " ")));
    }
    for e in std::fs::read_dir("/dev").into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if (name.starts_with("ttyUSB") || name.starts_with("ttyACM")) && !known.contains(&e.path()) {
            all.push((e.path().to_string_lossy().into_owned(), name));
        }
    }
    all.sort();
    all
}

fn open(port: &str, pro: bool) -> Result<File> {
    let f = OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(port).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => anyhow::anyhow!(tr("no está enchufada", "not plugged in")),
        std::io::ErrorKind::PermissionDenied => anyhow::anyhow!(tr("sin permiso para usarla: falta la regla udev del paquete o estar en el grupo dialout", "no permission to use it: the package's udev rule is missing, or you are not in the dialout group")),
        _ => e.into(),
    })?;
    termios::ioctl_tiocexcl(&f).context(tr("la está usando otro programa", "another program is using it"))?;
    let mut t = termios::tcgetattr(&f).context(tr("no es un puerto serie", "not a serial port"))?;
    t.make_raw();
    t.control_modes |= ControlModes::CLOCAL | ControlModes::CREAD | ControlModes::CSTOPB;
    t.control_modes -= ControlModes::CRTSCTS;
    // A la Pro le da igual: por dentro va por USB. En las otras es la velocidad del DMX.
    t.set_speed(if pro { 57_600 } else { 250_000 })?;
    termios::tcsetattr(&f, OptionalActions::Now, &t).context(tr("no admite la velocidad del DMX", "it does not support the DMX speed"))?;
    // Abierto sin esperar por si no hay nadie; a partir de aquí, escribir sí espera.
    let flags = rustix::fs::fcntl_getfl(&f)?;
    rustix::fs::fcntl_setfl(&f, flags - rustix::fs::OFlags::NONBLOCK)?;
    Ok(f)
}

/// Un corte en la línea, y el paquete detrás.
fn send_open(f: &mut File, data: &[u8; 512]) -> Result<()> {
    let fd = f.as_raw_fd();
    for (order, wait) in [(libc::TIOCSBRK, 110), (libc::TIOCCBRK, 16)] {
        // SAFETY: el descriptor es de `f`, que sigue abierto, y estas órdenes no llevan argumento.
        if unsafe { libc::ioctl(fd, order as _) } < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        std::thread::sleep(Duration::from_micros(wait));
    }
    let mut packet = [0; 513];
    packet[1..].copy_from_slice(data);
    f.write_all(&packet)?;
    Ok(termios::tcdrain(&*f)?)
}

pub struct Usb {
    tx: SyncSender<[u8; 512]>,
    errors: Receiver<Option<String>>,
}

impl Usb {
    pub fn start(port: &str, pro: bool) -> Usb {
        let (tx, frames) = sync_channel::<[u8; 512]>(1);
        let (report, errors) = std::sync::mpsc::channel();
        let port = port.to_owned();
        std::thread::spawn(move || {
            let mut last = [0; 512];
            loop {
                let run = |last: &mut [u8; 512]| -> Result<bool> {
                    let mut f = open(&port, pro)?;
                    let _ = report.send(None);
                    loop {
                        match frames.recv_timeout(Duration::from_millis(if pro { 500 } else { 25 })) {
                            Ok(d) => *last = d,
                            Err(RecvTimeoutError::Timeout) => {}
                            Err(RecvTimeoutError::Disconnected) => return Ok(true),
                        }
                        if pro {
                            f.write_all(&wire::usb_pro(last))?;
                        } else {
                            send_open(&mut f, last)?;
                        }
                    }
                };
                match run(&mut last) {
                    Ok(_) => return,
                    Err(e) => {
                        if report.send(Some(format!("{e:#}"))).is_err() {
                            return;
                        }
                    }
                }
                // Se vuelve a probar: la habrán desenchufado.
                for _ in 0..8 {
                    std::thread::sleep(Duration::from_millis(250));
                    if let Err(std::sync::mpsc::TryRecvError::Disconnected) = frames.try_recv() {
                        return;
                    }
                }
            }
        });
        Usb { tx, errors }
    }

    /// Si aún está con el anterior, este se pierde: detrás viene otro.
    pub fn send(&self, data: &[u8; 512]) {
        if let Err(TrySendError::Disconnected(_)) = self.tx.try_send(*data) {}
    }

    /// Si ha cambiado algo: qué le pasa, o que ya va.
    pub fn news(&self) -> Option<Option<String>> {
        self.errors.try_iter().last()
    }
}
