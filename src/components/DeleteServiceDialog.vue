<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed, ref } from "vue";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { Service } from "../lib/types";
import ModalDialog from "./ModalDialog.vue";

const props = defineProps<{ service: Service }>();
const emit = defineEmits<{ close: [] }>();
const error = ref<string | null>(null);
const busy = ref(false);
const host = computed(() => {
  try {
    return new URL(props.service.url).host;
  } catch {
    return props.service.url;
  }
});

async function confirm() {
  busy.value = true;
  try {
    await store.deleteService(props.service.id);
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog :title="t('Eliminar servicio')" @close="emit('close')">
    <div class="space-y-3 text-sm leading-relaxed text-navy-800">
      <p>
        {{ t("¿Eliminar") }} <strong>{{ service.name }}</strong> <span class="text-mist-400">({{ host }})</span>?
      </p>
      <p>
        {{ t("Se cerrará su vista y se borrará su perfil de navegación: cookies, sesión iniciada y datos guardados en este equipo. Si vuelves a añadirlo tendrás que iniciar sesión de nuevo.") }}
      </p>
      <p class="text-xs text-mist-400">
        {{ t("Tu cuenta en el servicio no se ve afectada. Si solo quieres liberar memoria, usa «Descargar vista»: conserva la sesión.") }}
      </p>
      <p v-if="error" class="text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2 pt-2">
        <button class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">{{ t("Cancelar") }}</button>
        <button class="primary rounded-xl bg-clay px-4 py-2 text-sm font-medium text-white hover:brightness-95 disabled:opacity-60" :disabled="busy" @click="confirm">
          {{ t("Eliminar y borrar sesión") }}
        </button>
      </div>
    </div>
  </ModalDialog>
</template>
