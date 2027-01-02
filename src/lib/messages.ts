import { isCommandError } from "./api";
import { N_, t } from "./i18n";
import type { CertificateProblem } from "./types";

/** User-facing text for the error codes returned by Rust, translated where shown. */
const ERROR_MESSAGES: Record<string, string> = {
  url_empty: N_("Escribe la dirección del servicio."),
  url_too_long: N_("La dirección es demasiado larga (máximo 2048 caracteres)."),
  url_invalid: N_("La dirección no es válida. Revisa que no tenga espacios ni caracteres extraños."),
  url_scheme: N_("Solo se admiten direcciones que empiecen por http:// o https://."),
  url_no_host: N_("Falta el dominio o la IP del servicio."),
  url_credentials: N_("No incluyas usuario ni contraseña en la dirección: inicia sesión dentro del servicio."),
  url_blocked_port: N_("Ese puerto está bloqueado por seguridad en los navegadores (por ejemplo 21, 22 o 25). Usa el puerto web del servicio."),
  name_empty: N_("Ponle un nombre."),
  name_too_long: N_("El nombre es demasiado largo (máximo 60 caracteres)."),
  workspace_not_found: N_("Ese espacio de trabajo ya no existe."),
  last_workspace: N_("Debe quedar al menos un espacio de trabajo."),
  service_not_found: N_("Ese servicio ya no existe."),
  invalid_order: N_("No se pudo guardar el nuevo orden."),
  forbidden_caller: N_("Operación no permitida."),
  webview_error: N_("No se pudo mostrar el servicio."),
  open_external_failed: N_("No se pudo abrir el navegador del sistema."),
  logo_too_large: N_("La imagen es demasiado grande (máximo 512 KB)."),
  logo_unsupported: N_("El logo debe ser una imagen PNG, JPEG, GIF, WebP, SVG o ICO."),
  logo_encoding: N_("No se pudo leer la imagen."),
  download_not_found: N_("Esa descarga ya no está en la lista."),
  download_missing: N_("El archivo descargado ya no está en la carpeta de descargas."),
  download_unsafe: N_("Portelo solo abre directamente documentos, imágenes, audio, vídeo y archivos comprimidos. Abre este desde su carpeta si confías en él."),
  service_disabled: N_("Ese servicio está desactivado. Actívalo para abrirlo."),
  invalid_idle_time: N_("Elige entre 5 minutos y 24 horas."),
  permission_request_not_found: N_("Esa petición de permiso ya no está pendiente."),
  proxy_invalid: N_("El proxy debe ser una dirección como http://proxy.lan:3128 o socks5://127.0.0.1:1080, sin usuario ni contraseña."),
  user_agent_invalid: N_("El user agent solo puede tener caracteres ASCII imprimibles, hasta 512."),
  certificate_not_pending: N_("Ese certificado ya no es el que rechazó el servicio. Vuelve a intentarlo."),
  autostart_failed: N_("No se pudo cambiar el arranque al iniciar sesión."),
  updates_unsupported: N_("Esta copia de Portelo se actualiza con su gestor de paquetes."),
  update_failed: N_("No se pudo actualizar Portelo. Inténtalo más tarde."),
  import_invalid: N_("El fichero no es una exportación de Portelo válida."),
  import_newer: N_("El fichero viene de una versión más reciente de Portelo: actualízalo antes de importarlo."),
  invalid_hours: N_("El horario necesita al menos un día y horas válidas."),
  invalid_focus_time: N_("La concentración debe durar entre 5 y 180 minutos."),
  invalid_break_time: N_("El descanso debe durar entre 1 y 60 minutos."),
  reminder_not_found: N_("Ese recordatorio ya no existe."),
  reminder_text_empty: N_("Escribe qué tienes que hacer."),
  reminder_text_too_long: N_("El recordatorio es demasiado largo (máximo 200 caracteres)."),
  reminder_repeat_without_date: N_("Para repetir un recordatorio, elige cuándo."),
  invalid_snooze: N_("Un recordatorio se puede posponer hasta una semana."),
  storage_error: N_("No se pudo guardar la configuración en disco."),
  service_not_loaded: N_("Abre el servicio antes de borrar sus datos."),
  custom_code_too_long: N_("El CSS y el JavaScript propios pueden ocupar hasta 64 KB cada uno."),
  ai_provider_not_found: N_("Ese proveedor de IA ya no existe."),
  ai_no_provider: N_("Añade un proveedor de IA para usar el asistente."),
  ai_provider_invalid: N_("Revisa el nombre, la dirección (http:// o https://), el modelo y la clave del proveedor."),
  ai_connection: N_("No se pudo conectar con el proveedor de IA. Revisa la dirección y que el servidor esté en marcha."),
  ai_provider_error: N_("El proveedor de IA devolvió un error."),
  ai_cancelled: N_("Respuesta detenida."),
  ai_access_denied: N_("El asistente no tiene permiso para eso en este servicio."),
  ai_instructions_too_long: N_("Las instrucciones pueden tener hasta 4000 caracteres."),
  ai_page_error: N_("El asistente no pudo usar la página."),
  mcp_port_invalid: N_("El puerto tiene que estar entre 1024 y 65535."),
  mcp_start_failed: N_("No se ha podido arrancar el servidor para agentes externos. Prueba con otro puerto."),
  mcp_approval_not_found: N_("Esa acción ya no está esperando."),
  lock_password_length: N_("La contraseña debe tener entre 4 y 128 caracteres."),
  lock_wrong_password: N_("La contraseña no es correcta."),
  lock_not_set: N_("Primero pon una contraseña en Ajustes."),
  locked: N_("Portelo está bloqueado."),
};

