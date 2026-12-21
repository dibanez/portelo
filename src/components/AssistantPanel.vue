<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { api } from "../lib/api";
import { ACCESS_OPTIONS, accessOf, assistant } from "../lib/assistant";
import { t } from "../lib/i18n";
import { errorMessage } from "../lib/messages";
import { availableActions, type QuickAction } from "../lib/quickActions";
import { store } from "../lib/store";
import type { AiAccess } from "../lib/types";
import AiProviders from "./AiProviders.vue";
import AppIcon from "./AppIcon.vue";
import MarkdownText from "./MarkdownText.vue";
import ExternalAgents from "./ExternalAgents.vue";

const service = store.activeService;
const conversation = computed(() => assistant.conversation(service.value?.id ?? null));
const providers = computed(() => store.state.config?.ai?.providers ?? []);
const selectedProvider = computed(
  () => providers.value.find((p) => p.id === store.state.config?.ai?.selectedProvider) ?? providers.value[0] ?? null,
);
const access = computed(() => accessOf(service.value));
const view = ref<"chat" | "providers" | "agents">(providers.value.length ? "chat" : "providers");
const draft = ref("");
const input = ref<HTMLTextAreaElement | null>(null);
const log = ref<HTMLElement | null>(null);

const shownItems = computed(() => conversation.value.items.filter((i) => !(i.kind === "approval" && i.answered)));

function send(text = draft.value) {
  if (!text.trim() || conversation.value.busy || !selectedProvider.value) return;
  if (text === draft.value) draft.value = "";
  void assistant.send(service.value ?? null, text, selection.value || undefined);
  if (selection.value) ignoredSelection = selection.value;
  selection.value = "";
}

// Text selected in the page, offered as context for the next message.
const selection = ref("");
let ignoredSelection = "";

async function readSelection() {
  const current = service.value;
  if (!current || access.value === "off" || store.state.views[current.id]?.state !== "loaded") {
    selection.value = "";
    return;
  }
  try {
    const result = (await api.aiPageTool(current.id, "selection", {})) as { selection?: string } | null;
    const text = result?.selection?.trim() ?? "";
    if (service.value?.id !== current.id) return;
    selection.value = text && text !== ignoredSelection ? text : "";
    if (!text) ignoredSelection = "";
  } catch {
    selection.value = "";
  }
}

function dropSelection() {
  ignoredSelection = selection.value;
  selection.value = "";
  input.value?.focus();
}

const quickActions = computed(() => (service.value ? availableActions(access.value, !!selection.value) : []));

function runAction(action: QuickAction) {
  send(action.prompt());
}

// Instructions the user gives the assistant for this service.
const editingInstructions = ref(false);
const instructionsDraft = ref("");
const instructionsError = ref("");
const hasInstructions = computed(() => !!service.value?.aiInstructions);

function editInstructions() {
  instructionsDraft.value = service.value?.aiInstructions ?? "";
  instructionsError.value = "";
  editingInstructions.value = !editingInstructions.value;
}

async function saveInstructions() {
  if (!service.value) return;
  try {
    await store.setAiInstructions(service.value.id, instructionsDraft.value);
    editingInstructions.value = false;
  } catch (error) {
    instructionsError.value = errorMessage(error);
  }
}

// Width of the panel, dragged from its left edge and remembered.
const WIDTH_KEY = "portelo.assistantWidth";
const DEFAULT_WIDTH = 380;
const MIN_WIDTH = 300;

function clampWidth(value: number) {
  const max = Math.max(MIN_WIDTH, Math.min(900, window.innerWidth - 520));
  return Math.round(Math.min(Math.max(value, MIN_WIDTH), max));
}

const width = ref(clampWidth(Number(localStorage.getItem(WIDTH_KEY)) || DEFAULT_WIDTH));
const resizing = ref(false);

function saveWidth() {
  localStorage.setItem(WIDTH_KEY, String(width.value));
}

function startResize(event: PointerEvent) {
  if (event.button !== 0) return;
  event.preventDefault();
  const handle = event.currentTarget as HTMLElement;
  handle.setPointerCapture(event.pointerId);
  const startX = event.clientX;
  const startWidth = width.value;
  resizing.value = true;
  const move = (e: PointerEvent) => (width.value = clampWidth(startWidth + startX - e.clientX));
  const end = () => {
    resizing.value = false;
    handle.removeEventListener("pointermove", move);
    handle.removeEventListener("pointerup", end);
    handle.removeEventListener("pointercancel", end);
    saveWidth();
  };
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
}

