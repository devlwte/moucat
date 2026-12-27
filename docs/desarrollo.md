# Desarrollo

Cómo está hecho Moucat y qué conviene saber antes de cambiarlo.

## Archivos

| Archivo | Responsabilidad |
|---|---|
| `src/main.rs` | Ventana transparente, bucle de mensajes, entrada del mouse, bandeja, puntito |
| `src/brain.rs` | Comportamiento. No llama a Windows, para poder probarlo |
| `src/brain/roam.rs` | Comportamiento del modo libre |
| `src/brain/mind.rs` | Necesidades, gustos y elección en modo libre |
| `src/brain/pair.rs` | Lo que hacen juntos los dos gatos |
| `src/brain/home.rs` | `Home`, lo que comparten; `Body`, el hambre y el sitio de cada uno |
| `src/brain/house.rs` | Huecos y piezas de la casa, dónde se pone el gato y por dónde se llega |
| `src/house.rs` | Dibujo de la casa, las piezas y el catálogo |
| `src/props.rs` | Ventanas de sus cosas y dibujo de la bola, el plato y la cama |
| `src/album.rs` | Dibujos ya hechos de cada gato, recortados, comprimidos y con un tope de memoria |
| `src/layer.rs` | Ventana transparente con un dibujo; la usan el gato y sus cosas |
| `src/scene.rs` | Bordes de ventanas visibles, para el modo libre |
| `src/draw.rs` | Poses, animaciones y dibujo por software |
| `src/skins.rs` | Datos de aspectos, accesorios y collares |
| `src/panel.rs` | Ventana de personalización, en su propio hilo |
| `src/settings.rs` | Ajustes y su archivo `.ini` |
| `src/sound.rs` | Lectura de los sonidos y reproducción |
| `src/lan.rs` | Mundo de la red: quién está, quién entra, dónde anda cada gato, firma, cifrado y envío |
| `src/tag.rs` | Nombre que llevan encima las visitas y nota abierta |
| `src/news.rs` | Aviso opcional de versiones nuevas |
| `src/volume.rs` | Avisos de cambio de volumen y de dispositivo de audio |
| `src/trash.rs` | Aviso de elementos nuevos en la papelera |
| `src/files.rs` | Detección de archivos bajo el puntero y del menú contextual |
| `src/guard.rs` | Proceso guardián que devuelve el puntero si el programa falla |
| `build.rs` | Incrusta el icono y los datos del programa en el ejecutable |
| `assets/` | El icono, que se incrusta en el ejecutable, y los siete WAV, que van en una carpeta `assets` a su lado |
| `instalador/` | Instalador NSIS, sus imágenes y `compilar.ps1`, que prueba, compila y lo crea |

## Pruebas

`cargo test --release` simula horas de vida de los gatos en unos segundos. Pruebas con salida visual o que dependen de la pantalla:

- `SHEET=ruta.bmp`: guarda una hoja con todas las animaciones.
- `SKINS=ruta.bmp`: guarda una hoja con todos los aspectos.
- `ICONS=ruta.bmp`: guarda una hoja con los iconos de cada gato a 16, 24, 32 y 48 px.
- `GROWN=0`: con `SHEET`, dibuja la hoja como cachorro; admite valores hasta 1.
- `PROPS=ruta.raw`: guarda sus cosas en crudo, 192 × 192 BGRA cada una.
- `GIFTS=ruta.raw`: guarda la cajita y los regalos en crudo, 144 × 144 BGRA cada uno.
- `HOUSE=ruta.raw`: guarda en crudo, BGRA, cinco casas y cuatro techos de 684 × 684 y el catálogo de 627 × 627.
- `NOTE=ruta.raw`: guarda en crudo, BGRA, la nota más larga.
- `cargo test asks_github -- --ignored --nocapture`: pregunta a GitHub cuál es la última versión.
- `PUNTOS="x,y x,y" cargo test puntos -- --ignored --nocapture`: dice si hay un archivo en esos puntos.

Después de cambiar el dibujo hay que mirar las hojas: las pruebas solo detectan cuadros vacíos,
cortados por el borde o aspectos repetidos.

## Funcionamiento

- **Coordenadas:** la lógica usa unidades de 96 por pulgada. El cuadro del gato mide 96 × 96.
  `scale` convierte a píxeles e incluye el tamaño elegido.
