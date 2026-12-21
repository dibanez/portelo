<script setup lang="ts">
import { computed, ref } from "vue";
import { assistant } from "../lib/assistant";
import { kindInfo, PROVIDER_KINDS } from "../lib/aiProviders";
import { api } from "../lib/api";
import { t } from "../lib/i18n";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { AiProvider, AiProviderKind } from "../lib/types";
import AppIcon from "./AppIcon.vue";

const emit = defineEmits<{ done: [] }>();

const providers = computed(() => store.state.config?.ai?.providers ?? []);
const selectedId = computed(() => store.state.config?.ai?.selectedProvider ?? providers.value[0]?.id ?? null);

/** The provider being edited; `null` id adds one. Absent: the list. */
const editing = ref<{ id: string | null } | null>(providers.value.length ? null : { id: null });
const kind = ref<AiProviderKind>("anthropic");
const name = ref("");
const baseUrl = ref("");
const model = ref("");
const apiKey = ref("");
const hasKey = ref(false);
const models = ref<string[]>([]);
const loadingModels = ref(false);
const error = ref("");
const saving = ref(false);

const info = computed(() => kindInfo(kind.value));

function startNew() {
  editing.value = { id: null };
  applyKind("anthropic");
}

function applyKind(value: AiProviderKind) {
  const defaults = kindInfo(value);
  kind.value = value;
  name.value = defaults.name;
  baseUrl.value = defaults.baseUrl;
  model.value = defaults.model;
  apiKey.value = "";
  hasKey.value = false;
  models.value = [];
  error.value = "";
}

function startEdit(provider: AiProvider) {
  editing.value = { id: provider.id };
  kind.value = provider.kind;
  name.value = provider.name;
  baseUrl.value = provider.baseUrl;
  model.value = provider.model;
  apiKey.value = "";
  hasKey.value = assistant.state.keys.includes(provider.id);
  models.value = [];
  error.value = "";
}

function onKindChange(event: Event) {
  if (editing.value?.id === null) applyKind((event.target as HTMLSelectElement).value as AiProviderKind);
  else kind.value = (event.target as HTMLSelectElement).value as AiProviderKind;
}

function detailOf(err: unknown): string {
  const detail = (err as { message?: string })?.message;
  const code = (err as { code?: string })?.code;
  return code === "ai_provider_error" || code === "ai_connection" ? `${errorMessage(err)} ${detail ?? ""}` : errorMessage(err);
}

async function loadModels() {
  loadingModels.value = true;
  error.value = "";
  try {
    models.value = await api.listAiModels(editing.value?.id ?? null, kind.value, baseUrl.value, apiKey.value.trim() || null);
    if (!models.value.length) error.value = t("El proveedor no ha devuelto ningún modelo.");
    else if (!model.value) model.value = models.value[0] ?? "";
  } catch (err) {
    error.value = detailOf(err);
  } finally {
    loadingModels.value = false;
  }
}

async function save() {
  if (!editing.value) return;
  if (!model.value.trim()) {
    error.value = t("Elige un modelo.");
    return;
  }
  saving.value = true;
  error.value = "";
  try {
    // An empty key field keeps the stored key.
    const key = apiKey.value.trim() ? apiKey.value.trim() : null;
    await store.saveAiProvider(editing.value.id, { name: name.value, kind: kind.value, baseUrl: baseUrl.value, model: model.value }, key);
    await assistant.loadKeys();
    editing.value = null;
    emit("done");
  } catch (err) {
    error.value = detailOf(err);
  } finally {
    saving.value = false;
  }
}

async function removeKey() {
  if (!editing.value?.id) return;
  try {
    await store.saveAiProvider(editing.value.id, { name: name.value, kind: kind.value, baseUrl: baseUrl.value, model: model.value }, "");
    await assistant.loadKeys();
    hasKey.value = false;
  } catch (err) {
    error.value = detailOf(err);
  }
}

async function remove(provider: AiProvider) {
  await store.deleteAiProvider(provider.id);
  await assistant.loadKeys();
}

if (editing.value) applyKind("anthropic");
</script>