export function errorMessage(error: unknown): string {
  if (isCommandError(error)) {
    const message = ERROR_MESSAGES[error.code];
    return message ? t(message) : t("Error inesperado: {detail}", { detail: error.message });
  }
  return t("Error inesperado: {detail}", { detail: String(error) });
}

export function loadFailureTitle(code: string): string {
  if (code === "crashed") {
    return t("El servicio se ha cerrado inesperadamente");
  }
  return code === "tls_error"
    ? t("El certificado del servidor no es de confianza")
    : t("No se pudo cargar el servicio");
}

/** Why a certificate was rejected, in the user's words. */
export const CERTIFICATE_PROBLEMS: Record<CertificateProblem, string> = {
  unknownAuthority: N_("No lo firma una autoridad conocida (autofirmado o de una autoridad privada)."),
  otherName: N_("Está emitido para otro nombre."),
  notYetValid: N_("Todavía no es válido."),
  expired: N_("Ha caducado."),
  revoked: N_("Ha sido revocado: no se puede aceptar."),
  insecure: N_("Usa un algoritmo o una clave inseguros."),
  other: N_("Tiene otro problema."),
};

export function loadFailureHint(code: string, certificateShown = false): string {
  if (code === "tls_error" && certificateShown) {
    return t("Si conoces el servidor (un panel de tu red, por ejemplo), compara esta huella con la de su certificado. Si coinciden, puedes confiar en él solo para este servicio.");
  }
  if (code === "crashed") {
    return t("Se ha cerrado otra vez justo después de volver a cargarlo. Pulsa Reintentar para abrirlo de nuevo.");
  }
  return code === "tls_error"
    ? t("Portelo no acepta certificados caducados, autofirmados o de otro dominio. Si es un panel interno, ábrelo en el navegador o instala un certificado válido.")
    : t("Comprueba la conexión y que la dirección sea correcta. Si el servicio está en tu red interna, revisa que el servidor esté encendido.");
}

export function configWarningMessage(warning: string): string {
  const [reason, backup] = warning.split("|");
  if (reason === "newer_version") {
    return t("La configuración guardada es de una versión más reciente de Portelo. Se ha apartado en {backup} y se ha empezado con una configuración vacía.", { backup: backup ?? "" });
  }
  return t("El archivo de configuración estaba dañado. Se ha guardado una copia en {backup} y se ha empezado con una configuración vacía.", { backup: backup ?? "" });
}
