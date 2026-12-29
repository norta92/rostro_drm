# Rostro DRM

El proceso Rust dibuja en la pantalla usando DRM/KMS. Requiere una consola con acceso a la tarjeta y al monitor. Para ver el movimiento con el escritorio abierto, usá [la comparación con voz](comparacion.mp4).

## Demo automática

Ejecutá `rostro demo` o abrí **Rostro Demo** desde el menú de aplicaciones. El avatar sintetiza cuatro frases con voz y gestos en vivo. En el escritorio usa una ventana de mpv. Desde una consola de texto sin sesión gráfica usa DRM. Al terminar se cierra solo. Podés interrumpirlo con Ctrl+C desde la terminal.

## Probar el rostro

En Linux, compilá con `cargo build --release --locked`. Iniciá `./target/release/rostro_drm` en la consola dedicada. Cuando aparezca el mensaje de escucha, usá otra terminal con el mismo entorno de usuario y audio.

```sh
python hablar.py --intencion curiosidad "Hola, ¿cómo estás? Te estaba esperando."
```

También podés ejecutar `python motion_brain.py` e ingresar una frase por línea. Las dos entradas usan el mismo controlador. Si ya hay un controlador activo, enviá los turnos a ese proceso o cerralo antes de iniciar otro.

## Conectar la IA

Mantené abierto `python motion_brain.py --json` y enviá un objeto JSON por línea a su entrada estándar. Leé una respuesta por evento. Cada turno con voz termina cuando finaliza la reproducción. Para manejar el sistema desde Python, importá `MotionBrain` desde el directorio del proyecto y usá el mismo método `handle` dentro de `with MotionBrain() as brain:`.

```jsonl
{"estado":"escuchando"}
{"estado":"pensando","intencion":"duda"}
{"texto":"Hola, ¿cómo estás? Te estaba esperando.","intencion":"curiosidad"}
{"estado":"idle"}
```

Usá `neutral`, `curiosidad`, `duda` o `entusiasmo`. La intención controla los gestos. La voz local conserva su timbre. El campo de texto es obligatorio para hablar. Al terminar se cierra la boca, se sostiene la expresión por cinco segundos y el rostro se desvanece si no llega otra orden. Cerrá la entrada para finalizar el controlador.

## Partes intercambiables

- `motion_brain.py` serializa los turnos y envía la pose a 60 Hz por `/tmp/rostro_ia.sock`. El modelo de IA solo entrega texto o estado e intención.
- `voz.py` usa el comando local `ptts` y el modelo español almacenado en caché. Para otro sintetizador, pasá a `MotionBrain(tts=...)` una función que reciba texto, ruta de salida, modelo y voz, y escriba un WAV PCM de 16 bits. Para elegir otro reproductor, pasá `player`, que recibe la ruta y una función para comunicar los labios mientras suena la voz. La reproducción incluida requiere Python con PyGObject, GStreamer 1.0, playbin, wavparse y una salida de audio. La apertura se estima por energía y el ancho por las variaciones entre muestras. Es una aproximación acústica sin reconocimiento de fonemas.
- `gestos.py` combina la expresión, las pausas y los acentos con la postura de la cabeza. Los ángulos se expresan en radianes. Para agregar intenciones editá `INTENTIONS`.
- `src/ipc.rs` recibe las poses. `src/mask.rs` las aplica a los vértices y `src/render.rs` dibuja la malla. El receptor cierra los labios si el emisor deja de enviar cuadros por 250 ms.

## Verificación

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
ROSTRO_TEST_TTS=1 python -m unittest discover -v
```

La prueba de voz sintetiza español localmente, reproduce con un reloj de audio silencioso y comprueba los mensajes en un socket temporal. Para omitir la síntesis, quitá la variable ROSTRO_TEST_TTS.
