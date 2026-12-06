<script setup lang="ts">
import { computed, ref } from "vue";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { Workspace } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const props = defineProps<{ workspace?: Workspace | null }>();
const emit = defineEmits<{ close: []; remove: [workspace: Workspace] }>();

const name = ref(props.workspace?.name ?? "");
const error = ref<string | null>(null);
const busy = ref(false);
const editing = computed(() => !!props.workspace);
const isLast = computed(() => store.workspaces.value.length <= 1);

async function submit() {
  busy.value = true;
  error.value = null;
  try {
    if (props.workspace) await store.renameWorkspace(props.workspace.id, name.value);
    else await store.createWorkspace(name.value);
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog :title="editing ? 'Editar espacio' : 'Nuevo espacio de trabajo'" @close="emit('close')">
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-pine-800">Nombre</span>
        <input
          v-model="name"
          maxlength="60"
          placeholder="Personal, Trabajo, Proyectos…"
          class="w-full rounded-xl border border-sand-200 bg-white px-3 py-2 text-sm outline-none focus:border-amber focus:ring-2 focus:ring-amber/30"
        />
      </label>
      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <div class="flex items-center justify-between gap-3 pt-1">
        <button
          v-if="workspace"
          type="button"
          class="text-sm text-clay disabled:cursor-not-allowed disabled:text-sand-400"
          :disabled="isLast"
          :title="isLast ? 'Debe quedar al menos un espacio' : ''"
          @click="emit('remove', workspace)"
        >
          Eliminar espacio…
        </button>
        <span v-else />
        <div class="flex gap-2">
          <button type="button" class="rounded-xl px-4 py-2 text-sm text-pine-700 hover:bg-sand-100" @click="emit('close')">Cancelar</button>
          <button type="submit" class="primary rounded-xl bg-pine-900 px-4 py-2 text-sm font-medium text-sand-50 hover:bg-pine-800 disabled:opacity-60" :disabled="busy">
            {{ editing ? "Guardar" : "Crear espacio" }}
          </button>
        </div>
      </div>
    </form>
  </ModalDialog>
</template>
