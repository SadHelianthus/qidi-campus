<template>
  <div class="skeleton" role="status" aria-label="正在加载页面">
    <div></div>
    <div class="card"></div>
    <div class="card"></div>
  </div>
</template>
<style scoped>
.skeleton {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
  gap: 20px;
}
.skeleton div {
  height: clamp(280px, 55vh, 560px);
  background: linear-gradient(100deg, var(--paper) 15%, var(--canvas) 42%, var(--paper) 61%) 0 0/250% 100%;
  animation: sheen 1.6s linear infinite;
}
.skeleton div:first-child {
  height: 30px;
  width: 155px;
  grid-column: 1/-1;
  border-radius: 8px;
}
@media (max-width: 735px) {
  .skeleton {
    grid-template-columns: 1fr;
  }
}
</style>
