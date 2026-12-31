# Adora · Especificación de producto

**Nombre provisional** · **Versión del documento 1.0** · **Etapa de definición previa al diseño**

Adora es una aplicación de escritorio para preparar y proyectar servicios de iglesia en Windows, macOS y Linux. Está pensada para que un voluntario pueda seguir un canto, encontrar un versículo inesperado o lanzar un video sin perder de vista lo que ve la congregación.

Este documento reúne las decisiones de producto. Describe el comportamiento previsto, no el estado de la implementación. Las propuestas técnicas y los objetivos de rendimiento requieren validación.

> Este documento describe el objetivo completo. Lo que ya existe y lo que falta está en [ESTADO.md](ESTADO.md). Si algo difiere, valen las decisiones posteriores del usuario en [CONTINUAR.md](CONTINUAR.md).

## 1. Principios y alcance

- **Operación sencilla.** Tres módulos principales, controles habituales siempre a mano y propiedades avanzadas según el elemento seleccionado.
- **Continuidad en vivo.** Buscar, editar, importar o cambiar de módulo conserva la salida actual. Cada módulo recuerda su selección y posición. Las acciones de proyección se distinguen de las de preparación.
- **Rendimiento.** El cambio de contenido y la reproducción tienen prioridad sobre la IA, la importación y la generación de miniaturas.
- **Trabajo local.** Una vez instalados los recursos, se puede preparar y realizar un servicio sin internet. La búsqueda externa y la IA en la nube requieren conexión. La IA es opcional.
- **Una fuente de contenido.** Las salidas se mantienen sincronizadas. Cada una usa la composición que le corresponde.

## 2. Espacio de trabajo

La primera versión tendrá un tema oscuro, con contraste alto, acentos lavanda y una indicación roja de lo que está **EN VIVO**. La selección del operador se distingue de la salida por texto o icono además del color.

| Zona | Función |
|---|---|
| Superior | Cantos, Multimedia y Biblia. Accesos a Pantallas y Configuración. |
| Izquierda | Biblioteca y carpetas del módulo activo. En Biblia, navegación e historial. |
| Centro | Diapositivas, recursos multimedia o lectura bíblica según el módulo. |
| Derecha | Monitor en vivo, controles de proyección y capas. |
| Inferior | Acceso rápido a fondos con filtros por tipo y favoritos. |

Los paneles se pueden redimensionar y ocultar. Una acción restablece la distribución predeterminada. El modo presentación prioriza la operación en vivo. El modo edición abre el editor compartido sin interrumpir la salida.

**Referencias iniciales** · [Cantos](design/v1/cantos.png) · [Multimedia](design/v1/multimedia.png) · [Biblia](design/v1/biblia.png)

[Maqueta principal V5](design/v5/principal.png) · La propuesta ubica Servicio junto a Biblioteca en el panel izquierdo. En Biblia se mantiene la proyección individual con un clic.

El panel inferior de Fondos tiene una lista vertical de carpetas a la izquierda, con buscador y botón para crear carpetas. La lista y la galería de miniaturas se desplazan por separado. Abrir una carpeta permite explorar sus fondos sin cambiar la proyección. Las categorías no ocupan la barra superior.

Dos deslizadores de tamaño independientes ajustan las miniaturas de las diapositivas y de los fondos. Al reducirlas caben más elementos y al ampliarlas se ven con mayor detalle. Se conserva la proporción de las miniaturas, la selección y el contenido en vivo. El ajuste solo afecta al panel correspondiente del operador.

## 3. Servicios

El servicio reúne cantos, videos, imágenes, presentaciones y pasajes bíblicos en orden de uso. Es accesible desde cualquier módulo.

- Crear, renombrar, fechar, guardar automáticamente y eliminar servicios.
- Buscar por nombre o fecha y consultar servicios próximos y anteriores.
- Arrastrar elementos desde la biblioteca, reordenarlos y quitarlos del servicio sin borrarlos de la biblioteca.
- Agrupar el contenido en secciones como Apertura, Alabanza, Anuncios, Predicación y Cierre. Permitir contraer, expandir, renombrar y mover secciones completas.
- **Duplicar para otro domingo.** Conservar orden, secciones, arreglos, fondos, medios, pasajes y configuración visual. Los cambios en el nuevo orden no alteran el servicio anterior. Los archivos multimedia se reutilizan sin copias físicas.
- **Crear desde plantilla.** Conservar las secciones y los elementos habituales, como la bienvenida y la despedida, dejando espacios para el contenido que cambia cada semana.

