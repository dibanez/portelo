<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed } from "vue";
import { store } from "../lib/store";
import type { Download } from "../lib/types";
import AppIcon from "./AppIcon.vue";

/** Rows shown at once; older downloads stay in the list until cleared. */
const MAX_ROWS = 3;
const rows = computed(() => store.visibleDownloads.value.slice(0, MAX_ROWS));
const hidden = computed(() => store.visibleDownloads.value.length - rows.value.length);

function serviceName(download: Download) {
  return store.state.config?.services.find((s) => s.id === download.serviceId)?.name ?? t("un servicio eliminado");
}

function stateText(download: Download) {
  switch (download.state) {
    case "inProgress":
      return t("Descargando…");
    case "completed":
      return download.risky ? t("Descargado · ábrelo desde su carpeta") : t("Descargado en Descargas");
    case "failed":
      return t("La descarga ha fallado");
  }
}
</script>

<template>
  <section v-if="rows.length" class="border-b border-mist-200 bg-surface" :aria-label="t('Descargas')">
    <ul>
      <li
        v-for="download in rows"
        :key="download.id"
        class="flex items-center gap-3 px-4 py-1.5 text-sm"
        :data-download="download.id"
      >
        <AppIcon
          :name="download.state === 'failed' ? 'alert' : download.state === 'inProgress' ? 'download' : 'file'"
          :size="16"
          class="shrink-0"
          :class="download.state === 'failed' ? 'text-clay' : download.state === 'completed' ? 'text-sea-deep' : 'text-mist-400'"
        />
        <span class="min-w-0 flex-1 truncate">
          <span class="font-medium text-navy-900">{{ download.fileName }}</span>
          <span class="text-mist-400"> · {{ stateText(download) }} · {{ t("desde {service}", { service: serviceName(download) }) }}</span>
        </span>
        <template v-if="download.state === 'completed'">
          <button
            v-if="!download.risky"
            class="download-btn font-semibold text-sea-deep"
            @click="store.openDownload(download.id)"
          >
            {{ t("Abrir") }}
          </button>
          <button class="download-btn text-navy-700" @click="store.showDownloadInFolder(download.id)">
            <AppIcon name="folder" :size="14" />
            {{ t("Mostrar en la carpeta") }}
          </button>
        </template>
        <button
          v-if="download.state !== 'inProgress'"
          class="rounded-md p-1 text-mist-400 hover:bg-mist-100 hover:text-navy-900"
          :aria-label="t('Quitar {file} de la lista', { file: download.fileName })"
          :title="t('Quitar de la lista')"
          @click="store.dismissDownload(download.id)"
        >
          <AppIcon name="close" :size="14" />
        </button>
      </li>
    </ul>
    <div v-if="hidden > 0" class="flex justify-between px-4 pb-1.5 text-xs text-mist-400">
      <span>{{ t("Y {n} más", { n: hidden }) }}</span>
      <button class="hover:text-navy-900" @click="store.clearDownloads()">{{ t("Limpiar terminadas") }}</button>
    </div>
  </section>
</template>

<style scoped>
@reference "../style.css";

.download-btn {
  @apply flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-xs hover:bg-mist-100;
}
</style>
