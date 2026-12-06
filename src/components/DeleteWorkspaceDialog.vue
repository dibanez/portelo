<script setup lang="ts">
import { t } from "../lib/i18n";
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
  <ModalDialog :title="t('Eliminar espacio')" @close="emit('close')">
    <div class="space-y-4 text-sm leading-relaxed text-navy-800">
      <p v-if="isLast">{{ t("Debe quedar al menos un espacio de trabajo. Crea otro antes de eliminar «{name}».", { name: workspace.name }) }}</p>

      <template v-else>
        <p>
          {{ t("¿Eliminar el espacio") }} <strong>{{ workspace.name }}</strong>?
          <template v-if="services.length === 0"> {{ t("Está vacío.") }}</template>
        </p>

        <fieldset v-if="services.length > 0" class="space-y-2">
          <legend class="mb-2">
            {{ services.length === 1 ? t("Tiene 1 servicio:") : t("Tiene {n} servicios:", { n: services.length }) }}
            <span class="text-navy-600">{{ services.map((s) => s.name).join(", ") }}</span>.
          </legend>
          <label
            class="flex cursor-pointer gap-3 rounded-xl border px-3 py-2.5"
            :class="mode === 'move' ? 'border-sea bg-sea-foam/60' : 'border-mist-200'"
          >
            <input v-model="mode" type="radio" value="move" class="mt-1 accent-sea-deep" />
            <span class="flex-1">
              <span class="block font-medium">{{ t("Moverlos a otro espacio") }}</span>
              <span class="block text-xs text-navy-600">{{ t("Conservan su sesión iniciada.") }}</span>
              <select
                v-model="target"
                class="mt-2 w-full rounded-lg border border-mist-200 bg-surface px-2 py-1.5 text-sm outline-none focus:border-sea"
                :disabled="mode !== 'move'"
                @click="mode = 'move'"
              >
                <option v-for="ws in others" :key="ws.id" :value="ws.id">{{ ws.name }}</option>
              </select>
            </span>
          </label>
          <label
            class="flex cursor-pointer gap-3 rounded-xl border px-3 py-2.5"
            :class="mode === 'delete' ? 'border-clay bg-clay/5' : 'border-mist-200'"
          >
            <input v-model="mode" type="radio" value="delete" class="mt-1 accent-clay" />
            <span>
              <span class="block font-medium">{{ t("Eliminarlos también") }}</span>
              <span class="block text-xs text-navy-600">
                {{ t("Se borran sus perfiles de navegación (cookies y sesión). Tendrás que volver a iniciar sesión si los añades de nuevo.") }}
              </span>
            </span>
          </label>
        </fieldset>
      </template>

      <p v-if="error" class="text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2 pt-1">
        <button class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">
          {{ isLast ? t("Cerrar") : t("Cancelar") }}
        </button>
        <button
          v-if="!isLast"
          class="primary rounded-xl px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
          :class="services.length > 0 && mode === 'move' ? 'bg-sea-deep hover:bg-sea-deeper' : 'bg-clay hover:brightness-95'"
          :disabled="busy"
          @click="confirm"
        >
          {{
            services.length === 0
              ? t("Eliminar espacio")
              : mode === "move"
                ? t("Mover y eliminar espacio")
                : services.length === 1
                  ? t("Eliminar espacio y 1 servicio")
                  : t("Eliminar espacio y {n} servicios", { n: services.length })
          }}
        </button>
      </div>
    </div>
  </ModalDialog>
</template>
