<script setup lang="ts">
import { computed } from "vue";
import { catalogEntry } from "../lib/catalog";
import { store } from "../lib/store";

const props = defineProps<{
  id: string;
  name: string;
  catalogId?: string | null;
  size?: "sm" | "md" | "lg";
  /** Image to show instead of the chosen icon (a preview); null hides the chosen icon. */
  custom?: string | null;
}>();

const COLORS = ["#f2a541", "#7fb7a4", "#e07a5f", "#8fa6d9", "#c9a0dc", "#d6c36a", "#6fb3c9", "#e3929b"];

const entry = computed(() => catalogEntry(props.catalogId));
/** Icon chosen by the user: it wins over everything else. */
const chosen = computed(() => (props.custom === undefined ? store.state.customIcons[props.id] : props.custom) ?? undefined);
/** Bundled logo of a catalog service. */
const logo = computed(() => (chosen.value ? undefined : entry.value?.icon));
/** Icon downloaded from the service's own site. */
const downloaded = computed(() => {
  if (chosen.value || logo.value) return undefined;
  const own = store.state.icons[props.id];
  if (own || !props.catalogId) return own;
  // Catalog tiles (and new accounts) reuse the icon of a service of the same brand.
  const sibling = store.state.config?.services.find((s) => s.catalogId === props.catalogId && store.state.icons[s.id]);
  return sibling ? store.state.icons[sibling.id] : undefined;
});

/** Background for the initials fallback. */
const color = computed(() => {
  const fromCatalog = entry.value?.color;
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
const glyphClass = computed(() => ({ sm: "size-4", md: "size-5", lg: "size-8" })[props.size ?? "md"]);
// Site icons are often full squares (apple-touch-icon): give them more room.
const imageClass = computed(() => ({ sm: "size-5", md: "size-7", lg: "size-11" })[props.size ?? "md"]);
</script>

<template>
  <span v-if="chosen" class="inline-flex shrink-0 items-center justify-center overflow-hidden bg-white" :class="sizeClass">
    <img :src="chosen" alt="" :class="imageClass" class="rounded-md object-contain" draggable="false" />
  </span>
  <span v-else-if="logo" class="inline-flex shrink-0 items-center justify-center bg-white" :class="sizeClass">
    <svg :class="glyphClass" viewBox="0 0 24 24" role="img" :aria-label="logo.title" :fill="`#${logo.hex}`">
      <path :d="logo.path" />
    </svg>
  </span>
  <span v-else-if="downloaded" class="inline-flex shrink-0 items-center justify-center overflow-hidden bg-white" :class="sizeClass">
    <img :src="downloaded" alt="" :class="imageClass" class="rounded-md object-contain" draggable="false" />
  </span>
  <span
    v-else
    class="no-theme inline-flex shrink-0 items-center justify-center font-semibold tracking-wide text-navy-950"
    :class="sizeClass"
    :style="{ backgroundColor: color }"
  >
    {{ initials }}
  </span>
</template>
