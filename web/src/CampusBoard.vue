<script setup lang="ts">
import { computed } from 'vue'
import { ArrowRightLeft, Truck } from '@lucide/vue'
import { load, type CampusSite } from './campusPins'
const props = defineProps<{ sites: CampusSite[]; selected: number; transfers: number; admin: boolean }>()
defineEmits<{ choose: [number]; jobs: ['transfer' | 'delivery'] }>()
const rows = computed(() => props.sites.map((s) => ({ ...s, ...load(s) })))
const sum = (key: 'used' | 'capacity' | 'delivery' | 'waiting') =>
  props.sites.reduce((n, s) => n + s[key], 0)
</script>
<template>
  <section class="overview">
    <div class="heading">
      <b>{{ admin ? '驿站列表' : '本站运营' }}</b
      ><span>{{ rows.length }} 站</span>
    </div>
    <div class="grid">
      <button
        v-for="s in rows"
        :key="s.id"
        :data-level="s.level"
        :aria-pressed="selected === s.id"
        @click="$emit('choose', s.id)"
      >
        <span class="dial" :style="{ '--load': Math.min(100, s.percent) + '%' }"
          ><b>{{ s.id }}</b></span
        >
        <span class="label"
          ><strong>{{ s.name }}</strong
          ><small>{{ s.campus }} · {{ s.used }} / {{ s.capacity }} · {{ s.label }}</small></span
        >
        <span class="percent">{{ s.percent }}%</span>
      </button>
    </div>
    <div class="stats">
      <span
        >在库 <b>{{ sum('used') }}</b> / {{ sum('capacity') }}</span
      ><span
        >排队 <b>{{ sum('waiting') }}</b> 人</span
      >
    </div>
    <div class="actions">
      <button :disabled="!transfers" @click="$emit('jobs', 'transfer')">
        <ArrowRightLeft :size="14" />跨站调拨 <strong>{{ transfers }}</strong>
      </button>
      <button :disabled="!sum('delivery')" @click="$emit('jobs', 'delivery')">
        <Truck :size="14" />宿舍配送 <strong>{{ sum('delivery') }}</strong>
      </button>
    </div>
  </section>
</template>
<style scoped>
.overview {
  display: flex;
  flex-direction: column;
  gap: 9px;
  min-height: 0;
}
.heading,
.stats,
.grid button,
.actions,
.actions button {
  display: flex;
  align-items: center;
}
.heading,
.stats {
  justify-content: space-between;
  padding: 0 7px;
  gap: 4px;
  color: var(--muted);
  font-size: 12px;
}
.heading b {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
}
.grid {
  display: grid;
  gap: 3px;
}
.grid button {
  gap: 10px;
  padding: 10px 9px;
  border-radius: 15px;
  text-align: left;
  min-width: 0;
}
.grid button:hover,
.actions button:hover {
  background: var(--tint);
}
.grid button[aria-pressed='true'] {
  background: light-dark(#fff9, #ffffff16);
  box-shadow:
    0 3px 16px #1838630d,
    inset 0 0 0 1px light-dark(#fff9, #fff1);
}
.grid button[aria-pressed='true'] strong {
  color: var(--accent);
}
.dial {
  flex: none;
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  position: relative;
  font-size: 12px;
}
.dial:before {
  content: '';
  position: absolute;
  inset: 0;
  background: conic-gradient(
    var(--status) var(--load),
    color-mix(in srgb, var(--status) 17%, transparent) 0
  );
  border-radius: 50%;
  mask: radial-gradient(closest-side, transparent 77%, black 82%);
}
.label {
  display: grid;
  min-width: 0;
  gap: 2px;
  font-size: 13px;
}
.label strong {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  font-weight: 600;
}
.label small {
  letter-spacing: -0.025em;
  white-space: nowrap;
}
.label small,
.stats {
  font-size: 11px;
  color: var(--muted);
}
.percent {
  font-size: 12px;
  letter-spacing: -0.035em;
  margin-left: auto;
  font-variant-numeric: tabular-nums;
  font-weight: 550;
}
.stats {
  padding-top: 8px;
  border-top: 1px solid var(--line);
}
.stats b {
  color: var(--ink);
}
.actions {
  gap: 5px;
}
.actions button {
  flex: 1;
  border-radius: 12px;
  font-size: 11px;
  gap: 4px;
  justify-content: center;
  background: light-dark(#fff8, #fff1);
  font-weight: 530;
  padding: 10px 0;
  white-space: nowrap;
}
.actions strong {
  color: var(--accent);
}
@media (max-height: 820px) {
  .grid button {
    padding-block: 6px;
  }
  .overview {
    gap: 7px;
  }
}
@media (max-height: 710px) {
  .grid button {
    padding-block: 4px;
  }
  .label small {
    font-size: 10px;
  }
  .dial {
    width: 26px;
    height: 26px;
  }
}

@media (min-width: 1051px) and (max-height: 780px) {
  .grid button {
    padding-block: 3px;
  }
  .overview {
    gap: 5px;
  }
  .label {
    gap: 0;
  }
  .grid .label small {
    font-size: 10px;
  }
}
</style>