La duplicación es local. El traslado de un servicio empaquetado a otra computadora queda para después.

## 4. Cantos

### Buscar y crear

1. Buscar primero en la biblioteca local por título, artista o fragmento de letra. Mostrar favoritos, recientes, carpetas, etiquetas, versiones e historial de uso.
2. Si falta el canto, permitir buscarlo en línea, pegar un enlace de YouTube o Spotify, pegar la letra, importar un archivo o crear el canto manualmente.
3. Comprobar posibles duplicados. Ofrecer usar el existente, actualizarlo o guardar otra versión.
4. Generar un borrador, revisar la estructura y las miniaturas, corregir y guardar. La creación no proyecta el resultado.

YouTube y Spotify sirven para identificar la canción y la interpretación. Para obtener la letra se necesita una fuente autorizada o texto aportado por el usuario. Si la letra no está disponible, mostrar la opción de pegarla. Quedan por evaluar la transcripción de audio o video propio y la extracción de texto de fotografías.

### Asistente de IA

Maquetas del flujo propuesto · [1. Origen](design/v5/ia-1-origen.png) · [2. Estructura](design/v5/ia-2-estructura.png) · [3. Revisión](design/v5/ia-3-revision.png)

- Elegir procesamiento local o en la nube. Mantener una ruta sin IA que separe párrafos y reconozca encabezados en Rust.
- Detectar estrofas, precoros, coros, puentes, introducciones, instrumentales y finales cuando el material lo permita. Conservar las palabras y el uso original de mayúsculas. Señalar dudas y sugerir correcciones para revisión.
- Crear **una diapositiva por estrofa o sección**. Evitar imponer dos o cuatro líneas y omitir una pantalla de configuración inteligente.
- Ofrecer la casilla **Incluir secciones repetidas**. Activada, conserva cada aparición en el orden disponible. Desactivada, presenta cada sección una vez. No inventar repeticiones desconocidas.
- Permitir compartir el texto entre apariciones del mismo coro y desvincular una cuando se necesite una variación.
- Distinguir las secciones mediante etiquetas y colores visibles solo para el operador.

La IA local es opcional y se descarga bajo demanda. Para equipos con poca RAM, evitar cargar modelos al inicio, aislar el procesamiento, limitar recursos y liberar memoria al terminar. Un fallo de red o del modelo debe permitir continuar manualmente.

### Edición rápida

Editar la canción como un documento, con encabezados de sección y líneas vacías entre diapositivas. Mostrar miniaturas actualizadas mientras se escribe. Permitir editar una miniatura, dividir en el cursor, unir, duplicar, reordenar, cambiar de sección y buscar y reemplazar.

Ofrecer acciones rápidas para convertir a MAYÚSCULAS, minúsculas, primera letra de frase en mayúscula, inicial de cada palabra en mayúscula y restaurar el original. Aplicarlas a una selección, una diapositiva o toda la canción.

### Ajuste para OBS

El editor comprueba el texto con el tamaño, la fuente y el espacio de cada plantilla activa. Si no cabe, identifica la salida afectada y ofrece **Dividir diapositiva** o **Ignorar**. La división propone cortes por frases y permite corregirlos manualmente. Al aceptarla, todas las salidas avanzan con las mismas diapositivas. OBS no necesita un operador que avance líneas por separado.

## 5. Multimedia

### Biblioteca administrada

- Organizar videos, imágenes, audio, fondos animados y presentaciones en carpetas y subcarpetas. Mostrar favoritos, recientes y filtros por tipo.
- Crear, renombrar, duplicar, mover, colorear y eliminar carpetas. Importar archivos o carpetas completas arrastrándolos desde el sistema. Admitir selección múltiple.
- Copiar los medios importados al almacenamiento administrado por Adora y detectar duplicados. Desconectar la memoria USB original no debe afectar la reproducción.
- Buscar en una carpeta o en toda la biblioteca. Alternar entre miniaturas y lista. Ordenar por nombre, fecha o duración.
- Centralizar en **Nuevo** las acciones de crear presentación, carpeta o lista e importar archivos o carpetas.

### Listas de reproducción

[Maqueta de Multimedia con 50 videos](design/v5/multimedia-compacta.png)

