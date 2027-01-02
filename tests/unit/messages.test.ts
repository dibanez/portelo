import { describe, expect, it } from "vitest";
import { configWarningMessage, errorMessage, loadFailureHint, loadFailureTitle } from "../../src/lib/messages";

describe("errorMessage", () => {
  it("translates known backend codes", () => {
    expect(errorMessage({ code: "url_scheme", message: "unsupported URL scheme: ftp" })).toContain("http://");
    expect(errorMessage({ code: "logo_too_large", message: "" })).toContain("512 KB");
  });

  it("falls back to the backend message for unknown codes", () => {
    expect(errorMessage({ code: "brand_new", message: "something broke" })).toBe(
      "Error inesperado: something broke",
    );
  });

  it("handles values that are not command errors", () => {
    expect(errorMessage(new Error("boom"))).toBe("Error inesperado: Error: boom");
    expect(errorMessage("plain")).toBe("Error inesperado: plain");
    expect(errorMessage(null)).toBe("Error inesperado: null");
  });
});

describe("load failures", () => {
  it("explains TLS errors separately", () => {
    expect(loadFailureTitle("tls_error")).toMatch(/certificado/);
    expect(loadFailureHint("tls_error")).toMatch(/certificado/);
  });

  it("explains a service that keeps crashing", () => {
    expect(loadFailureTitle("crashed")).toBe("El servicio se ha cerrado inesperadamente");
    expect(loadFailureHint("crashed")).toMatch(/Reintentar/);
  });

  it("uses a generic text for other failures", () => {
    expect(loadFailureTitle("network")).toBe("No se pudo cargar el servicio");
    expect(loadFailureHint("network")).toMatch(/conexión/);
  });
});

describe("configWarningMessage", () => {
  it("mentions the backup path", () => {
    expect(configWarningMessage("newer_version|/tmp/config.json.backup-1")).toMatch(
      /versión más reciente.*\/tmp\/config\.json\.backup-1/,
    );
    expect(configWarningMessage("corrupt|/tmp/b")).toMatch(/dañado.*\/tmp\/b/);
  });
});
