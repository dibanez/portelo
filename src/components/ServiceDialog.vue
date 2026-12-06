<script setup lang="ts">
import { computed, ref } from "vue";
import { api, isCommandError } from "../lib/api";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { Service } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const props = defineProps<{ service?: Service | null }>();
const emit = defineEmits<{ close: [] }>();

const name = ref(props.service?.name ?? "");
const url = ref(props.service?.url ?? "");
const workspaceId = ref(props.service?.workspaceId ?? store.selectedWorkspaceId.value ?? "");
const nameError = ref<string | null>(null);
const urlError = ref<string | null>(null);
const formError = ref<string | null>(null);
const normalizedUrl = ref<string | null>(null);
const busy = ref(false);
const editing = computed(() => !!props.service);
const moving = computed(() => !!props.service && props.service.workspaceId !== workspaceId.value);

async function checkUrl() {
  urlError.value = null;
  normalizedUrl.value = null;
  if (!url.value.trim()) return;
  try {
    const normalized = await api.validateServiceUrl(url.value);
    if (normalized !== url.value.trim()) normalizedUrl.value = normalized;
  } catch (e) {
    urlError.value = errorMessage(e);
  }
}

async function submit() {
  busy.value = true;
  nameError.value = urlError.value = formError.value = null;
  const input = { name: name.value, url: url.value, workspaceId: workspaceId.value };
  try {
    if (props.service) await store.updateService(props.service.id, input);
    else await store.addService(input);
    emit("close");
  } catch (e) {
    const code = isCommandError(e) ? e.code : "";
    if (code.startsWith("url_")) urlError.value = errorMessage(e);
    else if (code.startsWith("name_")) nameError.value = errorMessage(e);
    else formError.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog :title="editing ? 'Editar servicio' : 'Añadir servicio'" wide @close="emit('close')">
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-pine-800">Nombre</span>
        <input
          v-model="name"
          maxlength="60"
          placeholder="Slack del trabajo, Telegram personal…"
          class="w-full rounded-xl border border-sand-200 bg-white px-3 py-2 text-sm outline-none focus:border-amber focus:ring-2 focus:ring-amber/30"
        />
        <span v-if="nameError" class="mt-1 block text-sm text-clay" role="alert">{{ nameError }}</span>
      </label>
      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-pine-800">Dirección</span>
        <input
          v-model="url"
          inputmode="url"
          spellcheck="false"
          placeholder="https://app.slack.com o http://grafana.lan:3000"
          class="w-full rounded-xl border border-sand-200 bg-white px-3 py-2 font-mono text-[13px] outline-none focus:border-amber focus:ring-2 focus:ring-amber/30"
          @blur="checkUrl"
        />
        <span v-if="urlError" class="mt-1 block text-sm text-clay" role="alert">{{ urlError }}</span>
        <span v-else-if="normalizedUrl" class="mt-1 block text-xs text-pine-600">Se guardará como {{ normalizedUrl }}</span>
        <span v-else class="mt-1 block text-xs text-sand-400">Se admiten http:// y https://, también paneles de tu red interna.</span>
      </label>
      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-pine-800">Espacio de trabajo</span>
        <select
          v-model="workspaceId"
          class="w-full rounded-xl border border-sand-200 bg-white px-3 py-2 text-sm outline-none focus:border-amber focus:ring-2 focus:ring-amber/30"
        >
          <option v-for="ws in store.workspaces.value" :key="ws.id" :value="ws.id">{{ ws.name }}</option>
        </select>
      </label>
      <p v-if="!editing" class="rounded-xl bg-sand-100 px-3 py-2 text-xs leading-relaxed text-pine-700">
        Cada servicio tiene su propio perfil de navegación. Puedes añadir la misma dirección varias veces para usar cuentas
        distintas: sus cookies y datos no se mezclan.
      </p>
      <p v-else-if="moving" class="rounded-xl bg-sand-100 px-3 py-2 text-xs leading-relaxed text-pine-700">
        Al moverlo de espacio conserva su sesión: el perfil de navegación no cambia.
      </p>
      <p v-if="formError" class="text-sm text-clay" role="alert">{{ formError }}</p>
      <div class="flex justify-end gap-2 pt-1">
        <button type="button" class="rounded-xl px-4 py-2 text-sm text-pine-700 hover:bg-sand-100" @click="emit('close')">Cancelar</button>
        <button type="submit" class="primary rounded-xl bg-pine-900 px-4 py-2 text-sm font-medium text-sand-50 hover:bg-pine-800 disabled:opacity-60" :disabled="busy">
          {{ editing ? "Guardar cambios" : "Añadir y abrir" }}
        </button>
      </div>
    </form>
  </ModalDialog>
</template>
