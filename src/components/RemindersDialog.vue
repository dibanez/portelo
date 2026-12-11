<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { t } from "../lib/i18n";
import { errorMessage } from "../lib/messages";
import {
  fromLocalInput,
  reminderGroup,
  REPEATS,
  sortReminders,
  toLocalInput,
  whenLabel,
  type ReminderGroup,
} from "../lib/schedule";
import { store } from "../lib/store";
import type { Reminder, Repeat } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import ModalDialog from "./ModalDialog.vue";
import ServiceAvatar from "./ServiceAvatar.vue";

/**
 * Reminders: add one ("call Ana", "send the report to Luis") with or without
 * a date, a repetition and a service, and tick them off.
 */
const emit = defineEmits<{ close: [] }>();

const REPEAT_LABELS = computed<Record<Repeat, string>>(() => ({
  never: t("No se repite"),
  daily: t("Cada día"),
  weekdays: t("De lunes a viernes"),
  weekly: t("Cada semana"),
  monthly: t("Cada mes"),
}));

const GROUP_LABELS = computed<Record<ReminderGroup, string>>(() => ({
  due: t("Pendientes"),
  today: t("Hoy"),
  later: t("Más adelante"),
  undated: t("Sin fecha"),
  done: t("Hechos"),
}));

const text = ref("");
const due = ref("");
const repeat = ref<Repeat>("never");
const serviceId = ref("");
/** Reminder being edited in the form; null adds a new one. */
const editing = ref<string | null>(null);
const error = ref<string | null>(null);
const busy = ref(false);
const textInput = ref<HTMLInputElement | null>(null);

const reminders = computed(() => sortReminders(store.state.config?.reminders ?? [], store.state.now));
const groups = computed(() => {
  const result: { group: ReminderGroup; items: Reminder[] }[] = [];
  for (const reminder of reminders.value) {
    const group = reminderGroup(reminder, store.state.now);
    const last = result.at(-1);
    if (last?.group === group) last.items.push(reminder);
    else result.push({ group, items: [reminder] });
  }
  return result;
});

/** Services to choose from, with their workspace when there are several. */
const serviceChoices = computed(() => {
  const several = store.workspaces.value.length > 1;
  return store.workspaces.value.flatMap((ws) =>
    store.servicesOf(ws.id).map((s) => ({ id: s.id, label: several ? `${s.name} (${ws.name})` : s.name })),
  );
});

function serviceOf(id?: string) {
  return id ? store.state.config?.services.find((s) => s.id === id) : undefined;
}

function reset() {
  text.value = "";
  due.value = "";
  repeat.value = "never";
  serviceId.value = "";
  editing.value = null;
  error.value = null;
}

async function edit(reminder: Reminder) {
  editing.value = reminder.id;
  text.value = reminder.text;
  due.value = reminder.due !== undefined ? toLocalInput(reminder.due) : "";
  repeat.value = reminder.repeat ?? "never";
  serviceId.value = reminder.serviceId ?? "";
  error.value = null;
  await nextTick();
  textInput.value?.focus();
}

