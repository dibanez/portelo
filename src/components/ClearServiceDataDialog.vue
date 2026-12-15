<script setup lang="ts">
import { t } from "../lib/i18n";
import { ref } from "vue";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { Service } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const props = defineProps<{ service: Service }>();
const emit = defineEmits<{ close: [] }>();
const error = ref<string | null>(null);
const busy = ref(false);

async function confirm() {
  busy.value = true;
  error.value = null;
  try {
    await store.clearServiceData(props.service.id);
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog :title="t('Borrar datos del servicio')" @close="emit('close')">
    <div class="space-y-3 text-sm leading-relaxed text-navy-800">
      <p>
        {{ t("¿Borrar los datos de") }} <strong>{{ service.name }}</strong>?
      </p>
      <p>
        {{ t("Se borrarán sus cookies, la sesión iniciada, la caché y lo que guarda en este equipo, y se abrirá de nuevo su página de inicio. Tendrás que volver a iniciar sesión.") }}
      </p>
      <p class="text-xs text-mist-400">
        {{ t("El servicio sigue en Portelo con su nombre, su icono y sus ajustes.") }}
      </p>
      <p v-if="error" class="text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2 pt-2">
        <button class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">{{ t("Cancelar") }}</button>
        <button class="primary rounded-xl bg-clay px-4 py-2 text-sm font-medium text-white hover:brightness-95 disabled:opacity-60" :disabled="busy" @click="confirm">
          {{ t("Borrar datos") }}
        </button>
      </div>
    </div>
  </ModalDialog>
</template>