- **Direcciones:** 0 es la derecha y avanzan en sentido horario, de 45° en 45°.
- **Dibujo:** cada cuadro se genera la primera vez que se necesita y se guarda sin sus bordes vacíos y comprimido sin pérdida con XPRESS, que trae
  Windows (`album.rs`): ocupa la tercera parte y abrirlo cuesta 0,02 ms, contra 1,6 ms de dibujarlo. Al llegar a los 2 MB
  por gato (`ROOM`) se olvida el que lleva más tiempo sin usarse. Cambiar de aspecto o tamaño vacía el álbum.
- **Dibujo por cuadritos:** `render` reparte el cuadro en zonas de 8 px y en cada una solo mide las formas a menos de
  `REACH`. Si una forma nueva se nota más lejos, hay que subir `REACH` o saldrá cortada en línea recta. Lo mismo con las
  distancias de `nearby` en `extras`.
- **Casa:** al cambiar algo solo se redibujan los huecos afectados (`house::changes`). Todo dato nuevo de `View` que
  cambie el dibujo tiene que entrar ahí.
- **Consumo:** el bucle duerme cuando no hay nada que animar. No agregar temporizadores ni sondeos
  permanentes.
- **Hilos:** el gato, el panel, el menú de la bandeja y la consulta de archivos corren aparte y se comunican con mensajes
  `WM_APP`.
- **Ajustes:** se guardan junto al ejecutable, con su mismo nombre y extensión `.ini`. Los valores
  inválidos se ignoran.

## Decisiones

- El sonido usa `waveOut` abierto de forma continua: abrirlo en cada clic retrasa unos 400 ms. Son dos salidas para los
  maullidos y otra para el ronroneo, para que un sonido nunca corte a otro: cortarlo en seco chasquea.
- Los WAV se leen de `assets`, junto al ejecutable, una vez al abrir. Si falta uno o no tiene el formato esperado, el gato
  sigue funcionando sin ese sonido.
- El instalador es por usuario, en `%LOCALAPPDATA%\Programs\Moucat`, porque los ajustes se guardan junto al programa y ahí
  se puede escribir sin permisos. Cierra el gato con `WM_CLOSE`, nunca a la fuerza, para que devuelva el puntero. El
  desinstalador borra solo los archivos que puso.
- Las grabaciones van a su tono natural: agudizarlas las hace sonar falsas. Cada gato tiene tres maullidos que se turnan, y
  maúlla al saludar, al acariciarlo, celebrar, invitar a descansar, pedir comida, cambiar el volumen y a ratos porque sí. También con cada clic a su
  alcance. Los golpes de sus juegos, el mareo y el despertar van en silencio.
- El ronroneo se escribe a trozos de 100 ms mientras dura el mimo. Entra y sale poco a poco, y se repite sin costura.
- El ronroneo lleva los graves rebajados: por debajo de unos 150 Hz los altavoces de un portátil traquetean como si
  estuvieran rotos. Una prueba pone el tope en todos los sonidos.
- Los archivos se buscan en la lista de la ventana bajo el puntero. `ElementFromPoint` falla cuando hay
  una superposición invisible, como la de NVIDIA.
- Solo se consulta el tipo de elemento, nunca el nombre ni el contenido de los archivos.
- Del teclado solo se sabe que se pulsó algo. El código de la tecla no se lee, guarda ni envía, y con el
  interruptor apagado ni siquiera se escucha.
- De la música solo se lee el nivel de volumen del sistema, nunca el audio. Hacen falta unos 3 s de sonido
  sin pausas para que baile; así ignora avisos y la mayoría de las voces.
- Al copiar solo se recibe el aviso de Windows: el contenido del portapapeles no se lee. No reacciona al
  pegar, porque para saberlo habría que leer las teclas.
- La papelera se vigila con un hilo dormido por disco fijo, no con sondeos. Solo se mira el prefijo `$I`
  del archivo que crea Windows, no qué se borró.
- Las ventanas se consultan una vez por segundo: solo su posición y su estilo, nunca el título. En modo
  libre, además, la que pisa el gato se consulta en cada cuadro para ir montado sin retraso.
- El puntero solo se oculta si el guardián está en marcha. Este pregunta a la ventana si responde,
  porque `IsHungAppWindow` no la detecta.
- Los iconos de la bandeja y de la ventana salen de `draw::face`, una cara simplificada, no del gato
  reducido. Se dibujan al tamaño exacto en que Windows los muestra: 24 px en la barra de tareas a 100 %.
