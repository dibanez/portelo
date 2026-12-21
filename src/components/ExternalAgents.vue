<script setup lang="ts">
import type { UnlistenFn } from "@tauri-apps/api/event";
import { computed, onMounted, onUnmounted, ref } from "vue";
import { ACCESS_OPTIONS, accessOf } from "../lib/assistant";
import { api, onMcpActivity } from "../lib/api";
import { localeTag, t } from "../lib/i18n";
import { activityLabel, claudeCodeCommand, DEFAULT_MCP_PORT, mcpUrl, OUTCOME_LABELS, validPort } from "../lib/mcp";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { AiAccess, McpActivity, McpStatus, Service } from "../lib/types";
import AppIcon from "./AppIcon.vue";

const settings = computed(() => store.state.config?.mcp ?? { enabled: false, port: DEFAULT_MCP_PORT });
const services = computed(() => (store.state.config?.services ?? []).filter((s) => !s.disabled));
const status = ref<McpStatus | null>(null);
const activity = ref<McpActivity[]>([]);
const port = ref(settings.value.port);
const showToken = ref(false);
const copied = ref<"token" | "command" | "url" | null>(null);
const error = ref("");
const busy = ref(false);

const url = computed(() => (status.value?.port ? mcpUrl(status.value.port) : ""));
const command = computed(() => (status.value?.port ? claudeCodeCommand(status.value.port, status.value.token) : ""));
const maskedToken = computed(() => (status.value ? status.value.token.slice(0, 6) + "•".repeat(18) : ""));
/** The command as shown: its token stays hidden like the token's own field. */
const shownCommand = computed(() =>
  status.value?.port ? claudeCodeCommand(status.value.port, showToken.value ? status.value.token : maskedToken.value) : "",
);
const portChanged = computed(() => port.value !== settings.value.port);

async function refresh() {
  try {
    status.value = await api.mcpStatus();
  } catch (e) {
    error.value = errorMessage(e);
  }
}

