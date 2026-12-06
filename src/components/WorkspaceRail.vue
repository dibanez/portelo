<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { store } from "../lib/store";
import type { Workspace } from "../lib/types";
import AppIcon from "./AppIcon.vue";

const emit = defineEmits<{ create: []; edit: [workspace: Workspace]; remove: [workspace: Workspace] }>();

const menu = ref<{ workspace: Workspace; left: number; top: number } | null>(null);
const MENU_HEIGHT = 110;

function initials(name: string) {
  const words = name.trim().split(/\s+/);
  return (words.length > 1 ? (words[0]?.[0] ?? "") + (words[1]?.[0] ?? "") : name.slice(0, 2)).toUpperCase();
}

function openMenu(event: MouseEvent, workspace: Workspace) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  menu.value = {
    workspace,
    left: rect.right + 8,
    top: Math.max(8, Math.min(rect.top, window.innerHeight - MENU_HEIGHT)),
  };
}

function closeMenu(event: MouseEvent) {
  if (!(event.target as HTMLElement).closest("[data-workspace-menu]")) menu.value = null;
}

function act(kind: "edit" | "remove") {
  const workspace = menu.value?.workspace;
  menu.value = null;
  if (!workspace) return;
  if (kind === "edit") emit("edit", workspace);
  else emit("remove", workspace);
}

// The menu can reach over the content area, where the native service webview
// would cover it: hide the webview while it is open.
const menuOpen = computed(() => menu.value !== null);
watch(menuOpen, (open) => void (open ? store.pushOverlay() : store.popOverlay()));

onMounted(() => window.addEventListener("mousedown", closeMenu));
onBeforeUnmount(() => {
  window.removeEventListener("mousedown", closeMenu);
  if (menuOpen.value) void store.popOverlay();
});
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
      :title="`${ws.name} (clic derecho: editar o eliminar)`"
      :aria-current="ws.id === store.selectedWorkspaceId.value ? 'true' : undefined"
      @click="store.selectWorkspace(ws.id)"
      @contextmenu.prevent="openMenu($event, ws)"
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

    <div
      v-if="menu"
      data-workspace-menu
      class="fixed z-30 w-52 overflow-hidden rounded-xl bg-sand-50 py-1 text-sm text-ink shadow-xl ring-1 ring-pine-900/10"
      :style="{ left: `${menu.left}px`, top: `${menu.top}px` }"
      role="menu"
    >
      <div class="truncate border-b border-sand-200 px-3 pb-2 pt-1.5 font-medium text-pine-900">{{ menu.workspace.name }}</div>
      <button class="menu-item" role="menuitem" @click="act('edit')"><AppIcon name="edit" :size="16" /> Editar</button>
      <button
        class="menu-item text-clay disabled:cursor-not-allowed disabled:text-sand-400"
        role="menuitem"
        :disabled="store.workspaces.value.length <= 1"
        :title="store.workspaces.value.length <= 1 ? 'Debe quedar al menos un espacio' : ''"
        @click="act('remove')"
      >
        <AppIcon name="trash" :size="16" /> Eliminar…
      </button>
    </div>
  </nav>
</template>

<style scoped>
@reference "../style.css";

.menu-item {
  @apply flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-sand-100 disabled:hover:bg-transparent;
}
</style>
