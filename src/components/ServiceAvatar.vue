<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{ id: string; name: string; size?: "sm" | "md" | "lg" }>();

const COLORS = ["#f2a541", "#7fb7a4", "#e07a5f", "#8fa6d9", "#c9a0dc", "#d6c36a", "#6fb3c9", "#e3929b"];

const color = computed(() => {
  let hash = 0;
  for (const ch of props.id) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return COLORS[hash % COLORS.length];
});

const initials = computed(() => {
  const words = props.name.trim().split(/\s+/).filter(Boolean);
  const letters = words.length > 1 ? (words[0]?.[0] ?? "") + (words[1]?.[0] ?? "") : props.name.slice(0, 2);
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
