# Candela

Mesa de luces DMX para Linux: escenas, cuelist, efectos y cabezas móviles, por la red (Art-Net y sACN) o
por interfaces USB. Hermana de PixelSwitch 4K, PatchRed y RPG-Wall.

> **Sin probar con focos reales.** Hasta ahora solo ha funcionado contra el nodo simulado y contra puertos
> serie de mentira. La primera vez, fuera de un acto.

## Instalar

```sh
sudo apt install ./dist/candela_0.2.0_amd64.deb            # Ubuntu 26.04
sudo dnf install ./dist/candela-0.2.0-1.fc44.x86_64.rpm    # Fedora 44
```

Los paquetes se hacen con `scripts/deb.sh` y `scripts/rpm.sh`, en cualquier Linux con docker o podman, y
quedan en `dist/`. El manual de uso está dentro del programa, en «Ayuda» o con `F1`
(`crates/ui/src/ayuda.md`).

## Qué hace

- **Directo:** escenas de un toque con su fundido, escenas que se suman, cuelist con GO, master, faders de grupo y blackout.
- **Programar:** plano del escenario en vivo; luz, color, posición, fan y diez efectos al ritmo del tempo.
- **Biblioteca:** todas las escenas del espectáculo; en Directo, solo las que se quieran.
- **Patch:** mapa de cada universo, avisos de canales pisados y aparatos importados de la
  [Open Fixture Library](https://open-fixture-library.org).
- **Salidas:** Art-Net (con búsqueda de nodos), sACN, Enttec DMX USB Pro y cables FTDI tipo Open DMX.
- **Mandos MIDI**, también con la ventana minimizada.

La luz la lleva un hilo propio a 40 fotogramas por segundo, que no espera a la ventana. Lo que no se ha guardado
sobrevive a un cierre o a un apagón.

## Lo que no hace todavía

RDM, recibir DMX, barras por píxeles como un solo aparato, varias cuelists, ni manejarla desde otro equipo.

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

`tests/ofl` lleva tres aparatos de la Open Fixture Library (licencia MIT) para probar la importación.
