import { isCommandError } from "./api";

/** User-facing (Spanish) text for the error codes returned by Rust. */
const ERROR_MESSAGES: Record<string, string> = {
  url_empty: "Escribe la dirección del servicio.",
  url_too_long: "La dirección es demasiado larga (máximo 2048 caracteres).",
  url_invalid: "La dirección no es válida. Revisa que no tenga espacios ni caracteres extraños.",
  url_scheme: "Solo se admiten direcciones que empiecen por http:// o https://.",
  url_no_host: "Falta el dominio o la IP del servicio.",
  url_credentials: "No incluyas usuario ni contraseña en la dirección: inicia sesión dentro del servicio.",
  url_blocked_port: "Ese puerto está bloqueado por seguridad en los navegadores (por ejemplo 21, 22 o 25). Usa el puerto web del servicio.",
  name_empty: "Ponle un nombre.",
  name_too_long: "El nombre es demasiado largo (máximo 60 caracteres).",
  workspace_not_found: "Ese espacio de trabajo ya no existe.",
  last_workspace: "Debe quedar al menos un espacio de trabajo.",
  service_not_found: "Ese servicio ya no existe.",
  invalid_order: "No se pudo guardar el nuevo orden.",
  forbidden_caller: "Operación no permitida.",
  webview_error: "No se pudo mostrar el servicio.",
  open_external_failed: "No se pudo abrir el navegador del sistema.",
  logo_too_large: "La imagen es demasiado grande (máximo 512 KB).",
  logo_unsupported: "El logo debe ser una imagen PNG, JPEG, GIF, WebP, SVG o ICO.",
  logo_encoding: "No se pudo leer la imagen.",
  download_not_found: "Esa descarga ya no está en la lista.",
  download_missing: "El archivo descargado ya no está en la carpeta de descargas.",
  download_unsafe: "Portelo solo abre directamente documentos, imágenes, audio, vídeo y archivos comprimidos. Abre este desde su carpeta si confías en él.",
  service_disabled: "Ese servicio está desactivado. Actívalo para abrirlo.",
  invalid_idle_time: "Elige entre 5 minutos y 24 horas.",
  permission_request_not_found: "Esa petición de permiso ya no está pendiente.",
  unsupported: "Esta función no está disponible en este sistema.",
  storage_error: "No se pudo guardar la configuración en disco.",
};

export function errorMessage(error: unknown): string {
  if (isCommandError(error)) {
    return ERROR_MESSAGES[error.code] ?? `Error inesperado: ${error.message}`;
  }
  return `Error inesperado: ${String(error)}`;
}

export function loadFailureTitle(code: string): string {
  return code === "tls_error"
    ? "El certificado del servidor no es de confianza"
    : "No se pudo cargar el servicio";
}

export function loadFailureHint(code: string): string {
  return code === "tls_error"
    ? "Portelo no acepta certificados caducados, autofirmados o de otro dominio. Si es un panel interno, ábrelo en el navegador o instala un certificado válido."
    : "Comprueba la conexión y que la dirección sea correcta. Si el servicio está en tu red interna, revisa que el servidor esté encendido.";
}

export function configWarningMessage(warning: string): string {
  const [reason, backup] = warning.split("|");
  if (reason === "newer_version") {
    return `La configuración guardada es de una versión más reciente de Portelo. Se ha apartado en ${backup} y se ha empezado con una configuración vacía.`;
  }
  return `El archivo de configuración estaba dañado. Se ha guardado una copia en ${backup} y se ha empezado con una configuración vacía.`;
}
