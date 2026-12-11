<script setup lang="ts">
import { computed } from "vue";
import { t } from "../lib/i18n";
import { store } from "../lib/store";
import AppIcon from "./AppIcon.vue";

/** Reminders whose time came, until they are done or snoozed. */
const SHOWN = 3;
const due = computed(() => store.dueReminders.value.slice(0, SHOWN));
const more = computed(() => store.dueReminders.value.length - due.value.length);

function serviceName(id?: string) {
  return id ? store.state.config?.services.find((s) => s.id === id)?.name : undefined;
}
</script>

<template>
  <section
    v-if="due.length"
    class="border-b border-sea/30 bg-sea-foam text-sm text-navy-900"
    :aria-label="t('Recordatorios pendientes')"
    data-reminder-bar
  >
    <div v-for="reminder in due" :key="reminder.id" class="flex items-center gap-3 px-4 py-2" data-reminder>
      <AppIcon name="bell" :size="16" class="shrink-0 text-sea-deep" />
      <span class="min-w-0 flex-1 truncate font-medium">{{ reminder.text }}</span>
      <button
        v-if="serviceName(reminder.serviceId)"
        class="shrink-0 rounded-lg px-2.5 py-1 ring-1 ring-sea/40 hover:bg-surface/70"
        @click="store.selectService(reminder.serviceId!)"
      >
        {{ t("Abrir {name}", { name: serviceName(reminder.serviceId) ?? "" }) }}
      </button>
      <button class="shrink-0 rounded-lg px-2.5 py-1 hover:bg-surface/70" @click="store.snoozeReminder(reminder.id, 10)">
        {{ t("10 min más") }}
      </button>
      <button class="shrink-0 rounded-lg px-2.5 py-1 hover:bg-surface/70" @click="store.snoozeReminder(reminder.id, 60)">
        {{ t("1 h más") }}
      </button>
      <button
        class="shrink-0 rounded-lg bg-sea-deep px-3 py-1 font-semibold text-white hover:bg-sea-deeper"
        @click="store.setReminderDone(reminder.id, true)"
      >
        {{ t("Hecho") }}
      </button>
    </div>
    <button v-if="more > 0" class="w-full px-4 pb-2 text-left text-xs text-navy-700 underline" @click="store.state.remindersOpen = true">
      {{ t("Y {n} más en la lista de recordatorios", { n: more }) }}
    </button>
  </section>
</template>
