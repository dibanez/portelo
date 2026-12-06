<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { api } from "../lib/api";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { MemoryUsage, Theme } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const emit = defineEmits<{ close: [] }>();

const THEMES: { value: Theme; label: string }[] = [
  { value: "system", label: "Como el sistema" },
  { value: "light", label: "Claro" },
  { value: "dark", label: "Oscuro" },
];
const UNLOAD_CHOICES: { value: number | null; label: string }[] = [
  { value: null, label: "Nunca" },
  { value: 15, label: "Tras 15 minutos sin usarlas" },
  { value: 30, label: "Tras 30 minutos sin usarlas" },
  { value: 60, label: "Tras 1 hora sin usarlas" },
  { value: 120, label: "Tras 2 horas sin usarlas" },
];

const config = store.state.config;
const theme = ref<Theme>(config?.theme ?? "system");
const unloadAfter = ref<number | null>(config?.unloadAfterMinutes ?? null);
const routeLinks = ref(config?.routeLinks ?? true);
// Keep a value stored by hand (or an older version) selectable.
const unloadChoices = computed(() =>
  UNLOAD_CHOICES.some((c) => c.value === unloadAfter.value)
    ? UNLOAD_CHOICES
    : [...UNLOAD_CHOICES, { value: unloadAfter.value, label: `Tras ${unloadAfter.value} minutos sin usarlas` }],
);
const error = ref<string | null>(null);
const busy = ref(false);

const memory = ref<MemoryUsage | null>(null);
const unloadedNow = ref<number | null>(null);
const loadedViews = computed(() => Object.keys(store.state.views).length);

function formatBytes(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  return mb >= 1024 ? `${(mb / 1024).toLocaleString("es-ES", { maximumFractionDigits: 1 })} GB` : `${Math.round(mb)} MB`;
}

async function refreshMemory() {
  memory.value = await api.getMemoryUsage().catch(() => null);
}

async function unloadNow() {
  unloadedNow.value = await store.unloadIdleNow();
  await refreshMemory();
}

async function submit() {
  error.value = null;
  busy.value = true;
  try {
    await store.updateSettings(theme.value, unloadAfter.value, routeLinks.value);
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

onMounted(refreshMemory);
</script>

<template>
  <ModalDialog title="Ajustes" @close="emit('close')">
    <form class="space-y-5" @submit.prevent="submit">
      <fieldset>
        <legend class="mb-1.5 block text-sm font-medium text-navy-800">Apariencia</legend>
        <div class="grid grid-cols-3 gap-2">
          <label
            v-for="option in THEMES"
            :key="option.value"
            class="flex cursor-pointer items-center justify-center rounded-xl px-3 py-2 text-sm ring-1 transition"
            :class="theme === option.value ? 'bg-sea-foam font-medium text-navy-900 ring-sea' : 'text-navy-700 ring-mist-200 hover:bg-mist-100'"
          >
            <input v-model="theme" type="radio" name="theme" :value="option.value" class="sr-only" />
            {{ option.label }}
          </label>
        </div>
        <p class="mt-1 text-xs text-mist-400">Las webs que lo admiten también cambian a su modo oscuro.</p>
      </fieldset>

      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">Descargar las vistas ocultas</span>
        <select
          v-model="unloadAfter"
          data-field="unload"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        >
          <option v-for="choice in unloadChoices" :key="String(choice.value)" :value="choice.value">{{ choice.label }}</option>
        </select>
        <span class="mt-1 block text-xs text-mist-400">
          Libera memoria sin cerrar la sesión: la vista se vuelve a cargar al abrirla. Mientras está descargado, un servicio no avisa
          de nada; usa «Mantener siempre cargado» en su menú para los que necesites.
        </span>
      </label>

      <label class="flex items-start gap-3">
        <input v-model="routeLinks" type="checkbox" data-field="route-links" class="mt-1 size-4 accent-sea-deep" />
        <span>
          <span class="block text-sm font-medium text-navy-800">Abrir en Portelo los enlaces a otros servicios</span>
          <span class="block text-xs text-mist-400">
            Un enlace a la web de otro de tus servicios (por ejemplo, a Jira desde Slack) se abre en ese servicio en vez de en el
            navegador.
          </span>
        </span>
      </label>

      <div class="rounded-xl bg-mist-100 px-3 py-2.5 text-sm text-navy-800" data-memory>
        <div class="flex items-center justify-between gap-3">
          <span>
            <template v-if="memory">Portelo usa unos <strong>{{ formatBytes(memory.totalBytes) }}</strong></template>
            <template v-else>Uso de memoria no disponible</template>
            · {{ loadedViews === 1 ? "1 vista cargada" : `${loadedViews} vistas cargadas` }}
          </span>
          <button
            type="button"
            class="shrink-0 rounded-lg px-2.5 py-1 text-xs font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-surface"
            @click="unloadNow"
          >
            Descargar ahora
          </button>
        </div>
        <p v-if="unloadedNow !== null" class="mt-1 text-xs text-navy-700" role="status">
          {{ unloadedNow === 0 ? "No había vistas ocultas que descargar." : unloadedNow === 1 ? "Se descargó 1 vista." : `Se descargaron ${unloadedNow} vistas.` }}
        </p>
        <p class="mt-1 text-xs text-mist-400">Total de Portelo y de su motor web: no se puede medir cada servicio por separado.</p>
      </div>

      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2 pt-1">
        <button type="button" class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">Cancelar</button>
        <button type="submit" class="primary rounded-[10px] bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60" :disabled="busy">
          Guardar
        </button>
      </div>
    </form>
  </ModalDialog>
</template>
