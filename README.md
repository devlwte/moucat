![Moucat](capturas/portada.png)

# Moucat

Moucat es un gato que vive en tu escritorio de Windows y acompaña al puntero. Maúlla cuando haces clic, golpea un teclado mientras escribes, baila con la música y se duerme si dejas el equipo quieto. Puedes tener uno o dos, ponerles nombre y armarles una casa.

Ocupa unos 2 MB y no se conecta a internet, salvo que le pidas avisar de versiones nuevas. Si quieres, puede visitar a los gatos de otras personas de tu red.

**[Descargar la última versión](https://github.com/devlwte/moucat/releases/latest)**

![Gestos](capturas/gestos.gif)

## Cómo empezar

1. Descarga `Moucat-Setup-1.3.0.exe` y ábrelo.
2. Elige si quieres un acceso directo en el escritorio y que el gato aparezca al iniciar Windows. No hacen falta permisos de administrador.
3. Pulsa **Terminar**. El gato aparece junto al puntero y su cara sale en la bandeja, al lado del reloj.
4. Haz clic izquierdo en esa cara para personalizarlo, o clic derecho para ver el menú.

![Instalador de Moucat](capturas/instalador.png)

Windows puede mostrar «Windows protegió su PC», porque el instalador no lleva un certificado de pago. Si lo descargaste de esta página, pulsa **Más información** y luego **Ejecutar de todas formas**. En la página de descarga está la huella SHA-256 para comprobar el archivo:

```powershell
Get-FileHash .\Moucat-Setup-1.3.0.exe
```

Para enterarte de las versiones nuevas, enciende **Avisar de versiones nuevas** en la ventana de personalización: pregunta a GitHub una vez al día y te deja un botón para descargarla.

Para actualizar, abre el instalador nuevo: cierra el gato, cambia el programa y conserva tus ajustes. Si usabas la versión 1.0.0, que no se instalaba, cierra el gato y copia tu `moucat.ini` a `%LOCALAPPDATA%\Programs\Moucat`.

Para cerrarlo, haz clic derecho en su icono de la bandeja y elige **Cerrar Moucat**. Para quitarlo del equipo, desinstálalo desde **Configuración > Aplicaciones**. Al final te pregunta si también quieres borrar los ajustes de tus gatos.

Probado en Windows 11 de 64 bits.

## Qué hace

| Tú | El gato |
|---|---|
| Mueves el mouse | Camina o corre hasta quedar al lado del puntero |
| Haces clic | Maúlla y toca con una pata; con el botón central, con las dos |
| Giras la rueda | Se hace bola y da vueltas |
| Pasas el puntero despacio sobre él | Ronronea y suelta corazones |
| Sacudes el mouse | Ronronea; si lo sacudes muy fuerte, se marea |
| Escribes | Golpea un teclado a tu ritmo |
| Pones música | Baila siguiendo los golpes |
| Copias algo | Atrapa un papel que cae |
| Arrastras un archivo | Lleva una hoja en la boca |
| Mandas algo a la papelera | Se lo come hecho una bola |
| Dejas de usar el equipo | Se lame, caza una mariposa, bosteza y se duerme |
| Llevas 50 minutos seguidos | Te saluda con una taza para que descanses |
| Te queda poca batería | Se agota; al enchufar el cargador salta contento |

De noche se pone un gorrito y se duerme antes. Con una aplicación a pantalla completa, se esconde.

## Personalización

Puedes estirar la ventana o maximizarla: todo crece con ella. La próxima vez se abre donde la dejaste y del mismo tamaño.

![Pestaña Aspecto](capturas/ventana-aspecto.png)

Hay doce gatos, cinco opciones de accesorio, siete de collar y tres tamaños. Llega de cachorro y crece un poco cada día hasta los catorce; si lo prefieres adulto desde el principio, apaga «Crecer desde cachorro».

![Los doce aspectos](capturas/aspectos.png)

En **Comportamiento** eliges qué reacciones quieres y el volumen de los gatos, que no cambia el del equipo.

![Pestaña Comportamiento](capturas/ventana-comportamiento.png)

- **Modo libre:** deja de seguir al puntero. Pasea por las ventanas y la barra de tareas, juega, y a veces caza el puntero si lo dejas quieto. Para llamarlo, sacude el mouse.
- **Ocultar puntero:** cambia la flecha por un puntito. La barra de abajo ajusta su tamaño de 100 a 400 %.

El gato aprende. En modo libre repite más lo que haces seguir de caricias y menos lo que termina en un mareo.

## Segundo gato

Actívalo a la izquierda de la ventana. Tiene su propio aspecto, nombre y gustos, y vive siempre en modo libre. Entre ellos pelean en broma, se lamen, se persiguen y duermen juntos.

## Sus cosas y su casa

La bola de estambre, el plato y la cama se encienden en **Cosas y casa** y se arrastran por el escritorio adonde quieras. La bola se puede lanzar. El plato se llena con un clic.

![Pestaña Cosas y casa](capturas/ventana-cosas.png)

La casa tiene de uno a tres pisos, con cuatro huecos en cada uno. Los gatos usan todo lo que pongas: se afilan las uñas en el rascador, se esconden en la caja, miran los peces y encienden la lámpara. En la repisa quedan de recuerdo los últimos cuatro regalos que recibieron.

![La casa de día y de noche](capturas/casa.png)

Para decorarla, pulsa **Armar casa**, arrastra las piezas del catálogo a los huecos y termina con **Listo**. Una pieza se quita arrastrándola fuera de la casa, y la casa entera se mueve tirando del techo.

![Catálogo de piezas](capturas/catalogo.png)

## Visitas entre gatos

En la pestaña **Mundo** puedes juntarte con la gente de tu misma red. Cada persona conserva su gato, y los gatos se visitan: si el tuyo sale por la derecha de tu pantalla, entra por la izquierda de la otra, a la misma altura y con su nombre encima.

![Pestaña Mundo](capturas/ventana-mundo.png)

1. Enciende **Mundo de tu red**. Si Windows pregunta, permite el acceso en redes privadas. Eso crea tu mundo y te hace su padre.
2. Dale el código a quien quieras invitar. Esa persona enciende su mundo y lo escribe en **Código**.
3. Coloca a cada quien donde está de verdad: elige a la persona y luego un hueco de la cuadrícula. Así cada gato sale por el lado correcto.
4. Elige quién puede entrar en tu pantalla: **Todos**, **Con permiso** o **Nadie**. Con permiso, Moucat te avisa cuando llega alguien nuevo y tú decides. Si tienes apagadas las notificaciones de Windows, míralo en esta pestaña.

Para que tu gato salga, enciende el **Modo libre**. Visita a los demás cada pocos minutos, o cuando eliges a alguien y pulsas **Visitar**. Si le cambias el aspecto o el nombre mientras está fuera, allí también cambia al momento. Puedes llamarlo con **Que vuelva**, mandar una visita a su casa o bloquear a alguien. Caben tres visitas a la vez.

Las visitas están como en su casa: comen de tu plato, duermen en tu cama, corren tras la bola y juegan entre ellas. De tu casa usan todo menos la caja y la pecera, donde solo cabe un gato. Si tienes un segundo gato, él también viaja, aunque el primero no esté en modo libre.

El padre puede sacar a alguien del mundo con **Sacar**. Para que vuelva, sin elegir a nadie en la cuadrícula, pulsa **Readmitir** en ese mismo sitio.

Los gatos juegan con las visitas, y así se hacen amigos: un corazón cuando ya se conocen, dos cuando son amigos y tres cuando son mejores amigos. Los amigos se visitan más a menudo y se saludan con mimos. Elige a alguien en la cuadrícula para ver cuántas veces han jugado.

También puedes mandar regalos: elige a alguien y pulsa **Pescado**, **Estambre**, **Flor** o **Juguete**. A su gato le aparece una cajita, y va a abrirla. Si esa persona no está conectada, el regalo la espera y le llega cuando se conecte.

Tu gato también lleva mensajes. Elige a alguien, escribe hasta 60 letras en **Nota** y pulsa **Enviar nota**. Si tu gato ya está allí, el mensaje sale al momento encima de él, donde va su nombre. Si no, sale a llevarlo y lo enseña en cuanto entra en esa pantalla. Para eso hace falta el **Modo libre** o un segundo gato.

![Una visita enseña la nota que trae](capturas/nota.png)

La nota se queda a la vista hasta sumar 20 segundos de uso del equipo, así que no se pierde si no estás delante. Cada persona puede tener una pendiente; si está desconectada, tu gato se la lleva cuando vuelva.

## Privacidad

Moucat solo se conecta a internet si enciendes **Avisar de versiones nuevas**: una vez al día pregunta a GitHub cuál es la última, sin enviar nada de ti ni de tu equipo. Como cualquier página que visitas, GitHub ve tu dirección de internet. La descarga la haces tú.

Solo usa tu red local si enciendes **Mundo de tu red**. Entonces manda, cifrado y solo a quienes tienen el código, tu nombre en el mundo, quién está en él, los datos de tus gatos (aspecto, nombre, edad, gustos y cuánto han jugado en cada visita) y los regalos y notas que envías. Cada equipo firma lo que envía, así que nadie del mundo puede hacerse pasar por otro.

Para reaccionar solo consulta lo imprescindible:

- **Teclado:** sabe que se pulsó una tecla, no cuál.
- **Portapapeles:** recibe el aviso de que copiaste algo, sin leerlo.
- **Archivos:** comprueba si hay uno bajo el puntero, sin mirar su nombre ni su contenido.
- **Ventanas:** mira su posición, nunca el título.
- **Música:** lee el nivel de volumen, no el audio.

Las travesuras son dibujos. El gato no mueve tus archivos, tus ventanas ni el puntero.

## Consumo

Medido durante 5 minutos con dos gatos en tamaño grande, el plato y la cama: 5,7 % de un núcleo de media y unos 9 MB de memoria propia (23 MB contando lo que comparte con Windows). Gasta algo más durante el primer minuto, mientras prepara los dibujos. Con un gato y dos visitas, en otra medición de 5 minutos, 8,9 % de media: 13 % los dos primeros minutos y cerca del 5 % los dos últimos. Con dos gatos, tres visitas, la casa de tres pisos y todas sus cosas, en minuto y medio nada más llegar, entre 21 y 24 % y hasta 16 MB.

## Preguntas frecuentes

**Se cerró de golpe y sigo viendo el puntito.** Un segundo proceso devuelve la flecha si el gato falla. Si se cerraron los dos a la vez, vuelve a abrir Moucat y la flecha regresará.

**No se sube a una ventana.** Necesita que la ventana tenga barra de título y espacio encima. En las maximizadas no cabe.

**¿Dónde están mis ajustes?** En `moucat.ini`, dentro de `%LOCALAPPDATA%\Programs\Moucat`. Copia ese archivo si cambias de equipo.

**No veo a los demás en mi mundo.** Tienen que estar en la misma red, con el mismo código y la misma versión de Moucat, y con Moucat permitido en el cortafuegos de Windows. Para entrar por primera vez, el equipo del padre debe estar encendido. Las redes de invitados suelen impedir que los equipos se vean entre sí.

**El gato no suena.** Los sonidos están en la carpeta `assets`, junto al programa. Si falta alguno, vuelve a pasar el instalador.

**Lo quiero en otra pantalla o con otra escala.** El tamaño se calcula con la escala del monitor principal. Con varios monitores todavía no se ha probado; si algo se ve mal, cuéntalo en [Issues](https://github.com/devlwte/moucat/issues).

## Compilar

Hace falta Rust estable con las herramientas de Visual C++.

```powershell
cargo test --release
cargo build --release
```

El programa queda en `target\release\moucat.exe`. Para que suene, copia los WAV de `assets` a `target\release\assets`.

El instalador se hace con [NSIS 3](https://nsis.sourceforge.io) y queda en `target\instalador`:

```powershell
.\instalador\compilar.ps1
```

En [docs/desarrollo.md](docs/desarrollo.md) se explica cómo está hecho.

## Créditos y licencia

Creado por **KyrnForge** ([devlwte](https://github.com/devlwte)). Código y dibujos con licencia [MIT](LICENSE).

Los maullidos y el ronroneo son grabaciones de Joseph Sardin con licencia CC0, de [BigSoundBank](https://bigsoundbank.com) (números 1472, 1473, 1481, 1898, 1891 y 1010).
