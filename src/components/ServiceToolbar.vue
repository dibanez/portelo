<script setup lang="ts">
import { computed } from "vue";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const service = store.activeService;
const status = computed(() => (service.value ? (store.state.views[service.value.id] ?? null) : null));
const pageTitle = computed(() => (service.value ? store.state.titles[service.value.id] : undefined));
</script>

<template>
  <header class="flex h-14 shrink-0 items-center gap-3 border-b border-sand-200 bg-sand-50 px-4">
    <template v-if="service">
      <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" size="sm" />
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm font-semibold text-pine-900">{{ service.name }}</div>
        <div class="truncate text-xs text-sand-400">
          <template v-if="status?.state === 'loading'">Cargando…</template>
          <template v-else-if="status?.state === 'failed'">Error de carga</template>
          <template v-else-if="!status">Vista no cargada</template>
          <template v-else>{{ pageTitle || service.url }}</template>
        </div>
      </div>
      <div class="flex items-center gap-1">
        <button
          class="toolbar-btn"
          :disabled="!status"
          title="Recargar"
          aria-label="Recargar"
          @click="store.reload(service.id)"
        >
          <AppIcon name="reload" />
        </button>
        <button class="toolbar-btn" title="Abrir en el navegador" aria-label="Abrir en el navegador" @click="store.openInBrowser(service.id)">
          <AppIcon name="external" />
        </button>
        <button
          class="toolbar-btn"
          :disabled="!status"
          title="Descargar vista (libera memoria y conserva la sesión)"
          aria-label="Descargar vista"
          @click="store.unload(service.id)"
        >
          <AppIcon name="power" />
        </button>
      </div>
    </template>
    <div v-else class="text-sm text-sand-400">Portelo</div>
  </header>
</template>

<style scoped>
@reference "../style.css";

.toolbar-btn {
  @apply rounded-lg p-2 text-pine-700 hover:bg-sand-100 hover:text-pine-900 disabled:cursor-not-allowed disabled:text-sand-200 disabled:hover:bg-transparent;
}
</style>
