<script setup lang="ts">
import { computed, h, type VNode } from "vue";
import { api } from "../lib/api";
import { t } from "../lib/i18n";
import { parseMarkdown, type Block, type Inline } from "../lib/markdown";

const props = defineProps<{ text: string; serviceId: string | null }>();

const blocks = computed(() => parseMarkdown(props.text));

function openLink(event: MouseEvent, href: string) {
  event.preventDefault();
  void api.openAiLink(props.serviceId, href).catch(() => undefined);
}

function copy(text: string, event: MouseEvent) {
  const button = event.currentTarget as HTMLButtonElement;
  void navigator.clipboard.writeText(text).then(() => {
    button.textContent = t("Copiado");
    setTimeout(() => (button.textContent = t("Copiar")), 1500);
  });
}

function inline(nodes: Inline[]): (VNode | string)[] {
  return nodes.map((node) => {
    switch (node.type) {
      case "text":
        return node.text;
      case "break":
        return h("br");
      case "strong":
        return h("strong", { class: "font-semibold" }, inline(node.children));
      case "em":
        return h("em", inline(node.children));
      case "del":
        return h("del", { class: "opacity-70" }, inline(node.children));
      case "code":
        return h("code", { class: "md-code" }, node.text);
      case "link":
        return h(
          "a",
          {
            href: node.href,
            title: node.href,
            class: "font-medium text-sea-deep underline decoration-sea/40 underline-offset-2 hover:decoration-sea-deep",
            onClick: (event: MouseEvent) => openLink(event, node.href),
          },
          inline(node.children),
        );
    }
  });
}

const HEADING_CLASSES = ["text-base font-bold", "text-[0.95rem] font-bold", "font-semibold"];

function block(node: Block): VNode {
  switch (node.type) {
    case "heading":
      return h(`h${Math.min(node.level + 2, 6)}`, { class: HEADING_CLASSES[Math.min(node.level, 3) - 1] }, inline(node.children));
    case "paragraph":
      return h("p", inline(node.children));
    case "rule":
      return h("hr", { class: "border-mist-200" });
    case "quote":
      return h("blockquote", { class: "space-y-2 border-l-2 border-mist-200 pl-3 text-slate" }, node.children.map(block));
    case "code":
      return h("div", { class: "md-pre group relative" }, [
        h("pre", { class: "overflow-x-auto p-3 pr-16 text-xs leading-relaxed" }, h("code", node.text)),
        h(
          "button",
          {
            type: "button",
            class: "md-copy",
            onClick: (event: MouseEvent) => copy(node.text, event),
          },
          t("Copiar"),
        ),
      ]);
    case "list":
      return h(
        node.ordered ? "ol" : "ul",
        {
          class: ["space-y-1 pl-5", node.ordered ? "list-decimal" : "list-disc", "marker:text-mist-400"],
          start: node.ordered && node.start !== 1 ? node.start : undefined,
        },
        node.items.map((item) => h("li", { class: "space-y-1.5 pl-0.5" }, item.map(block))),
      );
    case "table":
      return h("div", { class: "overflow-x-auto rounded-lg border border-mist-200" }, [
        h("table", { class: "w-full border-collapse text-xs" }, [
          h(
            "thead",
            { class: "bg-mist-100" },
            h(
              "tr",
              node.header.map((cell, i) => h("th", { class: "md-cell font-semibold", style: { textAlign: node.align[i] ?? "left" } }, inline(cell))),
            ),
          ),
          h(
            "tbody",
            node.rows.map((row) =>
              h(
                "tr",
                { class: "border-t border-mist-200" },
                row.map((cell, i) => h("td", { class: "md-cell", style: { textAlign: node.align[i] ?? "left" } }, inline(cell))),
              ),
            ),
          ),
        ]),
      ]);
  }
}

const Rendered = () => blocks.value.map(block);
</script>

<template>
  <div class="markdown space-y-2.5 break-words">
    <Rendered />
    <slot />
  </div>
</template>

<style scoped>
@reference "../style.css";

.markdown :deep(.md-code) {
  @apply rounded bg-mist-100 px-1 py-px font-mono text-[0.85em] text-navy-900;
}

.markdown :deep(.md-pre) {
  @apply rounded-lg bg-mist-100 font-mono text-navy-900;
}

.markdown :deep(.md-copy) {
  @apply absolute top-1.5 right-1.5 rounded-md bg-surface px-2 py-0.5 font-sans text-[11px] font-semibold text-navy-700 opacity-0 ring-1 ring-mist-200 transition-opacity group-hover:opacity-100 focus-visible:opacity-100;
}

.markdown :deep(.md-cell) {
  @apply px-2 py-1.5 align-top;
}
</style>
