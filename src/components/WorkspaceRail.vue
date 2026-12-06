<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { store } from "../lib/store";
import { badgeText } from "../lib/unread";
import type { Workspace } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import BrandMark from "./BrandMark.vue";
import WorkspaceTile from "./WorkspaceTile.vue";

const emit = defineEmits<{ create: []; edit: [workspace: Workspace]; remove: [workspace: Workspace]; settings: [] }>();

const menu = ref<{ workspace: Workspace; left: number; top: number } | null>(null);
const MENU_HEIGHT = 110;

function openMenu(event: MouseEvent, workspace: Workspace) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  menu.value = {
    workspace,
    left: rect.right + 8,
    top: Math.max(8, Math.min(rect.top, window.innerHeight - MENU_HEIGHT)),
  };
}

function closeMenu(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof Element && target.closest("[data-workspace-menu]"))) menu.value = null;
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
  <nav class="flex w-[72px] shrink-0 flex-col items-center gap-3 bg-navy-900 py-3.5" aria-label="Espacios de trabajo">
    <div class="mb-1 flex size-11 items-center justify-center" title="Portelo">
      <BrandMark :size="36" on-dark />
    </div>
    <button
      v-for="ws in store.workspaces.value"
      :key="ws.id"
      class="group relative rounded-xl"
      :title="`${ws.name} (clic derecho: editar o eliminar)`"
      :aria-label="ws.name"
      :aria-current="ws.id === store.selectedWorkspaceId.value ? 'true' : undefined"
      @click="store.selectWorkspace(ws.id)"
      @contextmenu.prevent="openMenu($event, ws)"
    >
      <span
        v-if="ws.id === store.selectedWorkspaceId.value"
        class="absolute -left-3.5 top-1/2 h-5 w-1 -translate-y-1/2 rounded-r-full bg-sea"
        aria-hidden="true"
      />
      <WorkspaceTile
        :name="ws.name"
        :logo="store.state.workspaceLogos[ws.id]"
        class="transition"
        :class="
          ws.id === store.selectedWorkspaceId.value
            ? 'bg-sea text-navy-950 ring-2 ring-sea ring-offset-2 ring-offset-navy-900'
            : 'bg-navy-700 text-white group-hover:bg-navy-600'
        "
      />
      <span
        v-if="store.unreadOfWorkspace(ws.id) > 0"
        class="absolute -right-1.5 -top-1.5 min-w-[18px] rounded-full bg-clay px-1 text-center text-[10px] font-bold leading-[18px] text-white ring-2 ring-navy-900"
        :title="`${store.unreadOfWorkspace(ws.id)} sin leer`"
      >
        {{ badgeText(store.unreadOfWorkspace(ws.id)) }}
      </span>
    </button>
    <button
      class="flex size-11 items-center justify-center rounded-xl text-navy-300 ring-[1.5px] ring-navy-600 ring-inset hover:text-sea hover:ring-sea"
      title="Nuevo espacio de trabajo"
      aria-label="Nuevo espacio de trabajo"
      @click="emit('create')"
    >
      <AppIcon name="plus" />
    </button>
    <button
      class="mt-auto flex size-11 items-center justify-center rounded-xl transition"
      :class="store.state.config?.doNotDisturb ? 'bg-clay/90 text-white hover:bg-clay' : 'text-navy-300 hover:bg-navy-700 hover:text-white'"
      :title="store.state.config?.doNotDisturb ? 'No molestar: activado. Las notificaciones están silenciadas.' : 'No molestar: desactivado'"
      aria-label="No molestar"
      :aria-pressed="store.state.config?.doNotDisturb ? 'true' : 'false'"
      @click="store.setDoNotDisturb(!store.state.config?.doNotDisturb)"
    >
      <AppIcon :name="store.state.config?.doNotDisturb ? 'bellOff' : 'bell'" />
    </button>
    <button
      class="flex size-11 items-center justify-center rounded-xl text-navy-300 transition hover:bg-navy-700 hover:text-white"
      title="Ajustes"
      aria-label="Ajustes"
      @click="emit('settings')"
    >
      <AppIcon name="settings" />
    </button>

    <div
      v-if="menu"
      data-workspace-menu
      class="fixed z-30 w-52 overflow-hidden rounded-xl bg-surface surface py-1 text-sm text-ink shadow-xl ring-1 ring-navy-900/10"
      :style="{ left: `${menu.left}px`, top: `${menu.top}px` }"
      role="menu"
    >
      <div class="truncate border-b border-mist-200 px-3 pb-2 pt-1.5 font-medium text-navy-900">{{ menu.workspace.name }}</div>
      <button class="menu-item" role="menuitem" @click="act('edit')"><AppIcon name="edit" :size="16" /> Editar</button>
      <button
        class="menu-item text-clay disabled:cursor-not-allowed disabled:text-mist-400"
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
  @apply flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-mist-100 disabled:hover:bg-transparent;
}
</style>
