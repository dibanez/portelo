<script setup lang="ts">
import { computed } from "vue";
import { catalogEntry } from "../lib/catalog";

const props = defineProps<{ id: string; name: string; catalogId?: string | null; size?: "sm" | "md" | "lg" }>();

const COLORS = ["#f2a541", "#7fb7a4", "#e07a5f", "#8fa6d9", "#c9a0dc", "#d6c36a", "#6fb3c9", "#e3929b"];

/** Catalog services use their entry colour; the rest get a stable colour from their id. */
const color = computed(() => {
  const fromCatalog = catalogEntry(props.catalogId)?.color;
  if (fromCatalog) return fromCatalog;
  let hash = 0;
  for (const ch of props.id) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return COLORS[hash % COLORS.length];
});

const initials = computed(() => {
  // Ignore words that start with punctuation, e.g. "(Microsoft".
  const words = props.name
    .trim()
    .split(/\s+/)
    .map((w) => w.replace(/^[^\p{L}\p{N}]+/u, ""))
    .filter(Boolean);
  const letters = words.length > 1 ? (words[0]?.[0] ?? "") + (words[1]?.[0] ?? "") : (words[0] ?? props.name).slice(0, 2);
  return letters.toUpperCase();
});

const sizeClass = computed(
  () => ({ sm: "size-7 text-[11px] rounded-lg", md: "size-9 text-xs rounded-xl", lg: "size-14 text-lg rounded-2xl" })[props.size ?? "md"],
);
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center justify-center font-semibold tracking-wide text-pine-950"
    :class="sizeClass"
    :style="{ backgroundColor: color }"
  >
    {{ initials }}
  </span>
</template>
