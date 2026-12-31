# Adora · Estado frente al plan

Actualizado el 30 de diciembre de 2026. Compara [LUMINA.md](LUMINA.md) con el código de desarrollo. El detalle técnico y cómo se comprobó cada cosa están en [CONTINUAR.md](CONTINUAR.md).

**Hecho** significa que funciona en este Mac con datos de prueba. No significa probado en un servicio real.

## Hecho

| Área | Qué hay |
|---|---|
| Cantos | Biblioteca, búsqueda por título, artista o letra, favoritos, etiquetas y carpetas arrastrando. Crear a mano, pegando, importando TXT o SongSelect, buscando en línea y con LRCLIB (opcional). Sección por diapositiva, repeticiones y flechas del teclado. Miniaturas iguales a la proyección. |
| Editor | Letra y Diseño, capas, deshacer, borrador, temas, tipografía, colores con hexadecimal, borde, sombra, interlineado, estilos listos, arrastrar diapositivas y dividir para OBS a petición. |
| Biblia | RV 1909 incluida, 12 versiones libres para descargar, importación en varios formatos, cambio rápido de versión, búsqueda por cita o frase, historial y marcadores, diseño del versículo y de la cita, versículos largos ajustados o divididos. |
| Multimedia | Carpetas, favoritos, listas continuas, repetición, volumen, encuadre, video como fondo, vista previa en movimiento, recorte, portada y menú de clic derecho. Decodificación en la tarjeta gráfica en Mac. |
| Pantallas | Congregación, Retorno con reloj, temporizador y mensajes, y ventanas para OBS. Asignación por monitor, identificar, negro, congelar, limpiar y capas. Transición suave de letra, fondos, fotos y videos, ajustable. Logo de la iglesia al abrir y para proyectar. |
| Servicio | Crear, duplicar, fechar con calendario, buscar, ordenar arrastrando, clic derecho y secciones plegables. |
| IA | Sin IA, en este equipo o en la nube. Sin internet siempre queda el modo manual. |
| Nombre e icono | La app se llama **Adora** desde el 30-12-2026 (antes Lumina), con icono propio: una persona que adora, un libro abierto y dos pantallas. **El nombre no se ha comprobado**: falta revisar dominios, apps parecidas y marcas. |
| Windows | **Probado por primera vez el 30-12-2026** en un equipo alquilado (Windows 11, Tesla T4). Funcionan la ventana, los cantos, los fondos de video y la proyección. Una diapositiva sale en 17 ms. Falta un PC real y modesto, un proyector y OBS. |

## Falta construir

### Antes de usarla cada domingo

1. **Eliminar cantos, videos e imágenes**, con papelera y aviso si están en uso. Hoy no se puede.
2. **Copia de seguridad y restauración** de toda la biblioteca. Hoy no hay ninguna.
3. **Fundido del sonido** entre videos. La imagen, los fondos y la letra ya funden.
4. **Salida de audio elegible.** Hoy se usa la predeterminada del sistema.

### Partes del plan sin empezar

5. Importar cantos de ProPresenter (el plan le da prioridad alta), OpenLyrics, PowerPoint y PDF. Hacen falta archivos reales de ejemplo.
6. Música de fondo aparte del video e importar archivos de audio.
7. Editor: video como capa, zoom, ojo y sombra por capa, fuente por capa, guías entre capas y énfasis por palabra. El texto de una capa siempre sale delante de las imágenes.
8. Biblia: dos versiones a la vez, cambiar en vivo la versión del versículo proyectado y tolerar errores al escribir.
9. Diseño común de `controls.rs` en el modo Diseño del editor.
10. Listas virtualizadas para bibliotecas de miles de cantos.

## Falta probar

- Dentro de OBS: transparencia, copia de Congregación y audio sin duplicar.
- Audio audible y sincronizado, y archivos dañados.
- Desconectar y reconectar un monitor.
- Un servicio completo de dos horas: memoria, procesador y fluidez con todas las salidas.
- **Revisar el nombre Adora** antes de publicar nada: dominios, tiendas de apps, programas parecidos y marcas en los países previstos.
- **Elegir licencia del repositorio** (github.com/fredarcito/adora, público): sin archivo de licencia, nadie más tiene permiso para usar el código.
- **Video en 4K:** hoy los videos se proyectan en Full HD como máximo. Decidirlo solo según la pantalla y el equipo. Hace falta una pantalla 4K para comprobarlo.
- **Instalador de Windows:** creado el 30-12-2026, `releases/Adora-Setup.exe` (36 MB, versión 0.4.0) con `scripts/windows-setup.sh`. Lleva FFmpeg, crea accesos directos, conserva los datos y se desinstala desde Windows. **Falta instalarlo y abrirlo en un Windows real**, y también actualizar y desinstalar.
- **Instalador de Mac:** `releases/Adora.dmg` (Apple Silicon, macOS 12 o posterior, 0.4.0) con `scripts/macos-app.sh`. Probado en este Mac: arranque, teclado y video. Sin firma de Apple ni notarización: la primera vez hay que autorizarla en Ajustes. No hay versión para Mac con Intel.
- **Firma digital** para que Windows no muestre el aviso azul de SmartScreen. Tiene coste anual; por decidir.
- **Consumo con fondo de video en Windows:** casi un núcleo entero (21,9 % de 4 núcleos virtuales, versión de desarrollo). Ya aligerado en el código y medido en Mac (40 % a 31 % de un núcleo); falta repetir la medida en Windows.
- Un PC con Windows real y modesto, con proyector. Linux y Mac con Intel, sin comprobar.
- Una clave real de IA, Ollama con un modelo y un archivo real de SongSelect.
- Un video recortado usado como fondo, y las opciones del clic derecho una por una.

## Aplazado por decisión del usuario o del plan

Crear servicios desde plantilla, programación por hora, sincronización en la nube, control remoto, detección de pasajes por micrófono, MIDI e iluminación. Instaladores, solo cuando el usuario los pida.

## Historial · comprobaciones del paquete 0.3.0

- Pasaron 16 pruebas de Rust y la comprobación de formato. Se cubren la búsqueda y paginación bíblicas, los rangos de un capítulo, favoritos y fijados independientes, el guardado de listas de 50 entradas al reiniciar y el cambio de orden. El ensayo de 50 entradas usa identificadores simulados.
- La integración de escritorio crea y edita un canto de ejemplo, guarda en SQLite, pasa a Biblia, cambia el fondo, proyecta una imagen y recupera el texto. Prueba negro y ocultar letra. La salida wgpu confirma los cambios.
- Los eventos internos de teclado de GPUI verifican F3, escritura de una referencia sin proyección anticipada, Enter para Juan 3:16, espacio hasta Juan 3:17 y flecha izquierda para volver.
- El proceso de proyección en Metal a 1920 × 1080 procesó 60 cuadros de un patrón de dos segundos. Se comprobó pausa, reanudación y continuidad del fondo al cambiar de texto. Se abrió el dispositivo de audio con pista silenciosa. La prueba de GPUI incorporó una carpeta con dos videos diferentes y una imagen. Verificó la selección de los dos videos, el salto al segundo uno durante la pausa, el silencio y la recuperación del volumen, la precarga, el avance automático y la vuelta al texto al detener. La prueba directa del proceso de salida comprobó la repetición del mismo archivo con precarga y 30 cuadros tras saltar a la mitad de un video de dos segundos. Los ensayos usaron patrones sintéticos y acciones internas, sin simular el ratón.
- Las mediciones de rendimiento anteriores en README corresponden a texto sobre degradado. Contar cuadros procesados no mide la fluidez en pantalla.
