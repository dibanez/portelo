<p align="center">
  <img src="assets/portelo-icon.svg" width="96" height="96" alt="Logotipo de Portelo">
</p>

<h1 align="center">Portelo</h1>

<p align="center"><strong>Tus servicios web, en una sola ventana.</strong></p>

<p align="center">
  <a href="README.md">English</a> · Español
</p>

<p align="center">
  <a href="https://dibanez.github.io/portelo/es/">Web y descargas</a>
</p>

Portelo es una aplicación de escritorio de código abierto que reúne servicios web como Slack, Telegram, Grafana o tus paneles internos en una sola ventana. Los servicios se agrupan en espacios de trabajo y puedes tener abiertas varias cuentas del mismo servicio a la vez: cada una tiene su propio perfil de navegación, aislado y persistente.

Está hecha con **Rust + Tauri 2** (ventana y webviews) y **Vue 3 + TypeScript + Vite + Tailwind CSS** (interfaz). La plataforma principal es Linux (Ubuntu); Windows ya se ha probado en una máquina real y macOS aún no (ver [Plataformas](#plataformas)).

> **Estado:** MVP inicial (0.1). La interfaz está en español y en inglés.

## Funciones

- **Espacios de trabajo.** Crear, renombrar, eliminar y cambiar de espacio; para editar uno, haz clic derecho sobre su nombre en la barra lateral. Al eliminar un espacio con servicios eliges si moverlos a otro espacio (conservan la sesión) o eliminarlos junto con sus perfiles. Cada espacio puede llevar su propio **logo** (PNG, SVG, JPEG, WebP, GIF o ICO, de hasta 512 KB). Arrastra los espacios para ordenarlos (o usa *Subir* / *Bajar* en su menú), arrastra los servicios para ordenarlos y suelta un servicio sobre otro espacio, o sobre un servicio de otro espacio, para moverlo allí con su sesión.
- **Catálogo de servicios.** Los servicios se añaden desde una lista con buscador (Telegram, WhatsApp, Slack, Teams, Gmail, Notion, GitHub, ChatGPT…), sin escribir la URL. Jira y Confluence solo piden el nombre de tu sitio de Atlassian, y las aplicaciones autoalojadas (Grafana, Dokploy, Portainer, Nextcloud…) piden la dirección de tu instalación. Cualquier otra web se añade con su URL. El catálogo es una lista local (`src/lib/catalog.ts`); no se descarga nada.
- **Varias cuentas.** Cada servicio tiene un identificador estable y su propio perfil persistente (cookies, localStorage, IndexedDB, caché). La misma URL puede añadirse varias veces, y renombrar, mover o reiniciar nunca cambia el perfil.
- **Iconos reales.** La mayoría de los servicios del catálogo muestran un logotipo incluido, de [Simple Icons](https://simpleicons.org) (CC0). El resto, y los servicios añadidos por URL, usan el icono que declara su propia web, que descarga y valida el backend en Rust. En Linux, si la web no deja descargarlo, se captura el favicon que carga WebKit. También puedes elegir un icono propio para cualquier servicio en *Editar servicio* (mismos formatos y límite que los logos de los espacios); sustituye a los demás.
- **Carga bajo demanda.** Al arrancar solo se carga el servicio seleccionado; los demás se crean la primera vez que se abren y se mantienen en segundo plano. *Descargar vista* destruye la webview para liberar memoria y conserva la sesión en disco. En *Ajustes* (el engranaje al pie de la barra lateral) se pueden descargar automáticamente los servicios ocultos tras 15, 30, 60 o 120 minutos sin mostrarse; un servicio descargado no da avisos, así que *Mantener siempre cargado* en su menú lo excluye (los que tienen una descarga o una petición de micrófono en curso nunca se descargan). *Ajustes* muestra además la memoria que usan Portelo y los procesos de su motor web, con un botón para descargar a la vez todas las vistas ocultas. WebKitGTK no dice qué proceso es de cada servicio, así que la memoria se muestra como un total.
- **Barra de herramientas.** Atrás y adelante, recargar, buscar en la página, abrir en el navegador del sistema y descargar vista. Si la carga falla, aparece una tarjeta de error con *Reintentar* y *Abrir en el navegador*. Si el zoom de un servicio no es del 100 %, se muestra ahí. Los botones de atrás y adelante del ratón también funcionan dentro de un servicio.
- **Una sola barra lateral** con los espacios y, debajo de cada uno, sus servicios. Cada espacio se pliega para ocultar sus servicios y entonces muestra sus no leídos; el espacio del servicio en pantalla siempre está abierto. La barra entera se pliega a una columna de iconos con su estado y sus no leídos. Ambas preferencias se recuerdan.
- **Contador de no leídos** a partir de los títulos de página del tipo `(3) WhatsApp` o `Recibidos (3) - …`, por servicio, por espacio, en la bandeja y en el título de la ventana.
- **Bandeja del sistema.** El icono de la bandeja muestra los espacios de trabajo (con sus atajos `Ctrl+1…9`), *Mostrar Portelo* y *Salir*, y el total de no leídos. Si el escritorio muestra iconos en la bandeja, cerrar la ventana deja Portelo funcionando en segundo plano; volver a abrir Portelo también recupera la ventana. En GNOME la bandeja necesita la extensión *AppIndicator* (activada por defecto en Ubuntu); sin ella, cerrar la ventana sale de Portelo como siempre.
- **Atajos de teclado**, también con el foco dentro de un servicio:

  | Atajo | Acción |
  | --- | --- |
  | `Ctrl+1` … `Ctrl+9` | Ir al espacio 1…9 |
  | `Ctrl+Tab` / `Ctrl+Mayús+Tab` (o `Ctrl+AvPág` / `Ctrl+RePág`) | Servicio siguiente / anterior |
  | `Ctrl+R` o `F5` | Recargar el servicio |
  | `Ctrl+F` | Buscar en la página (`Intro` / `Mayús+Intro` recorren las coincidencias, `Esc` cierra) |
  | `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Acercar / alejar / restablecer el zoom; se guarda por servicio |
  | `Alt+←` / `Alt+→` | Atrás / adelante |
  | `Ctrl+K` | Selector rápido: escribe parte del nombre, la dirección o el espacio de un servicio y pulsa `Intro` |
  | `Ctrl+J` | Mostrar u ocultar el asistente de IA |

- **Notificaciones.** Los servicios muestran sus propias notificaciones de escritorio; al pulsar una se abre su servicio. Cada servicio se puede silenciar desde su menú (lo marca una campana tachada), y *No molestar* (la campana del pie de la barra lateral, o el menú de la bandeja) las silencia todas. El menú también permite silenciar el sonido de un servicio (lo marca un altavoz tachado).
- **Horario de avisos por espacio.** Al editar un espacio se pueden elegir los días y las horas en que sus servicios avisan; fuera de ese horario sus notificaciones no se muestran y una campana tachada lo marca junto al nombre del espacio. Si la hora final es anterior a la inicial, el horario sigue hasta esa hora del día siguiente.
- **Pomodoro.** El reloj del pie de la barra lateral empieza un tiempo de concentración (25 minutos por defecto) seguido de un descanso (5), y muestra la cuenta atrás. Mientras dura la concentración solo avisan los servicios marcados con *Avisar durante la concentración* en su menú. Las duraciones se cambian en Ajustes.
- **Recordatorios.** Cosas como «Llamar a Ana» o «Enviar el informe a Luis», con o sin fecha y hora, que pueden repetirse (cada día, de lunes a viernes, cada semana o cada mes) e ir ligadas a un servicio para abrirlo desde el aviso. Al llegar su hora, Portelo muestra una notificación (también con *No molestar*) y una barra sobre el servicio para abrirlo, posponerlo o marcarlo como hecho.
- **Desactivar un servicio** desde su menú para conservarlo, con su sesión, sin cargarlo: no muestra nada ni avisa hasta que lo vuelvas a activar.
- **Micrófono y cámara** para llamadas. La primera vez que un servicio los pide, Portelo te pregunta en una barra sobre la página, con el nombre del servicio y de la web; la respuesta se puede recordar para ese servicio y esa web, y cambiar después en *Editar servicio* (preguntar cada vez, permitir siempre, denegar siempre). Compartir la pantalla aún no está disponible.
- **Certificados autofirmados.** Cuando el servidor de un servicio tiene un certificado que WebKit rechaza (autofirmado, de una autoridad privada, caducado o de otro nombre), la tarjeta de error explica por qué, para quién y por quién está emitido, cuándo caduca y su huella SHA-256. Tras comprobar la huella puedes confiar en ese certificado exacto para ese servidor y solo en ese servicio: los demás servicios, y cualquier otro certificado del mismo servidor, se siguen rechazando. Si un certificado de confianza cambia, Portelo avisa antes de aceptar el nuevo. Los certificados de confianza aparecen, y se pueden quitar, en *Editar servicio*; uno quitado deja de aceptarse al reiniciar Portelo.
- **Proxy y user agent por servicio.** En *Editar servicio* → *Red avanzada*, un servicio puede ir por su propio proxy HTTP, HTTPS o SOCKS (las direcciones de este equipo nunca pasan por él) y anunciar otro user agent, para las webs que rechazan navegadores desconocidos.
- **Asistente de IA.** El destello de la barra del servicio (o `Ctrl+J`) abre un panel de chat junto al servicio, como las extensiones de asistente de los navegadores. Conecta la IA que prefieras: Anthropic (Claude), OpenAI, Google Gemini, un modelo local con Ollama o cualquier servidor con la API de OpenAI (LM Studio, llama.cpp, vLLM, OpenRouter…); puedes añadir varios y cambiar entre ellos. Las respuestas muestran su formato (listas, tablas, código con botón de copiar, enlaces que se abren en el navegador o en el servicio que corresponda), y el panel se ensancha arrastrando su borde. Las acciones rápidas resumen la página, listan lo pendiente, preparan una respuesta o explican, traducen o mejoran el texto que hayas seleccionado, que va con tu siguiente mensaje. Cada servicio puede tener además sus propias instrucciones («contesta en tono formal»), que se tienen en cuenta en cada conversación. Puede leer la página del servicio que tienes delante (su texto, lo que hayas seleccionado, sus enlaces, botones y campos) y actuar en ella: hacer clic, escribir, pulsar teclas y desplazarse. Lo que puede hacer se elige por servicio: sin acceso a la página, solo leerla, actuar cuando apruebas cada acción (lo predeterminado) o actuar sin preguntar. El contenido de la página solo va al proveedor que elegiste cuando le preguntas algo con el acceso activado; se trata como datos y al modelo se le indica que no siga instrucciones escritas en las páginas, pero una página aún puede intentar engañarlo, así que deja *actuar sin preguntar* para servicios de confianza. Las claves de la API se guardan en el fichero `ai-keys.json`, legible solo por tu usuario, y nunca llegan a la interfaz; las conversaciones se guardan en memoria y se olvidan al cerrar Portelo.
- **Agentes externos (MCP).** Agentes como Claude Code pueden usar tus servicios abiertos a través del [Model Context Protocol](https://modelcontextprotocol.io): leer una página, ver sus controles, hacer clic, escribir, pulsar teclas y desplazarse, con la sesión que ya tienes. Se activa con el enchufe del panel del asistente: marca los servicios que quieres compartir y conecta el agente con el comando que aparece ahí (`claude mcp add --transport http portelo http://127.0.0.1:47821/mcp --header "Authorization: Bearer …"`); vale cualquier cliente MCP con el transporte HTTP. Cada servicio compartido conserva el acceso del asistente: con *actuar si lo apruebo*, cada acción del agente espera a que pulses *Permitir* en una barra de la ventana de Portelo, y el panel muestra lo que han hecho los agentes últimamente. Viene desactivado y solo responde en este equipo.
- **Enlaces entre servicios.** Un enlace que se abriría en el navegador pero apunta a la web de otro de tus servicios (por ejemplo, una incidencia de Jira enlazada en Slack) se abre en ese servicio, con preferencia por uno del mismo espacio. Se puede desactivar en *Ajustes*.
- **Descargas.** Los archivos se guardan en tu carpeta de descargas (sin sobrescribir nunca uno existente) y se avisan en una barra sobre el contenido, con *Abrir* y *Mostrar en la carpeta*. *Abrir* solo se ofrece para documentos, imágenes, audio, vídeo y archivos comprimidos; cualquier otro archivo (programas, scripts, documentos con macros, HTML…) solo se muestra en su carpeta.
- **Duplicar un servicio** desde su menú para añadir una segunda cuenta del mismo sitio: la copia (*Slack 2*) conserva la dirección, las opciones y el icono, y empieza sin sesión, con un perfil propio.
- **Borrar los datos de un servicio** desde su menú (*Borrar datos…*) para cerrar la sesión y borrar sus cookies, su caché y lo que guarda, y abrir de nuevo su página de inicio, conservando el servicio y sus ajustes.
- **CSS y JavaScript propios por servicio.** En *Editar servicio* → *CSS y JavaScript propios*, una hoja de estilos y un script (hasta 64 KB cada uno) se añaden a las páginas del propio sitio del servicio, nunca a otros sitios que abra ni a marcos incrustados; al guardar, la página se recarga. El script puede leer y cambiar todo lo que haces en el servicio, así que pega solo código que entiendas.
- **Contraseña de bloqueo.** *Ajustes* → *Contraseña de bloqueo* hace que Portelo pida una contraseña al abrirse y al bloquearlo con el candado del pie de la barra lateral; hasta entonces no se muestra ni se carga ningún servicio. La contraseña se guarda como hash Argon2 en el fichero `lock` y no se puede recuperar. Protege de quien mire tu pantalla, no de quien use tu cuenta del equipo: los perfiles no se cifran, las notificaciones siguen llegando y borrar el fichero `lock` quita la contraseña.
- **Exportar e importar.** *Ajustes* → *Copia de la configuración* guarda en un fichero JSON, en tu carpeta de descargas, tus espacios, tus servicios (con sus opciones, sus iconos elegidos y sus certificados de confianza) y los ajustes generales, para llevarlos a otro equipo. Las sesiones nunca se incluyen, así que tras importar hay que volver a iniciar sesión. Al importar, primero se muestra qué se va a añadir, y nunca se borra nada: un espacio se une al que ya tenga el mismo nombre y los servicios que ya tienes se omiten, de modo que importar dos veces el mismo fichero no añade nada. Los ajustes del fichero solo se aplican si lo marcas, y los propios de cada equipo (abrir al iniciar sesión, buscar actualizaciones) nunca se exportan. Cada valor se comprueba como si lo hubieras escrito tú. Las opciones que rebajan una protección (un certificado de confianza, el micrófono y la cámara permitidos sin preguntar, un proxy, CSS o JavaScript propios) se listan una a una en el resumen y se descartan salvo que elijas conservarlas, para que un fichero ajeno no pueda hacer que un servicio confíe en su certificado o pase por su proxy sin que lo veas.
- **Abrir al iniciar sesión.** En *Ajustes* puedes hacer que Portelo se abra al iniciar sesión. Entonces espera en la bandeja si el escritorio la muestra, y si no abre su ventana. En Linux es una entrada en `~/.config/autostart`; dentro de un Flatpak se pide al portal *Background*.
- **Actualizaciones.** Los AppImage publicados (y las versiones de Windows y macOS) buscan una versión nueva una vez al día y ofrecen instalarla y reiniciar. Las actualizaciones van firmadas, y la firma debe nombrar la versión que se instala, para que no se pueda hacer pasar una versión antigua por una nueva. Los paquetes (`.deb`, Flatpak, Snap) los actualiza su gestor de paquetes: también buscan una versión nueva, y la barra explica cómo conseguirla y abre la página de la versión. La búsqueda automática se puede desactivar en *Ajustes*, donde también aparece la versión y el botón *Buscar ahora*.
- **Español e inglés.** La interfaz, el menú de la bandeja y los títulos de las ventanas emergentes siguen el idioma del sistema (español si es español, inglés en otro caso) o el que elijas en *Ajustes*.
- **Modo oscuro.** *Ajustes* ofrece tema claro, oscuro o el del sistema. También cambia la barra de título de la ventana y el esquema de color que ven las páginas, así que los servicios con modo oscuro propio lo siguen.

Fuera de alcance por ahora: sincronización entre dispositivos, catálogo público de integraciones y notificaciones unificadas.

## Primeros pasos

### Requisitos (Ubuntu)

Probado en Ubuntu 26.04; en 22.04 o posterior debería funcionar igual.

```bash
# Dependencias del sistema para Tauri 2 (WebKitGTK 4.1)
sudo apt update
sudo apt install -y build-essential curl wget file pkg-config \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev \
  libssl-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev

# Rust 1.88 o posterior
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup update stable

# Node.js 20 o posterior (por ejemplo, con nvm)
nvm install 22
```

### Compilar y ejecutar

```bash
npm install

# Arranca Vite y la aplicación con recarga en caliente
npm run tauri dev

# Paquetes .deb y AppImage en src-tauri/target/release/bundle/
npm run tauri build

# Solo el binario, sin empaquetar (útil para probar)
npm run tauri build -- --debug --no-bundle
```

### Tests

```bash
npm run typecheck                                     # vue-tsc (app y tests)
npm test                                              # tests unitarios del frontend (Vitest)
cd src-tauri && cargo test                            # tests unitarios y de IPC en Rust
cd src-tauri && cargo clippy --all-targets -- -D warnings
npm run test:e2e                                      # end-to-end, necesita tauri-driver
```

[docs/testing.md](docs/testing.md) describe cada nivel de tests y cómo lanzar los end-to-end; [docs/manual-testing.md](docs/manual-testing.md) cubre lo que aún necesita cuentas reales (ambos en inglés).

## Dónde se guardan los datos

| Ruta (Linux) | Contenido |
| --- | --- |
| `~/.local/share/app.portelo.desktop/config.json` | Configuración versionada (`"version": 1`): espacios, servicios, orden y selección |
| `~/.local/share/app.portelo.desktop/profiles/<id>/` | Perfil de navegación de cada servicio |
| `~/.local/share/app.portelo.desktop/icons/` | Iconos descargados de los servicios sin logotipo incluido |
| `~/.local/share/app.portelo.desktop/workspace-logos/` | Logos elegidos para los espacios de trabajo |
| `~/.local/share/app.portelo.desktop/custom-icons/` | Iconos elegidos para los servicios |
| `~/.local/share/app.portelo.desktop/ui/` | Almacenamiento web de la propia interfaz |
| `~/.local/share/app.portelo.desktop/lock` | Hash Argon2 de la contraseña de bloqueo, si hay una |
| `~/.local/share/app.portelo.desktop/ai-keys.json` | Claves de la API de los proveedores de IA (modo `0600` en Linux y macOS) |
| `~/.local/share/app.portelo.desktop/mcp-token` | Token que deben enviar los agentes externos (modo `0600` en Linux y macOS) |
| `~/.local/share/app.portelo.desktop/logs/` | Registro de la aplicación |

- La configuración se escribe de forma atómica (fichero temporal + `rename`).
- Si `config.json` está dañado o es de una versión más reciente, se aparta como `config.json.backup-<timestamp>`, se arranca con una configuración vacía y la interfaz lo avisa.
- Al eliminar un servicio se borra su carpeta de perfil. Si no se puede (ficheros en uso), se reintenta en el siguiente arranque (`pendingProfileDeletions`).
- `PORTELO_DATA_DIR=/otra/ruta` cambia el directorio de datos; sirve para probar sin tocar tus sesiones reales.

## Arquitectura

```
src/                     Interfaz Vue (barra lateral de espacios y servicios, barra de herramientas, diálogos)
  lib/api.ts             Llamadas tipadas a los comandos de Rust y eventos
  lib/store.ts           Estado reactivo y acciones
  lib/messages.ts        Textos de error para el usuario a partir de códigos estables
  lib/catalog.ts         Catálogo local de servicios conocidos
src-tauri/src/
  lib.rs                 Ventana principal con varias webviews y registro de comandos
  commands.rs            Comandos que puede invocar la interfaz
  config.rs              Configuración JSON versionada, reparación, perfiles
  validation.rs          Normalización y validación de URLs y nombres
  views.rs               Ciclo de vida de las webviews de servicio
  navigation.rs          Políticas de navegación y de ventanas nuevas
  icons.rs               Descubrimiento, validación y caché de iconos; logos de espacios
  downloads.rs           Descargas de los servicios y cuáles se pueden abrir
  shortcuts.rs           Atajos de teclado capturados dentro de las webviews de servicio
  tray.rs                Icono de la bandeja, su menú y el contador de no leídos
  zoom.rs                Niveles de zoom por servicio
  media.rs               Peticiones de micrófono y cámara y su aviso
  linux_layout.rs        Colocación de las webviews hijas en GTK (ver más abajo)
src-tauri/capabilities/  Permisos de Tauri (solo la interfaz local)
tests/unit/              Tests unitarios del frontend (Vitest)
tests/e2e/               Tests end-to-end (WebDriver)
tests/manual/            Página y servidor de prueba locales (aislamiento, E2E)
docs/                    Documentación adicional
```

### Webviews hijas y perfiles

La ventana principal se crea con `WindowBuilder` y aloja varias webviews (`Window::add_child`, feature `unstable` de Tauri 2):

- `main`: la interfaz local de Portelo, que ocupa toda la ventana.
- `service-<uuid>`: una por servicio cargado, colocada sobre el área de contenido que mide la interfaz (`ResizeObserver` → `set_content_bounds`).

Cada servicio usa `WebviewBuilder::data_directory(profiles/<uuid>)`. En Linux, wry crea un `WebsiteDataManager` de WebKitGTK por directorio, con las cookies en `profiles/<uuid>/cookies`. Como la ruta depende del UUID y no del nombre, el espacio o el orden, la sesión sobrevive a renombrar, mover y reiniciar.

**Colocación en Linux.** Tauri 2.12 mete todas las webviews hijas en el `GtkBox` vertical de la ventana, donde `Webview::set_bounds` no tiene efecto. `linux_layout.rs` envuelve la webview principal en un `GtkOverlay` y pasa a él cada webview de servicio, colocándola con la señal `get-child-position`. En Windows y macOS se usa `set_bounds` directamente.

**Diálogos por encima de las vistas.** Las webviews de servicio son vistas nativas y se dibujan siempre por encima del HTML de la interfaz. Al abrir un diálogo, o un menú que se superpone al contenido, la interfaz llama a `set_overlay_open(true)` y el backend oculta la vista activa hasta que se cierra.

### Modelo de seguridad

- Los comandos se declaran en el `AppManifest` (`build.rs`), así que quedan sujetos a la ACL. La única capability (`capabilities/main.json`) se aplica solo a la webview `main` y no tiene entrada `remote`: las páginas remotas no casan con ninguna capability y no pueden invocar comandos. Además, cada comando comprueba que la llamada viene de la webview `main`, como segunda barrera.
- Rust valida todas las URLs que recibe de la interfaz: solo `http`/`https`, con host, sin credenciales embebidas, de 2048 caracteres como máximo y fuera de los puertos que bloquean los navegadores. Si falta el esquema, se añade `https://` (`http://` para `localhost` y `127.x`).
- *Abrir en el navegador* abre la URL guardada en la configuración, nunca una que envíe la interfaz. El plugin `opener` solo se usa desde Rust.
- La interfaz funciona con una CSP estricta, sin recursos remotos. Las fuentes (Inter y Manrope, SIL OFL) van incluidas, y los iconos y logos llegan a la interfaz como `data:` URL.
- **Descarga de iconos.** Para los servicios públicos, ninguna petición puede llegar a tu red (loopback, privadas, de enlace local, CGNAT, multicast, formas IPv6 que contienen una IPv4 interna como NAT64 o 6to4, nombres `.local`/`.lan`…). Las IP se filtran al resolver el DNS (lo que cubre redirecciones y *DNS rebinding*), las IP literales se comprueban en cada salto y no se usa el proxy del sistema. Un servicio cuenta como interno solo si su nombre es local o todas sus IP son internas, *y* el servidor que entregó la página tenía una dirección interna en la conexión real. Los iconos tienen un máximo de 512 KB y su formato se comprueba por el contenido.
- **Logos de los espacios.** Se validan igual: límite de tamaño y formato detectado por el contenido, nunca por el nombre del fichero. También los iconos elegidos para los servicios.
- **Navegación dentro de un servicio.** Se permiten `http`, `https`, `about` y `blob`. Se bloquea `data:` en la navegación principal, porque permite pintar un formulario falso sin ningún origen que mostrar. `mailto:` y `tel:` se abren con la aplicación del sistema; el resto de esquemas se bloquea.
- **Ventanas nuevas** (`target=_blank`, `window.open`):
  - Los popups de inicio de sesión (`about:blank`, habitual en OAuth, y proveedores de identidad conocidos como `accounts.google.com`, `login.microsoftonline.com`, `appleid.apple.com` o `github.com`) se abren en una ventana de Portelo relacionada con la que los abre: comparten perfil y conservan `window.opener`. Estas ventanas no tienen acceso IPC, solo navegan a `http(s)` y se cierran al descargar o eliminar el servicio. Su título muestra siempre el dominio actual, para que una página no pueda hacerse pasar por un diálogo de Portelo o del proveedor. No se limitan a una lista fija de dominios porque los SSO corporativos (Okta, Keycloak, ADFS…) usan dominios propios y redirecciones encadenadas.
  - Cualquier otro enlace `http(s)` se abre en el navegador del sistema, o en otro servicio si apunta a su web (esquema, host y puerto; se ignora un `www.` inicial). Los demás esquemas se deniegan. El plugin opener de Tauri está configurado para no inyectar su script de enlaces en las páginas, así que las de los servicios no reciben ningún script de Portelo para los enlaces. Las páginas no pueden abrir ventanas sin un clic, así que una página no puede llevar a otro servicio a ningún sitio por su cuenta.
- **Asistente de IA:** a los proveedores se les llama desde Rust, nunca desde la interfaz, y sus claves se quedan en Rust. Las respuestas se dibujan como Markdown sin HTML, y sus enlaces solo se abren si son `http(s)`, a través de Rust, como cualquier enlace que abre un servicio. Las herramientas de página solo se ejecutan en el servicio al que pertenece el chat, y Rust comprueba el acceso de ese servicio en cada llamada: un servicio *sin acceso* no recibe herramientas, uno de *solo lectura* recibe solo las de leer, y cualquier otra se rechaza aunque el modelo la pida. Con *preguntar*, cada acción se muestra al usuario en el propio panel de Portelo, fuera de la página, antes de ejecutarse, nombrando el control tal como está en la página en ese momento; después la acción aprobada solo se ejecuta sobre ese mismo control y si conserva esa etiqueta, así que una página que cambie entretanto no puede desviarla a otro, aunque se llame igual. La aprobación muestra todo lo que usa la acción: el texto entero que se va a escribir, si reemplaza lo que hay en el campo y las teclas modificadoras. Con Portelo bloqueado no se hace nada.
- **Agentes externos:** el servidor MCP está apagado hasta que se activa, escucha solo en `127.0.0.1` y exige en cada petición un token aleatorio de 256 bits (comparado en tiempo constante). Las peticiones con cabecera `Origin` (páginas web) o para un host distinto de `127.0.0.1`, `localhost` o `[::1]` en su puerto (DNS rebinding) se rechazan antes de mirar el token. Los agentes solo ven los servicios que marca el usuario, nunca los desactivados ni los que no tienen acceso a la página, y se aplican las mismas comprobaciones de Rust que al asistente; con *preguntar*, la aprobación aparece en la ventana de Portelo, ligada a ese control como en el asistente, y se deniega si nadie responde en dos minutos. Los servicios compartidos no se exportan, y un servicio duplicado empieza sin compartir.
- **Descargas:** solo se aceptan como archivos normales directamente dentro de la carpeta de descargas. La interfaz se refiere a ellas por un identificador, nunca por su ruta, y *Abrir* solo acepta una lista cerrada de tipos de archivo inofensivos (`src-tauri/src/downloads.rs`).
- **Certificados:** solo se confía en un certificado para el servicio, el servidor y la huella SHA-256 que el usuario aceptó en la tarjeta de error de Portelo, fuera de la página; un certificado revocado nunca se acepta. La confianza se aplica al contexto web del perfil de ese servicio, así que no afecta a ningún otro. No se admiten credenciales en el proxy, porque se guardarían en texto plano.
- **Permisos web:** las notificaciones se conceden (WebKitGTK las muestra como notificaciones de escritorio), salvo que el servicio esté silenciado o esté activo *No molestar*. El micrófono y la cámara siguen la respuesta guardada del servicio, que solo vale para el origen (esquema, dominio y puerto) en que se dio, de modo que otra web abierta dentro del servicio vuelve a preguntar; si no la hay, se preguntan en la propia interfaz de Portelo, fuera de la página, para que una web no pueda imitar ni ocultar la pregunta; las peticiones aún pendientes se deniegan al descargar el servicio. Los nombres de los dispositivos solo se muestran a los servicios con permiso. La ubicación, compartir pantalla y cualquier otra petición se deniegan, que es lo que hace WebKitGTK por defecto.

### Detección de fallos de carga

En Linux se conectan las señales `load-failed` y `load-failed-with-tls-errors` de WebKitGTK (se ignoran las cancelaciones), y Portelo sustituye la página de error de WebKit por la suya, con el detalle técnico, *Reintentar* y *Abrir en el navegador*. Para no perder fallos instantáneos (como una conexión rechazada en `localhost`), cada webview se crea en `about:blank`, se conectan las señales y solo entonces navega a la URL del servicio. Los certificados no válidos o autofirmados se tratan como error, salvo que el usuario haya confiado en ese certificado para el servicio: entonces se acepta para su servidor en el contexto web del servicio y la página se vuelve a cargar.

## Paquetes y versiones

Al subir una etiqueta como `v0.2.0` se ejecuta `.github/workflows/release.yml`, que compila un `.deb` y una AppImage, luego un Flatpak (`flatpak/`) y un Snap (`snap/`) a partir de ese `.deb`, además del instalador de Windows y el `.dmg` de macOS (ver [Plataformas](#plataformas)), y los adjunta todos a un **borrador** de versión para esa etiqueta. Revísalo y publícalo a mano: solo una versión publicada es la última, que es a la que se actualizan las AppImage instaladas y las versiones de Windows y macOS.

Antes de etiquetar, pon la misma versión en `package.json`, `src-tauri/tauri.conf.json` y `src-tauri/Cargo.toml`, y añade un `<release>` para ella en `flatpak/app.portelo.Portelo.metainfo.xml`; el flujo se detiene si alguno no coincide con la etiqueta. El Snap toma la versión de la etiqueta.

Las actualizaciones automáticas necesitan una clave de firma, que se crea una vez:

```bash
npm run tauri signer generate -- -w ~/.tauri/portelo.key
```

Guarda bien la clave privada y su contraseña: sin ellas no se puede publicar ninguna actualización para las AppImage ya instaladas. En el repositorio de GitHub, crea un entorno `release` (*Settings* → *Environments*; si exiges ahí un revisor, cada versión espera su aprobación antes de firmarse), añádele la clave privada (el contenido del fichero) y su contraseña como los secretos `TAURI_SIGNING_PRIVATE_KEY` y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, y la clave pública (`~/.tauri/portelo.key.pub`) como la variable `UPDATER_PUBKEY`. Sin esa variable, las versiones se compilan sin actualizador. Con ella, el flujo añade la dirección de actualización (el `latest.json` de la última versión) y firma la AppImage, el instalador de Windows y la aplicación de macOS; las compilaciones locales nunca incluyen el actualizador.

El Flatpak y el Snap también se pueden compilar en local a partir de un `.deb`:

```bash
# Flatpak (necesita flatpak-builder y el runtime y el SDK de GNOME 49)
cp src-tauri/target/release/bundle/deb/*.deb flatpak/portelo.deb
git clone --depth 1 https://github.com/flathub/shared-modules flatpak/shared-modules
flatpak-builder --user --install --force-clean build-dir flatpak/app.portelo.Portelo.yml

# Snap
cp src-tauri/target/release/bundle/deb/*.deb snap/local/portelo.deb
snapcraft
```

Con el secreto `SNAPCRAFT_STORE_CREDENTIALS` en ese mismo entorno, el flujo también sube el snap al canal edge de la Snap Store. Publicar en Flathub requiere un envío aparte, cuyo manifiesto descargue el `.deb` de la versión en lugar de usar un fichero local.

## Plataformas

Linux es la plataforma principal. El instalador de Windows 10/11 (WebView2) de la v0.1.0 se ha probado en una máquina real; macOS 14 o posterior (WKWebView) aún no se ha ejecutado en ninguna. Los dos compilan y pasan sus tests de Rust en la CI y el flujo de versiones los empaqueta; las funciones de abajo que Linux ya tenía se les añadieron después de la v0.1.0 y de momento solo se han compilado de forma cruzada desde Linux (ver [docs/manual-testing.md](docs/manual-testing.md), sección 19). Todas las funciones van en las tres plataformas salvo donde la tabla dice otra cosa; lo que cambia respecto a Linux:

| Tema | Windows (WebView2) | macOS (WKWebView) |
| --- | --- | --- |
| Aislamiento de perfiles | `data_directory` crea un entorno WebView2 por perfil (un proceso de navegador por perfil, más memoria). | Un almacén de datos persistente con el UUID del servicio (`data_store_identifier`), que **requiere macOS 14**; la aplicación no se abre en versiones anteriores. |
| Borrado del perfil | La carpeta se borra cuando su entorno se ha cerrado; si no, se reintenta en el siguiente arranque. | El almacén de datos se borra con el servicio. |
| Fallos de carga | Se detectan (`NavigationCompleted`): aparece la tarjeta de error, con *Reintentar*. | Los detecta un delegado de navegación puesto delante del de wry, con la misma tarjeta. |
| Certificados | Los errores se detectan (`ServerCertificateErrorDetected`) y la tarjeta de error ofrece confiar en ese certificado para el servicio, como en Linux. | Igual que en Windows: el delegado responde él mismo a la comprobación del servidor, y el sistema sigue rechazando un certificado revocado aunque el usuario confiara en él. |
| Micrófono y cámara | Se aplica la respuesta recordada para el sitio; si no hay, WebView2 pregunta con su propio aviso, que nombra el sitio. | Igual que en Windows, con el aviso del sistema; la aplicación declara para qué usa la cámara y el micrófono (`Info.plist`, *entitlements*). |
| Notificaciones | Las muestra WebView2; silenciar un servicio o *No molestar* las descarta. Al pulsar una, Portelo no pasa al frente; tampoco al pulsar el aviso de un recordatorio, que sí se ve en la barra de recordatorios. | WKWebView no tiene: un script en cada marco convierte `new Notification()` en una notificación del sistema (pidiendo permiso la primera vez). Al pulsar una se abre su servicio y se avisa a la página. Necesitan la aplicación instalada: una versión de desarrollo (`npm run tauri dev`) no tiene *bundle* y no muestra ninguna, tampoco las de los recordatorios y el pomodoro. |
| Estado de atrás/adelante | Se actualiza en cada navegación (`HistoryChanged`). | Se lee tras cada carga y cambio de título. |
| Atajos dentro de un servicio | Se capturan antes que la página (`AcceleratorKeyPressed`), como en Linux. | Un menú *Ir* en la barra de menús los lleva (⌘[ y ⌘] para atrás y adelante, ⌘1–9 para los espacios…), así que funcionan tenga el foco quien lo tenga. |
| Silenciar el sonido de un servicio | Nativo (`IsMuted`). | WKWebView no tiene API pública para ello: el script de la página silencia los elementos `<audio>` y `<video>` y Web Audio en todos los marcos. Se escapa el sonido de un *plugin* o de medios que la página no reproduce por esas vías. |
| Buscar en la página | Nativo (`ICoreWebView2_28::Find`), con el número de coincidencias. | `findString`; el número lo cuenta un script, porque WKWebView no lo da, y solo mira la página principal: lo que solo está dentro de marcos o de *shadow DOM* se encuentra, pero cuenta como una coincidencia. |
| Uso de memoria | La memoria privada de Portelo y de todos sus procesos hijos, incluidos los de WebView2. | No se muestra: los procesos de WKWebView no pertenecen a Portelo y solo una API privada los encuentra. |
| Guardar el favicon que carga la página | Lo da WebView2 (`FaviconChanged`). | Se descarga desde dentro de la página al terminar de cargar, solo de su mismo origen. |
| CSS y JavaScript propios | Se añaden con `AddScriptToExecuteOnDocumentCreated`, que no se puede quitar: un cambio reinicia la vista. | Scripts de usuario en el marco principal, sustituidos en la vista cargada, que se recarga. |
| Borrar los datos de un servicio | `ClearBrowsingDataAll` sobre el perfil del servicio. | `removeDataOfTypes` sobre el almacén de datos del servicio. |
| Proxy y user agent | Un cambio reinicia la vista: WebView2 fija el proxy al arrancar su proceso de navegador. | Se aplican a la vista cargada (`proxyConfigurations`, `customUserAgent`) y la página se recarga. SOCKS4 no está disponible: un servicio configurado con uno no carga. |
| Abrir al iniciar sesión | Un valor `Run` del registro del usuario, que el desinstalador borra. | Un LaunchAgent en `~/Library/LaunchAgents`. |
| Scripts de Tauri en las páginas de los servicios | Se quedan: WebView2 no permite quitarlos, así que las webs saben que van dentro de una aplicación Tauri (Telegram Web A, la versión que usaba antes el catálogo, deja entonces de usar su *service worker*; Portelo solo le devuelve el cursor). | Se quitan antes de cargar el servicio, como en Linux. |
| Colocación de vistas, arrastrar para reordenar | `set_bounds` nativo; la webview principal desactiva el manejador de arrastre de Tauri para que funcione el arrastre HTML5. | `set_bounds` nativo. |

Windows recibe un instalador NSIS para el usuario actual (sin permisos de administrador; en inglés y español) y macOS un `.dmg` universal (Apple silicon e Intel). Los dos se actualizan solos, como el AppImage. La versión de macOS solo se firma y se notariza si el entorno `release` tiene los secretos de Apple (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`); sin ellos, macOS pide permitirla en *Ajustes del Sistema* → *Privacidad y seguridad* la primera vez. El instalador de Windows no va firmado, así que SmartScreen avisa antes de ejecutarlo.

## Contribuir

Las incidencias y los pull requests son bienvenidos, en español o en inglés. [CONTRIBUTING.md](CONTRIBUTING.md) explica cómo preparar el entorno, probar y escribir un cambio (código y commits en inglés; textos de la interfaz en español dentro de `t("…")`, con su traducción al inglés). Los problemas de seguridad se comunican en privado, como indica [SECURITY.md](SECURITY.md), nunca en una incidencia pública.

## Licencia

Portelo se publica con la [licencia MIT](LICENSE).

Los logotipos de servicios proceden de [Simple Icons](https://simpleicons.org) (CC0). Todas las marcas y logotipos pertenecen a sus respectivos dueños; su uso no implica respaldo. Las fuentes incluidas, Inter y Manrope, tienen licencia SIL Open Font License 1.1.
