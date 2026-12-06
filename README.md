# Portelo · Tus servicios, en una sola ventana

Portelo reúne servicios web —Slack, Telegram, Grafana, paneles internos…— en una sola ventana de escritorio, organizados por espacios de trabajo y con varias cuentas del mismo servicio a la vez. Toma [Ferdium](https://ferdium.org) como referencia funcional, con una interfaz propia.

Está hecho con **Rust + Tauri 2** (ventana y webviews) y **Vue 3 + TypeScript + Vite + Tailwind CSS** (interfaz). La primera plataforma es Ubuntu.

## Qué incluye el MVP

- **Espacios de trabajo**: crear, seleccionar, editar y eliminar. Para editar o eliminar, haz clic derecho sobre el espacio en la barra izquierda (o clic en su nombre). Si el espacio tiene servicios, al eliminarlo puedes moverlos a otro espacio (conservan la sesión) o eliminarlos también (se borran sus perfiles). Siempre queda al menos un espacio. Cada espacio puede llevar un **logo** propio (PNG, SVG, JPEG, WebP, GIF o ICO de hasta 512 KB), que se elige o se arrastra en el diálogo del espacio y sustituye a las iniciales en la barra. Rust comprueba el formato por el contenido del fichero, no por su extensión.
- **Catálogo de servicios**: al añadir un servicio se elige de una lista con buscador (Telegram, WhatsApp, Slack, Teams, Gmail, Notion, GitHub, ChatGPT…), sin escribir la URL. Jira y Confluence solo piden el nombre del sitio de Atlassian, y los autoalojados (Grafana, Dokploy, Portainer, Nextcloud…) piden la dirección de tu instalación. Lo que no está en la lista se añade con *Otro servicio* y su URL. El catálogo es una lista local (`src/lib/catalog.ts`); no se descarga nada. Si el espacio ya tiene un «Slack», el nombre sugerido es «Slack 2», para la segunda cuenta.
- **Iconos reales**: los servicios del catálogo muestran su logotipo, incluido con la app (de [Simple Icons](https://simpleicons.org), licencia CC0; las marcas pertenecen a sus dueños). Slack, Teams, Outlook, ChatGPT, LinkedIn y Dokploy, que no están en Simple Icons, y los servicios añadidos con su URL usan el icono que declara su propia web. Rust lo descarga al añadir el servicio (`apple-touch-icon`, `<link rel=icon>` o `/favicon.ico`; como máximo 512 KB, con el formato comprobado por contenido) y lo guarda en `icons/`. En Linux, si la web no deja descargarlo, se captura el favicon que carga WebKit al abrir el servicio. Sin icono se muestran las iniciales. La interfaz recibe los iconos como `data:` URL y nunca carga recursos remotos. Si el servicio es público, ninguna petición de iconos puede ir a direcciones de tu red (loopback, privadas, de enlace local, CGNAT, multicast, formas IPv6 que contienen una IPv4 interna como NAT64 o 6to4, nombres `.local`/`.lan`…):
  - Las IP se filtran al resolver el DNS, lo que cubre redirecciones y *DNS rebinding*.
  - Las IP literales se comprueban en cada salto.
  - No se usa el proxy del sistema, que resolvería los nombres por su cuenta.

  Así, una web externa no puede hacer que Portelo sondee tu red. Un servicio cuenta como interno solo si su nombre es local o si **todas** sus IP son internas, y además el servidor que entregó la página (tras las redirecciones) tenía una dirección interna. Esa dirección es la de la conexión real, no la de otra consulta DNS, así que un dominio con *DNS rebinding* no puede cambiar la respuesta entre la comprobación y la descarga. Solo entonces sus iconos pueden venir de hosts internos.
- **Servicios** (`http://` y `https://`): editar, mover de espacio, reordenar (arrastrando o con *Subir/Bajar*) y eliminar con confirmación.
- **Varias cuentas**: cada servicio tiene un identificador estable (UUID) y su propio perfil persistente de navegación (cookies, localStorage, IndexedDB, caché). La misma URL puede añadirse varias veces. Renombrar, mover o reiniciar no cambian el perfil.
- **Carga bajo demanda**: al arrancar solo se crea la vista del servicio seleccionado. Las demás se crean la primera vez que se abren y se conservan ocultas al cambiar de servicio. *Descargar vista* destruye la webview para liberar memoria y conserva la sesión en disco.
- **Barra de herramientas**: recargar, abrir en el navegador y descargar vista. Si la carga falla, se muestra un aviso con *Reintentar* y *Abrir en el navegador*.
- **Columna de servicios plegable** (botón `«`/`»` junto al nombre del espacio): plegada, solo muestra los avatares con su estado y los no leídos, y las opciones se abren con clic derecho. La preferencia se recuerda entre sesiones.
- **Contador de no leídos** cuando el título de la página empieza por `(n)` (Slack, Telegram y otros lo hacen).

Queda fuera de esta versión: sincronización, catálogo público de integraciones y notificaciones unificadas.

## Requisitos en Ubuntu

Probado en Ubuntu 26.04. En 22.04 o posterior debería funcionar igual.

```bash
# Dependencias del sistema para Tauri 2 (WebKitGTK 4.1)
sudo apt update
sudo apt install -y build-essential curl wget file pkg-config \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev \
  libssl-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev

# Rust (mínimo 1.88) con rustup
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup update stable

# Node.js 20 o posterior (por ejemplo, con nvm)
nvm install 22
```

## Desarrollo y compilación

```bash
npm install

# Arranca Vite y la aplicación con recarga en caliente
npm run tauri dev

# Paquetes .deb y AppImage en src-tauri/target/release/bundle/
npm run tauri build

# Solo el binario (sin empaquetar), útil para probar
npm run tauri build -- --debug --no-bundle
```

Comprobaciones:

```bash
npm run typecheck                                 # vue-tsc
npm run build                                     # vue-tsc + vite build
cd src-tauri && cargo test                        # validación de URLs, config, políticas de navegación
cd src-tauri && cargo clippy --all-targets        # sin avisos
```

## Dónde guarda los datos

| Ruta (Linux) | Contenido |
| --- | --- |
| `~/.local/share/app.portelo.desktop/config.json` | Configuración versionada (`"version": 1`): espacios, servicios, orden y selección |
| `~/.local/share/app.portelo.desktop/profiles/<id>/` | Perfil de navegación de cada servicio |
| `~/.local/share/app.portelo.desktop/icons/` | Iconos descargados de los servicios sin logotipo incluido |
| `~/.local/share/app.portelo.desktop/workspace-logos/` | Logos elegidos para los espacios de trabajo |
| `~/.local/share/app.portelo.desktop/ui/` | Almacenamiento web de la propia interfaz |
| `~/.local/share/app.portelo.desktop/logs/` | Registro de la aplicación |

- La configuración se escribe de forma atómica (fichero temporal + `rename`).
- Si `config.json` está dañado o es de una versión más reciente, se aparta como `config.json.backup-<timestamp>`, se arranca con una configuración vacía y la interfaz lo avisa.
- Al eliminar un servicio se borra su carpeta de perfil. Si no se puede borrar (ficheros en uso), se reintenta en el siguiente arranque (`pendingProfileDeletions`).
- La variable `PORTELO_DATA_DIR=/otra/ruta` cambia el directorio de configuración, perfiles y `ui/`. Sirve para probar sin tocar tus sesiones reales.

## Arquitectura

```
src/                     Interfaz Vue (barra de espacios, lista de servicios, barra de herramientas, diálogos)
  lib/api.ts             Llamadas tipadas a los comandos de Rust y eventos
  lib/store.ts           Estado reactivo y acciones
  lib/messages.ts        Textos de error en español a partir de códigos estables
  lib/catalog.ts         Catálogo local de servicios conocidos
src-tauri/src/
  lib.rs                 Ventana principal multiwebview y registro de comandos
  commands.rs            Comandos invocables desde la interfaz
  config.rs              Configuración JSON versionada, migración, perfiles
  validation.rs          Normalización y validación de URLs y nombres
  views.rs               Ciclo de vida de las webviews de servicio
  navigation.rs          Políticas de navegación y de ventanas nuevas
  icons.rs               Descubrimiento, validación y caché de iconos
  linux_layout.rs        Colocación de las webviews en GTK (ver más abajo)
src-tauri/capabilities/  Permisos de Tauri (solo la interfaz local)
tests/manual/            Página y servidor para la prueba de aislamiento
```

### Webviews hijas y perfiles

La ventana principal se crea con `WindowBuilder` y aloja varias webviews (`Window::add_child`, feature `unstable` de Tauri 2):

- `main`: la interfaz local de Portelo, ocupa toda la ventana.
- `service-<uuid>`: una por servicio cargado, colocada sobre el área de contenido que mide la interfaz (`ResizeObserver` → comando `set_content_bounds`).

Cada servicio usa `WebviewBuilder::data_directory(profiles/<uuid>)`. En Linux, wry crea un `WebContext` (un `WebsiteDataManager` de WebKitGTK) por directorio, con las cookies persistidas en `profiles/<uuid>/cookies`. Como la ruta depende del UUID y no del nombre, el espacio o el orden, la sesión sobrevive a renombrar, mover y reiniciar.

**Limitación de Tauri en Linux que resuelve `linux_layout.rs`.** Tauri 2.12 añade todas las webviews hijas al `GtkBox` vertical de la ventana, donde `Webview::set_bounds` no hace nada: en la primera prueba la vista del servicio aparecía apilada debajo de la interfaz. Portelo envuelve la webview principal en un `GtkOverlay` y pasa cada webview de servicio a ese overlay. Su rectángulo lo fija la señal `get-child-position` con los límites del área de contenido. En Windows y macOS se usa `set_bounds` directamente.

**Diálogos por encima de las vistas.** Las webviews de servicio son vistas nativas y se dibujan siempre por encima del HTML de la interfaz. Por eso, al abrir un diálogo, la interfaz llama a `set_overlay_open(true)` y Rust oculta la vista activa hasta que se cierra. Los menús contextuales se quedan dentro de la barra lateral.

### Permisos y seguridad

- `build.rs` declara los comandos en el `AppManifest`, así que quedan sujetos a la ACL. La única capability (`capabilities/main.json`) se aplica solo a la webview `main` y no tiene `remote`: las páginas remotas no casan con ninguna capability y no pueden invocar comandos. Verificado: una página de servicio que llama a `__TAURI_INTERNALS__.invoke("get_state")` recibe `get_state not allowed on window "main", webview "service-…"`.
- Además, cada comando comprueba que la llamada viene de la webview `main` (segunda barrera por si alguien amplía la capability por error).
- Rust valida todas las URLs que recibe de la interfaz: solo `http`/`https`, con host y sin credenciales embebidas, de 2048 caracteres como máximo y fuera de los puertos que bloquean los navegadores (WebKitGTK los bloquea sin emitir ningún error). Si falta el esquema, se añade `https://` (`http://` para `localhost` y `127.x`).
- *Abrir en el navegador* abre la URL guardada en la configuración, nunca una que llegue desde la interfaz. El plugin `opener` se usa solo desde Rust: la interfaz no tiene permisos sobre él.
- La interfaz usa una CSP estricta: sin recursos remotos. Las fuentes (Inter y Manrope, licencia SIL OFL) van incluidas en la app y los iconos de servicio llegan como `data:` URL.
- **Navegación dentro de un servicio**: se permiten `http`, `https`, `about` y `blob`. Se bloquea `data:` en la navegación principal, porque permite pintar un formulario falso sin ningún origen que mostrar. `mailto:` y `tel:` se abren con la aplicación del sistema. El resto (`file:`, `slack://`, `tg://`…) se bloquea.
- **Ventanas nuevas** (`target=_blank`, `window.open`):
  - Los popups de inicio de sesión (`about:blank`, que suele usarse para OAuth, y proveedores de identidad conocidos como `accounts.google.com`, `login.microsoftonline.com`, `appleid.apple.com` o `github.com`) se abren en una ventana de Portelo relacionada con la que los abre. Comparten perfil y conservan `window.opener`. Esas ventanas no tienen acceso IPC y se cierran al descargar o eliminar el servicio. Dentro del popup solo se navega a `http(s)` (ni `data:` ni `blob:`), y el título de la ventana muestra siempre el dominio actual («dominio — título», con «(no seguro)» si es `http`), para que una página no pueda hacerse pasar por un diálogo de Portelo o del proveedor. Mientras el popup está en `about:blank`, la página que lo abre podría escribir su contenido y su título, así que se ignora el título de la página y se muestra «Ventana emergente de <dominio del servicio>». No se restringe el popup a una lista fija de dominios porque los SSO corporativos (Okta, Keycloak, ADFS…) usan dominios propios y redirecciones encadenadas. Si en el futuro hace falta endurecerlo, la opción es una lista configurable por servicio.
  - Cualquier otro enlace `http(s)` se abre en el navegador del sistema.
  - Los demás esquemas se deniegan.
- **Permisos web**: las notificaciones del propio servicio se conceden (WebKitGTK las muestra como notificaciones de escritorio). Cámara, micrófono, ubicación y compartir pantalla se deniegan, que es el comportamiento por defecto de WebKitGTK.

### Detección de fallos de carga

En Linux se conectan las señales `load-failed` y `load-failed-with-tls-errors` de WebKitGTK. Se ignoran las cancelaciones, como una navegación nueva o una descarga. Portelo sustituye la página de error de WebKit por la suya, con el detalle técnico, *Reintentar* y *Abrir en el navegador*. Para no perder fallos instantáneos (por ejemplo, conexión rechazada en `localhost`), la webview se crea en `about:blank`, se conectan las señales y después se navega a la URL del servicio.

Los certificados no válidos o autofirmados se tratan como error. Para un panel interno con certificado propio, ábrelo en el navegador o instala un certificado de confianza.

## Comprobaciones pendientes en Windows y macOS

| Tema | Windows (WebView2) | macOS (WKWebView) |
| --- | --- | --- |
| Aislamiento de perfiles | `data_directory` crea un entorno WebView2 por perfil (un proceso de navegador por perfil, más memoria). Hay que comprobar que varias webviews de una misma ventana pueden usar directorios distintos sin conflicto de entorno. | `data_directory` no existe: se usa `data_store_identifier(uuid)`, que **requiere macOS 14 o posterior**. En versiones anteriores todas las vistas compartirían almacén, así que habría que bloquear las cuentas múltiples o avisar. |
| Borrado del perfil | Borrar la carpeta funciona cuando el entorno se ha cerrado. Si no, queda pendiente para el siguiente arranque. | Hay que llamar a `WKWebsiteDataStore.remove(forIdentifier:)`. Ahora no se borra el almacén. |
| Colocación de vistas | `set_bounds` nativo, sin `linux_layout`. | `set_bounds` nativo. |
| Fallos de carga | No detectados todavía. Falta conectar `NavigationCompleted` (`IsSuccess == false`). | No detectados todavía. Falta conectar `didFailProvisionalNavigation`. |
| Popups de login | `window_features` debe compartir el mismo entorno WebView2 que la vista que abre el popup. | Debe compartir la misma `WKWebViewConfiguration`. |
| Arrastrar para reordenar | La webview principal desactiva el manejador de arrastre de Tauri (`disable_drag_drop_handler`) para que funcione el arrastre HTML5. | Sin cambios. |

## Verificación manual

### 1. Aislamiento de perfiles (página de prueba local)

```bash
python3 tests/manual/serve.py 8765        # en otra terminal
PORTELO_DATA_DIR=/tmp/portelo-prueba npm run tauri dev
```

1. Añade «Cuenta A» con `http://127.0.0.1:8765/isolation.html?instance=A` y «Cuenta B» con `http://127.0.0.1:8765/isolation.html?instance=B`. Tienen el mismo origen.
2. Cada página guarda un valor aleatorio en `localStorage` y en una cookie, y el servidor imprime `REPORT instance=… ls=… cookie=…`. Los valores de A y B deben ser distintos.
3. Cambia entre A y B: la página no se recarga (no aparece un `REPORT` nuevo) y cada una sigue mostrando sus valores.
4. Cierra y vuelve a abrir Portelo: solo se carga el servicio seleccionado. Al abrir el otro, ambos muestran los mismos valores que antes.
5. Renombra B y muévelo a otro espacio: sigue mostrando los mismos valores.
6. La línea «Acceso a comandos nativos» debe decir `denegado: … not allowed …`.
7. El botón `window.open` abre un popup que muestra los valores de su servicio (comparte perfil).
8. Redimensiona la ventana: la vista sigue ocupando exactamente el área de contenido. Abre «Añadir servicio»: el diálogo queda por encima.

### 2. Telegram Web

1. Añade `https://web.telegram.org/a/` → aparece el login por QR.
2. Inicia sesión escaneando el QR con el móvil, o por número de teléfono.
3. Reinicia Portelo: la sesión sigue abierta.
4. Añade una segunda instancia con otro nombre: aparece de nuevo el QR (perfil independiente) y puedes entrar con otra cuenta.
5. Activa las notificaciones en los ajustes de Telegram y comprueba que llegan al escritorio con Portelo en segundo plano.
6. Comprueba que el contador `(n)` del título aparece en la barra lateral.

### 3. Slack

1. Añade `https://app.slack.com/client` → aparece «Sign in to your workspace».
2. Inicia sesión con correo y código. Si usas «Sign in with Google», el popup de Google debe abrirse en una ventana de Portelo y volver a Slack al terminar.
3. Si el proveedor bloquea el login dentro de la webview (Google puede rechazar navegadores embebidos con «Este navegador o esta aplicación pueden no ser seguros»), usa el inicio de sesión por correo o enlace mágico de Slack, o *Abrir en el navegador*.
4. Añade dos espacios de Slack de cuentas distintas como dos servicios y comprueba que no se mezclan.
5. Las llamadas (*huddles*) necesitan micrófono, que Portelo deniega en esta versión.

### 4. Panel interno (Grafana o Dokploy)

1. Añade `http://<host>:3000` (Grafana) o `http://<host>:3000` / `https://dokploy.<dominio>` (Dokploy). Se acepta `http://`.
2. Inicia sesión, reinicia Portelo y comprueba que la sesión se conserva.
3. Apaga el servidor y pulsa *Recargar* → aparece «No se pudo cargar el servicio». Vuelve a encenderlo y pulsa *Reintentar*.
4. Con un certificado autofirmado aparece «El certificado del servidor no es de confianza».

### Estado de la verificación de esta versión

Comprobado en Ubuntu 26.04 (WebKitGTK 2.52), con la app ejecutándose en un servidor X virtual (Xvfb) y controlada con `xdotool`:

- Prueba de aislamiento completa (pasos 1–8): valores distintos para A y B, persistencia tras dos reinicios, conservación al cambiar de vista, al renombrar y al mover de espacio, IPC denegado a la página remota y popup con perfil compartido.
- El arranque crea solo la vista seleccionada: tras arrancar solo existe la carpeta de perfil de ese servicio.
- Errores: conexión rechazada y DNS inexistente muestran la tarjeta de error. *Reintentar* carga el servicio cuando vuelve a estar disponible. La URL `ftp://…` se rechaza con mensaje en el formulario.
- *Descargar vista* (cierra también el popup y conserva el perfil) y *Eliminar* (borra el perfil), reordenar y crear, renombrar y mover servicios entre espacios.
- Alta desde el catálogo (Slack dos veces → «Slack» y «Slack 2»; Jira con solo el nombre del sitio) y eliminación de un espacio en sus dos variantes: mover sus servicios conservando los perfiles, o borrarlos junto con sus perfiles.
- WhatsApp Web (login por QR), Microsoft Teams (login de Microsoft) y Discord (login) cargan sin aviso de navegador no compatible. No se ha iniciado sesión en ninguno.
- Telegram Web (pantalla de login por QR), Slack («Sign in to your workspace», sin aviso de navegador no compatible) y Grafana Play (`https://play.grafana.org`, dashboards navegables) cargan y se muestran correctamente dentro de Portelo.

Pendiente, porque necesita cuentas reales y el escritorio del usuario:

- Completar el login en Telegram, Slack (incluido el popup de Google) y un Grafana o Dokploy propio.
- Recibir notificaciones de escritorio de esos servicios.
- Comprobar la apertura de enlaces externos y `mailto:` en el navegador del sistema. No se probó para no abrir ventanas en el escritorio real.
- Probar en una sesión Wayland nativa con aceleración (las pruebas usaron X11 por software).
- Todas las comprobaciones de Windows y macOS de la tabla anterior.
