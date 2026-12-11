<script setup lang="ts">
import { t } from "../lib/i18n";
import { computed, ref } from "vue";
import { ACCEPTED_IMAGES as ACCEPTED, MAX_IMAGE_BYTES as MAX_LOGO_BYTES, readAsDataUrl } from "../lib/imageFile";
import { errorMessage } from "../lib/messages";
import { clock, parseClock } from "../lib/schedule";
import { store } from "../lib/store";
import type { NotificationHours, Workspace } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import ModalDialog from "./ModalDialog.vue";
import WorkspaceTile from "./WorkspaceTile.vue";

const props = defineProps<{ workspace?: Workspace | null }>();
const emit = defineEmits<{ close: []; remove: [workspace: Workspace] }>();

const name = ref(props.workspace?.name ?? "");
const error = ref<string | null>(null);
const busy = ref(false);
const dragOver = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);
const editing = computed(() => !!props.workspace);
const isLast = computed(() => store.workspaces.value.length <= 1);

/** Logo change applied on save: a new file, removal, or nothing. */
const pendingFile = ref<File | null>(null);
const pendingPreview = ref<string | null>(null);
const removeLogo = ref(false);
/** Set once a new workspace exists, so a retry after a logo error does not create it twice. */
const createdId = ref<string | null>(null);

const currentLogo = computed(() => {
  const id = props.workspace?.id ?? createdId.value;
  return id ? store.state.workspaceLogos[id] : undefined;
});
const previewLogo = computed(() => pendingPreview.value ?? (removeLogo.value ? null : (currentLogo.value ?? null)));

async function pick(file: File | undefined) {
  if (!file) return;
  error.value = null;
  if (file.size > MAX_LOGO_BYTES) {
    error.value = errorMessage({ code: "logo_too_large", message: "" });
    return;
  }
  try {
    pendingPreview.value = await readAsDataUrl(file);
    pendingFile.value = file;
    removeLogo.value = false;
  } catch {
    error.value = errorMessage({ code: "logo_encoding", message: "" });
  }
}

function onFileChange(event: Event) {
  const input = event.target as HTMLInputElement;
  void pick(input.files?.[0]);
  input.value = "";
}

function onDrop(event: DragEvent) {
  dragOver.value = false;
  void pick(event.dataTransfer?.files?.[0]);
}

/** Days as the hours store them (0 is Monday), with their initial. */
const DAYS = computed(() => [
  { day: 0, label: t("L"), name: t("Lunes") },
  { day: 1, label: t("M"), name: t("Martes") },
  { day: 2, label: t("X"), name: t("Miércoles") },
  { day: 3, label: t("J"), name: t("Jueves") },
  { day: 4, label: t("V"), name: t("Viernes") },
  { day: 5, label: t("S"), name: t("Sábado") },
  { day: 6, label: t("D"), name: t("Domingo") },
]);

const savedHours = props.workspace?.notificationHours ?? null;
const hoursEnabled = ref(!!savedHours);
const hoursDays = ref<number[]>(savedHours ? [...savedHours.days] : [0, 1, 2, 3, 4]);
const hoursFrom = ref(clock(savedHours?.from ?? 9 * 60));
const hoursTo = ref(clock(savedHours?.to ?? 18 * 60));

function toggleDay(day: number) {
  hoursDays.value = hoursDays.value.includes(day)
    ? hoursDays.value.filter((d) => d !== day)
    : [...hoursDays.value, day].sort((a, b) => a - b);
}

/** The hours to store, null for always, or a message when they are not valid. */
function chosenHours(): NotificationHours | null | string {
  if (!hoursEnabled.value) return null;
  const from = parseClock(hoursFrom.value);
  const to = parseClock(hoursTo.value);
  if (hoursDays.value.length === 0) return t("Elige al menos un día para el horario.");
  if (from === null || to === null) return t("Escribe las horas del horario como 09:00.");
  return { days: [...hoursDays.value], from, to };
}

function sameHours(a: NotificationHours | null, b: NotificationHours | null) {
  return JSON.stringify(a) === JSON.stringify(b);
}

function clearLogo() {
  pendingFile.value = null;
  pendingPreview.value = null;
  removeLogo.value = true;
}

