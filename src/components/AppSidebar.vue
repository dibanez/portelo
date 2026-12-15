<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { store } from "../lib/store";
import { countdown } from "../lib/schedule";
import { badgeText } from "../lib/unread";
import type { Service, Workspace } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import BrandMark from "./BrandMark.vue";
import ServiceAvatar from "./ServiceAvatar.vue";
import WorkspaceTile from "./WorkspaceTile.vue";

/**
 * The single left column: every workspace as a group that folds open or shut,
 * with its services underneath. The whole column also folds down to icons.
 */
const emit = defineEmits<{
  addService: [workspaceId: string | null];
  editService: [service: Service];
  removeService: [service: Service];
  clearServiceData: [service: Service];
  createWorkspace: [];
  editWorkspace: [workspace: Workspace];
  removeWorkspace: [workspace: Workspace];
  settings: [];
}>();

const COLLAPSED_KEY = "portelo.sidebarCollapsed";
const CLOSED_KEY = "portelo.closedWorkspaces";
const MENU_MARGIN = 8;

const collapsed = ref(localStorage.getItem(COLLAPSED_KEY) === "1");

function readClosed(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(CLOSED_KEY) ?? "[]");
    return Array.isArray(value) ? value.filter((id): id is string => typeof id === "string") : [];
  } catch {
    return [];
  }
}

/** Workspaces whose group is folded shut. */
const closed = ref<string[]>(readClosed());

function isOpen(id: string) {
  return !closed.value.includes(id);
}

function setOpen(id: string, open: boolean) {
  closed.value = open ? closed.value.filter((c) => c !== id) : [...closed.value, id];
  localStorage.setItem(CLOSED_KEY, JSON.stringify(closed.value));
}

// The service on screen always has its group open, also when it was chosen
// from a shortcut, the tray or a notification.
watch(
  () => store.activeService.value?.workspaceId,
  (id) => {
    if (id && !isOpen(id)) setOpen(id, true);
  },
  { immediate: true },
);

function toggleCollapsed() {
  menu.value = null;
  collapsed.value = !collapsed.value;
  localStorage.setItem(COLLAPSED_KEY, collapsed.value ? "1" : "0");
}

