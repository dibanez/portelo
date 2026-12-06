<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";

const input = ref<HTMLInputElement | null>(null);
const query = ref(store.state.find.query);
let timer: ReturnType<typeof setTimeout> | undefined;

watch(
  () => store.state.find.focusRequest,
  () =>
    nextTick(() => {
      input.value?.focus();
      input.value?.select();
    }),
  { immediate: true },
);

const result = computed(() => {
  const matches = store.state.find.matches;
  if (matches === null || !query.value) return "";
  if (matches === 0) return "Sin resultados";
  if (matches >= 1000) return "Más de 1000";
  return matches === 1 ? "1 coincidencia" : `${matches} coincidencias`;
});

function onInput() {
  clearTimeout(timer);
  timer = setTimeout(() => void store.find(query.value), 150);
}

/** Next (or previous) match; a changed query starts a new search. */
function go(backwards: boolean) {
  clearTimeout(timer);
  if (!query.value) return;
  const again = query.value === store.state.find.query && store.state.find.matches !== null;
  void store.find(query.value, backwards, again);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Enter") {
    event.preventDefault();
    go(event.shiftKey);
  } else if (event.key === "Escape") {
    event.preventDefault();
    void store.closeFind();
  }
}

onBeforeUnmount(() => clearTimeout(timer));
</script>

<template>
  <div class="flex items-center gap-1 rounded-lg border border-mist-200 bg-mist-50 py-1 pr-1 pl-2.5" role="search">
    <AppIcon name="search" :size="15" class="shrink-0 text-mist-400" />
    <input
      ref="input"
      v-model="query"
      type="text"
      class="w-44 bg-transparent px-1 text-sm text-navy-900 outline-none placeholder:text-mist-400"
      placeholder="Buscar en la página"
      aria-label="Buscar en la página"
      @input="onInput"
      @keydown="onKeydown"
    />
    <span class="min-w-[5.5rem] text-right text-xs text-mist-400" aria-live="polite">{{ result }}</span>
    <button class="find-btn" title="Anterior (Mayús+Intro)" aria-label="Coincidencia anterior" :disabled="!query" @click="go(true)">
      <AppIcon name="up" :size="16" />
    </button>
    <button class="find-btn" title="Siguiente (Intro)" aria-label="Coincidencia siguiente" :disabled="!query" @click="go(false)">
      <AppIcon name="down" :size="16" />
    </button>
    <button class="find-btn" title="Cerrar (Esc)" aria-label="Cerrar la búsqueda" @click="store.closeFind()">
      <AppIcon name="close" :size="16" />
    </button>
  </div>
</template>

<style scoped>
@reference "../style.css";

.find-btn {
  @apply rounded-md p-1 text-navy-700 hover:bg-mist-200 disabled:text-mist-200 disabled:hover:bg-transparent;
}
</style>