La lista tiene un deslizador de tamaño independiente del de la biblioteca. Al reducir las miniaturas, se redistribuyen en filas con desplazamiento vertical. En modo compacto se mantienen visibles el número de orden y la duración. El cambio de tamaño conserva el orden, la selección y la reproducción en curso. La cantidad de columnas depende del ancho disponible.

Para preparar Navidad, abrir su carpeta, arrastrar videos individuales o la carpeta completa a una lista, ajustar el orden y reproducir. Una lista referencia los archivos de biblioteca. El mismo video puede pertenecer a varias listas.

- Guardar varias listas y modificarlas durante la reproducción sin cortar el video actual al reordenar los siguientes.
- Mostrar duración individual, total, progreso y tiempo restante.
- Reproducir, pausar, detener, avanzar, retroceder, silenciar y ajustar volumen.
- Elegir avance manual o continuo, repetir un elemento o toda la lista y precargar el siguiente video.
- Permitir puntos de entrada y salida, fundidos, transiciones, mantener el último fotograma y usar un video como fondo.

Una lista ordena medios para reproducirlos. El orden del servicio combina contenido de los tres módulos. La programación automática por hora queda aplazada.

### Presentaciones e importación

**Nueva presentación** abre el mismo editor visual de Cantos. Permite preparar anuncios, eventos, bienvenidas, cumpleaños y predicaciones desde cero. Abrir PowerPoint y PDF es parte del alcance. La migración de canciones desde ProPresenter tiene prioridad alta. Antes de prometer fidelidad, probar archivos reales y documentar qué texto, formatos, animaciones y recursos se conservan. Evaluar también OpenLyrics y texto plano.

## 6. Biblia

[Maqueta del lector](design/v5/biblia-lector.png) · El deslizador Texto junto al título del capítulo ajusta únicamente el tamaño de lectura del operador. Mantiene el versículo actual y no cambia la tipografía de las salidas ni el tamaño de las miniaturas de fondos.

El objetivo de uso es encontrar y proyectar un pasaje conocido en menos de tres segundos con teclado. Se validará con operadores. La lectura debe ser igual de sencilla con mouse.

1. Pulsar **F3** desde cualquier módulo. Enfocar el buscador sin alterar la proyección.
2. Escribir **jn 4 1**, **Juan 4:1** o un fragmento. Mostrar resultados locales mientras se escribe. Admitir abreviaturas, diferencias de acentos y mayúsculas y errores leves. Si hay ambigüedad, mostrar opciones.
3. Mostrar el capítulo completo con el versículo buscado cerca de la parte superior y los siguientes visibles. También se puede llegar mediante selectores de libro, capítulo y versículo.
4. **Un clic en un versículo lo proyecta inmediatamente.** Enter proyecta el resultado enfocado. Buscar o desplazarse por el capítulo no proyecta.
5. Proyectar **un versículo a la vez**, incluso al abrir un capítulo o rango. Si uno es demasiado largo, dividirlo por puntuación en partes legibles, indicar el progreso y terminar sus partes antes de avanzar.
6. Resaltar el pasaje en vivo y señalar el siguiente. Desplazar la lectura al avanzar y continuar al capítulo siguiente sin buscar de nuevo.
7. Mantener historial del servicio, favoritos, pasajes fijados y regreso rápido a la posición anterior. Permitir agregar referencias al servicio.

**Fondo y traducción.** Conservar el fondo activo, incluido el punto de reproducción del video. Usar negro si no hay fondo. La plantilla bíblica controla fuente, tamaño, márgenes, alineación, sombras y ubicación del texto y la referencia. Permitir mostrar u ocultar versión y número. Instalar traducciones autorizadas para uso offline y conservar la referencia al cambiar de versión.

| Atajo propuesto | Acción |
|---|---|
| F1 / F2 / F3 | Cantos / Multimedia / Biblia con foco en búsqueda |
| Ctrl o Cmd + F | Volver a buscar en el módulo activo |
| Enter | Proyectar el resultado bíblico enfocado |
| Flecha derecha o espacio / flecha izquierda | Avanzar / retroceder durante la lectura |
| Shift + flecha derecha o izquierda | Cambiar de capítulo |
| Esc | Cancelar búsqueda y volver a la lectura |

Al escribir, espacio y flechas editan el texto. Evitar que una tecla de escritura dispare accidentalmente una acción en vivo.

## 7. Editor visual y temas

[Maqueta de Cantos](design/v5/editor-cantos.png) · [Maqueta de Presentaciones](design/v5/editor-presentaciones.png)