async function submit() {
  error.value = null;
  const hours = chosenHours();
  if (typeof hours === "string") {
    error.value = hours;
    return;
  }
  busy.value = true;
  try {
    let id = props.workspace?.id ?? createdId.value;
    if (id) await store.renameWorkspace(id, name.value);
    else id = createdId.value = await store.createWorkspace(name.value);
    if (id && !sameHours(hours, savedHours)) await store.setWorkspaceHours(id, hours);
    if (id && pendingFile.value) await store.setWorkspaceLogo(id, pendingFile.value);
    else if (id && removeLogo.value && currentLogo.value) await store.removeWorkspaceLogo(id);
    emit("close");
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ModalDialog :title="editing ? t('Editar espacio') : t('Nuevo espacio de trabajo')" @close="emit('close')">
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Nombre") }}</span>
        <input
          v-model="name"
          maxlength="60"
          :placeholder="t('Personal, Trabajo, Proyectos…')"
          class="w-full rounded-xl border border-mist-200 bg-surface px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        />
      </label>

      <div>
        <span class="mb-1.5 block text-sm font-medium text-navy-800">{{ t("Logo") }} <span class="font-normal text-mist-400">{{ t("(opcional)") }}</span></span>
        <div
          class="flex items-center gap-4 rounded-xl border border-dashed p-3 transition"
          :class="dragOver ? 'border-sea bg-sea-foam/60' : 'border-mist-200'"
          @dragover.prevent="dragOver = true"
          @dragleave="dragOver = false"
          @drop.prevent="onDrop"
        >
          <WorkspaceTile :name="name || '?'" :logo="previewLogo" class="no-theme bg-navy-700 text-white" />
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100"
                @click="fileInput?.click()"
              >
                <AppIcon name="image" :size="16" /> {{ previewLogo ? t("Cambiar imagen…") : t("Elegir imagen…") }}
              </button>
              <button
                v-if="previewLogo"
                type="button"
                class="rounded-lg px-3 py-1.5 text-sm text-clay hover:bg-clay/5"
                @click="clearLogo"
              >
                {{ t("Quitar") }}
              </button>
            </div>
            <p class="mt-1.5 text-xs text-mist-400">{{ t("PNG, SVG, JPEG, WebP, GIF o ICO de hasta 512 KB. También puedes arrastrarla aquí.") }}</p>
          </div>
          <input ref="fileInput" type="file" :accept="ACCEPTED" class="hidden" @change="onFileChange" />
        </div>
      </div>

      <fieldset data-hours>
        <label class="flex items-start gap-3">
          <input v-model="hoursEnabled" type="checkbox" data-field="hours-enabled" class="mt-1 size-4 accent-sea-deep" />
          <span>
            <span class="block text-sm font-medium text-navy-800">{{ t("Avisar solo en un horario") }}</span>
            <span class="block text-xs text-mist-400">{{ t("Fuera de él, los servicios de este espacio no muestran notificaciones.") }}</span>
          </span>
        </label>
        <div v-if="hoursEnabled" class="mt-3 space-y-3 pl-7">
          <div class="flex gap-1.5" role="group" :aria-label="t('Días')">
            <button
              v-for="d in DAYS"
              :key="d.day"
              type="button"
              class="size-8 rounded-lg text-sm font-medium ring-1 transition"
              :class="hoursDays.includes(d.day) ? 'bg-sea-foam text-navy-900 ring-sea' : 'text-navy-700 ring-mist-200 hover:bg-mist-100'"
              :title="d.name"
              :aria-label="d.name"
              :aria-pressed="hoursDays.includes(d.day) ? 'true' : 'false'"
              @click="toggleDay(d.day)"
            >
              {{ d.label }}
            </button>
          </div>
          <div class="flex items-center gap-2 text-sm text-navy-700">
            <label class="flex items-center gap-2">
              {{ t("De") }}
              <input
                v-model="hoursFrom"
                type="time"
                data-field="hours-from"
                class="rounded-lg border border-mist-200 bg-surface px-2 py-1 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
              />
            </label>
            <label class="flex items-center gap-2">
              {{ t("a") }}
              <input
                v-model="hoursTo"
                type="time"
                data-field="hours-to"
                class="rounded-lg border border-mist-200 bg-surface px-2 py-1 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
              />
            </label>
          </div>
          <p class="text-xs text-mist-400">
            {{ t("Si la hora final es anterior a la inicial, el horario sigue hasta esa hora del día siguiente. Con las dos iguales, avisa el día entero.") }}
          </p>
        </div>
      </fieldset>

      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <div class="flex items-center justify-between gap-3 pt-1">
        <button
          v-if="workspace"
          type="button"
          class="text-sm text-clay disabled:cursor-not-allowed disabled:text-mist-400"
          :disabled="isLast"
          :title="isLast ? t('Debe quedar al menos un espacio') : ''"
          @click="emit('remove', workspace)"
        >
          {{ t("Eliminar espacio…") }}
        </button>
        <span v-else />
        <div class="flex gap-2">
          <button type="button" class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">{{ t("Cancelar") }}</button>
          <button type="submit" class="primary rounded-[10px] bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60" :disabled="busy">
            {{ editing || createdId ? t("Guardar") : t("Crear espacio") }}
          </button>
        </div>
      </div>
    </form>
  </ModalDialog>
</template>