function resizeWithKeys(event: KeyboardEvent) {
  const step = event.shiftKey ? 80 : 20;
  if (event.key === "ArrowLeft") width.value = clampWidth(width.value + step);
  else if (event.key === "ArrowRight") width.value = clampWidth(width.value - step);
  else if (event.key === "Home") width.value = clampWidth(DEFAULT_WIDTH);
  else return;
  event.preventDefault();
  saveWidth();
}

function resetWidth() {
  width.value = clampWidth(DEFAULT_WIDTH);
  saveWidth();
}

function onWindowResize() {
  width.value = clampWidth(width.value);
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    send();
  }
}

function setAccess(event: Event) {
  if (!service.value) return;
  void store.setAiAccess(service.value.id, (event.target as HTMLSelectElement).value as AiAccess);
}

function selectProvider(event: Event) {
  void store.selectAiProvider((event.target as HTMLSelectElement).value);
}

const copied = ref("");

function copyAnswer(text: string, event: MouseEvent) {
  (event.currentTarget as HTMLElement).blur();
  void navigator.clipboard.writeText(text).then(() => {
    copied.value = text;
    setTimeout(() => {
      if (copied.value === text) copied.value = "";
    }, 1500);
  });
}

const STATE_ICONS = { running: "timer", done: "check", failed: "alert", denied: "block" } as const;

// Keeps the newest message in view while the answer is written.
watch(
  () => {
    const items = conversation.value.items;
    const last = items[items.length - 1];
    return [items.length, last && last.kind === "assistant" ? last.text.length : 0];
  },
  async () => {
    await nextTick();
    log.value?.scrollTo({ top: log.value.scrollHeight });
  },
);

watch(
  () => providers.value.length,
  (count, before) => {
    if (count && !before) view.value = "chat";
  },
);

watch(
  () => [service.value?.id, access.value],
  () => {
    editingInstructions.value = false;
    ignoredSelection = "";
  },
);

// The selection is read again when the service, its access or its page change.
watch(
  () => [service.value?.id, access.value, service.value ? store.state.views[service.value.id]?.state : null],
  () => void readSelection(),
);

onMounted(() => {
  void assistant.loadKeys();
  void readSelection();
  input.value?.focus();
  window.addEventListener("resize", onWindowResize);
});

onBeforeUnmount(() => window.removeEventListener("resize", onWindowResize));
</script>