function host(url: string) {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

function unreadOfService(id: string): string | null {
  const count = store.unreadOf(id);
  return count > 0 ? badgeText(count) : null;
}

/** Unread messages of a folded group; an open one shows them per service. */
function unreadOfGroup(id: string): number {
  return isOpen(id) ? 0 : store.unreadOfWorkspace(id);
}

function statusOf(id: string) {
  return store.state.views[id]?.state ?? null;
}

const isSelected = (ws: Workspace) => ws.id === store.selectedWorkspaceId.value;

// --- Options menus ---------------------------------------------------------

type MenuTarget =
  | { kind: "service"; service: Service }
  | { kind: "workspace"; workspace: Workspace }
  | { kind: "focus" };
const menu = ref<(MenuTarget & { left: number; top: number }) | null>(null);
const aside = ref<HTMLElement | null>(null);

function menuKey(target: MenuTarget) {
  if (target.kind === "focus") return "focus";
  return target.kind === "service" ? `s:${target.service.id}` : `w:${target.workspace.id}`;
}
const openMenuKey = computed(() => (menu.value ? menuKey(menu.value) : null));
// --- Pomodoro --------------------------------------------------------------

const focus = computed(() => store.state.focus);
const focusLeft = computed(() => (focus.value ? countdown(focus.value.endsAt, store.state.now) : ""));
const focusMinutesLeft = computed(() =>
  focus.value ? Math.max(0, Math.ceil((focus.value.endsAt - store.state.now) / 60_000)) : 0,
);
const focusTitle = computed(() => {
  if (!focus.value) return t("Pomodoro");
  return focus.value.phase === "focus"
    ? t("Concentración: quedan {time}", { time: focusLeft.value })
    : t("Descanso: quedan {time}", { time: focusLeft.value });
});
/** Services that may notify during the focus time. */
const focusExceptions = computed(() => (store.state.config?.services ?? []).filter((s) => s.notifyDuringFocus));

const menuWorkspace = computed(() => (menu.value?.kind === "workspace" ? menu.value.workspace : null));
/** The service of the open menu, as it is now (its flags change while the menu is open). */
const menuService = computed(() => {
  const current = menu.value;
  return current?.kind === "service" ? (serviceById(current.service.id) ?? null) : null;
});

/**
 * Opens the options menu of a row: below it in the open sidebar (above it
 * when there is no room below), beside it when the sidebar is folded.
 */
async function toggleMenu(target: MenuTarget, event: MouseEvent) {
  if (openMenuKey.value === menuKey(target)) {
    menu.value = null;
    return;
  }
  const row = (event.currentTarget as HTMLElement).closest("[data-row]")?.getBoundingClientRect();
  if (!row) return;
  menu.value = collapsed.value
    ? { ...target, left: row.right + MENU_MARGIN, top: row.top }
    : { ...target, left: row.left, top: row.bottom + 4 };
  await nextTick();
  const element = document.querySelector<HTMLElement>("[role=menu][data-sidebar-menu]");
  const current = menu.value;
  if (!element || !current) return;
  const bottom = window.innerHeight - MENU_MARGIN;
  let { left, top } = current;
  if (top + element.offsetHeight > bottom) {
    top = Math.max(MENU_MARGIN, collapsed.value ? bottom - element.offsetHeight : row.top - element.offsetHeight - 4);
  }
  // Open, the sidebar holds the whole menu, so it never reaches the webview.
  const right = aside.value?.getBoundingClientRect().right ?? 0;
  if (!collapsed.value && right > 0) left = Math.max(4, Math.min(left, right - element.offsetWidth - 4));
  menu.value = { ...current, left, top };
}

// When folded, the menu sticks out over the content area, where the native
// service webview would cover it: hide the webview while it is open.
const menuOverContent = computed(() => collapsed.value && menu.value !== null);
watch(menuOverContent, (open) => void (open ? store.pushOverlay() : store.popOverlay()));

function closeMenu(event: MouseEvent) {
  const target = event.target;
  if (!(target instanceof Element && target.closest("[data-sidebar-menu]"))) menu.value = null;
}

/** Runs a menu item, which reads the menu's target before the menu closes. */
async function menuAction(action: () => unknown) {
  const result = action();
  menu.value = null;
  await result;
}

// --- Drag and drop ---------------------------------------------------------

/** What the pointer is over while dragging: "w:<id>" or "s:<id>". */
const dropTarget = ref<string | null>(null);

function onDragStart(event: DragEvent, kind: "workspace" | "service", id: string) {
  menu.value = null;
  store.state.drag = { kind, id };
  event.dataTransfer?.setData("text/plain", id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

function onDragEnd() {
  store.state.drag = null;
  dropTarget.value = null;
}

function serviceById(id: string) {
  return store.state.config?.services.find((s) => s.id === id);
}

function overWorkspace(ws: Workspace) {
  const drag = store.state.drag;
  if (!drag || (drag.kind === "workspace" && drag.id === ws.id)) return;
  // A service already in this workspace has nowhere to go.
  if (drag.kind === "service" && serviceById(drag.id)?.workspaceId === ws.id) return;
  dropTarget.value = `w:${ws.id}`;
}

function overService(service: Service) {
  const drag = store.state.drag;
  if (drag?.kind === "service" && drag.id !== service.id) dropTarget.value = `s:${service.id}`;
}

function leave(key: string) {
  if (dropTarget.value === key) dropTarget.value = null;
}

async function dropOnWorkspace(ws: Workspace) {
  const drag = store.state.drag;
  onDragEnd();
  if (!drag) return;
  if (drag.kind === "service") {
    await store.moveServiceToWorkspace(drag.id, ws.id);
    if (!isOpen(ws.id)) setOpen(ws.id, true);
    return;
  }
  if (drag.id === ws.id) return;
  const ids = store.workspaces.value.map((w) => w.id);
  ids.splice(ids.indexOf(ws.id), 0, ...ids.splice(ids.indexOf(drag.id), 1));
  await store.reorderWorkspaces(ids);
}

/** A service dropped on another takes its place, in that service's workspace. */
async function dropOnService(target: Service) {
  const drag = store.state.drag;
  onDragEnd();
  if (drag?.kind !== "service" || drag.id === target.id) return;
  const source = serviceById(drag.id);
  if (!source) return;
  if (source.workspaceId !== target.workspaceId) {
    await store.moveServiceToWorkspace(source.id, target.workspaceId, target.id);
    return;
  }
  const ids = store.servicesOf(target.workspaceId).map((s) => s.id);
  ids.splice(ids.indexOf(target.id), 0, ...ids.splice(ids.indexOf(source.id), 1));
  await store.reorder(ids, target.workspaceId);
}

onMounted(() => window.addEventListener("mousedown", closeMenu));
onBeforeUnmount(() => {
  window.removeEventListener("mousedown", closeMenu);
  if (menuOverContent.value) void store.popOverlay();
});
</script>

<template>
  <aside
    ref="aside"
    class="flex shrink-0 flex-col bg-navy-900 text-navy-200"
    :class="collapsed ? 'w-[64px]' : 'w-[256px]'"
    :aria-label="collapsed ? t('Espacios y servicios (plegado)') : t('Espacios y servicios')"
  >
    <header class="flex h-14 shrink-0 items-center" :class="collapsed ? 'justify-center' : 'justify-between gap-2 pl-4 pr-2'">
      <div v-if="!collapsed" class="flex min-w-0 items-center gap-2" title="Portelo">
        <BrandMark :size="28" on-dark />
        <span class="font-display text-base font-bold text-white">Portelo</span>
      </div>
      <button
        class="shrink-0 rounded-lg p-1.5 text-navy-300 hover:bg-navy-700 hover:text-white"
        :title="collapsed ? t('Desplegar la barra lateral') : t('Plegar la barra lateral')"
        :aria-label="collapsed ? t('Desplegar la barra lateral') : t('Plegar la barra lateral')"
        :aria-expanded="!collapsed"
        @click="toggleCollapsed"
      >
        <AppIcon :name="collapsed ? 'expand' : 'collapse'" :size="16" />
      </button>
    </header>

    <div data-sidebar-list class="flex-1 overflow-y-auto pb-2" :class="collapsed ? 'px-1.5' : 'px-2'" @scroll="menu = null">
      <section
        v-for="(ws, index) in store.workspaces.value"
        :key="ws.id"
        :data-workspace="ws.id"
        :class="collapsed && index > 0 ? 'mt-2 border-t border-navy-700 pt-2' : index > 0 ? 'mt-2' : ''"
      >
        <div
          data-row
          class="group flex items-center rounded-xl transition"
          :class="[
            collapsed ? 'justify-center py-1' : 'gap-1 py-1 pl-1 pr-1 hover:bg-navy-800',
            dropTarget === `w:${ws.id}` ? 'ring-2 ring-sea' : '',
            store.state.drag?.kind === 'workspace' && store.state.drag.id === ws.id ? 'opacity-50' : '',
          ]"
          draggable="true"
          @dragstart="onDragStart($event, 'workspace', ws.id)"
          @dragover.prevent="overWorkspace(ws)"
          @dragleave="leave(`w:${ws.id}`)"
          @drop.prevent="dropOnWorkspace(ws)"
          @dragend="onDragEnd"
          @contextmenu.prevent="toggleMenu({ kind: 'workspace', workspace: ws }, $event)"
        >
          <button
            class="relative flex min-w-0 items-center rounded-lg text-left"
            :class="collapsed ? '' : 'flex-1 gap-2 py-0.5'"
            :title="t('{name} (arrastra para ordenar; clic derecho: más opciones)', { name: ws.name })"
            :aria-label="ws.name"
            :aria-expanded="isOpen(ws.id)"
            :aria-current="isSelected(ws) ? 'true' : undefined"
            :data-drop-target="dropTarget === `w:${ws.id}` ? 'true' : undefined"
            @click="setOpen(ws.id, !isOpen(ws.id))"
          >
            <AppIcon
              v-if="!collapsed"
              name="down"
              :size="14"
              class="shrink-0 text-navy-300 transition-transform"
              :class="isOpen(ws.id) ? '' : '-rotate-90'"
            />
            <WorkspaceTile
              :name="ws.name"
              :logo="store.state.workspaceLogos[ws.id]"
              :size="collapsed ? 'md' : 'sm'"
              :class="isSelected(ws) ? 'bg-sea text-navy-950' : 'bg-navy-700 text-white'"
            />
            <span
              v-if="!collapsed"
              class="min-w-0 flex-1 truncate font-display text-sm font-bold"
              :class="isSelected(ws) ? 'text-white' : 'text-navy-200'"
            >
              {{ ws.name }}
            </span>
            <AppIcon
              v-if="!collapsed && store.outsideHours(ws.id)"
              name="bellOff"
              :size="13"
              class="shrink-0 text-navy-300"
              role="img"
              :aria-label="t('Fuera de su horario: no avisa')"
            />
            <span
              v-if="unreadOfGroup(ws.id) > 0"
              class="rounded-full bg-clay text-center font-bold text-white"
              :class="
                collapsed
                  ? 'absolute -right-1.5 -top-1.5 min-w-[18px] px-1 text-[10px] leading-[18px] ring-2 ring-navy-900'
                  : 'px-1.5 py-0.5 text-[10px]'
              "
              :title="t('{n} sin leer', { n: unreadOfGroup(ws.id) })"
            >
              {{ badgeText(unreadOfGroup(ws.id)) }}
            </span>
          </button>
          <button
            v-if="!collapsed"
            data-sidebar-menu
            class="rounded-lg p-1 text-navy-300 opacity-0 transition hover:bg-navy-600 hover:text-white group-hover:opacity-100 focus:opacity-100"
            :class="{ 'opacity-100': openMenuKey === `w:${ws.id}` }"
            :aria-label="t('Opciones del espacio {name}', { name: ws.name })"
            @click="toggleMenu({ kind: 'workspace', workspace: ws }, $event)"
          >
            <AppIcon name="more" />
          </button>
        </div>

        <ul
          v-if="isOpen(ws.id)"
          class="mt-0.5 space-y-0.5"
          :class="collapsed ? '' : 'pl-2'"
          :aria-label="t('Servicios de {name}', { name: ws.name })"
        >
          <li
            v-for="service in store.servicesOf(ws.id)"
            :key="service.id"
            draggable="true"
            @dragstart="onDragStart($event, 'service', service.id)"
            @dragover.prevent="overService(service)"
            @dragleave="leave(`s:${service.id}`)"
            @drop.prevent="dropOnService(service)"
            @dragend="onDragEnd"
          >
            <div
              data-row
              @contextmenu.prevent="toggleMenu({ kind: 'service', service }, $event)"
              class="group flex items-center rounded-xl py-1.5 transition"
              :class="[
                collapsed ? 'justify-center px-0' : 'gap-3 px-2',
                service.id === store.activeServiceId.value ? 'bg-navy-700 text-white shadow-[inset_3px_0_0_var(--color-sea)]' : 'hover:bg-navy-800',
                dropTarget === `s:${service.id}` ? 'ring-2 ring-sea' : '',
                store.state.drag?.kind === 'service' && store.state.drag.id === service.id ? 'opacity-50' : '',
              ]"
            >
              <button
                class="flex min-w-0 items-center gap-3 text-left"
                :class="[collapsed ? '' : 'flex-1', service.disabled ? 'opacity-50' : '']"
                :data-disabled="service.disabled ? 'true' : undefined"
                :title="collapsed ? t('{name} · {host} (clic derecho: opciones)', { name: service.name, host: host(service.url) }) : undefined"
                :aria-label="collapsed ? service.name : undefined"
                :aria-current="service.id === store.activeServiceId.value ? 'page' : undefined"
                @click="store.selectService(service.id)"
              >
                <span class="relative">
                  <ServiceAvatar :id="service.id" :name="service.name" :catalog-id="service.catalogId" />
                  <span
                    v-if="statusOf(service.id)"
                    class="absolute -bottom-0.5 -right-0.5 size-3 rounded-full ring-2 ring-navy-900"
                    :class="{
                      'bg-sea': statusOf(service.id) === 'loaded',
                      'animate-pulse bg-navy-300': statusOf(service.id) === 'loading',
                      'bg-[#e0664d]': statusOf(service.id) === 'failed',
                    }"
                    :title="
                      statusOf(service.id) === 'failed'
                        ? t('Error de carga')
                        : statusOf(service.id) === 'loading'
                          ? t('Cargando')
                          : t('Cargado en memoria')
                    "
                  />
                  <span
                    v-if="collapsed && unreadOfService(service.id)"
                    class="absolute -right-1.5 -top-1.5 min-w-4 rounded-full bg-sea px-1 text-center text-[9px] font-bold leading-4 text-navy-950 ring-2 ring-navy-900"
                  >
                    {{ unreadOfService(service.id) }}
                  </span>
                </span>
                <template v-if="!collapsed">
                  <span class="min-w-0 flex-1">
                    <span class="flex items-center gap-1 truncate text-sm font-medium">
                      <span class="truncate">{{ service.name }}</span>
                      <AppIcon
                        v-if="service.audioMuted"
                        name="volumeOff"
                        :size="13"
                        class="shrink-0 text-navy-300"
                        role="img"
                        :aria-label="t('Sonido silenciado')"
                      />
                      <AppIcon
                        v-if="service.muted"
                        name="bellOff"
                        :size="13"
                        class="shrink-0 text-navy-300"
                        role="img"
                        :aria-label="t('Notificaciones silenciadas')"
                      />
                    </span>
                    <span class="block truncate text-xs text-navy-300">{{ host(service.url) }}</span>
                  </span>
                  <span
                    v-if="unreadOfService(service.id)"
                    class="rounded-full bg-sea px-1.5 py-0.5 text-[10px] font-bold text-navy-950"
                    :title="t('{n} sin leer', { n: unreadOfService(service.id) ?? '' })"
                  >
                    {{ unreadOfService(service.id) }}
                  </span>
                </template>
              </button>
              <button
                v-if="!collapsed"
                data-sidebar-menu
                class="rounded-lg p-1 text-navy-300 opacity-0 transition hover:bg-navy-600 hover:text-white group-hover:opacity-100 focus:opacity-100"
                :class="{ 'opacity-100': openMenuKey === `s:${service.id}` }"
                :aria-label="t('Opciones de {name}', { name: service.name })"
                @click="toggleMenu({ kind: 'service', service }, $event)"
              >
                <AppIcon name="more" />
              </button>
            </div>
          </li>
          <li v-if="!collapsed && store.servicesOf(ws.id).length === 0">
            <button
              class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-xs text-navy-300 hover:bg-navy-800 hover:text-white"
              @click="emit('addService', ws.id)"
            >
              <AppIcon name="plus" :size="14" />{{ t("Añadir servicio") }}
            </button>
          </li>
        </ul>
      </section>

      <div class="mt-3 space-y-0.5" :class="collapsed ? 'flex flex-col items-center' : ''">
        <button
          class="flex items-center text-sm text-navy-300 hover:text-white"
          :class="collapsed ? 'size-9 justify-center rounded-xl hover:bg-navy-800' : 'w-full gap-2 rounded-lg px-2 py-1.5 hover:bg-navy-800'"
          data-action="add-service"
          :title="t('Añadir servicio')"
          :aria-label="collapsed ? t('Añadir servicio') : undefined"
          @click="emit('addService', null)"
        >
          <AppIcon name="plus" :size="16" /><span v-if="!collapsed">{{ t("Añadir servicio") }}</span>
        </button>
        <button
          class="flex items-center text-sm text-navy-300 hover:text-white"
          :class="collapsed ? 'size-9 justify-center rounded-xl hover:bg-navy-800' : 'w-full gap-2 rounded-lg px-2 py-1.5 hover:bg-navy-800'"
          :title="t('Nuevo espacio de trabajo')"
          :aria-label="t('Nuevo espacio de trabajo')"
          @click="emit('createWorkspace')"
        >
          <AppIcon name="folderPlus" :size="16" /><span v-if="!collapsed">{{ t("Nuevo espacio") }}</span>
        </button>
      </div>
    </div>

    <footer class="flex shrink-0 gap-1 border-t border-navy-700 p-2" :class="collapsed ? 'flex-col items-center' : 'items-center'">
      <button
        data-row
        data-sidebar-menu
        class="flex h-10 shrink-0 items-center justify-center gap-1.5 rounded-xl px-2.5 font-semibold tabular-nums transition"
        :class="[
          focus ? (focus.phase === 'focus' ? 'bg-sea text-navy-950 hover:bg-sea/90' : 'bg-navy-700 text-white hover:bg-navy-600') : 'text-navy-300 hover:bg-navy-700 hover:text-white',
          collapsed ? 'w-10 px-0 text-[11px]' : 'min-w-10 text-sm',
        ]"
        :title="focusTitle"
        :aria-label="t('Pomodoro')"
        :aria-expanded="openMenuKey === 'focus'"
        data-action="focus"
        @click="toggleMenu({ kind: 'focus' }, $event)"
      >
        <AppIcon v-if="!focus || !collapsed" name="timer" />
        <span v-if="focus">{{ collapsed ? `${focusMinutesLeft}′` : focusLeft }}</span>
      </button>
      <button
        class="relative flex size-10 shrink-0 items-center justify-center rounded-xl text-navy-300 transition hover:bg-navy-700 hover:text-white"
        :title="t('Recordatorios')"
        :aria-label="t('Recordatorios')"
        data-action="reminders"
        @click="store.state.remindersOpen = true"
      >
        <AppIcon name="checklist" />
        <span
          v-if="store.dueReminders.value.length"
          class="absolute -right-0.5 -top-0.5 min-w-4 rounded-full bg-clay px-1 text-center text-[9px] font-bold leading-4 text-white ring-2 ring-navy-900"
          :title="t('{n} pendientes', { n: store.dueReminders.value.length })"
        >
          {{ store.dueReminders.value.length }}
        </span>
      </button>
      <span v-if="!collapsed" class="flex-1" />
      <button
        class="flex size-10 shrink-0 items-center justify-center rounded-xl transition"
        :class="store.state.config?.doNotDisturb ? 'bg-clay/90 text-white hover:bg-clay' : 'text-navy-300 hover:bg-navy-700 hover:text-white'"
        :title="store.state.config?.doNotDisturb ? t('No molestar: activado. Las notificaciones están silenciadas.') : t('No molestar: desactivado')"
        :aria-label="t('No molestar')"
        :aria-pressed="store.state.config?.doNotDisturb ? 'true' : 'false'"
        @click="store.setDoNotDisturb(!store.state.config?.doNotDisturb)"
      >
        <AppIcon :name="store.state.config?.doNotDisturb ? 'bellOff' : 'bell'" />
      </button>
      <button
        v-if="store.state.lock.enabled"
        class="flex size-10 shrink-0 items-center justify-center rounded-xl text-navy-300 transition hover:bg-navy-700 hover:text-white"
        :title="t('Bloquear Portelo')"
        :aria-label="t('Bloquear Portelo')"
        data-action="lock"
        @click="store.lock()"
      >
        <AppIcon name="lock" />
      </button>
      <button
        class="flex size-10 shrink-0 items-center justify-center rounded-xl text-navy-300 transition hover:bg-navy-700 hover:text-white"
        :title="t('Ajustes')"
        :aria-label="t('Ajustes')"
        @click="emit('settings')"
      >
        <AppIcon name="settings" />
      </button>
    </footer>

    <div
      v-if="menu"
      data-sidebar-menu
      class="fixed z-30 w-60 overflow-hidden rounded-xl bg-surface surface py-1 text-sm text-ink shadow-xl ring-1 ring-navy-900/10"
      :style="{ left: `${menu.left}px`, top: `${menu.top}px` }"
      role="menu"
    >
      <template v-if="menuWorkspace">
        <div class="truncate border-b border-mist-200 px-3 pb-2 pt-1.5 font-medium text-navy-900">{{ menuWorkspace.name }}</div>
        <button class="menu-item" role="menuitem" @click="menuAction(() => emit('addService', menuWorkspace!.id))">
          <AppIcon name="plus" :size="16" /> {{ t("Añadir servicio") }}
        </button>
        <button class="menu-item" role="menuitem" @click="menuAction(() => emit('editWorkspace', menuWorkspace!))">
          <AppIcon name="edit" :size="16" /> {{ t("Editar") }}
        </button>
        <button
          class="menu-item"
          role="menuitem"
          :disabled="store.workspaces.value[0]?.id === menuWorkspace.id"
          @click="menuAction(() => store.moveWorkspace(menuWorkspace!.id, -1))"
        >
          <AppIcon name="up" :size="16" /> {{ t("Subir") }}
        </button>
        <button
          class="menu-item"
          role="menuitem"
          :disabled="store.workspaces.value.at(-1)?.id === menuWorkspace.id"
          @click="menuAction(() => store.moveWorkspace(menuWorkspace!.id, 1))"
        >
          <AppIcon name="down" :size="16" /> {{ t("Bajar") }}
        </button>
        <button
          class="menu-item text-clay"
          role="menuitem"
          :disabled="store.workspaces.value.length <= 1"
          :title="store.workspaces.value.length <= 1 ? t('Debe quedar al menos un espacio') : ''"
          @click="menuAction(() => emit('removeWorkspace', menuWorkspace!))"
        >
          <AppIcon name="trash" :size="16" /> {{ t("Eliminar…") }}
        </button>
      </template>
      <template v-else-if="menu.kind === 'focus'">
        <div class="border-b border-mist-200 px-3 pb-2 pt-1.5" data-focus-status>
          <template v-if="focus">
            <div class="font-medium text-navy-900">{{ focus.phase === "focus" ? t("Concentración") : t("Descanso") }}</div>
            <div class="font-display text-2xl font-bold tabular-nums text-navy-900">{{ focusLeft }}</div>
          </template>
          <template v-else>
            <div class="font-medium text-navy-900">{{ t("Pomodoro") }}</div>
            <div class="text-xs text-mist-400">
              {{
                t("{focus} min de concentración y {pause} min de descanso", {
                  focus: store.state.config?.focusMinutes ?? 25,
                  pause: store.state.config?.breakMinutes ?? 5,
                })
              }}
            </div>
          </template>
        </div>
        <button v-if="!focus" class="menu-item" role="menuitem" @click="menuAction(() => store.startFocus())">
          <AppIcon name="play" :size="16" /> {{ t("Empezar a concentrarme") }}
        </button>
        <template v-else-if="focus.phase === 'focus'">
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.endFocusPhase(false))">
            <AppIcon name="skip" :size="16" /> {{ t("Pasar al descanso") }}
          </button>
          <button class="menu-item" role="menuitem" @click="menuAction(() => store.endFocusPhase(true))">
            <AppIcon name="stop" :size="16" /> {{ t("Parar") }}
          </button>
        </template>
        <button v-else class="menu-item" role="menuitem" @click="menuAction(() => store.endFocusPhase(true))">
          <AppIcon name="stop" :size="16" /> {{ t("Terminar el descanso") }}
        </button>
        <p class="border-t border-mist-200 px-3 pb-1.5 pt-2 text-xs text-mist-400">
          {{
            focusExceptions.length
              ? t("Durante la concentración solo avisan: {names}.", { names: focusExceptions.map((s) => s.name).join(", ") })
              : t("Durante la concentración no avisa ningún servicio. Para que alguno pueda, usa «Avisar durante la concentración» en su menú.")
          }}
        </p>
      </template>
      <template v-else-if="menuService">
        <div v-if="collapsed" class="border-b border-mist-200 px-3 pb-2 pt-1.5">
          <div class="truncate font-medium text-navy-900">{{ menuService.name }}</div>
          <div class="truncate text-xs text-mist-400">{{ host(menuService.url) }}</div>
        </div>
        <button class="menu-item" role="menuitem" @click="menuAction(() => emit('editService', menuService!))">
          <AppIcon name="edit" :size="16" /> {{ t("Editar") }}
        </button>
        <button class="menu-item" role="menuitem" data-action="duplicate-service" @click="menuAction(() => store.duplicateService(menuService!.id))">
          <AppIcon name="copy" :size="16" /> {{ t("Duplicar") }}
        </button>
        <button class="menu-item" role="menuitem" @click="menuAction(() => store.moveService(menuService!.id, -1))">
          <AppIcon name="up" :size="16" /> {{ t("Subir") }}
        </button>
        <button class="menu-item" role="menuitem" @click="menuAction(() => store.moveService(menuService!.id, 1))">
          <AppIcon name="down" :size="16" /> {{ t("Bajar") }}
        </button>
        <button class="menu-item" role="menuitem" @click="menuAction(() => store.setMuted(menuService!.id, !menuService!.muted))">
          <AppIcon :name="menuService.muted ? 'bell' : 'bellOff'" :size="16" />
          {{ menuService.muted ? t("Activar notificaciones") : t("Silenciar notificaciones") }}
        </button>
        <button
          class="menu-item"
          role="menuitemcheckbox"
          :aria-checked="menuService.notifyDuringFocus ? 'true' : 'false'"
          :title="t('Sus notificaciones se muestran aunque estés en un pomodoro')"
          data-action="notify-during-focus"
          @click="menuAction(() => store.setNotifyDuringFocus(menuService!.id, !menuService!.notifyDuringFocus))"
        >
          <AppIcon name="timer" :size="16" />
          <span class="flex-1 text-left">{{ t("Avisar durante la concentración") }}</span>
          <AppIcon v-if="menuService.notifyDuringFocus" name="check" :size="14" class="text-sea-deep" />
        </button>
        <button class="menu-item" role="menuitem" @click="menuAction(() => store.setAudioMuted(menuService!.id, !menuService!.audioMuted))">
          <AppIcon :name="menuService.audioMuted ? 'volume' : 'volumeOff'" :size="16" />
          {{ menuService.audioMuted ? t("Activar sonido") : t("Silenciar sonido") }}
        </button>
        <button
          class="menu-item"
          role="menuitemcheckbox"
          :aria-checked="menuService.keepLoaded ? 'true' : 'false'"
          :title="t('No se descarga aunque pase tiempo sin usarlo, así sigue avisando')"
          @click="menuAction(() => store.setKeepLoaded(menuService!.id, !menuService!.keepLoaded))"
        >
          <AppIcon name="pin" :size="16" />
          <span class="flex-1 text-left">{{ t("Mantener siempre cargado") }}</span>
          <AppIcon v-if="menuService.keepLoaded" name="check" :size="14" class="text-sea-deep" />
        </button>
        <button v-if="statusOf(menuService.id)" class="menu-item" role="menuitem" @click="menuAction(() => store.unload(menuService!.id))">
          <AppIcon name="power" :size="16" /> {{ t("Descargar vista") }}
        </button>
        <button
          class="menu-item"
          role="menuitem"
          :title="menuService.disabled ? undefined : t('Deja de cargarse y de avisar, sin perder la sesión')"
          @click="menuAction(() => store.setDisabled(menuService!.id, !menuService!.disabled))"
        >
          <AppIcon name="block" :size="16" /> {{ menuService.disabled ? t("Activar servicio") : t("Desactivar servicio") }}
        </button>
        <button
          v-if="!menuService.disabled"
          class="menu-item"
          role="menuitem"
          :title="t('Cierra la sesión y borra cookies, caché y datos guardados de este servicio')"
          data-action="clear-service-data"
          @click="menuAction(() => emit('clearServiceData', menuService!))"
        >
          <AppIcon name="eraser" :size="16" /> {{ t("Borrar datos…") }}
        </button>
        <button class="menu-item text-clay" role="menuitem" @click="menuAction(() => emit('removeService', menuService!))">
          <AppIcon name="trash" :size="16" /> {{ t("Eliminar…") }}
        </button>
      </template>
    </div>
  </aside>
</template>

<style scoped>
@reference "../style.css";

.menu-item {
  @apply flex w-full items-center gap-2.5 px-3 py-2 text-left hover:bg-mist-100 disabled:cursor-not-allowed disabled:text-mist-400 disabled:hover:bg-transparent;
}
</style>
