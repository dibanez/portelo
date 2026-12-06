<script setup lang="ts">
import { computed, ref } from "vue";
import { errorMessage } from "../lib/messages";
import { store } from "../lib/store";
import type { Workspace } from "../lib/types";
import AppIcon from "./AppIcon.vue";
import ModalDialog from "./ModalDialog.vue";
import WorkspaceTile from "./WorkspaceTile.vue";

const props = defineProps<{ workspace?: Workspace | null }>();
const emit = defineEmits<{ close: []; remove: [workspace: Workspace] }>();

const MAX_LOGO_BYTES = 512 * 1024;
const ACCEPTED = "image/png,image/jpeg,image/gif,image/webp,image/svg+xml,image/x-icon,image/vnd.microsoft.icon";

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

// Previews use data URLs: the CSP does not allow blob: images.
function readAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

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

function clearLogo() {
  pendingFile.value = null;
  pendingPreview.value = null;
  removeLogo.value = true;
}

async function submit() {
  busy.value = true;
  error.value = null;
  try {
    let id = props.workspace?.id ?? createdId.value;
    if (id) await store.renameWorkspace(id, name.value);
    else id = createdId.value = await store.createWorkspace(name.value);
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
  <ModalDialog :title="editing ? 'Editar espacio' : 'Nuevo espacio de trabajo'" @close="emit('close')">
    <form class="space-y-4" @submit.prevent="submit">
      <label class="block">
        <span class="mb-1.5 block text-sm font-medium text-navy-800">Nombre</span>
        <input
          v-model="name"
          maxlength="60"
          placeholder="Personal, Trabajo, Proyectos…"
          class="w-full rounded-xl border border-mist-200 bg-white px-3 py-2 text-sm outline-none focus:border-sea focus:ring-2 focus:ring-sea/30"
        />
      </label>

      <div>
        <span class="mb-1.5 block text-sm font-medium text-navy-800">Logo <span class="font-normal text-mist-400">(opcional)</span></span>
        <div
          class="flex items-center gap-4 rounded-xl border border-dashed p-3 transition"
          :class="dragOver ? 'border-sea bg-sea-foam/60' : 'border-mist-200'"
          @dragover.prevent="dragOver = true"
          @dragleave="dragOver = false"
          @drop.prevent="onDrop"
        >
          <WorkspaceTile :name="name || '?'" :logo="previewLogo" class="bg-navy-700 text-white" />
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium text-navy-900 ring-1 ring-mist-200 hover:bg-mist-100"
                @click="fileInput?.click()"
              >
                <AppIcon name="image" :size="16" /> {{ previewLogo ? "Cambiar imagen…" : "Elegir imagen…" }}
              </button>
              <button
                v-if="previewLogo"
                type="button"
                class="rounded-lg px-3 py-1.5 text-sm text-clay hover:bg-clay/5"
                @click="clearLogo"
              >
                Quitar
              </button>
            </div>
            <p class="mt-1.5 text-xs text-mist-400">PNG, SVG, JPEG, WebP, GIF o ICO de hasta 512 KB. También puedes arrastrarla aquí.</p>
          </div>
          <input ref="fileInput" type="file" :accept="ACCEPTED" class="hidden" @change="onFileChange" />
        </div>
      </div>

      <p v-if="error" class="text-sm text-clay" role="alert">{{ error }}</p>
      <div class="flex items-center justify-between gap-3 pt-1">
        <button
          v-if="workspace"
          type="button"
          class="text-sm text-clay disabled:cursor-not-allowed disabled:text-mist-400"
          :disabled="isLast"
          :title="isLast ? 'Debe quedar al menos un espacio' : ''"
          @click="emit('remove', workspace)"
        >
          Eliminar espacio…
        </button>
        <span v-else />
        <div class="flex gap-2">
          <button type="button" class="rounded-xl px-4 py-2 text-sm text-navy-700 hover:bg-mist-100" @click="emit('close')">Cancelar</button>
          <button type="submit" class="primary rounded-[10px] bg-sea-deep px-4 py-2 text-sm font-semibold text-white hover:bg-sea-deeper disabled:opacity-60" :disabled="busy">
            {{ editing || createdId ? "Guardar" : "Crear espacio" }}
          </button>
        </div>
      </div>
    </form>
  </ModalDialog>
</template>
