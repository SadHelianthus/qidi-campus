<script setup lang="ts">
import RollingNumber from './RollingNumber.vue'
import { computed, ref, shallowRef, watch } from 'vue'
import {
  CalendarDays,
  ChevronRight,
  Clock3,
  Download,
  PackageCheck,
  PackagePlus,
  UsersRound,
  Wallet,
} from '@lucide/vue'
import { api, go, notify, state, type Report } from './store'
import Pager from './Pager.vue'
import Trends from './Trends.vue'

const requested = ref(7)
const report = shallowRef<Report>(state.report!)
const range = computed(() => report.value.trend.length)
const loading = ref(false)
const page = ref(1)
const size = 7

// Ignore outdated responses when a different period is selected or the station data changes.
watch([requested, () => state.report], async ([days, current], _, onCleanup) => {
  if (!current) return
  let stale = false
  onCleanup(() => {
    stale = true
  })
  loading.value = true
  try {
    const next = current.trend.length === days ? current : await api<Report>('/dashboard?days=' + days)
    if (stale) return
    if (range.value !== days) page.value = 1
    report.value = next
  } catch (e) {
    if (stale) return
    requested.value = 7
    notify((e as Error).message, 'error')
  } finally {
    if (!stale) loading.value = false
  }
})

const period = computed(() => {
  const days = report.value.trend
  return days[0].date + ' 至 ' + days[days.length - 1].date
})
const rows = computed(() =>
  report.value.trend
    .slice()
    .reverse()
    .slice((page.value - 1) * size, page.value * size),
)
const count = (n: number) => n.toLocaleString('zh-CN')
const amount = (n: number) =>
  n.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
const metrics = computed(() => {
  const sum = (field: 'received' | 'picked' | 'revenue') =>
    report.value.trend.reduce((total, day) => total + day[field], 0)
  const received = sum('received')
  const picked = sum('picked')
  return [
    {
      name: '累计入库',
      icon: PackagePlus,
      color: '#007aff',
      value: count(received),
      unit: '件',
      note: '日均入库 ' + (received / range.value).toFixed(1) + ' 件',
    },
    {
      name: '累计取件',
      icon: PackageCheck,
      color: '#2ba477',
      value: count(picked),
      unit: '件',
      note: '日均取件 ' + (picked / range.value).toFixed(1) + ' 件',
    },
    {
      name: '活跃学生数',
      icon: UsersRound,
      color: '#8563df',
      value: count(report.value.stats.activeUsers),
      unit: '人',
      note: '寄取件学生，每人计一次',
    },
    {
      name: '模拟实收金额',
      icon: Wallet,
      color: '#e68635',
      value: amount(sum('revenue')),
      unit: '元',
      note: '按支付日统计，已扣除退款',
    },
  ]
})

function exportCsv() {
  const lines = ['日期,入库量（件）,取件量（件）,新增寄件订单（单）,模拟实收（元）']
  for (const day of report.value.trend) {
    lines.push([day.date, day.received, day.picked, day.orders, day.revenue.toFixed(2)].join(','))
  }
  const data = new Blob(['\ufeff', lines.join('\r\n'), '\r\n'], { type: 'text/csv;charset=utf-8' })
  const url = URL.createObjectURL(data)
  const link = document.createElement('a')
  link.href = url
  link.download = '栖递每日明细_' + period.value.replaceAll(' ', '') + '.csv'
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}
</script>