<template>
  <aside
    class="surface relative flex shrink-0 flex-col border-l border-mist-200 bg-surface"
    :style="{ width: `${width}px` }"
    :aria-label="t('Asistente de IA')"
  >
    <div
      class="resize-handle"
      :class="{ 'is-active': resizing }"
      role="separator"
      aria-orientation="vertical"
      tabindex="0"
      :aria-valuenow="width"
      :aria-valuemin="MIN_WIDTH"
      :aria-label="t('Ancho del asistente')"
      :title="t('Arrastra para cambiar el ancho; doble clic para el ancho normal')"
      data-action="assistant-resize"
      @pointerdown="startResize"
      @dblclick="resetWidth"
      @keydown="resizeWithKeys"
    />
    <header class="flex h-14 shrink-0 items-center gap-2 border-b border-mist-200 px-3">
      <AppIcon name="sparkle" class="text-sea-deep" />
      <h2 class="flex-1 text-sm font-semibold text-navy-900">{{ view === "agents" ? t("Agentes externos") : t("Asistente") }}</h2>
      <button
        v-if="view === 'chat' && conversation.items.length"
        class="panel-btn"
        :disabled="conversation.busy"
        :title="t('Empezar otra conversación')"
        :aria-label="t('Empezar otra conversación')"
        @click="assistant.clear(service?.id ?? null)"
      >
        <AppIcon name="eraser" />
      </button>
      <button
        class="panel-btn"
        :class="view === 'agents' ? 'bg-mist-100 text-navy-900' : ''"
        :title="t('Agentes externos (MCP)')"
        :aria-label="t('Agentes externos (MCP)')"
        :aria-pressed="view === 'agents'"
        data-action="external-agents"
        @click="view = view === 'agents' ? 'chat' : 'agents'"
      >
        <AppIcon name="plug" />
      </button>
      <button
        class="panel-btn"
        :class="view === 'providers' ? 'bg-mist-100 text-navy-900' : ''"
        :title="t('Proveedores de IA')"
        :aria-label="t('Proveedores de IA')"
        :aria-pressed="view === 'providers'"
        @click="view = view === 'providers' ? 'chat' : 'providers'"
      >
        <AppIcon name="settings" />
      </button>
      <button class="panel-btn" :title="t('Cerrar el asistente (Ctrl+J)')" :aria-label="t('Cerrar el asistente')" @click="store.state.assistantOpen = false">
        <AppIcon name="close" />
      </button>
    </header>

    <AiProviders v-if="view === 'providers'" @done="view = 'chat'" />
    <ExternalAgents v-else-if="view === 'agents'" />

    <template v-else>
      <div class="space-y-2 border-b border-mist-200 px-3 py-2.5 text-xs">
        <label v-if="providers.length > 1" class="flex items-center gap-2">
          <span class="w-16 shrink-0 text-mist-400">{{ t("Modelo") }}</span>
          <select class="field" :value="selectedProvider?.id" @change="selectProvider">
            <option v-for="provider in providers" :key="provider.id" :value="provider.id">
              {{ provider.name }} · {{ provider.model }}
            </option>
          </select>
        </label>
        <div v-else-if="selectedProvider" class="flex items-center gap-2">
          <span class="w-16 shrink-0 text-mist-400">{{ t("Modelo") }}</span>
          <span class="truncate text-navy-800">{{ selectedProvider.name }} · {{ selectedProvider.model }}</span>
        </div>
        <label v-if="service" class="flex items-center gap-2">
          <span class="w-16 shrink-0 truncate text-mist-400" :title="service.name">{{ service.name }}</span>
          <select class="field" :value="access" data-field="ai-access" @change="setAccess">
            <option v-for="option in ACCESS_OPTIONS" :key="option.value" :value="option.value">{{ t(option.label) }}</option>
          </select>
        </label>
        <div v-if="service" class="flex items-center gap-2">
          <span class="w-16 shrink-0" />
          <button
            type="button"
            class="flex min-w-0 items-center gap-1 rounded-md py-0.5 text-sea-deep hover:underline"
            :aria-expanded="editingInstructions"
            data-action="assistant-instructions"
            @click="editInstructions"
          >
            <AppIcon name="edit" :size="13" class="shrink-0" />
            <span class="truncate">{{ hasInstructions ? t("Editar las instrucciones") : t("Añadir instrucciones") }}</span>
          </button>
        </div>
        <form v-if="service && editingInstructions" class="space-y-2" @submit.prevent="saveInstructions">
          <textarea
            v-model="instructionsDraft"
            rows="4"
            maxlength="4000"
            class="field w-full resize-y py-1.5 pr-2 leading-relaxed"
            :placeholder="t('Por ejemplo: contesta en tono formal y firma como Ana.')"
            :aria-label="t('Instrucciones para el asistente en {name}', { name: service.name })"
            data-field="ai-instructions"
          />
          <p class="text-mist-400">{{ t("El asistente las tendrá en cuenta en cada conversación de {name}.", { name: service.name }) }}</p>
          <p v-if="instructionsError" class="text-clay" role="alert">{{ instructionsError }}</p>
          <div class="flex justify-end gap-2">
            <button type="button" class="rounded-lg px-2.5 py-1 font-semibold text-navy-700 hover:bg-mist-100" @click="editingInstructions = false">
              {{ t("Cancelar") }}
            </button>
            <button type="submit" class="rounded-lg bg-sea-deep px-2.5 py-1 font-semibold text-white hover:bg-sea-deeper">{{ t("Guardar") }}</button>
          </div>
        </form>
        <p v-if="access === 'auto'" class="rounded-lg bg-clay/10 px-2 py-1.5 text-clay">
          {{ t("Actuará sin preguntarte. Una página puede contener instrucciones escritas para engañar al asistente: úsalo solo en servicios de confianza.") }}
        </p>
      </div>

      <div ref="log" class="flex-1 space-y-3 overflow-y-auto px-3 py-3 text-sm" aria-live="polite">
        <div v-if="!selectedProvider" class="mt-8 text-center text-slate">
          <p>{{ t("Conecta una IA para empezar: un servicio en la nube con tu clave o un modelo local con Ollama.") }}</p>
          <button class="mt-3 rounded-[10px] bg-sea-deep px-3 py-2 text-sm font-semibold text-white hover:bg-sea-deeper" @click="view = 'providers'">
            {{ t("Añadir proveedor") }}
          </button>
        </div>
        <div v-else-if="!conversation.items.length" class="mt-8 text-center text-slate">
          <p>
            {{
              service && access !== "off"
                ? t("Pregunta sobre lo que tienes abierto en {name} o pídele que haga algo en la página.", { name: service.name })
                : t("Pregunta lo que quieras.")
            }}
          </p>
          <div v-if="quickActions.length" class="mt-4 flex flex-wrap justify-center gap-1.5">
            <button
              v-for="action in quickActions"
              :key="action.id"
              type="button"
              class="chip"
              :data-quick-action="action.id"
              @click="runAction(action)"
            >
              {{ t(action.label) }}
            </button>
          </div>
        </div>

        <template v-for="(item, index) in shownItems" :key="index">
          <div v-if="item.kind === 'user'" class="ml-8 rounded-2xl rounded-br-md bg-sea-foam px-3 py-2 text-navy-900">
            <p v-if="item.quote" class="mb-1.5 line-clamp-3 border-l-2 border-sea/50 pl-2 text-xs text-slate">{{ item.quote }}</p>
            <p class="whitespace-pre-wrap break-words">{{ item.text }}</p>
          </div>
          <div v-else-if="item.kind === 'assistant'" class="group/answer relative text-navy-900">
            <MarkdownText :text="item.text" :service-id="service?.id ?? null">
              <span v-if="item.streaming" class="inline-block h-3.5 w-1.5 animate-pulse bg-sea-deep align-middle" />
            </MarkdownText>
            <button
              v-if="!item.streaming && item.text"
              type="button"
              class="copy-answer"
              :title="t('Copiar la respuesta')"
              :aria-label="t('Copiar la respuesta')"
              @click="copyAnswer(item.text, $event)"
            >
              <AppIcon :name="copied === item.text ? 'check' : 'copy'" :size="14" />
            </button>
          </div>
          <div v-else-if="item.kind === 'tool'" class="flex items-start gap-1.5 text-xs" :class="item.state === 'failed' || item.state === 'denied' ? 'text-clay' : 'text-mist-400'">
            <AppIcon :name="STATE_ICONS[item.state]" :size="14" class="mt-px shrink-0" />
            <span>
              {{ item.label }}
              <template v-if="item.state === 'denied'"> — {{ t("no permitido") }}</template>
              <span v-if="item.detail" class="block opacity-80">{{ item.detail }}</span>
            </span>
          </div>
          <div v-else-if="item.kind === 'approval'" class="rounded-xl border border-sea/40 bg-sea-foam/50 p-3" role="group" :aria-label="t('Acción pendiente')">
            <p class="text-xs text-mist-400">{{ t("El asistente quiere:") }}</p>
            <p class="mt-0.5 max-h-48 overflow-y-auto whitespace-pre-wrap break-words font-medium text-navy-900">{{ item.label }}</p>
            <div class="mt-2 flex gap-2">
              <button class="rounded-lg bg-sea-deep px-3 py-1.5 text-xs font-semibold text-white hover:bg-sea-deeper" @click="assistant.answer(item.id, true)">
                {{ t("Permitir") }}
              </button>
              <button class="rounded-lg px-3 py-1.5 text-xs font-semibold text-navy-700 ring-1 ring-mist-200 hover:bg-mist-100" @click="assistant.answer(item.id, false)">
                {{ t("Rechazar") }}
              </button>
            </div>
          </div>
          <div v-else-if="item.kind === 'error'" class="flex items-start gap-1.5 rounded-xl bg-clay/10 px-3 py-2 text-xs text-clay" role="alert">
            <AppIcon name="alert" :size="14" class="mt-px shrink-0" />
            <span>
              {{ item.text }}
              <span v-if="item.detail" class="mt-0.5 block break-words opacity-80">{{ item.detail }}</span>
            </span>
          </div>
          <p v-else class="text-center text-xs text-mist-400">{{ item.text }}</p>
        </template>
      </div>

      <form class="border-t border-mist-200 p-3" @submit.prevent="send()">
        <div v-if="selection" class="mb-2 flex items-start gap-2 rounded-lg bg-mist-100 px-2 py-1.5 text-xs" data-field="assistant-selection">
          <span class="min-w-0 flex-1">
            <span class="font-semibold text-navy-800">{{ t("Texto seleccionado") }}</span>
            <span class="mt-0.5 line-clamp-2 block text-slate">{{ selection }}</span>
          </span>
          <button type="button" class="rounded p-0.5 text-mist-400 hover:text-navy-900" :title="t('No usar la selección')" :aria-label="t('No usar la selección')" @click="dropSelection">
            <AppIcon name="close" :size="14" />
          </button>
        </div>
        <div v-if="selection && conversation.items.length && !conversation.busy" class="mb-2 flex flex-wrap gap-1.5">
          <button
            v-for="action in quickActions.filter((a) => a.needs === 'selection')"
            :key="action.id"
            type="button"
            class="chip"
            :data-quick-action="action.id"
            @click="runAction(action)"
          >
            {{ t(action.label) }}
          </button>
        </div>
        <div class="flex items-end gap-2 rounded-xl border border-mist-200 bg-surface px-2 py-1.5 focus-within:border-sea focus-within:ring-2 focus-within:ring-sea/30">
          <textarea
            ref="input"
            v-model="draft"
            rows="2"
            class="composer max-h-40 min-h-[2.5rem] flex-1 resize-none bg-transparent px-1 py-1 text-sm text-navy-900 outline-none placeholder:text-mist-400"
            :placeholder="t('Escribe al asistente…')"
            :aria-label="t('Mensaje para el asistente')"
            :disabled="!selectedProvider"
            data-field="assistant-input"
            @keydown="onKeydown"
            @focus="readSelection"
          />
          <button
            v-if="conversation.busy"
            type="button"
            class="rounded-lg p-2 text-clay hover:bg-clay/10"
            :title="t('Detener')"
            :aria-label="t('Detener')"
            @click="assistant.stop(service?.id ?? null)"
          >
            <AppIcon name="stop" />
          </button>
          <button
            v-else
            type="submit"
            class="rounded-lg p-2 text-sea-deep hover:bg-sea-foam disabled:text-mist-200 disabled:hover:bg-transparent"
            :disabled="!draft.trim() || !selectedProvider"
            :title="t('Enviar (Intro)')"
            :aria-label="t('Enviar')"
          >
            <AppIcon name="send" />
          </button>
        </div>
      </form>
    </template>
  </aside>