Cantos y Multimedia comparten un lienzo con vista previa, guardado automático, deshacer y rehacer. Las herramientas se muestran según la selección. Las propiedades avanzadas se abren a petición.

| Selección | Herramientas |
|---|---|
| Texto | Varios cuadros, fuente, tamaño, color, énfasis por palabra, espaciado, alineación, contorno, sombra y opacidad. |
| Imagen o logo | Recorte, posición, tamaño y transparencia. |
| Video | Reproducción, volumen, entrada y salida. |
| Forma o línea | Relleno, degradado, borde y transparencia. |
| Fondo | Color sólido, imagen o video. |
| Diapositiva | Tema, corte, fundido, desplazamiento y duración. |

Permitir mover y redimensionar, alinear con guías, respetar márgenes de seguridad, introducir medidas exactas, rotar, agrupar, bloquear y ordenar capas. Guardar temas reutilizables y aplicarlos a una diapositiva, una selección, un canto o los cantos de un servicio. Definir un tema para canciones nuevas. Compartir herramientas de estilo con las plantillas de Biblia y de salida.

## 8. Salidas y operación en vivo

La pantalla del operador controla cuatro salidas de contenido. Las dos de OBS son virtuales y pueden funcionar simultáneamente sin monitores físicos adicionales.

| Destino | Composición |
|---|---|
| Congregación | Presentación principal con fondo, textos, imágenes, videos y transiciones. |
| Retorno de músicos | Letra actual grande y siguiente diferenciada, identificación de secciones y reloj sobre negro. Tamaños, colores y elementos configurables. |
| OBS Full Screen | Copia exacta de la congregación, incluidos cambios de fondo, videos, transiciones y negro. OBS coloca la cámara pequeña en su propia escena. |
| OBS Lower Thirds | Letras y versículos en la parte inferior con canal alfa, sin fondo de la congregación. Posición, márgenes, fuente, sombra, contorno y banda semitransparente opcional. |

El operador de OBS elige la escena. Full Screen sigue siempre a la congregación, sin filtros por tipo de contenido. Para Lower Thirds se propone transparencia total al quitar texto. Falta confirmar el comportamiento de esa fuente durante un video a pantalla completa y el del retorno durante Biblia y Multimedia.

### Pantallas y controles

- Detectar, identificar, asignar y recordar monitores. Permitir vista previa, resolución y activación por salida. Recuperar la asignación después de una reconexión.
- Tratar fondo, contenido multimedia, texto y mensajes como capas controlables. Cambiar texto conserva el fondo en movimiento salvo cambio explícito del operador.
- Controles rápidos propuestos para quitar texto, quitar fondo, limpiar todo, poner en negro temporalmente, congelar, avanzar, retroceder y ajustar volumen. Diferenciar negro temporal de limpiar contenido.
- Enviar mensajes manuales solo al retorno, por ejemplo «Repetir el coro». Nunca deben aparecer en congregación ni en OBS.
- Incluir reloj, cronómetro de predicación y cuentas regresivas manuales de 5, 10, 15 minutos o duración personalizada. Permitir mostrar el temporizador únicamente en retorno.

### Audio

Permitir música de fondo mientras se muestran letras o anuncios. Incluir volumen general, volumen por video, silencio y fundidos. Validar la selección de dispositivo y el envío de audio a OBS por separado de la señal visual para evitar audio duplicado.

## 9. Persistencia y recuperación

Guardado automático, recuperación tras cierres inesperados, restauración del último servicio, copias de seguridad locales, papelera y detección de recursos faltantes. Distinguir entre quitar un elemento de una lista y eliminarlo de la biblioteca. Avisar si el recurso que se pretende eliminar está en uso.

## 10. Arquitectura y validación técnica

| Área | Dirección técnica por validar |
|---|---|
| Aplicación | Rust, Cargo Workspace, GPUI para la interfaz y wgpu con winit para proyección. |
| Plataformas | macOS Intel y Apple Silicon con Metal, Windows con DirectX 12 y Linux con Vulkan. |
| Medios | FFmpeg y decodificación por hardware donde esté disponible. CPAL y Symphonia para audio. |
| Texto | cosmic-text y glyphon para composición y renderizado. |
| Datos | SQLite con rusqlite y FTS5 para búsqueda local. Serde para configuración e intercambio. |
| Tareas y diagnóstico | Rayon, Tokio, tracing y Tracy según la carga. |
| IA | Evaluar llama.cpp, whisper.cpp y APIs de nube. Proveedor, modelos y costos pendientes. |
| OBS | Evaluar Spout2 en Windows, Syphon en macOS y alternativas para Linux y red como NDI o fuente de navegador local. Verificar canal alfa, complementos y latencia en cada sistema. |

