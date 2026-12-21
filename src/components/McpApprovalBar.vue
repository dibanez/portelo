<script setup lang="ts">
import { t } from "../lib/i18n";
import { describeApproval } from "../lib/mcp";
import { store } from "../lib/store";
import type { McpApproval } from "../lib/types";
import AppIcon from "./AppIcon.vue";

function serviceName(approval: McpApproval) {
  return store.state.config?.services.find((s) => s.id === approval.serviceId)?.name ?? t("Un servicio");
}
</script>

<template>
  <!-- Drawn by Portelo outside the page, so neither the page nor the agent can answer it. -->
  <section v-if="store.state.mcpApprovals.length" class="border-b border-sea/30 bg-sea-foam" :aria-label="t('Agentes externos')">
    <div
      v-for="approval in store.state.mcpApprovals"
      :key="approval.id"
      role="alertdialog"
      :aria-label="t('Acción de {client} en {service}', { client: approval.client, service: serviceName(approval) })"
      :data-mcp-approval="approval.id"
      class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2.5 text-sm text-navy-900"
    >
      <AppIcon name="plug" :size="18" class="shrink-0 text-sea-deep" />
      <span class="min-w-0 flex-1">
        {{ t("El agente externo «{client}» quiere hacer esto en {service}:", { client: approval.client, service: serviceName(approval) }) }}
        <strong class="block max-h-40 overflow-y-auto whitespace-pre-wrap break-words">{{ describeApproval(approval) }}</strong>
      </span>
      <div class="flex shrink-0 gap-2">
        <button class="rounded-lg px-3 py-1.5 font-medium text-navy-700 hover:bg-surface/70" data-action="mcp-deny" @click="store.answerMcpApproval(approval.id, false)">
          {{ t("Denegar") }}
        </button>
        <button
          class="rounded-lg bg-sea-deep px-3 py-1.5 font-semibold text-white hover:bg-sea-deeper"
          data-action="mcp-allow"
          @click="store.answerMcpApproval(approval.id, true)"
        >
          {{ t("Permitir") }}
        </button>
      </div>
    </div>
  </section>
</template>