- Los ajustes se definen una vez en `panel.rs` (`choices`, `SWITCHES`, `choose`) y su sitio en la ventana, en `layout`; el panel y el menú usan
  esa lista.
- Los clics en el icono de la bandeja llegan directos a `wndproc`, no a la cola de mensajes: por eso se
  reenvían como `WM_TRAY_CLICK`. Hay que probarlos con clics reales, no con `PostMessage`.
- El gato vuelve a ponerse encima cuando Windows avisa de que aparece una ventana (`on_window`). La
  comprobación de cada segundo es solo un respaldo.
- `raise` y `Props::stack` apilan de arriba abajo, cada ventana debajo de la anterior. En el orden contrario, el gato se
  vería un instante por delante de la caja o las cosas por delante del gato.
- Las ventanas de sus cosas reciben clics solo donde hay dibujo, y no toman el foco. La del gato los deja
  pasar siempre.
- Los gustos y las piezas se guardan por posición: lo nuevo va al final de `Want` o de `Piece::ALL`, o se mezclarían los ya aprendidos.
- `Brain::busy` gira al gato hacia el puntero al empezar una reacción, salvo si juega con la bola o con el otro.
  `Brain::set` evita además que una pose quieta quede de espaldas: solo están dibujadas de frente.
- En cada paso se elige una sola animación de andar: ponerle dos seguidas la reinicia y el gato se desliza con las patas
  quietas. `steps`, en las pruebas de `roam.rs`, lo vigila en todas las simulaciones.
- `Home` es una sola: pasa de un cerebro a otro con `swap` alrededor de `Brain::step`. Fuera de ahí el segundo gato no
  tiene casa: lo que se le pregunte desde `main.rs` debe recibirla, como `hidden_in`. `Pair::step` va después.
- La casa son dos ventanas, cuerpo y techo, para que solo el techo reciba clics. El frente de la caja es otra, justo
  delante del gato que está dentro y detrás del otro. Aparece y desaparece en lo más alto del salto (`HOP`), cuando las
  patas ya pasan del borde. El agua de la pecera también es una ventana aparte: volver a
  dibujar la casa entera en cada paso de los peces costaría demasiado.
- Los gatos apartan su hueco (`Brain::claim`) al decidir, no al llegar: los dos pueden elegir en el mismo cuadro.
- En el `.ini`, las claves del segundo gato son las mismas terminadas en 2.
- Hay una sola instancia. La segunda abre el panel de la primera y termina.
- En la red, `Club` lleva las reglas sin red ni reloj, para poder probarlas con mensajes perdidos y equipos que se apagan.
- De cada gato manda su dueño. Cada viaje lleva un número que siempre sube, y si alguien dice tener al gato con un viaje viejo,
  el dueño le ordena quitarlo: así no quedan dos. Desaparece de una pantalla antes de aparecer en la otra; si en 2 s nadie
  contesta, vuelve a entrar por donde salió.
- Mientras está fuera, su dueño manda cómo es (`aspecto`) con cada saludo y en cuanto cambia algo, así que el aspecto, el nombre y
  la edad se ven al momento en la otra pantalla.
- Lo que aprende de visita no vuelve con él: ningún otro equipo puede cambiar los datos de un gato ajeno.
- Los permisos los comprueba quien recibe. `Peer::open` solo sirve para no intentarlo en vano.
- Del mundo (gente, sitios y nombre) solo se cree lo que firma su padre, y solo si el número de versión sube.
- Los mensajes van por UDP al puerto 47632, cifrados con AES-GCM. La clave sale del código con 600 000 vueltas de PBKDF2, para
  que no se pueda adivinar probando. Dentro van firmados con ECDSA P-256, y el identificador de cada equipo es la huella de su
  clave pública: ni con el código se puede hablar en nombre de otro. Todo lo hace Windows: no hay dependencias nuevas.
- La clave privada está en `moucat.key`, junto al `.ini`, cifrada para ese usuario de Windows. Copiada a otro equipo no sirve, y
  ahí se crea otra.
- Con «Mundo de tu red» apagado no se abre ningún puerto. Encendido, el hilo de red saluda cada 2 s.
- La ventana de personalización se dibuja en unidades lógicas y `Panel::fit` calcula la escala según su tamaño: al estirarla crece todo.
  `Panel::settle` corre con el temporizador de la vista previa: guarda `ventana` si cambió y, si algo quedó fuera, la mete en el
  monitor más cercano. Mientras la mueven no toca nada.
