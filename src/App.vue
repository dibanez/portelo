<script setup lang="ts">
import { t } from "./lib/i18n";
import { onBeforeUnmount, onMounted, ref } from "vue";
import AppIcon from "./components/AppIcon.vue";
import AppSidebar from "./components/AppSidebar.vue";
import AssistantPanel from "./components/AssistantPanel.vue";
import ContentStage from "./components/ContentStage.vue";
import ClearServiceDataDialog from "./components/ClearServiceDataDialog.vue";
import DeleteServiceDialog from "./components/DeleteServiceDialog.vue";
import DeleteWorkspaceDialog from "./components/DeleteWorkspaceDialog.vue";
import DownloadsBar from "./components/DownloadsBar.vue";
import LockScreen from "./components/LockScreen.vue";
import McpApprovalBar from "./components/McpApprovalBar.vue";
import PermissionBar from "./components/PermissionBar.vue";
import QuickSwitcher from "./components/QuickSwitcher.vue";
import ReminderBar from "./components/ReminderBar.vue";
import RemindersDialog from "./components/RemindersDialog.vue";
import ServiceDialog from "./components/ServiceDialog.vue";
import ServiceToolbar from "./components/ServiceToolbar.vue";
import UpdateBar from "./components/UpdateBar.vue";
import SettingsDialog from "./components/SettingsDialog.vue";
import WorkspaceDialog from "./components/WorkspaceDialog.vue";
import { shortcutFor } from "./lib/shortcuts";
import { store } from "./lib/store";
import type { Service, Workspace } from "./lib/types";

type Dialog =
  | { kind: "workspace"; workspace: Workspace | null }
  | { kind: "deleteWorkspace"; workspace: Workspace }
  | { kind: "service"; service: Service | null; workspaceId?: string | null }
  | { kind: "delete"; service: Service }
  | { kind: "clearData"; service: Service }
  | { kind: "settings" };

const dialog = ref<Dialog | null>(null);

/** Shortcuts pressed while the Portelo UI has the focus (services forward theirs from Rust). */
function onKeydown(event: KeyboardEvent) {
  const action = shortcutFor(event);
  if (!action) return;
  // Also stops the UI webview from reloading or zooming itself.
  event.preventDefault();
  void store.runShortcut(action);
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  void store.init();
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <div v-if="store.state.ready" class="flex h-full">
    <AppSidebar
      @add-service="(workspaceId) => (dialog = { kind: 'service', service: null, workspaceId })"
      @edit-service="(service) => (dialog = { kind: 'service', service })"
      @remove-service="(service) => (dialog = { kind: 'delete', service })"
      @clear-service-data="(service) => (dialog = { kind: 'clearData', service })"
      @create-workspace="dialog = { kind: 'workspace', workspace: null }"
      @edit-workspace="(workspace) => (dialog = { kind: 'workspace', workspace })"
      @remove-workspace="(workspace) => (dialog = { kind: 'deleteWorkspace', workspace })"
      @settings="dialog = { kind: 'settings' }"
    />
    <main class="surface flex min-w-0 flex-1 flex-col bg-mist-100">
      <ServiceToolbar />
      <div
        v-if="store.state.notice"
        class="flex items-start gap-2 border-b px-4 py-2 text-sm"
        :class="store.state.notice.kind === 'error' ? 'border-clay/20 bg-clay/10 text-clay' : 'border-sea/30 bg-sea-foam text-navy-900'"
        role="status"
      >
        <AppIcon :name="store.state.notice.kind === 'error' ? 'alert' : 'info'" :size="16" class="mt-0.5 shrink-0" />
        <span class="flex-1">{{ store.state.notice.text }}</span>
        <button class="shrink-0 opacity-70 hover:opacity-100" :aria-label="t('Cerrar aviso')" @click="store.dismissNotice()">
          <AppIcon name="close" :size="16" />
        </button>
      </div>
      <ReminderBar />
      <PermissionBar />
      <McpApprovalBar />
      <UpdateBar />
      <DownloadsBar />
      <ContentStage @add="dialog = { kind: 'service', service: null }" />
    </main>
    <AssistantPanel v-if="store.state.assistantOpen" />

    <WorkspaceDialog
      v-if="dialog?.kind === 'workspace'"
      :workspace="dialog.workspace"
      @close="dialog = null"
      @remove="(workspace) => (dialog = { kind: 'deleteWorkspace', workspace })"
    />
    <DeleteWorkspaceDialog v-if="dialog?.kind === 'deleteWorkspace'" :workspace="dialog.workspace" @close="dialog = null" />
    <ServiceDialog
      v-if="dialog?.kind === 'service'"
      :service="dialog.service"
      :workspace-id="dialog.workspaceId"
      @close="dialog = null"
    />
    <QuickSwitcher v-if="store.state.quickSwitch && !dialog && !store.state.remindersOpen" @close="store.closeQuickSwitch()" />
    <SettingsDialog v-if="dialog?.kind === 'settings'" @close="dialog = null" />
    <RemindersDialog v-if="store.state.remindersOpen && !dialog" @close="store.state.remindersOpen = false" />
    <DeleteServiceDialog v-if="dialog?.kind === 'delete'" :service="dialog.service" @close="dialog = null" />
    <ClearServiceDataDialog v-if="dialog?.kind === 'clearData'" :service="dialog.service" @close="dialog = null" />
    <LockScreen v-if="store.state.lock.locked" />
  </div>
</template>
