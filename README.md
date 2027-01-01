# Candela

Mesa de luces DMX para Linux: escenas, cuelist, efectos y cabezas móviles, por la red (Art-Net y sACN) o
por interfaces USB. Hermana de PixelSwitch 4K, PatchRed y RPG-Wall.

## English

Candela is a DMX lighting console for Linux: one-touch scenes, a cue list with GO, effects and moving heads, with a live
view of the stage plan and more than 2,000 fixture models. It outputs over Art-Net, sACN or USB interfaces. Free and open
source, GPL-3.0.

- **Download:** `.deb` for Ubuntu and `.rpm` for Fedora, in [Releases](https://github.com/jaso69/candela/releases/latest).
- **More information and screenshots:** [studioav-os.com/en/candela](https://studioav-os.com/en/candela/)
- **Language:** the interface and the manual are in English and Spanish. It follows the system language, and the
  EN/ES button at the top changes it. The rest of this README is in Spanish.

Part of [StudioAV-OS](https://studioav-os.com/en/), a Linux distribution for auditoriums and control rooms. Issues in English are welcome.

## Instalar

```sh
sudo apt install ./dist/candela_0.4.0_amd64.deb            # Ubuntu 26.04
sudo dnf install ./dist/candela-0.4.0-1.fc44.x86_64.rpm    # Fedora 44
```

Los paquetes se hacen con `scripts/deb.sh` y `scripts/rpm.sh`, en cualquier Linux con docker o podman, y
quedan en `dist/`. El manual de uso está dentro del programa, en «Ayuda» o con `F1`
(`crates/ui/src/ayuda.md`).

## Qué hace

- **Idioma:** español e inglés, el del sistema o el que se elija con el botón EN/ES de arriba.
- **Directo:** escenas de un toque con su fundido, escenas que se suman, cuelist con GO, master, faders de grupo y blackout.
- **Programar:** plano del escenario en vivo; luz, color, posición, fan y diez efectos al ritmo del tempo.
- **Biblioteca:** todas las escenas del espectáculo; en Directo, solo las que se quieran.
- **Patch:** más de 2.000 modelos por marca y modo, sin internet; mapa de cada universo y avisos de canales pisados.
  Vienen de la [Open Fixture Library](https://open-fixture-library.org) (MIT) y de
  [QLC+](https://www.qlcplus.org) (Apache 2.0), y se pueden importar más de las dos.
- **Salidas:** Art-Net (con búsqueda de nodos), sACN, Enttec DMX USB Pro y cables FTDI tipo Open DMX.
- **Mandos MIDI**, también con la ventana minimizada.

La luz la lleva un hilo propio a 40 fotogramas por segundo, que no espera a la ventana. Lo que no se ha guardado
sobrevive a un cierre o a un apagón.

## Lo que no hace todavía

RDM, recibir DMX, manejar por separado los píxeles de una barra, varias cuelists, ni manejarla desde otro ordenador.

## Desarrollar sin focos

```sh
cargo run --bin candela-sim                 # un nodo Art-Net y sACN de mentira, solo en este ordenador
cargo run --bin candela -- --simulado       # «Buscar nodos» también lo encuentra a él
cargo run --bin candela -- --demo           # el escenario de demostración, sin guardar nada
cargo test
```

Para compilar hacen falta Rust 1.95 y las cabeceras de ALSA (`alsa-lib-devel` o `libasound2-dev`). Compilando a mano, el permiso para el USB:
`sudo cp empaquetado/60-candela.rules /etc/udev/rules.d/`.

| Carpeta | Qué es |
|---|---|
| `crates/nucleo` | Aparatos, escenas, motor de luz y salidas |
| `crates/ui` | La ventana y los mandos MIDI |
| `crates/sim` | El nodo simulado |

La biblioteca de aparatos es `crates/nucleo/datos/aparatos.gz`; cómo se rehace está en
`crates/nucleo/examples/biblioteca.rs`, y las licencias, en `crates/nucleo/datos/LICENCIAS`. `tests/ofl` y
`tests/qxf` llevan aparatos de esas dos bibliotecas para probar la importación.
