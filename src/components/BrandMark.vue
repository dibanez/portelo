<script setup lang="ts">
/**
 * Portelo symbol: a window with the services bar on the left and the active
 * service as an arch. `onDark` swaps the tile and bar colours so the mark
 * does not get lost on dark backgrounds.
 */
const props = defineProps<{ size?: number; onDark?: boolean }>();
</script>

<template>
  <svg :width="props.size ?? 32" :height="props.size ?? 32" viewBox="0 0 64 64" role="img" aria-label="Portelo">
    <path
      d="M14 0H50A14 14 0 0 1 64 14V50A14 14 0 0 1 50 64H14A14 14 0 0 1 0 50V14A14 14 0 0 1 14 0Z"
      :fill="props.onDark ? '#19A47F' : '#15233B'"
    />
    <path d="M17 13H47A7 7 0 0 1 54 20V44A7 7 0 0 1 47 51H17A7 7 0 0 1 10 44V20A7 7 0 0 1 17 13Z" fill="#FFFFFF" />
    <path d="M17 13H25V51H17A7 7 0 0 1 10 44V20A7 7 0 0 1 17 13Z" :fill="props.onDark ? '#15233B' : '#19A47F'" />
    <path d="M14 26V21.5A3.5 3.5 0 0 1 21 21.5V26Z" fill="#FFFFFF" />
    <path
      d="M15.75 30H19.25A1.75 1.75 0 0 1 21 31.75V35.25A1.75 1.75 0 0 1 19.25 37H15.75A1.75 1.75 0 0 1 14 35.25V31.75A1.75 1.75 0 0 1 15.75 30ZM15.75 40H19.25A1.75 1.75 0 0 1 21 41.75V45.25A1.75 1.75 0 0 1 19.25 47H15.75A1.75 1.75 0 0 1 14 45.25V41.75A1.75 1.75 0 0 1 15.75 40Z"
      :fill="props.onDark ? '#19A47F' : '#15233B'"
    />
  </svg>
</template>