</template>

<style scoped>
@reference "../style.css";

.panel-btn {
  @apply rounded-lg p-2 text-navy-700 hover:bg-mist-100 hover:text-navy-900 disabled:cursor-not-allowed disabled:text-mist-200 disabled:hover:bg-transparent;
}

/* A strip over the left border; it is wider than it looks. */
.resize-handle {
  @apply absolute inset-y-0 -left-1 z-10 w-2 cursor-col-resize touch-none outline-none;
}

.resize-handle::after {
  content: "";
  @apply absolute inset-y-0 left-[3px] w-0.5 bg-transparent transition-colors;
}

.resize-handle:hover::after,
.resize-handle.is-active::after,
.resize-handle:focus-visible::after {
  @apply bg-sea;
}

.chip {
  @apply rounded-full bg-surface px-3 py-1 text-xs font-medium text-navy-800 ring-1 ring-mist-200 hover:bg-sea-foam hover:ring-sea/40;
}

.copy-answer {
  @apply absolute -bottom-1 -right-1 rounded-md p-1 text-mist-400 opacity-0 transition-opacity group-hover/answer:opacity-100 hover:bg-mist-100 hover:text-navy-900 focus-visible:opacity-100;
}

/* The box around it shows the focus. */
.composer:focus-visible {
  outline: none;
}

.field {
  @apply min-w-0 flex-1 rounded-lg border border-mist-200 bg-surface py-1 pr-8 pl-2 text-xs text-navy-800 outline-none focus:border-sea focus:ring-2 focus:ring-sea/30;
}
</style>
