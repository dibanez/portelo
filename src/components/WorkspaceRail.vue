<script setup lang="ts">
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";

const emit = defineEmits<{ create: [] }>();

function initials(name: string) {
  const words = name.trim().split(/\s+/);
  return (words.length > 1 ? (words[0]?.[0] ?? "") + (words[1]?.[0] ?? "") : name.slice(0, 2)).toUpperCase();
}
</script>

<template>
  <nav class="flex w-[68px] shrink-0 flex-col items-center gap-2 bg-pine-950 py-3" aria-label="Espacios de trabajo">
    <div class="mb-2 flex size-10 items-center justify-center rounded-xl text-amber" title="Portelo">
      <AppIcon name="gate" :size="26" />
    </div>
    <button
      v-for="ws in store.workspaces.value"
      :key="ws.id"
      class="group relative flex size-11 items-center justify-center rounded-2xl text-sm font-semibold transition"
      :class="
        ws.id === store.selectedWorkspaceId.value
          ? 'bg-amber text-pine-950'
          : 'bg-pine-800 text-pine-200 hover:rounded-xl hover:bg-pine-700'
      "
      :title="ws.name"
      :aria-current="ws.id === store.selectedWorkspaceId.value ? 'true' : undefined"
      @click="store.selectWorkspace(ws.id)"
    >
      <span
        v-if="ws.id === store.selectedWorkspaceId.value"
        class="absolute -left-3 h-6 w-1 rounded-r-full bg-amber"
        aria-hidden="true"
      />
      {{ initials(ws.name) }}
    </button>
    <button
      class="mt-1 flex size-11 items-center justify-center rounded-2xl border border-dashed border-pine-600 text-pine-300 hover:border-amber hover:text-amber"
      title="Nuevo espacio de trabajo"
      aria-label="Nuevo espacio de trabajo"
      @click="emit('create')"
    >
      <AppIcon name="plus" />
    </button>
  </nav>
</template>
