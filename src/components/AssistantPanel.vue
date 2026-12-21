<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { accessOf, assistant } from "../lib/assistant";
import { N_, t } from "../lib/i18n";
import { store } from "../lib/store";
import type { AiAccess } from "../lib/types";
import AiProviders from "./AiProviders.vue";
import AppIcon from "./AppIcon.vue";

const service = store.activeService;
const conversation = computed(() => assistant.conversation(service.value?.id ?? null));
const providers = computed(() => store.state.config?.ai?.providers ?? []);
const selectedProvider = computed(
  () => providers.value.find((p) => p.id === store.state.config?.ai?.selectedProvider) ?? providers.value[0] ?? null,
);
const access = computed(() => accessOf(service.value));
const view = ref<"chat" | "providers">(providers.value.length ? "chat" : "providers");
const draft = ref("");
const input = ref<HTMLTextAreaElement | null>(null);
const log = ref<HTMLElement | null>(null);

const ACCESS_OPTIONS: { value: AiAccess; label: string }[] = [
  { value: "off", label: N_("Sin acceso a la página") },
  { value: "read", label: N_("Solo leer la página") },
  { value: "ask", label: N_("Leer y actuar si lo apruebo") },
  { value: "auto", label: N_("Leer y actuar sin preguntar") },
];

const shownItems = computed(() => conversation.value.items.filter((i) => !(i.kind === "approval" && i.answered)));

function send() {
  const text = draft.value;
  if (!text.trim() || conversation.value.busy || !selectedProvider.value) return;
  draft.value = "";
  void assistant.send(service.value ?? null, text);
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

onMounted(() => {
  void assistant.loadKeys();
  input.value?.focus();
});
</script>

<template>
  <aside class="surface flex w-[380px] shrink-0 flex-col border-l border-mist-200 bg-surface" :aria-label="t('Asistente de IA')">
    <header class="flex h-14 shrink-0 items-center gap-2 border-b border-mist-200 px-3">
      <AppIcon name="sparkle" class="text-sea-deep" />
      <h2 class="flex-1 text-sm font-semibold text-navy-900">{{ t("Asistente") }}</h2>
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
        <p v-else-if="!conversation.items.length" class="mt-8 text-center text-slate">
          {{
            service && access !== "off"
              ? t("Pregunta sobre lo que tienes abierto en {name} o pídele que haga algo en la página.", { name: service.name })
              : t("Pregunta lo que quieras.")
          }}
        </p>

        <template v-for="(item, index) in shownItems" :key="index">
          <div v-if="item.kind === 'user'" class="ml-8 whitespace-pre-wrap rounded-2xl rounded-br-md bg-sea-foam px-3 py-2 text-navy-900">
            {{ item.text }}
          </div>
          <div v-else-if="item.kind === 'assistant'" class="whitespace-pre-wrap break-words text-navy-900">
            {{ item.text }}<span v-if="item.streaming" class="ml-0.5 inline-block h-3.5 w-1.5 animate-pulse bg-sea-deep align-middle" />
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
            <p class="mt-0.5 font-medium text-navy-900">{{ item.label }}</p>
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

      <form class="border-t border-mist-200 p-3" @submit.prevent="send">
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

/* The box around it shows the focus. */
.composer:focus-visible {
  outline: none;
}

.field {
  @apply min-w-0 flex-1 rounded-lg border border-mist-200 bg-surface py-1 pr-8 pl-2 text-xs text-navy-800 outline-none focus:border-sea focus:ring-2 focus:ring-sea/30;
}
</style>