async function apply(enabled: boolean) {
  if (!validPort(port.value)) {
    error.value = t("El puerto tiene que estar entre {min} y {max}.", { min: 1024, max: 65535 });
    return;
  }
  busy.value = true;
  error.value = "";
  try {
    await store.setMcpSettings(enabled, port.value);
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
  await refresh();
}

async function regenerate() {
  try {
    status.value = await api.regenerateMcpToken();
    copied.value = null;
  } catch (e) {
    error.value = errorMessage(e);
  }
}

async function copy(what: "token" | "command" | "url") {
  const text = what === "token" ? status.value?.token : what === "command" ? command.value : url.value;
  if (!text) return;
  await navigator.clipboard.writeText(text);
  copied.value = what;
}

function setAccess(service: Service, event: Event) {
  void store.setAiAccess(service.id, (event.target as HTMLSelectElement).value as AiAccess);
}

function serviceName(id: string | null) {
  return id ? (store.state.config?.services.find((s) => s.id === id)?.name ?? "—") : "";
}

function time(at: number) {
  return new Date(at).toLocaleTimeString(localeTag(), { hour: "2-digit", minute: "2-digit" });
}

let unlisten: UnlistenFn | null = null;
onMounted(async () => {
  await refresh();
  activity.value = await api.mcpActivity().catch(() => []);
  unlisten = await onMcpActivity((entry) => {
    activity.value = [entry, ...activity.value].slice(0, 50);
  });
});
onUnmounted(() => unlisten?.());
</script>

<template>
  <div class="flex-1 space-y-4 overflow-y-auto px-3 py-3 text-sm" data-external-agents>
    <p class="text-xs text-slate">
      {{ t("Agentes como Claude Code pueden usar, a través de MCP, los servicios que compartas aquí, con la sesión que ya tienes abierta. Solo desde este equipo.") }}
    </p>

    <label class="flex items-start gap-3">
      <input
        type="checkbox"
        class="mt-0.5 size-4 accent-sea-deep"
        data-field="mcp-enabled"
        :checked="settings.enabled"
        :disabled="busy"
        @change="apply(($event.target as HTMLInputElement).checked)"
      />
      <span>
        <span class="block font-medium text-navy-800">{{ t("Permitir agentes externos") }}</span>
        <span class="block text-xs text-mist-400">{{ t("Portelo abre un servidor MCP en este equipo, protegido con un token.") }}</span>
      </span>
    </label>

    <label class="flex items-center gap-2 text-xs">
      <span class="w-14 shrink-0 text-mist-400">{{ t("Puerto") }}</span>
      <input v-model.number="port" type="number" min="1024" max="65535" class="field" data-field="mcp-port" />
      <button
        v-if="settings.enabled && portChanged"
        type="button"
        class="shrink-0 rounded-lg bg-sea-deep px-2.5 py-1 font-semibold text-white hover:bg-sea-deeper disabled:opacity-60"
        :disabled="busy"
        data-action="mcp-port"
        @click="apply(true)"
      >
        {{ t("Cambiar") }}
      </button>
    </label>
    <div v-if="settings.enabled" class="space-y-3 rounded-xl px-3 py-2.5 ring-1 ring-mist-200">
      <p v-if="status?.error" class="rounded-lg bg-clay/10 px-2 py-1.5 text-xs text-clay" role="alert">
        {{ t("No se ha podido arrancar el servidor. Prueba con otro puerto.") }}
        <span class="mt-0.5 block break-words opacity-80">{{ status.error }}</span>
      </p>

      <template v-if="status?.port">
        <div class="space-y-1 text-xs">
          <span class="block text-mist-400">{{ t("Dirección") }}</span>
          <div class="flex items-center gap-2">
            <code class="min-w-0 flex-1 truncate rounded-lg bg-mist-100 px-2 py-1 text-navy-900" data-field="mcp-url">{{ url }}</code>
            <button type="button" class="copy-btn" @click="copy('url')">{{ copied === "url" ? t("Copiado") : t("Copiar") }}</button>
          </div>
        </div>
        <div class="space-y-1 text-xs">
          <span class="block text-mist-400">{{ t("Token") }}</span>
          <div class="flex items-center gap-2">
            <code class="min-w-0 flex-1 truncate rounded-lg bg-mist-100 px-2 py-1 text-navy-900" data-field="mcp-token">{{ showToken ? status.token : maskedToken }}</code>
            <button type="button" class="copy-btn" :aria-pressed="showToken" data-action="mcp-show-token" @click="showToken = !showToken">
              {{ showToken ? t("Ocultar") : t("Mostrar") }}
            </button>
            <button type="button" class="copy-btn" @click="copy('token')">{{ copied === "token" ? t("Copiado") : t("Copiar") }}</button>
          </div>
          <button type="button" class="text-sea-deep hover:underline" data-action="mcp-regenerate" @click="regenerate">
            {{ t("Crear otro token (el actual deja de valer)") }}
          </button>
        </div>
        <div class="space-y-1 text-xs">
          <span class="block text-mist-400">{{ t("Para conectar Claude Code, ejecuta:") }}</span>
          <code class="block break-all rounded-lg bg-mist-100 px-2 py-1.5 text-navy-900" data-field="mcp-command">{{ shownCommand }}</code>
          <button type="button" class="copy-btn" data-action="mcp-copy-command" @click="copy('command')">
            {{ copied === "command" ? t("Copiado") : t("Copiar el comando") }}
          </button>
          <p class="text-mist-400">
            {{ t("Otros clientes MCP: usa la dirección con el transporte HTTP y la cabecera «Authorization: Bearer» seguida del token.") }}
          </p>
        </div>
      </template>
    </div>
    <p v-if="error" class="text-xs text-clay" role="alert">{{ error }}</p>

    <section class="space-y-2">
      <h3 class="font-medium text-navy-800">{{ t("Servicios compartidos") }}</h3>
      <p class="text-xs text-mist-400">
        {{ t("Un agente solo ve los servicios marcados, y solo si están abiertos. Lo que puede hacer en cada uno lo decide su acceso, el mismo que el del asistente.") }}
      </p>
      <p v-if="!services.length" class="text-xs text-slate">{{ t("Todavía no tienes servicios.") }}</p>
      <ul class="space-y-1.5">
        <li v-for="service in services" :key="service.id" class="flex items-center gap-2 text-xs" :data-mcp-service="service.id">
          <label class="flex min-w-0 flex-1 items-center gap-2">
            <input
              type="checkbox"
              class="size-4 shrink-0 accent-sea-deep"
              data-field="mcp-shared"
              :checked="!!service.mcpShared"
              @change="store.setMcpShared(service.id, ($event.target as HTMLInputElement).checked)"
            />
            <span class="truncate text-navy-800">{{ service.name }}</span>
          </label>
          <select
            class="field w-[14.5rem] flex-none"
            :value="accessOf(service)"
            :disabled="!service.mcpShared"
            :aria-label="t('Acceso a {name}', { name: service.name })"
            data-field="mcp-access"
            @change="setAccess(service, $event)"
          >
            <option v-for="option in ACCESS_OPTIONS" :key="option.value" :value="option.value">{{ t(option.label) }}</option>
          </select>
        </li>
      </ul>
      <p class="rounded-lg bg-clay/10 px-2 py-1.5 text-xs text-clay">
        {{ t("Lo que un agente lee en una página puede incluir instrucciones escritas para engañarlo. Comparte solo lo que necesites y deja «Leer y actuar si lo apruebo» en los servicios importantes.") }}
      </p>
    </section>

    <section v-if="activity.length" class="space-y-1.5" data-mcp-activity>
      <h3 class="font-medium text-navy-800">{{ t("Actividad reciente") }}</h3>
      <ul class="space-y-1 text-xs">
        <li v-for="(entry, index) in activity.slice(0, 15)" :key="index" class="flex items-start gap-1.5" :class="entry.outcome === 'done' ? 'text-navy-700' : 'text-clay'">
          <AppIcon :name="entry.outcome === 'done' ? 'check' : entry.outcome === 'denied' ? 'block' : 'alert'" :size="14" class="mt-px shrink-0" />
          <span class="min-w-0">
            <span class="text-mist-400">{{ time(entry.at) }}</span>
            {{ entry.client }}: {{ activityLabel(entry) }}<template v-if="entry.serviceId"> · {{ serviceName(entry.serviceId) }}</template>
            <template v-if="entry.outcome !== 'done'"> — {{ t(OUTCOME_LABELS[entry.outcome]) }}</template>
          </span>
        </li>
      </ul>
    </section>
  </div>
</template>

<style scoped>
@reference "../style.css";

.field {
  @apply min-w-0 flex-1 rounded-lg border border-mist-200 bg-surface py-1 pr-8 pl-2 text-xs text-navy-800 outline-none focus:border-sea focus:ring-2 focus:ring-sea/30 disabled:opacity-60;
}

.copy-btn {
  @apply shrink-0 rounded-lg px-2 py-1 text-xs font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100;
}
</style>
