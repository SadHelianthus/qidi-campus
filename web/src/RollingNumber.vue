<script setup lang="ts">
import { computed, ref, watch } from 'vue'
const props = defineProps<{ value: string | number }>()
const text = computed(() => String(props.value))
const previous = ref('')
watch(text, (_, old) => {
  previous.value = old
})
const digits = computed(() =>
  Array.from(text.value, (char, i) => {
    const place = text.value.length - i
    return { char, place, from: previous.value.at(-place) ?? '' }
  }),
)
const descending = computed(
  () => Number(text.value.replaceAll(',', '')) < Number(previous.value.replaceAll(',', '')),
)
</script>
<template>
  <bdi class="rolling" :class="{ descending }" :aria-label="text">
    <span v-for="digit in digits" :key="digit.place" aria-hidden="true"
      ><i
        :key="digit.char"
        :data-from="digit.from"
        :style="{ '--lag': Math.min(digit.place - 1, 5) * 28 + 'ms' }"
        >{{ digit.char }}</i
      ></span
    >
  </bdi>
</template>
<style scoped>
.rolling {
  font-variant-numeric: tabular-nums;
  direction: ltr;
  --shift: 1.09em;
}
.descending {
  --shift: -1.09em;
}
span {
  display: inline-block;
  vertical-align: baseline;
  overflow: clip;
  line-height: 1.09;
  padding-right: 0.05em;
  margin-right: -0.05em;
}
i {
  position: relative;
  display: inline-block;
  font-style: normal;
  animation: roll 0.52s cubic-bezier(0.18, 0.85, 0.23, 1) var(--lag) both;
}
i:before {
  content: attr(data-from);
  position: absolute;
  left: 0;
  top: calc(-1 * var(--shift));
}
@keyframes roll {
  from {
    transform: translateY(var(--shift));
  }
  to {
    transform: translateY(0);
  }
}
</style>
