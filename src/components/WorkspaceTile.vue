<script setup lang="ts">
import { computed } from "vue";

/**
 * Square tile of a workspace: its logo on a white ground (so transparent or
 * dark logos stay visible) or, without one, its initials.
 */
const props = defineProps<{ name: string; logo?: string | null; size?: "sm" | "md" | "lg" }>();

const initials = computed(() => {
  const words = props.name.trim().split(/\s+/).filter(Boolean);
  const letters = words.length > 1 ? (words[0]?.[0] ?? "") + (words[1]?.[0] ?? "") : props.name.trim().slice(0, 2);
  return letters.toUpperCase();
});

const boxClass = computed(
  () => ({ sm: "size-7 rounded-lg", md: "size-9 rounded-xl", lg: "size-11 rounded-xl" })[props.size ?? "lg"],
);
const logoPadding = computed(() => ({ sm: "p-0.5", md: "p-1", lg: "p-1.5" })[props.size ?? "lg"]);
const textClass = computed(() => ({ sm: "text-[11px]", md: "text-[13px]", lg: "text-[15px]" })[props.size ?? "lg"]);
</script>

<template>
  <span
    v-if="logo"
    class="flex shrink-0 items-center justify-center overflow-hidden !bg-white"
    :class="[boxClass, logoPadding]"
  >
    <img :src="logo" alt="" class="size-full object-contain" draggable="false" />
  </span>
  <span v-else class="flex shrink-0 items-center justify-center font-display font-bold" :class="[boxClass, textClass]">
    {{ initials }}
  </span>
</template>
