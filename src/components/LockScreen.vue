<script setup lang="ts">
import { t } from "../lib/i18n";
import { onMounted, ref } from "vue";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";

const password = ref("");
const error = ref<string | null>(null);
const busy = ref(false);
const field = ref<HTMLInputElement | null>(null);

onMounted(() => field.value?.focus());

async function unlock() {
  if (!password.value || busy.value) return;
  busy.value = true;
  error.value = null;
  try {
    await store.unlock(password.value);
  } catch (e) {
    error.value = errorMessage(e);
    password.value = "";
    field.value?.focus();
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="fixed inset-0 z-[60] flex items-center justify-center bg-navy-900 p-6" data-lock-screen>
    <form class="flex w-full max-w-xs flex-col items-center gap-4 text-center" @submit.prevent="unlock">
      <span class="flex size-14 items-center justify-center rounded-2xl bg-navy-700 text-sea">
        <AppIcon name="lock" :size="26" />
      </span>
      <h1 class="text-lg font-bold tracking-tight text-white">{{ t("Portelo está bloqueado") }}</h1>
      <input
        ref="field"
        v-model="password"
        type="password"
        autocomplete="current-password"
        data-field="unlock-password"
        :aria-label="t('Contraseña')"
        :placeholder="t('Contraseña')"
        :disabled="busy"
        class="w-full rounded-xl border border-navy-700 bg-navy-950 px-3 py-2 text-sm text-white placeholder:text-navy-300 focus:border-sea focus:outline-none"
      />
      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <button
        type="submit"
        class="w-full rounded-xl bg-sea px-4 py-2 text-sm font-medium text-navy-950 hover:brightness-95 disabled:opacity-60"
        :disabled="busy || !password"
      >
        {{ t("Desbloquear") }}
      </button>
    </form>
  </div>
</template>
