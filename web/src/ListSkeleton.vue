<script setup lang="ts">
defineProps<{ label: string }>()
</script>
<template>
  <div class="skeleton" role="status" :aria-label="label">
    <div v-for="i in 8" :key="i" aria-hidden="true"><i /><i /><i /><i /><i /></div>
  </div>
</template>
<style scoped>
.skeleton {
  animation: reveal 0.22s ease 0.12s both;
}
.skeleton div {
  display: grid;
  grid-template-columns: 1fr 1.35fr 1fr 1fr 0.7fr;
  gap: 7%;
  padding: 24px;
  border-top: 1px solid var(--line);
}
i {
  height: 15px;
  background: linear-gradient(105deg, var(--canvas) 33%, var(--line), var(--canvas) 67%) 0 0/230%;
  border-radius: 7px;
  animation: sheen 1.5s linear infinite;
}
@keyframes reveal {
  from {
    opacity: 0;
  }
}
@media (max-width: 700px) {
  .skeleton div {
    grid-template-columns: 1fr 1fr;
    gap: 18px 10%;
  }
  .skeleton i:nth-child(even) {
    width: 70%;
    justify-self: end;
  }
}
</style>