async function submit() {
  error.value = null;
  const dueAt = fromLocalInput(due.value);
  const input = {
    text: text.value,
    due: dueAt,
    repeat: dueAt === null ? ("never" as const) : repeat.value,
    serviceId: serviceId.value || null,
  };
  busy.value = true;
  try {
    if (editing.value) await store.updateReminder(editing.value, input);
    else await store.addReminder(input);
    reset();
    textInput.value?.focus();
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}

function openService(id: string) {
  emit("close");
  void store.selectService(id);
}

function describe(reminder: Reminder): string {
  const parts: string[] = [];
  if (reminder.snoozedUntil && !reminder.done) {
    parts.push(t("pospuesto hasta {when}", { when: whenLabel(reminder.snoozedUntil, store.state.now) }));
  } else if (reminder.due !== undefined) {
    parts.push(whenLabel(reminder.due, store.state.now));
  }
  if (reminder.repeat && reminder.repeat !== "never") parts.push(REPEAT_LABELS.value[reminder.repeat].toLowerCase());
  return parts.join(" · ");
}

onMounted(async () => {
  const highlighted = store.state.highlightedReminder;
  store.state.highlightedReminder = null;
  await nextTick();
  if (highlighted) document.querySelector(`[data-reminder-id="${highlighted}"]`)?.scrollIntoView({ block: "nearest" });
  else textInput.value?.focus();
});
</script>

<template>
  <ModalDialog :title="t('Recordatorios')" size="lg" @close="emit('close')">
    <form class="space-y-3" data-reminder-form @submit.prevent="submit">
      <input
        ref="textInput"
        v-model="text"
        maxlength="200"
        data-field="reminder-text"
        :aria-label="t('Qué tienes que hacer')"
        :placeholder="t('Llamar a Ana, enviar el informe a Luis…')"
        class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
      />
      <div class="grid grid-cols-[1.5fr_1fr_1fr] gap-2">
        <label class="block">
          <span class="mb-1 block text-xs text-navy-700">{{ t("Cuándo (opcional)") }}</span>
          <input
            v-model="due"
            type="datetime-local"
            data-field="reminder-due"
            class="w-full rounded-xl border border-mist-200 bg-surface px-2 py-1.5 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
          />
        </label>
        <label class="block">
          <span class="mb-1 block text-xs text-navy-700">{{ t("Repetir") }}</span>
          <select
            v-model="repeat"
            data-field="reminder-repeat"
            :disabled="!due"
            :title="due ? undefined : t('Elige antes cuándo')"
            class="w-full rounded-xl border border-mist-200 bg-surface px-2 py-1.5 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30 disabled:opacity-60"
          >
            <option v-for="r in REPEATS" :key="r" :value="r">{{ REPEAT_LABELS[r] }}</option>
          </select>
        </label>
        <label class="block">
          <span class="mb-1 block text-xs text-navy-700">{{ t("Servicio (opcional)") }}</span>
          <select
            v-model="serviceId"
            data-field="reminder-service"
            class="w-full rounded-xl border border-mist-200 bg-surface px-2 py-1.5 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
          >
            <option value="">{{ t("Ninguno") }}</option>
            <option v-for="choice in serviceChoices" :key="choice.id" :value="choice.id">{{ choice.label }}</option>
          </select>
        </label>
      </div>
      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <div class="flex justify-end gap-2">
        <button v-if="editing" type="button" class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="reset">
          {{ t("Cancelar") }}
        </button>
        <button
          type="submit"
          class="primary rounded-[10px] bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60"
          :disabled="busy || !text.trim()"
        >
          {{ editing ? t("Guardar cambios") : t("Añadir recordatorio") }}
        </button>
      </div>
    </form>

    <p v-if="groups.length === 0" class="mt-6 text-center text-sm text-mist-400">
      {{ t("No tienes recordatorios. Los que tengan fecha te avisarán con una notificación, aunque esté activo «No molestar».") }}
    </p>

    <div v-for="entry in groups" :key="entry.group" class="mt-5" :data-group="entry.group">
      <div class="mb-1.5 flex items-center justify-between">
        <h3 class="text-sm font-semibold text-navy-800">{{ GROUP_LABELS[entry.group] }}</h3>
        <button
          v-if="entry.group === 'done'"
          type="button"
          class="text-xs text-navy-700 underline hover:text-navy-900"
          @click="store.clearDoneReminders()"
        >
          {{ t("Borrar los hechos") }}
        </button>
      </div>
      <ul class="divide-y divide-mist-200 rounded-xl ring-1 ring-mist-200">
        <li
          v-for="reminder in entry.items"
          :key="reminder.id"
          class="group flex items-center gap-3 px-3 py-2"
          :class="editing === reminder.id ? 'bg-sea-foam/60' : ''"
          :data-reminder-id="reminder.id"
        >
          <input
            type="checkbox"
            class="size-4 shrink-0 accent-sea-deep"
            :checked="reminder.done"
            :aria-label="reminder.done ? t('Marcar «{text}» como pendiente', { text: reminder.text }) : t('Marcar «{text}» como hecho', { text: reminder.text })"
            @change="store.setReminderDone(reminder.id, !reminder.done)"
          />
          <button type="button" class="min-w-0 flex-1 text-left" :title="t('Editar')" @click="edit(reminder)">
            <span class="block truncate text-sm" :class="reminder.done ? 'text-mist-400 line-through' : 'text-navy-900'">
              {{ reminder.text }}
            </span>
            <span v-if="describe(reminder)" class="block truncate text-xs" :class="entry.group === 'due' ? 'text-clay' : 'text-mist-400'">
              {{ describe(reminder) }}
            </span>
          </button>
          <template v-if="entry.group === 'due'">
            <button type="button" class="shrink-0 rounded-lg px-2 py-1 text-xs text-navy-700 hover:bg-mist-100" @click="store.snoozeReminder(reminder.id, 10)">
              {{ t("10 min más") }}
            </button>
          </template>
          <button
            v-if="serviceOf(reminder.serviceId)"
            type="button"
            class="flex shrink-0 items-center rounded-lg p-1 hover:bg-mist-100"
            :title="t('Abrir {name}', { name: serviceOf(reminder.serviceId)!.name })"
            @click="openService(reminder.serviceId!)"
          >
            <ServiceAvatar
              :id="reminder.serviceId!"
              :name="serviceOf(reminder.serviceId)!.name"
              :catalog-id="serviceOf(reminder.serviceId)!.catalogId"
              size="sm"
            />
          </button>
          <button
            type="button"
            class="shrink-0 rounded-lg p-1 text-mist-400 opacity-0 transition hover:bg-mist-100 hover:text-clay group-hover:opacity-100 focus:opacity-100"
            :aria-label="t('Eliminar «{text}»', { text: reminder.text })"
            @click="store.deleteReminder(reminder.id)"
          >
            <AppIcon name="trash" :size="16" />
          </button>
        </li>
      </ul>
    </div>
  </ModalDialog>
</template>
