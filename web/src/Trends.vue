<script setup lang="ts">
import RollingNumber from './RollingNumber.vue'
import { onMounted, onBeforeUnmount, ref, computed, watch } from 'vue'
import { dark, reducedMotion } from './theme'
import { use, init, graphic, type ECharts } from 'echarts/core'
import { ChartColumn, ChartSpline } from '@lucide/vue'
import { LineChart, BarChart } from 'echarts/charts'
import { TooltipComponent, GridComponent } from 'echarts/components'
import { SVGRenderer } from 'echarts/renderers'
import { api, notify, state, type Report } from './store'
use([LineChart, BarChart, GridComponent, TooltipComponent, SVGRenderer])

const props = defineProps<{ report?: Report; days?: number }>()
const range = ref(7)
const data = ref<Report>()
const current = computed(() => props.report || data.value || state.report!)
const el = ref<HTMLElement>()
let chart: ECharts | undefined
let observer: ResizeObserver
const palette = ['#007aff', '#59b6ed', '#615bc5', '#8c85ef', '#36b5a4', '#b5b6bd']
const bars = ref(localStorage.getItem('qidi.graph') === 'bar')
watch(bars, (v) => localStorage.setItem('qidi.graph', v ? 'bar' : 'line'))
function toggleSeries(i: number) {
  if (!enabled.value[1 - i] && enabled.value[i]) enabled.value[1 - i] = true
  enabled.value[i] = !enabled.value[i]
}
const total = computed(() => current.value.carriers.reduce((a, b) => a + b.count, 0))
const slices = computed(() => {
  const companies = current.value.carriers
  const items =
    companies.length > 6
      ? [
          ...companies.slice(0, 5),
          { name: '其他', count: companies.slice(5).reduce((a, b) => a + b.count, 0) },
        ]
      : companies
  let offset = 0
  return items.map((c, i) => {
    const part = (100 * c.count) / (total.value || 1)
    const item = { ...c, part, offset, color: palette[i] }
    offset += part
    return item
  })
})
// Arc endpoints are in percentage units so very small sectors keep their proper order.
function arc(start: number, share: number) {
  const angle = Math.PI / 50
  const gap = Math.min(0.28, share * 0.09)
  const a = (start + gap) * angle,
    b = (start + share - gap) * angle
  const c = Math.min(0.043, (b - a) / 3)
  const point = (r: number, t: number) => [60 + Math.cos(t) * r, 60 + Math.sin(t) * r].join(' ')
  const long = Number(b - a - 2 * c > Math.PI)
  const round = c * 47
  return [
    'M',
    point(56, a + c),
    'A',
    56,
    56,
    0,
    long,
    1,
    point(56, b - c),
    'Q',
    point(56, b),
    point(56 - round, b),
    'L',
    point(41 + round, b),
    'Q',
    point(41, b),
    point(41, b - c),
    'A',
    41,
    41,
    0,
    long,
    0,
    point(41, a + c),
    'Q',
    point(41, a),
    point(41 + round, a),
    'L',
    point(56 - round, a),
    'Q',
    point(56, a),
    point(56, a + c),
    'Z',
  ].join(' ')
}
const hovered = ref(-1),
  pinned = ref(-1)
