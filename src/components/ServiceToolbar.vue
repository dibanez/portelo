<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed } from "vue";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";
import FindBar from "./FindBar.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const service = store.activeService;
const status = computed(() => (service.value ? (store.state.views[service.value.id] ?? null) : null));
const pageTitle = computed(() => (service.value ? store.state.titles[service.value.id] : undefined));
const navigation = computed(() => (service.value ? store.state.navigation[service.value.id] : undefined));
// Without history information (other platforms), both stay enabled.
const canGoBack = computed(() => !!status.value && (navigation.value?.canGoBack ?? true));
const canGoForward = computed(() => !!status.value && (navigation.value?.canGoForward ?? true));
const zoomPercent = computed(() => Math.round((service.value?.zoom ?? 1) * 100));
</script>

<template>
  <header class="flex h-14 shrink-0 items-center gap-3 border-b border-mist-200 bg-surface px-4">
    <template v-if="service">
      <div class="-ml-1 flex items-center">
        <button class="toolbar-btn" :disabled="!canGoBack" :title="t('Atrás (Alt+←)')" :aria-label="t('Atrás')" @click="store.goBack(service.id)">
          <AppIcon name="back" />
        </button>
        <button
          class="toolbar-btn"
          :disabled="!canGoForward"
          :title="t('Adelante (Alt+→)')"
          :aria-label="t('Adelante')"
          @click="store.goForward(service.id)"
        >
          <AppIcon name="forward" />
        </button>
      </div>
      <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" size="sm" />
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm font-semibold text-navy-900">{{ service.name }}</div>
        <div class="truncate text-xs text-mist-400">
          <template v-if="status?.state === 'loading'">{{ t("Cargando…") }}</template>
          <template v-else-if="status?.state === 'failed'">{{ t("Error de carga") }}</template>
          <template v-else-if="!status">{{ t("Vista no cargada") }}</template>
          <template v-else>{{ pageTitle || service.url }}</template>
        </div>
      </div>
      <FindBar v-if="store.state.find.open" />
      <div class="flex items-center gap-1">
        <button
          v-if="zoomPercent !== 100"
          class="rounded-lg px-2 py-1 text-xs font-semibold text-navy-700 hover:bg-mist-100"
          :title="t('Zoom {percent} %: clic para volver al 100 % (Ctrl+0)', { percent: zoomPercent })"
          :aria-label="t('Zoom {percent} %, restablecer', { percent: zoomPercent })"
          @click="store.zoom(service.id, 'reset')"
        >
          {{ zoomPercent }} %
        </button>
        <button
          v-if="!store.state.find.open"
          class="toolbar-btn"
          :disabled="status?.state !== 'loaded'"
          :title="t('Buscar en la página (Ctrl+F)')"
          :aria-label="t('Buscar en la página')"
          @click="store.openFind()"
        >
          <AppIcon name="search" />
        </button>
        <button
          class="toolbar-btn"
          :disabled="!status"
          :title="t('Recargar (Ctrl+R)')"
          :aria-label="t('Recargar')"
          @click="store.reload(service.id)"
        >
          <AppIcon name="reload" />
        </button>
        <button
          class="toolbar-btn"
          :class="store.state.assistantOpen ? 'bg-sea-foam text-sea-deep' : ''"
          :title="t('Asistente de IA (Ctrl+J)')"
          :aria-label="t('Asistente de IA')"
          :aria-pressed="store.state.assistantOpen"
          data-action="assistant"
          @click="store.state.assistantOpen = !store.state.assistantOpen"
        >
          <AppIcon name="sparkle" />
        </button>
        <button class="toolbar-btn" :title="t('Abrir en el navegador')" :aria-label="t('Abrir en el navegador')" @click="store.openInBrowser(service.id)">
          <AppIcon name="external" />
        </button>
        <button
          class="toolbar-btn"
          :disabled="!status"
          :title="t('Descargar vista (libera memoria y conserva la sesión)')"
          :aria-label="t('Descargar vista')"
          @click="store.unload(service.id)"
        >
          <AppIcon name="power" />
        </button>
      </div>
    </template>
    <div v-else class="font-display text-[15px] font-bold text-navy-900">Portelo</div>
  </header>
</template>

<style scoped>
@reference "../style.css";

.toolbar-btn {
  @apply rounded-lg p-2 text-navy-700 hover:bg-mist-100 hover:text-navy-900 disabled:cursor-not-allowed disabled:text-mist-200 disabled:hover:bg-transparent;
}
</style>
