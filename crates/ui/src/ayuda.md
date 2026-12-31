# Primeros pasos

## De los focos a la primera escena

1. En **Patch**, «Añadir equipo…»: qué focos son, cuántos y la dirección que tienen puesta en su menú.
2. En **Salidas**, por dónde va la señal: un nodo de la red o un cable USB. Se añade apagada; se revisa y se enciende.
3. En **Programar**, se eligen focos, se les da luz y color, y «Guardar escena nueva…». Queda en la **Biblioteca**.
4. En **Directo**, cada escena es un botón.
5. **Control+S** guarda el espectáculo.

Sin salidas también se puede programar todo: el plano enseña cómo quedaría.

## Guardar

**Control+S** guarda el espectáculo, y **Control+mayúsculas+S** lo guarda con otro nombre. El punto naranja en «Espectáculos» avisa de que hay cambios sin guardar.

Si se cierra Candela o se va la luz sin haber guardado, no se pierde nada: al volver a abrirla los cambios siguen ahí, todavía sin guardar, y las escenas que había puestas entran de nuevo.

Control+Z deshace los cambios de escenas, patch, cuelist y salidas.

## Para probarlo sin focos

En **Espectáculos**, «Demostración» abre un escenario con 24 focos y escenas hechas.

# Directo

## Escenas

Un clic en la tarjeta y entra con su fundido, sustituyendo a la que hubiera. Las nueve primeras, también con las teclas del 1 al 9.

- Las que dicen **se suma** se ponen encima de la que hay, y con otro clic se quitan. Donde coinciden gana la más intensa.
- Los tres puntos, o el botón derecho: nombre, color, tiempo, orden, retocarla o quitarla de Directo.
- «Quitar de Directo» solo quita el botón: la escena sigue en la biblioteca y en la cuelist. Si es de las que se suman y está puesta, también se apaga.
- «+ Añadir escena» trae una de la biblioteca.
- Las muestras de abajo son los focos que lleva encendidos.
- «Quitar escenas» lo funde todo a negro.

## Cuelist

Las escenas en el orden del acto. **GO** o la barra espaciadora pasa a la siguiente, que es la del borde verde; «BACK» o la tecla de borrar vuelve a la anterior. Un clic en cualquiera salta a ella.

En los tres puntos de cada cue se le pone una nota, otro tiempo de fundido o que pase solo al siguiente.

## Master y grupos

**MASTER** baja todos los focos a la vez y cada grupo tiene el suyo. Se arrastran desde donde están, sin saltar; con mayúsculas, más fino. Dos clics los ponen a tope o a cero.

## Blackout

Apaga todos los focos esté donde esté la mesa, y para el humo. Al volver a pulsar quedan como estaban. No toca los canales fijados a mano en «Canales».

# Programar

## Elegir focos

Un clic en cada uno, rodearlos arrastrando o los botones de los grupos. Un clic en el fondo los deja. El número que sale en cada foco es su orden: así les llegan los efectos y el fan.

Con «Colocar» puesto, arrastrar los mueve por el plano.

## Luz, color y posición

Lo que se toca aquí **manda sobre las escenas** hasta que se suelta, y se ve en los focos de verdad en el momento.

- Un foco sin tocar está en blanco: basta subir la intensidad.
- En «Posición» se mueven todos a la vez y conservan la forma. «Fan» los abre o los cruza.
- Los gobos, colores de rueda y demás tramos salen con su nombre si el equipo se importó de un fichero.

## Efectos

Van al ritmo del **tempo** de arriba: se pulsa ahí siguiendo la música. «Vuelta» es cuántos golpes dura, y «Reparto» cuánto se retrasa cada foco respecto del anterior. En cada foco cabe uno de intensidad, uno de color y uno de movimiento.

## Guardar

- **Todo lo que se ve ahora:** una escena completa, que sustituye a la que haya.
- **Solo lo que he tocado:** para sumarla a otras. Sirve para un destello, un color de fondo o un efecto.

Las dos quedan en la biblioteca y, si se deja marcado, también en Directo.

## Cambiar una que ya existe

«Cargar escena…» la trae de la biblioteca. Los cambios se ven en los focos mientras se hacen. Después, «Guardar en…» la sustituye, «Guardar como nueva…» deja la de antes y hace otra, y «Descartar» la deja como estaba.

