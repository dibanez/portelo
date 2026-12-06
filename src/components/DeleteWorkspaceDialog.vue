<script setup lang="ts">
import { computed, ref } from "vue";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { Workspace } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const props = defineProps<{ workspace: Workspace }>();
const emit = defineEmits<{ close: [] }>();

const services = computed(() => store.servicesOf(props.workspace.id));
const others = computed(() => store.workspaces.value.filter((w) => w.id !== props.workspace.id));
const isLast = computed(() => others.value.length === 0);
/** What happens to the services: move them (keeps sessions) or delete them. */
const mode = ref<"move" | "delete">("move");
const target = ref(others.value[0]?.id ?? "");
const error = ref<string | null>(null);
const busy = ref(false);

async function confirm() {
  busy.value = true;
  error.value = null;
  try {
    const moveTo = services.value.length > 0 && mode.value === "move" ? target.value : null;
    await store.deleteWorkspace(props.workspace.id, moveTo);
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog title="Eliminar espacio" @close="emit('close')">
    <div class="space-y-4 text-sm leading-relaxed text-pine-800">
      <p v-if="isLast">Debe quedar al menos un espacio de trabajo. Crea otro antes de eliminar «{{ workspace.name }}».</p>

      <template v-else>
        <p>
          ¿Eliminar el espacio <strong>{{ workspace.name }}</strong>?
          <template v-if="services.length === 0"> Está vacío.</template>
        </p>

        <fieldset v-if="services.length > 0" class="space-y-2">
          <legend class="mb-2">
            Tiene {{ services.length }} {{ services.length === 1 ? "servicio" : "servicios" }}:
            <span class="text-pine-600">{{ services.map((s) => s.name).join(", ") }}</span>.
          </legend>
          <label
            class="flex cursor-pointer gap-3 rounded-xl border px-3 py-2.5"
            :class="mode === 'move' ? 'border-amber bg-amber/5' : 'border-sand-200'"
          >
            <input v-model="mode" type="radio" value="move" class="mt-1 accent-amber-strong" />
            <span class="flex-1">
              <span class="block font-medium">Moverlos a otro espacio</span>
              <span class="block text-xs text-pine-600">Conservan su sesión iniciada.</span>
              <select
                v-model="target"
                class="mt-2 w-full rounded-lg border border-sand-200 bg-white px-2 py-1.5 text-sm outline-none focus:border-amber"
                :disabled="mode !== 'move'"
                @click="mode = 'move'"
              >
                <option v-for="ws in others" :key="ws.id" :value="ws.id">{{ ws.name }}</option>
              </select>
            </span>
          </label>
          <label
            class="flex cursor-pointer gap-3 rounded-xl border px-3 py-2.5"
            :class="mode === 'delete' ? 'border-clay bg-clay/5' : 'border-sand-200'"
          >
            <input v-model="mode" type="radio" value="delete" class="mt-1 accent-clay" />
            <span>
              <span class="block font-medium">Eliminarlos también</span>
              <span class="block text-xs text-pine-600">
                Se borran sus perfiles de navegación (cookies y sesión). Tendrás que volver a iniciar sesión si los añades de nuevo.
              </span>
            </span>
          </label>
        </fieldset>
      </template>

      <p v-if="error" class="text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2 pt-1">
        <button class="rounded-xl px-4 py-2 text-sm text-pine-700 hover:bg-sand-100" @click="emit('close')">
          {{ isLast ? "Cerrar" : "Cancelar" }}
        </button>
        <button
          v-if="!isLast"
          class="primary rounded-xl px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
          :class="services.length > 0 && mode === 'move' ? 'bg-pine-900 hover:bg-pine-800' : 'bg-clay hover:brightness-95'"
          :disabled="busy"
          @click="confirm"
        >
          {{
            services.length === 0
              ? "Eliminar espacio"
              : mode === "move"
                ? "Mover y eliminar espacio"
                : `Eliminar espacio y ${services.length} ${services.length === 1 ? "servicio" : "servicios"}`
          }}
        </button>
      </div>
    </div>
  </ModalDialog>
</template>
