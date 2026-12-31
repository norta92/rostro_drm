# Eva · Rostro DRM

Eva es un rostro 3D para Linux que se activa por voz. Rust controla la sesión, la pose y el dibujo. Vosk reconoce español en el equipo, un modelo local contesta en texto y Phonon sintetiza la voz. El objetivo es que **solo las consultas que necesitan una respuesta verbal lleguen al modelo**.

**Estado actual.** Se probó la conversación en ventana con un TCL T803E (Android 16) conectado por USB. La sesión en consola virtual está implementada y queda pendiente validarla con una pantalla DRM física. Las órdenes de expresión y movimiento se ejecutan en Rust sin consultar al modelo de conversación.

![Eva guiña un ojo, muestra duda, se acerca y ríe, y gira con sorpresa](expresiones.png)

## Gestos sin modelo de conversación

Para probar solo la animación con el micrófono del celular, prepará Rust, Vosk y el audio como indica [Instalación](#instalación). Este modo funciona sin GGUF, llama-server, ptts ni modelo de voz. Omití `--cel` para usar la entrada del escritorio.

```bash
./target/release/rostro_drm --eva-ventana --cel --solo-gestos
```

| Decile a Eva | Qué hace |
| --- | --- |
| «Eva, sonreí un poquito» | Levanta las comisuras, mueve las mejillas y entrecierra los ojos a media intensidad. |
| «Eva, guiñame un ojo» | Cierra un párpado y acompaña el guiño con una sonrisa. |
| «Eva, duda» o «Eva, hacé cara de duda» | Levanta una ceja, desvía la mirada e inclina la cabeza. |
| «Eva, sorpresa» o «Eva, sorprendete» | Abre los ojos y la boca y levanta las cejas. |
| «Eva, acercate y reíte» | Se acerca y anima una risa silenciosa con tres impulsos de mandíbula, cabeza y párpados. |
| «Eva, asentí» o «Eva, negá con la cabeza» | Hace un movimiento breve y vuelve a la postura previa. |
| «Eva, mirá a la izquierda» o «Eva, girá a la derecha» | Orienta la mirada o gira la cabeza hacia ese lado de la pantalla. |
| «Eva, girar» o «Eva, girar a la izquierda» | Gira unos 46 grados. Sin dirección, gira a la derecha de la pantalla. |
| «Eva, perfil», «Eva, perfil izquierdo» o «Eva, de frente» | Gira unos 80 grados hacia la derecha o la izquierda, o recupera la postura central. |
| «Eva, correte a la izquierda», «subí», «bajá», «acercate» o «alejate» | Cambia la posición o la distancia y conserva la postura mientras sigue activa. |
| «Eva, sonreí y quedate así» o «Eva, volvé al centro» | Sostiene la sonrisa mientras escucha o restablece la pose. |

Las expresiones se relajan en unos tres segundos. Podés combinar una postura y una expresión con «y». Al pasar a negro se restablecen ambas. En modo conversación, las órdenes reconocidas usan el mismo camino local y las preguntas siguen al modelo.

## Conversar con Eva

Ejecutá los comandos desde la raíz del repositorio, después de la [instalación](#instalación). Elegí un modo por sesión.

| Modo | Comando |
| --- | --- |
| Ventana con micrófono predeterminado | `./target/release/rostro_drm --eva-ventana` |
| Ventana con micrófono Android | `./target/release/rostro_drm --eva-ventana --cel` |
| Consola virtual con micrófono predeterminado | `./target/release/rostro_drm --eva` |

1. Esperá a que carguen los modelos. La pantalla negra es el estado de espera.
2. Decí **«Eva, ¿cuánto es dos más dos?»**. También podés decir «Eva» y esperar a que aparezca antes de preguntar.
3. Mientras habla, decí «Eva» para interrumpirla. Cuando termina, podés continuar sin repetir el nombre durante 15 segundos. La actividad de voz reconocida renueva ese plazo. Al vencer, el rostro se desvanece.
4. Cerrá la ventana o usá Ctrl+C para terminar. **Minimizar la ventana mantiene el micrófono activo.** En consola, al cambiar de TTY, Eva solicita detener la voz y la captura, libera la pantalla y mantiene cargados Vosk y el modelo de conversación. Al volver, espera otra llamada en negro.

### Android por USB

Usá un cable de datos. Con el teléfono desbloqueado, activá la depuración USB en las opciones de desarrollador y autorizá la PC. Comprobá con `adb devices` que figure un único teléfono USB en estado `device`. Ejecutá el modo de ventana con `--cel`.

- Si Eva queda en negro, verificá con `pactl list short sources` que aparezca `eva_usb_<PID>.monitor` en estado `RUNNING`. El canal recibe el micrófono de scrcpy. El monitor HDMI corresponde al audio del escritorio.
- Si escuchás tu voz por los parlantes, revisá `pactl list short sink-inputs` y `pactl list short source-outputs`. La segunda columna de los flujos de scrcpy y parec debe apuntar al mismo canal de Eva. `route_usb` intenta corregir la ruta al iniciar.
- Si desconectás el cable, volvé a conectar el teléfono y reiniciá la sesión. La reconexión automática está pendiente. Si los parlantes vuelven a activar a Eva, probá con auriculares.

### Consola dedicada

Después de la instalación, registrá el comando desde la raíz del proyecto una vez. Usá una carpeta del PATH de tu usuario.

```bash
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/eva" "$HOME/.local/bin/eva"
```

Entrá a una consola Linux con Ctrl+Alt+F3, iniciá sesión y ejecutá **`eva`** desde cualquier carpeta. Requiere acceso a DRM/KMS y al audio de tu sesión. Al arrancar usa el Android autorizado por USB si lo detecta con ADB y encuentra scrcpy. En otro caso toma el micrófono predeterminado. Podés forzar la entrada con `eva --cel` o `eva --local`. Para usar gestos sin cargar el modelo de conversación ejecutá `eva --solo-gestos`.

Para arrancar automáticamente después del login en tty3, agregá este bloque una sola vez a `~/.bash_profile`. Si ya tenés un selector de consolas, poné la llamada al lanzador en la rama de tty3.

```bash
if [[ $(tty 2>/dev/null) == /dev/tty3 ]]; then
    "$HOME/.local/bin/eva"
fi
```

El bloque se ejecuta después del inicio de sesión. Si falla la apertura del monitor o del micrófono, revisá `.eva/inicio.log`. El archivo puede contener texto enviado al sintetizador.

## Instalación

Para usar solo gestos, completá la preparación de Vosk y la compilación. La conversación agrega los requisitos de voz y modelo que se detallan debajo.

- Linux, Rust y Cargo estables, Python 3 con `venv`, PyGObject y GStreamer 1.0 con `playbin`, `wavparse` y salida de audio.
- `parec` para captura, `mpv` para ventana. Para Android también se necesitan `adb`, `scrcpy` con `--audio-source=mic` y `pactl` con soporte JSON y `module-null-sink`. Se probó scrcpy 5.2 con PipeWire.
- `llama-server` de llama.cpp con soporte para socket Unix y `ptts` de Phonon en el PATH. Los modelos, el entorno de Python y los binarios compilados se preparan en cada equipo.

```bash
cargo build --release --locked
python -m venv --system-site-packages .eva
.eva/bin/python -m pip install vosk==0.3.45
curl -fL https://alphacephei.com/vosk/models/vosk-model-small-es-0.42.zip -o .eva/es.zip
python -m zipfile -e .eva/es.zip .eva
```

**Conversación.** [ia_local.py](ia_local.py) busca un GGUF de Ministral 3 3B Instruct Q4_K_M bajo `~/models/lmstudio-community/`. Se probó `Ministral-3-3B-Instruct-2512-Q4_K_M.gguf`. Para otro archivo, exportá `ROSTRO_MODELO` con su ruta antes de iniciar Eva. El servidor usa CPU, seis hilos y 4096 tokens de contexto.

**Voz.** [voz.py](voz.py) busca el primer directorio de `~/.cache/huggingface/hub/models--gradium--phonon-40m-es/snapshots/*`. Para preparar la caché con la versión de `ptts` que admite repositorios `hf://`, ejecutá una síntesis de prueba. Verificá las rutas desde el mismo entorno que usa Eva.

```bash
ptts --lang es -m hf://gradium/phonon-40m-es -o .eva/prueba.wav -- "Hola, soy Eva."
.eva/bin/python -c 'from ia_local import LocalModel; from voz import DEFAULT_MODEL; print(LocalModel().model, DEFAULT_MODEL)'
```

En modo conversación, la primera preparación requiere descargar los modelos que falten. El funcionamiento posterior usa archivos locales. Si la ruta de voz indica `None`, revisá la caché antes de iniciar.

## Cómo funciona el motor

- [src/eva.rs](src/eva.rs) decide cuándo escuchar, interrumpir, esperar o hablar. Una transcripción parcial puede despertar a Eva. La orden se ejecuta al recibir la frase final. El identificador de turno descarta respuestas atrasadas.
- [src/gestures.rs](src/gestures.rs) interpreta órdenes completas en español. Combina postura y expresión, acepta variantes frecuentes de la transcripción y aplica los cambios juntos. Si queda una parte desconocida, la frase entera pasa a conversación. Con `--solo-gestos` se descarta esa consulta.
- [eva_audio.py](eva_audio.py) conecta Vosk con Rust y envía las consultas de conversación a llama.cpp en texto libre. Guarda hasta seis mensajes anteriores en memoria. La instrucción pide hasta 30 palabras, con un límite de generación de 150 tokens. [voz.py](voz.py) estima apertura y ancho de labios a partir de las muestras de un WAV PCM de 16 bits y usa el reloj de GStreamer para reproducir los movimientos.
- [src/ipc.rs](src/ipc.rs) suaviza los cambios de pose. La mirada sigue su objetivo más rápido que la cabeza. [src/mask.rs](src/mask.rs) deforma y proyecta 62 vértices. [src/render.rs](src/render.rs) agrupa aristas por intensidad y dibuja curvas para cejas, párpados y labios. La proyección da más tamaño a los puntos cercanos y atenúa los rasgos del lado oculto al girar. Cuando llega el negro estable se suspenden los envíos repetidos de cuadros.

## Mediciones locales

**Dibujo.** En este equipo, cuatro tandas de 500 cuadros a 640 × 640 con el mismo barrido de giro y mandíbula dieron una mediana de **0,95 ms antes y 0,70 ms después** por cuadro. Se midieron proyección y rasterización en memoria, con optimización de Rust. La transferencia a mpv o DRM y la inferencia se miden aparte.

**Espera antes de hablar.** Se midió una ejecución por frase con el servidor ya cargado, sin historial, con salida silenciosa de GStreamer. El reloj empieza al entregar el texto al modelo y termina en la primera apertura de labios. La captura del micrófono y el tiempo que necesita Vosk para cerrar la frase quedan fuera de la medición.

| Pedido de prueba | Modelo | Síntesis | Hasta la primera apertura |
| --- | ---: | ---: | ---: |
| «Cuánto es dos más dos» | 1,68 s | 1,02 s | 2,92 s |
| «Sonreí» antes de las órdenes locales | 3,27 s | 1,53 s | 4,95 s |
| «Contame en dos frases por qué se hace de noche» | 6,76 s | 3,89 s | 10,84 s |

«Sonreí» ahora activa una pose en Rust. Se evitan ambas etapas de generación. La demora percibida aún incluye el reconocimiento de voz y la transición de la cara. Los tiempos dependen del equipo y de la frase.

## Plan de mejoras

| Prioridad | Trabajo pendiente | Cómo comprobarlo |
| --- | --- | --- |
| Alta | Medir desde el fin de voz hasta la primera reacción y hasta el primer sonido. Separar captura USB, reconocimiento, generación, síntesis y reproducción. | Repetir las mismas frases con micrófono local y USB. Comparar mediana y percentil 95 en frío y en caliente. |
| Alta | Recibir texto por partes y sintetizar en cuanto cierre la primera frase. Hoy se espera la respuesta y el WAV completos. Interrumpir también la inferencia y el proceso de síntesis, que pueden seguir ocupando el turno. | Interrumpir al pensar, sintetizar y hablar. Confirmar que el turno nuevo arranca sin esperar al anterior ni reproducir audio viejo. |
| Alta | Recuperar la captura tras perder el USB, acotar esperas de voz y detectar reproducción estancada. Evitar que el eco se interprete como otro pedido. | Desenchufar, reconectar y reproducir una respuesta con la palabra «Eva». Comprobar que quede una sola captura y que una llamada real aún interrumpa. |
| Alta | Validar la TTY en hardware. Revisar selección de conector, ancho real de cada fila del búfer, errores al presentar cuadros y liberación de DRM. | Cambiar de consola durante una respuesta, comprobar silencio y micrófono libre, volver a negro y activar otra vez. |
| Media | Probar más voces y acentos, separar indicaciones de citas y admitir «un poquito más» o «al otro lado» según la pose anterior. | Comparar «sonreí», «no sonrías» y «¿qué significa sonreír?». Medir órdenes perdidas y acciones disparadas por error. |
| Media | Agregar risa sonora con variantes locales sincronizadas, mejorar el perfil con ocultación geométrica y coordinar labios y mejillas con los sonidos de la voz. | Comparar clips de frente y de perfil, a distintas distancias, sin caras recortadas, pupilas flotantes ni labios abiertos en silencio. |
| Media | Reducir CPU y memoria en espera. Comparar un detector de palabra clave con Vosk continuo y medir el costo de la comunicación por cuadro antes de migrar más módulos a Rust. | Medir CPU, memoria, cuadros demorados y falsos despertares durante reposo, gestos y conversación. Verificar que «Eva» y la pregunta seguidas se conserven completas. |
| Media | Aislar el socket del controlador externo por usuario, detectar receptores activos y limpiar sockets abandonados. | Abrir dos instancias y comprobar que la segunda respete la primera. Probar reinicio después de un cierre forzado. |

## Control externo y demos

El controlador clásico permite dirigir el rostro desde otra aplicación. En una terminal iniciá `./target/release/rostro_drm --ventana` para mpv o `./target/release/rostro_drm` para DRM. Cuando aparezca el mensaje de escucha, elegí un comando en otra terminal desde la misma carpeta.

```bash
python motion_brain.py --demo
python motion_brain.py --gestos
python hablar.py --intencion curiosidad "Hola, ¿cómo estás?"
python motion_brain.py --ia
python motion_brain.py --json
```

La primera demo pronuncia cuatro frases. La segunda interpreta siete actitudes con la misma grabación. Sin argumentos, `motion_brain.py` recibe una frase por línea. En `--json` enviá un objeto por línea y leé la respuesta antes del siguiente turno.

```jsonl
{"estado":"escuchando"}
{"estado":"pensando","intencion":"duda"}
{"texto":"Hola, ¿cómo estás?","intencion":"curiosidad"}
{"estado":"idle"}
```

[gestos.py](gestos.py) define las intenciones `neutral`, `curiosidad`, `duda`, `entusiasmo`, `orgullo`, `confusion`, `nervios`, `cariño`, `enojo` y `tristeza`. En este modo, el reposo tras hablar dura cinco segundos. [motion_brain.py](motion_brain.py) envía las poses a 60 Hz y el receptor cierra la boca si pasan 250 ms sin actualizaciones.

Usá un controlador por receptor. Para aislar el canal, definí `ROSTRO_SOCKET` en ambas terminales con la misma ruta libre dentro de un directorio privado. El socket predeterminado `/tmp/rostro_ia.sock` permite escritura a otros usuarios locales y un segundo receptor puede reemplazarlo. Eva usa canales internos separados.

Desde Python podés llamar a `brain.handle(evento)` dentro de `with MotionBrain() as brain:`. Podés reemplazar el sintetizador con `MotionBrain(tts=...)` y el reproductor con `MotionBrain(player=...)`. El primero recibe texto, ruta de salida, modelo y voz y escribe el WAV. El segundo recibe la ruta y una función para emitir los movimientos de labios.

## Verificación

```bash
cargo fmt --all --check
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
ROSTRO_TEST_TTS=1 python -m unittest discover -v
```

La prueba de síntesis utiliza la voz local y una salida silenciosa. Sin `ROSTRO_TEST_TTS` se omite esa prueba. Para comprobar la independencia del modelo, apuntá `ROSTRO_MODELO` a una ruta inexistente y ejecutá `--eva-ventana --solo-gestos`. Pedí un guiño, una sonrisa y un giro. Esperá el desvanecimiento, volvé a llamar a Eva y verificá que aparece centrada.
