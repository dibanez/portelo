<script setup lang="ts">
import { N_, t } from "../lib/i18n";
import { reactive } from "vue";
import { store } from "../lib/store";
import type { PermissionPrompt } from "../lib/types";
import AppIcon from "./AppIcon.vue";

/** "Remember for this service" choice of each prompt (checked by default). */
const remember = reactive<Record<number, boolean>>({});

const WHAT: Record<PermissionPrompt["kind"], string> = {
  microphone: N_("quiere usar el micrófono."),
  camera: N_("quiere usar la cámara."),
  microphoneAndCamera: N_("quiere usar el micrófono y la cámara."),
};

function serviceName(prompt: PermissionPrompt) {
  return store.state.config?.services.find((s) => s.id === prompt.serviceId)?.name ?? t("Un servicio");
}

function answer(prompt: PermissionPrompt, allow: boolean) {
  void store.answerPermission(prompt.id, allow, remember[prompt.id] ?? true);
}
</script>

<template>
  <!-- Drawn by Portelo outside the page, so a page cannot imitate or hide it. -->
  <section v-if="store.state.permissionPrompts.length" class="border-b border-sea/30 bg-sea-foam" :aria-label="t('Permisos')">
    <div
      v-for="prompt in store.state.permissionPrompts"
      :key="prompt.id"
      role="alertdialog"
      :aria-label="t('Permiso para {name}', { name: serviceName(prompt) })"
      :data-permission="prompt.id"
      class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2.5 text-sm text-navy-900"
    >
      <span class="flex shrink-0 items-center gap-1 text-sea-deep" aria-hidden="true">
        <AppIcon v-if="prompt.kind !== 'camera'" name="mic" :size="18" />
        <AppIcon v-if="prompt.kind !== 'microphone'" name="camera" :size="18" />
      </span>
      <span class="min-w-0 flex-1">
        <strong>{{ serviceName(prompt) }}</strong>
        <span v-if="prompt.origin" class="text-slate"> ({{ prompt.origin }})</span>
        {{ t(WHAT[prompt.kind]) }}
      </span>
      <label class="flex shrink-0 items-center gap-1.5 text-xs text-navy-700">
        <input
          type="checkbox"
          class="accent-sea-deep"
          :checked="remember[prompt.id] ?? true"
          @change="remember[prompt.id] = ($event.target as HTMLInputElement).checked"
        />
        {{ t("Recordar para este servicio") }}
      </label>
      <div class="flex shrink-0 gap-2">
        <button class="rounded-lg px-3 py-1.5 font-medium text-navy-700 hover:bg-surface/70" @click="answer(prompt, false)">
          {{ t("Denegar") }}
        </button>
        <button class="rounded-lg bg-sea-deep px-3 py-1.5 font-semibold text-white hover:bg-sea-deeper" @click="answer(prompt, true)">
          {{ t("Permitir") }}
        </button>
      </div>
    </div>
  </section>
</template>