const highlighted = computed(() => (hovered.value < 0 ? pinned.value : hovered.value))
function pin(index: number) {
  pinned.value = pinned.value === index ? -1 : index
  hovered.value = -1
}
watch(current, () => {
  hovered.value = -1
  pinned.value = -1
})
const active = computed(() => slices.value[highlighted.value])
const lines = [
  { name: '入库量', color: '#007aff', key: 'received' },
  { name: '取件量', color: '#6a59d8', key: 'picked' },
] as const
const enabled = ref([true, true])
function draw() {
  if (!chart || !current.value) return
  const rows = current.value.trend
  const isSmall = chart.getWidth() < 400
  const gray = dark.value ? '#aaaab0' : '#727278'
  chart.setOption(
    {
      animation: !reducedMotion.value,
      animationDuration: 450,
      animationEasing: 'cubicOut',
      grid: {
        left: isSmall ? 34 : 40,
        right: bars.value ? 8 : 22,
        top: 13,
        bottom: 30,
        outerBoundsMode: 'none',
      },
      tooltip: {
        trigger: 'axis',
        confine: true,
        borderWidth: 0,
        padding: [10, 14],
        borderRadius: 11,
        valueFormatter: (v: number) => v.toLocaleString() + ' 件',
        backgroundColor: '#1d1d1ff5',
        extraCssText: 'box-shadow:0 8px 26px #112e3029',
        textStyle: { fontSize: 12, color: '#fff' },
        axisPointer: {
          type: bars.value ? 'shadow' : 'line',
          shadowStyle: { color: '#8694a915' },
          lineStyle: { color: '#93aaa9', type: 'dashed' },
        },
      },
      xAxis: {
        type: 'category',
        data: rows.map((r) => r.label),
        boundaryGap: bars.value,
        axisTick: { show: false },
        axisLine: { show: false },
        axisLabel: {
          margin: 14,
          color: gray,
          fontSize: isSmall ? 10 : 12,
          fontFamily: 'Inter Variable',
          hideOverlap: true,
        },
      },
      yAxis: {
        type: 'value',
        minInterval: 1,
        splitNumber: 4,
        axisLabel: { margin: 12, color: gray, fontFamily: 'Inter Variable', fontSize: 12 },
        splitLine: { lineStyle: { type: 'dashed', color: dark.value ? '#343438' : '#e8e8ed' } },
      },
      series: lines.flatMap<Record<string, unknown>>((line, i) => {
        if (!enabled.value[i]) return []
        const common = { name: line.name, color: line.color, data: rows.map((r) => r[line.key]) }
        if (bars.value)
          return [
            {
              ...common,
              type: 'bar',
              barMaxWidth: 22,
              barGap: '20%',
              itemStyle: {
                borderRadius: [5, 5, 0, 0],
                color: new graphic.LinearGradient(0, 0, 0, 1, [
                  { offset: 0, color: line.color },
                  { offset: 1, color: line.color + 'a1' },
                ]),
              },
            },
          ]
        return [
          {
            ...common,
            type: 'line',
            smooth: 0.32,
            smoothMonotone: 'x',
            symbol: 'circle',
            showSymbol: rows.length === 7,
            symbolSize: 6,
            lineStyle: { width: 2.8, color: line.color, cap: 'round' },
            itemStyle: { color: dark.value ? '#1c1c1e' : '#fff', borderWidth: 2, borderColor: line.color },
            emphasis: {
              scale: 1.45,
              itemStyle: { color: line.color, borderColor: '#fff', borderWidth: 2 },
            },
            areaStyle: {
              color: new graphic.LinearGradient(0, 0, 0, 1, [
                { offset: 0, color: line.color + '48' },
                { offset: 0.65, color: line.color + '0f' },
                { offset: 1, color: line.color + '00' },
              ]),
            },
          },
        ]
      }),
    },
    true,
  )
}
watch([current, enabled, dark, bars, reducedMotion], draw, { deep: true })
watch([range, () => state.report], async ([v], _, onCleanup) => {
  let expired = false
  onCleanup(() => {
    expired = true
  })
  if (props.report || !state.report) return
  try {
    const result = v === 7 ? undefined : await api<Report>('/dashboard?days=' + v)
    if (!expired && v === range.value) data.value = result
  } catch (e) {
    if (expired) return
    notify((e as Error).message, 'error')
    range.value = 7
  }
})
onMounted(() => {
  chart = init(el.value!, undefined, { renderer: 'svg' })
  draw()
  observer = new ResizeObserver(() => {
    if (
      !chart ||
      (chart.getWidth() === el.value?.clientWidth && chart.getHeight() === el.value?.clientHeight)
    )
      return
    chart.resize()
    draw()
  })
  observer.observe(el.value!)
})
onBeforeUnmount(() => {
  observer?.disconnect()
  chart?.dispose()
})
</script>
<template>
  <div class="duo">
    <section class="card traffic">
      <header class="card-header">
        <h2>包裹流量趋势</h2>
        <div class="legend">
          <button
            v-for="(line, i) in lines"
            :key="line.name"
            :class="{ off: !enabled[i] }"
            :aria-pressed="enabled[i]"
            @click="toggleSeries(i)"
          >
            <i :style="{ background: line.color }"></i>{{ line.name }}
          </button>
        </div>
        <button
          class="viewgraph icon-btn"
          :title="bars ? '切换到折线图' : '切换到柱状图'"
          :aria-label="bars ? '切换到折线图' : '切换到柱状图'"
          @click="bars = !bars"
        >
          <component :is="bars ? ChartSpline : ChartColumn" :size="17" />
        </button>
        <select v-if="!props.report" v-model.number="range" aria-label="统计时段">
          <option v-for="n in [7, 14, 30]" :key="n" :value="n">近 {{ n }} 天</option>
        </select>
      </header>
      <div
        class="chart"
        ref="el"
        role="img"
        :aria-label="
          '每日' +
          lines
            .filter((_, i) => enabled[i])
            .map((l) => l.name)
            .join('和') +
          (bars ? '柱状图' : '折线图')
        "
      ></div>
    </section>
    <section class="card carriers">
      <header class="card-header">
        <h2>快递公司占比</h2>
        <span class="muted">近 {{ props.days || range }} 天</span>
      </header>
      <div v-if="total" class="distribution">
        <div class="ring">
          <svg viewBox="0 0 120 120" role="img" aria-label="快递公司入库量占比图">
            <circle
              v-if="slices.length === 1"
              cx="60"
              cy="60"
              r="48.5"
              fill="none"
              stroke-width="15"
              :stroke="slices[0].color"
            />
            <path
              v-for="(item, i) in slices.length > 1 ? slices : []"
              :key="item.name"
              :d="arc(item.offset, item.part)"
              :fill="item.color"
              :class="{ focus: highlighted === i, dim: highlighted >= 0 && highlighted !== i }"
              @mouseenter="hovered = i"
              @mouseleave="hovered = -1"
              @click="pin(i)"
            />
          </svg>
          <div>
            <strong><RollingNumber :value="(active?.count ?? total).toLocaleString()" /></strong
            ><span>{{ active?.name || '入库总量' }}</span>
          </div>
        </div>
        <ul>
          <li v-for="(item, i) in slices" :key="item.name">
            <button
              :class="{ selected: highlighted === i }"
              @mouseenter="hovered = i"
              @mouseleave="hovered = -1"
              @focus="hovered = i"
              @blur="hovered = -1"
              @click="pin(i)"
              :aria-pressed="pinned === i"
              :aria-label="item.name + ' ' + item.count + ' 件，占比 ' + item.part.toFixed(1) + '%'"
            >
              <i :style="{ background: item.color }"></i><span class="truncate">{{ item.name }}</span
              ><b>{{ item.part.toFixed(1) }}%</b>
            </button>
          </li>
        </ul>
      </div>
      <div v-else class="empty">所选时段内暂无入库记录</div>
    </section>
  </div>