# Biblioteca

## Todas las escenas

Las del espectáculo, estén o no en Directo. Un clic en una la carga en Programar.

- **En Directo** le pone o le quita el botón.
- **Eliminar** la borra del todo, con los cues que la usan. Es el único sitio donde se eliminan. Control+Z la recupera mientras no se abra otro espectáculo ni se cierre Candela.

# Patch

## Añadir

Se elige la marca y el modelo, o se escribe parte del nombre arriba, y después el **modo**: el mismo que tenga puesto el foco en su menú. Vienen más de dos mil modelos, y no hace falta internet.

Candela propone el primer hueco libre. Los que pisan canales de otro salen en rojo. También se puede pulsar un canal libre del mapa.

La lista la han hecho voluntarios y puede tener errores. «Ver sus canales» sirve para compararlos con el manual, y «Copiar y cambiar…» para corregirlos: el corregido queda en **Propios**.

Si el foco no está en la lista:

- **Importar:** un fichero de open-fixture-library.org («Open Fixture Library JSON») o de QLC+ (.qxf), con todos sus modos.
- **Escribirlo a mano:** los canales en el orden de su manual. Queda en «Propios» para todos los espectáculos.

Una barra con varios píxeles va toda de un color. Para llevar cada píxel por separado, se pone como varios focos RGB seguidos.

## Saber cuál es cuál

«Encender para probar» pone ese foco a tope, haya lo que haya en las escenas.

## Focos que apuntan al revés

En los que cuelgan boca abajo o miran al otro lado: «Girar al revés» e «Inclinar al revés».

# Canales

## Lo que sale por el cable

Los 512 canales de cada universo con su valor de ahora mismo, de 0 a 255. Al pasar por encima dice de qué foco es cada uno.

## Fijar un canal

Se arrastra arriba o abajo y se queda en ese valor, por encima de las escenas y del blackout. Sirve para averiguar qué hace un canal. Dos clics lo sueltan. No se guarda con el espectáculo.

# Salidas

## Art-Net y sACN

Por la red, de cable mejor que wifi. «Buscar nodos Art-Net» enseña los que contestan y sus universos: con un clic se añade la salida.

- La IP en blanco manda a todos los de la red en Art-Net, y por multidifusión en sACN. Con muchos universos, mejor la IP de cada nodo.
- El primer universo de Art-Net es el **0**; el de sACN, el **1**.
- Si el ordenador tiene varias tarjetas, se elige la de los focos.

## Cables USB

- **USB Pro:** Enttec DMX USB Pro y compatibles. El más seguro de los dos.
- **USB sencillo:** Enttec Open DMX y otros cables con chip FTDI. El ritmo lo lleva el ordenador; si los focos parpadean, hace falta uno de los otros.

Si se desenchufa, vuelve sola al enchufarla. Si dice que no hay permiso y se acaba de instalar Candela, hay que desenchufarla y volver a enchufarla.

## Al cerrar

Los focos se quedan sin señal: unos mantienen lo último y otros se apagan. Se elige en el menú de cada foco.

# Mandos

## MIDI

Se enchufa, se pulsa «Aprender» en lo que se quiera manejar y se toca el botón o el fader. Funcionan aunque la ventana esté minimizada.

Un fader no actúa hasta que pasa por el nivel que hay en la mesa: así la luz no da un salto. Los botones con luz se encienden con su escena.

# Espectáculos

## Uno para cada acto

Cada uno lleva sus focos, escenas, cuelist y salidas.

- **Guardar** y **Guardar como…**, como en cualquier programa.
- **Volver a lo guardado** deshace todo lo cambiado desde la última vez que se guardó.
- **Nuevo con estos focos** sirve para otro acto en la misma sala: lleva también la biblioteca de escenas, con Directo y la cuelist vacíos.

Al abrir otro con cambios sin guardar, se pregunta qué hacer con ellos.

## Llevarlo a otro ordenador

«Exportar…» lo guarda en un fichero, e «Importar…» lo abre en el otro ordenador, con las salidas apagadas hasta que se revisen.

Los ficheros están en esta carpeta:

```
~/.config/candela/espectaculos
```