<template>
  <div class="flex-1 overflow-y-auto px-3 py-3 text-sm">
    <template v-if="!editing">
      <p class="mb-3 text-xs text-slate">
        {{ t("Las claves se guardan solo en este equipo y solo se envían a su proveedor.") }}
      </p>
      <ul class="space-y-2">
        <li
          v-for="provider in providers"
          :key="provider.id"
          class="flex items-center gap-2 rounded-xl px-3 py-2 ring-1"
          :class="provider.id === selectedId ? 'bg-sea-foam ring-sea' : 'ring-mist-200'"
        >
          <button class="min-w-0 flex-1 text-left" :aria-pressed="provider.id === selectedId" @click="store.selectAiProvider(provider.id)">
            <span class="block truncate font-medium text-navy-900">{{ provider.name }}</span>
            <span class="block truncate text-xs text-mist-400">{{ provider.model }}</span>
          </button>
          <button class="rounded-lg p-1.5 text-navy-700 hover:bg-mist-100" :title="t('Editar')" :aria-label="t('Editar {name}', { name: provider.name })" @click="startEdit(provider)">
            <AppIcon name="edit" :size="16" />
          </button>
          <button class="rounded-lg p-1.5 text-navy-700 hover:bg-clay/10 hover:text-clay" :title="t('Quitar')" :aria-label="t('Quitar {name}', { name: provider.name })" @click="remove(provider)">
            <AppIcon name="trash" :size="16" />
          </button>
        </li>
      </ul>
      <button class="mt-3 flex items-center gap-1.5 rounded-[10px] px-3 py-2 text-sm font-semibold text-sea-deep hover:bg-sea-foam" @click="startNew">
        <AppIcon name="plus" :size="16" />
        {{ t("Añadir proveedor") }}
      </button>
    </template>

    <form v-else class="space-y-3" @submit.prevent="save">
      <label class="block">
        <span class="label">{{ t("Tipo") }}</span>
        <select class="input" :value="kind" data-field="ai-kind" @change="onKindChange">
          <option v-for="option in PROVIDER_KINDS" :key="option.kind" :value="option.kind">{{ t(option.label) }}</option>
        </select>
      </label>
      <label class="block">
        <span class="label">{{ t("Nombre") }}</span>
        <input v-model="name" class="input" maxlength="60" required data-field="ai-name" />
      </label>
      <label class="block">
        <span class="label">{{ t("Dirección de la API") }}</span>
        <input v-model="baseUrl" class="input" type="url" required spellcheck="false" data-field="ai-url" />
      </label>
      <label class="block">
        <span class="label">
          {{ t("Clave de la API") }}
          <span v-if="!info.needsKey" class="font-normal text-mist-400">{{ t("(opcional)") }}</span>
        </span>
        <input
          v-model="apiKey"
          class="input"
          type="password"
          autocomplete="off"
          spellcheck="false"
          :placeholder="hasKey ? t('Guardada: escribe otra para cambiarla') : ''"
          data-field="ai-key"
        />
        <button v-if="hasKey" type="button" class="mt-1 text-xs text-clay hover:underline" @click="removeKey">{{ t("Borrar la clave guardada") }}</button>
      </label>
      <div>
        <label class="block">
          <span class="label">{{ t("Modelo") }}</span>
          <div class="flex gap-2">
            <input v-model="model" class="input" list="ai-models" spellcheck="false" required data-field="ai-model" />
            <button
              type="button"
              class="shrink-0 rounded-xl px-3 text-xs font-semibold text-sea-deep ring-1 ring-mist-200 hover:bg-sea-foam disabled:opacity-50"
              :disabled="loadingModels"
              @click="loadModels"
            >
              {{ loadingModels ? t("Cargando…") : t("Ver modelos") }}
            </button>
          </div>
        </label>
        <datalist id="ai-models">
          <option v-for="option in models" :key="option" :value="option" />
        </datalist>
        <p v-if="models.length" class="mt-1 text-xs text-mist-400">{{ t("{count} modelos disponibles: elige uno en la lista.", { count: models.length }) }}</p>
      </div>
      <p v-if="error" class="rounded-lg bg-clay/10 px-2 py-1.5 text-xs text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2 pt-1">
        <button v-if="providers.length" type="button" class="rounded-[10px] px-3 py-2 text-sm font-semibold text-navy-700 hover:bg-mist-100" @click="editing = null">
          {{ t("Cancelar") }}
        </button>
        <button type="submit" class="rounded-[10px] bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60" :disabled="saving">
          {{ t("Guardar") }}
        </button>
      </div>
    </form>
  </div>
</template>

<style scoped>
@reference "../style.css";

.label {
  @apply mb-1 block text-xs font-medium text-navy-800;
}

.input {
  @apply w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm text-navy-900 outline-none focus:border-sea focus:ring-2 focus:ring-sea/30;
}
</style>