- Las visitas usan el `Home` de quien las recibe, con el mismo `swap`. No entran en la caja ni usan la pecera, que son de uno en
  uno. En `Home::right` se aparta el lado derecho de la cama y del plato: si los dos lados están ocupados, no van. Al quitar un gato
  de la pantalla hay que llamar a `Home::vacate`.
- La bola se reparte una sola vez por cuadro entre todos los presentes, con `take_turns`.
- Los dos gatos viajan por separado: en la red cada gato es un `Who`, la persona y cuál de los dos. La amistad se cuenta por persona.
- Cada visita lleva su propio `Pair`, que juega con el primer gato o, si no está o anda ocupado, con el segundo. Al quitar una
  visita hay que pasar por `send_off`: si no, quien jugaba con ella se queda esperándola. Las visitas libres juegan entre sí con
  `App::mingle`, y eso no cuenta para la amistad.
- Quien recibe cuenta los juegos y manda el total de la visita en cada saludo. El dueño suma solo lo que falta, así que un
  mensaje perdido o repetido no cambia la cuenta, y nunca cree más de 12 por visita. Se guarda en `amigo`, por persona.
- Los regalos los guarda quien los envía (`regalo_para`) hasta que el otro contesta que ya los tiene en su disco. Van de uno en
  uno y con un número que siempre sube, así que repetir un mensaje no repite el regalo. Quien recibe los guarda en `regalo_de`
  hasta que el gato abre la caja.
- La nota, de 60 letras como mucho, la lleva un gato. Se guarda en `nota_para`, una por persona, y solo se envía mientras un gato
  propio está en esa pantalla. Si no hay ninguno, `App::send_notes` manda uno en cuanto pueda. Quien recibe contesta cuando ya se
  ve; ocupa el lugar del nombre hasta sumar 20 s de uso del equipo.
- Los últimos cuatro regalos abiertos (`recuerdos`) se ven en la repisa.
- El aviso de versiones está apagado de fábrica y es lo único que usa internet. Pregunta una vez al día; si no contestan, a la hora.
  De la respuesta solo se cree el número de versión, y siempre se abre la misma página. Para verlo: `MOUCAT_VERSION=1.0.0`, solo con
  `debug_assertions`.
- La cajita es `Home::present` y la abre `Plan::Unwrap`, también fuera del modo libre. Es solo para el primer gato.
- Para probar varios equipos en uno: copias en carpetas distintas compiladas con `debug_assertions` y
  `MOUCAT_PUERTOS="47801,47802,47803"` (el propio y los de los demás), con el mismo `mundo_codigo` en su `.ini`.
- Para probar otra escala sin cambiar la de Windows: `MOUCAT_ESCALA=1.5`, también solo con `debug_assertions`. Si la ventana de
  personalización no cabe en la pantalla, se dibuja más pequeña.

## Límites conocidos

- La escala se toma del monitor principal. Se probó simulada a 125, 150 y 200 %; falta en una pantalla con esa escala y con varios
  monitores.
- No se sube a ventanas maximizadas, sin barra de título normal o sin espacio encima.
- En modo libre no reconoce los iconos del escritorio ni lo que hay dentro de las ventanas.
- Los juegos entre dos visitas no cuentan para la amistad. Los regalos los abre solo el primer gato.
- Todos los del mundo necesitan la misma versión: la 1.3.0 no se entiende con la 1.2.0.
- Los avisos dependen de que Windows tenga encendidas las notificaciones. Con ellas apagadas, la única señal de que alguien pide
  entrar está en la pestaña Mundo.
- Pueden esperar 3 regalos por persona y 8 en total. Al cambiar de mundo se pierden los que no se han entregado.
- Tras un fallo, el gato no se vuelve a abrir solo. Es a propósito: lo que debe volver es el puntero.
- Si se cierran a la fuerza el gato y el guardián a la vez, el puntito queda hasta abrir el programa o
  cerrar sesión en Windows. Al abrirlo, el puntero vuelve y la opción de ocultarlo queda apagada.

## Icono

`assets/moucat.ico`, de 16 a 256 px. Sale de tres dibujos: `moucat-mini.svg` (16 y 20),
`moucat-pequeno.svg` (24 a 40) y `moucat.svg` (48 en adelante). `moucat.png` es la versión de 1024 px.
Si cambia un SVG hay que volver a generar el `.ico`. El icono de la bandeja es la cara del gato elegido.
