<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { store } from "../lib/store";
import type { Service } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

const emit = defineEmits<{
  add: [];
  edit: [service: Service];
  remove: [service: Service];
  renameWorkspace: [];
}>();

const menuFor = ref<string | null>(null);
const dragging = ref<string | null>(null);
const dropTarget = ref<string | null>(null);

function host(url: string) {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

function unreadCount(id: string): string | null {
  const match = store.state.titles[id]?.match(/^\((\d+\+?)\)/);
  return match?.[1] ?? null;
}

function statusOf(id: string) {
  return store.state.views[id]?.state ?? null;
}

function toggleMenu(id: string) {
  menuFor.value = menuFor.value === id ? null : id;
}

function closeMenu(event: MouseEvent) {
  if (!(event.target as HTMLElement).closest("[data-service-menu]")) menuFor.value = null;
}

async function menuAction(action: () => unknown) {
  menuFor.value = null;
  await action();
}

function onDragStart(event: DragEvent, id: string) {
  dragging.value = id;
  event.dataTransfer?.setData("text/plain", id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

async function onDrop(targetId: string) {
  const source = dragging.value;
  dragging.value = dropTarget.value = null;
  if (!source || source === targetId) return;
  const ids = store.workspaceServices.value.map((s) => s.id);
  const from = ids.indexOf(source);
  const to = ids.indexOf(targetId);
  ids.splice(to, 0, ...ids.splice(from, 1));
  await store.reorder(ids);
}

onMounted(() => window.addEventListener("mousedown", closeMenu));
onBeforeUnmount(() => window.removeEventListener("mousedown", closeMenu));
</script>

<template>
  <aside class="flex w-[256px] shrink-0 flex-col bg-pine-900 text-pine-200">
    <header class="flex h-14 items-center justify-between px-4">
      <button
        class="group flex min-w-0 items-center gap-2 rounded-lg py-1 text-left"
        title="Renombrar espacio"
        @click="emit('renameWorkspace')"
      >
        <span class="truncate text-[15px] font-semibold text-sand-50">{{ store.selectedWorkspace.value?.name }}</span>
        <AppIcon name="edit" :size="14" class="shrink-0 text-pine-300 opacity-0 transition group-hover:opacity-100" />
      </button>
    </header>

    <ul class="flex-1 space-y-0.5 overflow-y-auto px-2 pb-2" aria-label="Servicios">
      <li
        v-for="service in store.workspaceServices.value"
        :key="service.id"
        class="relative"
        draggable="true"
        @dragstart="onDragStart($event, service.id)"
        @dragover.prevent="dropTarget = service.id"
        @dragleave="dropTarget = dropTarget === service.id ? null : dropTarget"
        @drop.prevent="onDrop(service.id)"
        @dragend="dragging = dropTarget = null"
      >
        <div
          class="group flex items-center gap-3 rounded-xl px-2 py-2 transition"
          :class="[
            service.id === store.activeServiceId.value ? 'bg-pine-700 text-sand-50' : 'hover:bg-pine-800',
            dropTarget === service.id && dragging !== service.id ? 'ring-2 ring-amber/70' : '',
            dragging === service.id ? 'opacity-50' : '',
          ]"
        >
          <button class="flex min-w-0 flex-1 items-center gap-3 text-left" @click="store.selectService(service.id)">
            <span class="relative">
              <ServiceAvatar :id="service.id" :name="service.name" />
              <span
                v-if="statusOf(service.id)"
                class="absolute -bottom-0.5 -right-0.5 size-3 rounded-full ring-2 ring-pine-900"
                :class="{
                  'bg-emerald-400': statusOf(service.id) === 'loaded',
                  'animate-pulse bg-amber': statusOf(service.id) === 'loading',
                  'bg-clay': statusOf(service.id) === 'failed',
                }"
                :title="
                  statusOf(service.id) === 'failed'
                    ? 'Error de carga'
                    : statusOf(service.id) === 'loading'
                      ? 'Cargando'
                      : 'Cargado en memoria'
                "
              />
            </span>
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm font-medium">{{ service.name }}</span>
              <span class="block truncate text-xs text-pine-300">{{ host(service.url) }}</span>
            </span>
            <span
              v-if="unreadCount(service.id)"
              class="rounded-full bg-amber px-1.5 py-0.5 text-[10px] font-bold text-pine-950"
              :title="`${unreadCount(service.id)} sin leer`"
            >
              {{ unreadCount(service.id) }}
            </span>
          </button>
          <button
            data-service-menu
            class="rounded-lg p-1 text-pine-300 opacity-0 transition hover:bg-pine-600 hover:text-sand-50 group-hover:opacity-100 focus:opacity-100"
            :class="{ 'opacity-100': menuFor === service.id }"
            :aria-label="`Opciones de ${service.name}`"
            @click="toggleMenu(service.id)"
          >
            <AppIcon name="more" />
          </button>
        </div>

        <div
          v-if="menuFor === service.id"
          data-service-menu
          class="absolute right-1 top-11 z-20 w-52 overflow-hidden rounded-xl bg-sand-50 py-1 text-sm text-ink shadow-xl ring-1 ring-pine-900/10"
          role="menu"
        >
          <button class="menu-item" role="menuitem" @click="menuAction(() => emit('edit', service))">
            <AppIcon name="edit" :size="16" /> Editar
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.moveService(service.id, -1))">
            <AppIcon name="up" :size="16" /> Subir
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.moveService(service.id, 1))">
            <AppIcon name="down" :size="16" /> Bajar
          </button>
          <button
            v-if="statusOf(service.id)"
            class="menu-item"
            role="menuitem"
            @click="menuAction(() => store.unload(service.id))"
          >
            <AppIcon name="power" :size="16" /> Descargar vista
          </button>
          <button class="menu-item text-clay" role="menuitem" @click="menuAction(() => emit('remove', service))">
            <AppIcon name="trash" :size="16" /> Eliminar…
          </button>
        </div>
      </li>
    </ul>

    <div class="p-3">
      <button
        class="flex w-full items-center justify-center gap-2 rounded-xl bg-pine-800 py-2.5 text-sm font-medium text-sand-50 hover:bg-pine-700"
        @click="emit('add')"
      >
        <AppIcon name="plus" :size="16" /> Añadir servicio
      </button>
    </div>
  </aside>
</template>

<style scoped>
@reference "../style.css";

.menu-item {
  @apply flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-sand-100;
}
</style>