</template>
<style scoped>
.traffic,
.carriers {
  display: flex;
  flex-direction: column;
  container-type: inline-size;
}
.card-header {
  height: 72px;
  padding-block: 0;
  flex-wrap: wrap;
  gap: 10px;
}
h2 {
  display: flex;
  align-items: center;
  gap: 9px;
}
h2 svg {
  color: var(--muted);
}
.legend,
.legend button,
li button,
.distribution {
  display: flex;
  align-items: center;
}
.legend {
  gap: 18px;
  margin-left: auto;
}
.legend button,
.muted {
  font-size: 12px;
  color: var(--subtle);
  gap: 7px;
  white-space: nowrap;
}
.legend button.off {
  opacity: 0.4;
  text-decoration: line-through;
}
i {
  display: inline-block;
  width: 9px;
  height: 9px;
  border-radius: 50%;
  flex-shrink: 0;
}
select {
  height: 31px;
  font-size: 12px;
  border-radius: 8px;
  color: var(--subtle);
  margin-left: 0;
  padding-inline: 9px;
}
.chart {
  height: clamp(200px, 15.4vw, 266px);
  margin: 0 15px 18px 16px;
}
.distribution {
  flex: 1;
  justify-content: space-evenly;
  gap: 4%;
  padding: 0 5% 22px;
}
.ring {
  position: relative;
  flex: 0 1 49%;
  max-width: 212px;
}
.ring svg {
  display: block;
  transform: rotate(-90deg);
  width: 100%;
}

.viewgraph {
  width: 31px;
  height: 31px;
  border: 1px solid var(--stroke);
  border-radius: 9px;
  color: var(--subtle);
  margin-left: 4px;
}
.viewgraph:hover {
  color: var(--accent);
  background: var(--soft);
}
.legend i {
  border-radius: 4px;
  width: 13px;
  height: 4px;
}
.ring path {
  cursor: pointer;
  transform-origin: center;
  transition:
    opacity 0.22s,
    transform 0.22s;
}
.ring path.focus {
  transform: scale(1.05);
}
.ring path.dim {
  opacity: 0.42;
}
.ring:before {
  content: '';
  position: absolute;
  inset: 20%;
  border-radius: 50%;
  background: radial-gradient(circle at 50% 80%, var(--tint), transparent 75%);
}
.ring div {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  pointer-events: none;
  font-size: 12px;
  color: var(--muted);
}
.ring strong {
  font-size: clamp(21px, 7cqw, 32px);
  letter-spacing: -0.04em;
  color: var(--ink);
  line-height: 1.4;
}
ul {
  list-style: none;
  padding: 0;
  flex: 1;
  max-width: 207px;
  min-width: 131px;
}
li button {
  width: 100%;
  border-radius: 8px;
  gap: 9px;
  font-size: 13px;
  color: var(--subtle);
  padding: 6px 8px;
}
li button.selected {
  background: var(--canvas);
  color: var(--ink);
}
li b {
  margin-left: auto;
  font-weight: 560;
  color: var(--ink);
}
@container (max-width:483px) {
  .distribution {
    gap: 5%;
    padding-inline: 5%;
  }
  li button {
    padding-inline: 3px;
    font-size: 12px;
    gap: 7px;
  }
  ul {
    min-width: 118px;
  }
  .viewgraph {
    margin-left: auto;
  }

  .traffic .card-header {
    height: auto;
    padding: 16px;
    row-gap: 10px;
  }
  .legend {
    gap: 14px;
    order: 3;
    width: 100%;
  }
  .chart {
    height: 180px;
    margin-inline: 6px;
  }
}
@container (max-width:315px) {
  .card-header h2 {
    font-size: 15px;
  }
  .card-header h2 svg {
    display: none;
  }
  .traffic .card-header {
    padding: 13px;
    gap: 7px;
  }
  .viewgraph {
    margin-left: auto;
  }
  .card-header select {
    padding-inline: 5px;
  }
  .ring strong {
    font-size: 18px;
  }
  .ring div {
    font-size: 10px;
  }
}
</style>