Separar la interfaz del motor de proyección. Probar procesos independientes para que un bloqueo del operador no detenga el contenido. Compartir texturas y decodificar cada video una sola vez cuando sea posible. Reutilizar el cuadro de congregación en OBS Full Screen. Precargar recursos próximos, limitar cachés, virtualizar listas y evitar renderizados innecesarios en reposo.

**Estado de la prueba** · Primera integración de GPUI con un proceso de salida wgpu en macOS Apple Silicon. Consultar el [alcance y las mediciones del prototipo](README.md). Faltan las pruebas en las demás plataformas y con varias salidas.

### Metas iniciales de rendimiento

Son hipótesis de trabajo. Registrar equipo, sistema, adaptador, resolución, contenido, compilación y número de muestras antes de comparar resultados.

| Métrica | Objetivo inicial |
|---|---|
| Inicio | Menos de 1 s |
| Reposo sin IA cargada | Menos de 150 MB de RAM y 1 % de CPU |
| Diapositiva precargada | Menos de 16 ms desde la acción hasta enviar el cuadro a la GPU |
| Proyección | 60 FPS estables con cuatro salidas a 1080p |
| Interfaz | Hasta 120 FPS en pantallas compatibles |
| Búsqueda local | Menos de 20 ms entre 50 000 canciones |
| Video | Reproducción 4K con hardware compatible |

Separar calentamiento de operación sostenida. Registrar mediana y percentil 95, cuadros perdidos, CPU, RAM y uso de GPU. Diferenciar el envío del cuadro, la finalización en GPU y la aparición física en pantalla. Repetir en equipos modestos y con IA activa.

## 11. Pruebas de aceptación para los próximos diseños

| Escenario | Resultado esperado |
|---|---|
| Durante un canto, buscar Juan 4:1 y avanzar hasta 4:5 | La búsqueda conserva la salida. Un clic proyecta el primer versículo, el fondo sigue sin reiniciarse y los próximos versículos permanecen visibles. |
| Cambiar a Multimedia y regresar a Biblia | Se recuperan la referencia y la posición de lectura. |
| Crear un canto con un coro repetido | La casilla produce el orden completo o secciones únicas. Se conserva la letra original. |
| Una estrofa excede la plantilla inferior | El editor identifica OBS, permite dividir y mantiene sincronizados congregación, retorno y transmisión. |
| Preparar los videos de Navidad desde una memoria USB | Los medios importados siguen disponibles al retirarla. Se pueden arrastrar a una lista, reordenar y reproducir. |
| Duplicar el domingo anterior | Se pueden cambiar cantos y orden sin alterar el servicio previo ni duplicar los videos. |
| Cambiar en OBS entre cámara grande y cámara pequeña | Una fuente entrega texto transparente y la otra refleja exactamente lo que ve la iglesia. |
| Enviar un aviso a los músicos | Solo lo muestra el retorno. |
| Perder conexión a internet | Siguen disponibles la biblioteca local, las traducciones instaladas, la edición manual y la proyección. |

## 12. Pendientes y siguientes pasos

**Antes de cerrar la implementación**, validar los formatos reales de ProPresenter, PowerPoint y PDF, las licencias de letras y traducciones, la integración de OBS y el presupuesto de recursos por plataforma. Confirmar el comportamiento de los controles de salida, el audio y los atajos con operadores.

**Para fases posteriores** quedan la programación automática, el traslado de servicios entre equipos, la sincronización en la nube, la colaboración, el control remoto, la detección de pasajes por micrófono, la comparación de traducciones, MIDI, OSC, iluminación y extensiones.

**Orden del diseño** primero el espacio de trabajo común, después Cantos y su asistente, Multimedia, Biblia, editor visual, servicios, pantallas y configuración general. Revisar cada propuesta en imágenes antes de implementar la interfaz.

**Orden técnico propuesto** validar GPUI y wgpu, construir el motor de proyección y las capas, priorizar Biblia y Multimedia, integrar el editor compartido y Cantos, completar servicios y añadir IA opcional. Medir estabilidad y rendimiento durante todas las fases.