<template>
  <div class="reports" :aria-busy="loading">
    <div class="page-heading">
      <h1>数据统计</h1>
      <div class="controls">
        <select v-model.number="requested" aria-label="统计时段">
          <option v-for="days in [7, 14, 30]" :key="days" :value="days">近 {{ days }} 天</option>
        </select>
        <button class="btn primary" :disabled="loading" @click="exportCsv">
          <Download :size="16" />{{ loading ? '正在加载' : '导出 CSV' }}
        </button>
      </div>
    </div>

    <div class="metrics card">
      <section v-for="item in metrics" :key="item.name" class="metric" :style="{ '--tone': item.color }">
        <h3>
          <i><component :is="item.icon" :size="18" /></i>{{ item.name }}
        </h3>
        <div>
          <RollingNumber :value="item.value" /><small>{{ item.unit }}</small>
        </div>
        <p>{{ item.note }}</p>
      </section>
    </div>

    <Trends :report="report" :days="range" />

    <section class="card detail">
      <header class="card-header">
        <h2>每日明细</h2>
        <span class="muted"><CalendarDays :size="14" />{{ period }}</span>
        <button class="overdue" @click="go('parcels', 'overdue')">
          <Clock3 :size="15" />当前超 72 小时未取 {{ state.report?.stats.overdue }} 件
          <ChevronRight :size="14" />
        </button>
      </header>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>日期</th>
              <th>入库<span>量（件）</span></th>
              <th>取件<span>量（件）</span></th>
              <th><span>新增</span>寄件<span>订单（单）</span></th>
              <th>模拟实收<span>（元）</span></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="day in rows" :key="day.date">
              <td>
                <time :datetime="day.date"
                  ><span>{{ day.date.slice(0, 5) }}</span
                  >{{ day.date.slice(5) }}</time
                >
              </td>
              <td>{{ count(day.received) }}</td>
              <td>{{ count(day.picked) }}</td>
              <td>{{ count(day.orders) }}</td>
              <td>¥{{ amount(day.revenue) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <Pager v-model="page" :total="range" :size="size" />
    </section>
    <p class="muted note">
      统计周期按北京时间计算，包含今天。已取消的申请计入新增寄件订单。活跃学生指在此期间取过件，或提交过寄件申请且未取消的学生。
    </p>
  </div>
</template>

<style scoped>
.reports {
  --gap: clamp(15px, 1.38vw, 24px);
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--gap);
  container-type: inline-size;
}
.page-heading {
  margin: 0;
}
.controls,
.metric h3,
.card-header .muted,
.overdue {
  display: flex;
  align-items: center;
  gap: 10px;
}
.controls select {
  height: 38px;
}
.metrics {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  padding-block: 19px;
}
.metric + .metric {
  border-left: 1px solid var(--line);
}
.metric {
  padding: 0 clamp(16px, 2.3cqw, 36px);
}
.metric h3 {
  color: light-dark(#555d6b, var(--secondary));
  font-size: 14px;
  font-weight: 520;
}
.metric i {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  border-radius: 10px;
  color: var(--tone);
  background: color-mix(in srgb, var(--tone) 12%, var(--paper));
}
.metric div {
  font-size: clamp(25px, 2.7cqw, 36px);
  line-height: 1.25;
  font-weight: 680;
  letter-spacing: -0.035em;
  margin: 10px 0 6px;
  overflow-wrap: anywhere;
}
.metric small {
  font-size: 13px;
  font-weight: 400;
  margin-left: 7px;
  color: var(--muted);
}
.metric p,
.note {
  font-size: 12px;
  color: var(--muted);
}
.card-header {
  justify-content: flex-start;
  flex-wrap: wrap;
}
.card-header .muted {
  font-size: 12px;
  gap: 6px;
}
.overdue {
  font-size: 13px;
  margin-left: auto;
  color: var(--accent);
  gap: 6px;
}
.overdue:hover {
  color: #c44b0c;
}
table {
  font-variant-numeric: tabular-nums;
}
td:not(:first-child),
th:not(:first-child) {
  text-align: right;
}
td:last-child {
  font-weight: 550;
}
@container (max-width: 800px) {
  .metric {
    padding-inline: 14px;
  }
  .metric h3 {
    font-size: 13px;
    gap: 7px;
  }
  .metric i {
    width: 27px;
    height: 27px;
    border-radius: 8px;
  }
  .metric p {
    font-size: 11px;
  }
}
@container (max-width: 700px) {
  .metrics {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    padding: 0;
  }
  .metric:nth-child(3) {
    border-left: 0;
  }
  .metric:nth-child(n + 3) {
    border-top: 1px solid var(--line);
  }
  .metric {
    padding: 13px;
  }
  .metric div {
    font-size: clamp(20px, 6cqw, 27px);
  }
  .overdue {
    margin-left: 0;
  }
  td,
  th {
    font-size: 12px;
    padding-inline: 6px;
  }
  th span,
  time span {
    display: none;
  }
  .controls {
    gap: 7px;
  }
  .controls select {
    padding-inline: 7px;
    font-size: 13px;
  }
}
@container (max-width: 440px) {
  .metric p {
    text-wrap: balance;
  }
  .metric h3 {
    font-size: 12px;
  }
  .metric small {
    font-size: 11px;
    margin-left: 4px;
  }
  .card-header .muted {
    order: 1;
    width: 100%;
  }
  .overdue {
    margin-left: auto;
    font-size: 12px;
  }
}
</style>
