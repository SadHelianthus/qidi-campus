<script setup lang="ts">
import { computed, ref } from 'vue'
import { scenario } from '../demo/scenario'
import { slots } from '../dispatchLab'

const volume = ref(400)
const totals = computed(() => {
  const { before, after } = scenario(volume.value)
  return [before[slots].processed, after[slots].processed]
})
const delta = computed(() => totals.value[1] - totals.value[0])
</script>

<template>
  <div class="example">
    <label
      >两小时到件量 <b>{{ volume }} 件</b>
      <input
        aria-label="两小时到件量"
        :aria-valuetext="volume + ' 件'"
        type="range"
        min="100"
        max="700"
        step="25"
        v-model.number="volume"
      />
    </label>
    <div class="results" aria-live="polite" aria-atomic="true">
      <div class="bar" v-for="(value, i) in totals" :key="i">
        {{ i ? '跨站分流' : '原站处理' }}
        <i><span :style="{ width: (value / volume) * 100 + '%' }"></span></i>
        <b>{{ value }} 件</b>
      </div>
      <p>
        模拟结果
        <strong>{{
          delta
            ? '分流后' + (delta > 0 ? '多' : '少') + '入库 ' + Math.abs(delta) + ' 件'
            : '两种方案入库量相同'
        }}</strong>
      </p>
    </div>
  </div>
</template>

<style scoped>
.example {
  color: #304255;
  padding: 28px;
  background: #ffffffed;
  border-radius: 22px;
  box-shadow: 0 8px 34px #16397a0d;
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
label {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: center;
}
label b {
  font-size: 19px;
  color: var(--blue);
}
input {
  grid-column: 1/-1;
  width: 100%;
  height: 36px;
  margin: 3px 0 6px;
  accent-color: var(--blue);
  cursor: pointer;
}
.bar {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-block: 10px;
}
.bar i,
.bar span {
  display: block;
  border-radius: 5px;
  height: 9px;
}
.bar i {
  flex: 1;
  background: #eef2f6;
}
.bar span {
  background: #8faccf;
  transition: width 0.25s ease;
}
.bar + .bar span {
  background: #0575ef;
}
.bar b {
  min-width: 4em;
  text-align: right;
}
.results p {
  display: flex;
  align-items: center;
  justify-content: space-between;
  border-top: 1px solid #dfe6f0;
  margin-top: 20px;
  padding-top: 16px;
  font-size: 13px;
}
strong {
  font-size: 17px;
  color: var(--blue);
}
@media (max-width: 600px) {
  .example {
    font-size: 13px;
    padding: 18px;
  }
  .bar {
    gap: 7px;
  }
  strong {
    font-size: 15px;
  }
}
</style>
