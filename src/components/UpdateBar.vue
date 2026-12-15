<script setup lang="ts">
import { computed } from "vue";
import { t } from "../lib/i18n";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";

const update = computed(() => {
  const available = store.state.updates.available;
  return available && available.version !== store.state.dismissedUpdate ? available : null;
});

/** Builds a package manager updates only hear about the new version. */
const packaged = computed(() => !store.state.updates.supported && store.state.updates.package);

/** How to get the new version with this build's package manager. */
const howToUpdate = computed(() => {
  switch (packaged.value) {
    case "flatpak":
      return t("Actualízala desde tu tienda de aplicaciones o con «flatpak update».");
    case "snap":
      return t("Snap la instala solo; para tenerla ya, ejecuta «snap refresh portelo».");
    case "system":
      return t("Descarga el paquete nuevo e instálalo.");
    default:
      return "";
  }
});
</script>

<template>
  <section
    v-if="update"
    class="flex items-center gap-3 border-b border-sea/30 bg-sea-foam px-4 py-2 text-sm text-navy-900"
    :aria-label="t('Actualización')"
    data-update-bar
  >
    <AppIcon name="download" :size="16" class="shrink-0 text-sea-deep" />
    <span class="min-w-0 flex-1 truncate" :title="update.notes">
      {{ t("Portelo {version} está disponible.", { version: update.version }) }}
      <span v-if="packaged" class="text-navy-700" data-update-how>{{ howToUpdate }}</span>
    </span>
    <button
      v-if="packaged"
      class="shrink-0 rounded-lg bg-sea-deep px-3 py-1.5 font-semibold text-white hover:bg-sea-deeper"
      @click="store.openReleasePage()"
    >
      {{ packaged === "system" ? t("Descargar") : t("Ver novedades") }}
    </button>
    <button
      v-else
      class="shrink-0 rounded-lg bg-sea-deep px-3 py-1.5 font-semibold text-white hover:bg-sea-deeper disabled:opacity-60"
      :disabled="store.state.installingUpdate"
      @click="store.installUpdate()"
    >
      {{ store.state.installingUpdate ? t("Instalando…") : t("Instalar y reiniciar") }}
    </button>
    <button class="shrink-0 rounded-md p-1 text-navy-700 hover:bg-surface/70" :aria-label="t('Más tarde')" :title="t('Más tarde')" @click="store.dismissUpdate()">
      <AppIcon name="close" :size="14" />
    </button>
  </section>
</template>
