<script setup lang="ts">
import { computed, ref, shallowRef } from 'vue'
import {
  ArrowUpRight,
  ArrowRight,
  ArrowDownToLine,
  ArrowUp,
  BookOpen,
  CalendarDays,
  CircleHelp,
  Clock3,
  LoaderCircle,
  RefreshCw,
  Route,
  Sparkles,
  ScanEye,
  Sunrise,
  ChartNoAxesCombined,
} from '@lucide/vue'
import { api, go } from './store'
import { useLive } from './station'
import Modal from './Modal.vue'
import {
  type Brief,
  type Plan,
  label,
  review,
  history,
  warnings,
  report,
  routing,
  windowName,
} from './opsCenter'

const emit = defineEmits<{ detail: [number] }>()
const data = shallowRef<Brief>()
const plan = shallowRef<Plan>()
const loading = ref(false)
const routeError = ref(false)
const explain = ref(false)
const day = ref('')
const inquiry = ref('')
const { sync, error } = useLive(async () => {
  loading.value = true
  try {
    const next = await api<Brief>('/insights/center')
    let result: Plan | undefined
    try {
      result = await routing(next)
    } catch {
      /* the report still works without roads */
    }
    routeError.value = !result
    data.value = next
    plan.value = result
    if (!next.sites[0].daily.some((d) => d.date === day.value)) day.value = ''
  } finally {
    loading.value = false
  }
})
const days = computed(() => (data.value ? history(data.value) : []))
const selected = computed(() =>
  Math.max(
    0,
    days.value.findIndex((d) => d.date === day.value),
  ),
)
const current = computed(() => days.value[selected.value])
const checks = computed(() => (data.value && selected.value ? review(data.value, selected.value) : []))
const alerts = computed(() => (data.value ? warnings(data.value) : []))
const max = computed(() => Math.max(1, ...days.value.map((d) => Math.max(d.received, d.picked))))
const stations = computed(() => data.value?.sites ?? [])
const coverage = computed(() => stations.value.filter((s) => s.forecast.total !== null).length)
const choices = [
  '预计明天下午各站到件量和排班缺口',
  '帮我筛选超过三天没有领取的包裹',
  '全校有哪些异常需要处理？',
  '全校千问解读，今天要优先处理什么？',
]
function ask(question: string) {
  if (question.trim()) go('assistant', 'studio:' + question.trim())
}
</script>
<template>
  <div class="studio">
    <div class="studio-top">
      <div>
        <button class="back" @click="emit('detail', 0)"><BookOpen :size="14" />站点洞察</button>
        <h1>智能运营</h1>
      </div>
      <div class="studio-actions">
        <button class="icon-btn" title="刷新" aria-label="刷新全校数据" :disabled="loading" @click="sync">
          <component :is="loading ? LoaderCircle : RefreshCw" :size="17" />
        </button>
        <button class="btn" @click="explain = true"><CircleHelp :size="16" />分析依据</button>
      </div>
    </div>
    <div v-if="error" role="alert" class="error-panel">
      {{ error }} <button class="link" @click="sync">重试</button>
    </div>
    <div v-if="!data && !error" class="card loading-panel" aria-label="正在读取全校记录"></div>
    <template v-if="data">
      <section class="digest">
        <div class="totals">
          <div class="date-line">
            <CalendarDays :size="16" /><span>全校日报</span>
            <select aria-label="日报日期" v-model="day">
              <option v-for="(d, i) in days" :key="d.date" :value="i ? d.date : ''">
                {{ i === 0 ? '今天' : d.date }}
              </option>
            </select>
          </div>
          <div class="main-stat">
            <strong>{{ current.received.toLocaleString() }}</strong
            >件首次入库
          </div>
          <div class="comparison">
            <span>签收 {{ current.picked }} 件</span><span>到站 {{ current.visits }} 人次</span
            ><span>净变化 {{ current.net > 0 ? '+' : '' }}{{ current.net }}</span>
          </div>
          <button class="save" @click="report(data, selected, plan)">
            <ArrowDownToLine :size="16" />下载全校日报
          </button>
        </div>
        <div class="graph">
          <div class="graph-key">
            <span>近 14 天</span><span class="dot">入库</span><span class="dot violet">签收</span>
          </div>
          <div class="bars" role="group" aria-label="按日查看全校业务">
            <button
              v-for="(d, i) in days"
              :key="d.date"
              :aria-pressed="i === selected"
              :title="d.date + ' 入库 ' + d.received + ' 件，签收 ' + d.picked + ' 件'"
              :aria-label="d.date + ' 入库 ' + d.received + ' 件，签收 ' + d.picked + ' 件'"
              @click="day = i ? d.date : ''"
            >
              <i :style="{ height: (100 * d.received) / max + '%' }"></i
              ><i :style="{ height: (100 * d.picked) / max + '%' }"></i>
            </button>
          </div>
          <div class="axis">
            <span>{{ days.at(-1)?.date.slice(5) }}</span
            ><span>{{ selected ? current.source : '截至 ' + data.at.slice(11, 16) + ' · 北京时间' }}</span
            ><span>{{ days[0].date.slice(5) }}</span>
          </div>
        </div>
      </section>
      <section v-if="selected" class="card archive">
        <h2>{{ current.date }} · 分站流水</h2>
        <div v-for="s in stations" :key="s.id" class="archived">
          <b>{{ s.name }}</b
          ><span>入库 {{ s.daily[selected].received }} 件</span>
          <span>签收 {{ s.daily[selected].picked }} 件</span><span>净变化 {{ s.daily[selected].net }}</span>
        </div>
        <div class="review">
          <b>当日复核建议</b>
          <p v-if="!checks.length">当日未发现时段外签收、异常出库或库存净增。</p>
          <p v-for="m in checks" :key="m">{{ m }}</p>
        </div>
        <button class="link" @click="day = ''">回到今天</button>
      </section>
      <template v-if="!selected">
        <section class="ask-box card">
          <form @submit.prevent="ask(inquiry)">
            <Sparkles :size="20" /><input
              aria-label="询问运营助手"
              maxlength="360"
              v-model="inquiry"
              placeholder="明天下午各站预计到件多少？"
            />
            <button class="send" type="submit" aria-label="发送给运营助手" :disabled="!inquiry.trim()">
              <ArrowUp :size="18" />
            </button>
          </form>
          <div class="presets">
            <button v-for="(q, i) in choices" :key="q" @click="ask(q)">
              {{ ['预测与排班', '筛选超期件', '异常分析', '综合研判'][i] }}<ArrowUpRight :size="13" />
            </button>
          </div>
        </section>
        <section class="card staff">
          <div class="title">
            <div>
              <h2><Sunrise :size="20" />明日到件与排班</h2>
              <p>{{ data.tomorrow }} · {{ coverage }} / {{ stations.length }} 站具备全天到件预测样本</p>
            </div>
            <button class="link" @click="ask(choices[0])">问助手<ArrowUpRight :size="14" /></button>
          </div>
          <div class="line keys">
            <span>站点</span><span>全天到件</span><span>下午到件</span><span>到站人数</span
            ><span>营业高峰 · 建议与已排</span><span>排班</span>
          </div>
          <article class="line" v-for="s in stations" :key="s.id">
            <button class="station" @click="emit('detail', s.id)">
              <b>{{ s.name }} <ArrowUpRight :size="12" /></b>
              <small>{{ s.campus }} · {{ s.forecast.samples }} 天记录</small>
            </button>
            <div class="estimate">
              <small>全天到件</small> <span v-if="s.forecast.total !== null">{{ s.forecast.total }} 件</span
              ><em v-else>样本不足</em>
              <small v-if="s.forecast.mae !== null">平均误差 {{ s.forecast.mae }} 件</small>
            </div>
            <div class="estimate">
              <small>下午到件</small
              ><span v-if="s.forecast.afternoon !== null">{{ s.forecast.afternoon }} 件</span
              ><em v-else>—</em>
            </div>
            <div class="estimate">
              <small>到站人数</small
              ><span v-if="s.forecast.people !== null">{{ s.forecast.people }} 人</span><em v-else>—</em>
            </div>
            <div v-if="s.forecast.peak" class="window">
              <span
                ><Clock3 :size="13" />{{ windowName(s.forecast.peak) }} ·
                {{ s.forecast.peak.visits }} 人次</span
              >
              <small
                >建议 {{ s.forecast.peak.needed }} 人 · 已排 {{ s.forecast.peak.scheduled }} 人
                <i v-if="s.forecast.peak.gap">缺 {{ s.forecast.peak.gap }} 人</i></small
              >
            </div>
            <em class="window" v-else>暂无明确高峰</em>
            <button
              class="roster"
              :aria-label="s.name + '明日排班'"
              @click="go('team', 'site:' + s.id + ':' + data.tomorrow)"
            >
              排班<ArrowUpRight :size="13" />
            </button>
          </article>
          <p>
            下午按 12–18 时统计。缺少近两周的对应样本时显示破折号。排班按每人次 3 分钟估算，需人工确认。
          </p>
        </section>
        <div class="split">
          <section class="card alerts">
            <div class="title">
              <div>
                <h2><ScanEye :size="20" />当前需核对</h2>
                <p>共 {{ alerts.length }} 项 · 按最新业务数据检测</p>
              </div>
            </div>
            <div v-if="alerts.length" class="scroll-list">
              <button
                v-for="item in alerts"
                :key="item.site + item.title"
                @click="go(item.page, item.focus)"
              >
                <div>
                  <span>{{ item.title }} · {{ label(data, item.site) }}</span
                  ><small>{{ item.body }}</small>
                </div>
                <ArrowUpRight :size="16" />
              </button>
            </div>
            <p v-else>当前没有触发异常规则。</p>
          </section>
          <section class="card transport">
            <div class="title">
              <div>
                <h2><Route :size="20" />在库调度建议</h2>
                <p>综合在途库存、站点余量、路网和排队人数</p>
              </div>
            </div>
            <p v-if="routeError" role="status">
              校园路网暂不可用。<button class="link" @click="sync">重试</button>
            </p>
            <template v-else-if="plan">
              <div class="scroll-list" v-if="plan.after.paths.length">
                <button v-for="(r, i) in plan.after.paths" :key="i" @click="go('lab', 'site:' + r.from)">
                  <div>
                    <span>{{ label(data, r.from) }} <ArrowRight :size="14" /> {{ label(data, r.to) }}</span>
                    <small>{{ r.carrier }} · {{ r.count }} 件 · 校园路网约 {{ r.meters }} 米</small>
                  </div>
                  <ArrowUpRight :size="16" />
                </button>
              </div>
              <p v-else>{{ plan.unmatched ? '暂未找到可用路线。' : '当前没有达到分流预警线的站点。' }}</p>
              <p v-if="plan.unmatched">{{ plan.unmatched }} 件暂未匹配，请核对余量和道路。</p>
            </template>
            <p>默认允许全部品牌。入库尺寸、品牌合作及调拨清单需人工核对，系统不会自动调拨。</p>
            <button class="link lab" @click="go('lab')">
              <ChartNoAxesCombined :size="16" />打开调度实验室
            </button>
          </section>
        </div>
      </template></template
    >
    <Modal v-if="explain" title="智能运营的分析依据" @close="explain = false" :width="550">
      <div class="source">
        <b>日报</b>
        <p>
          按北京时间展示最近 14 天。服务启动和每隔 15 分钟检查昨日是否已归档，保留 13
          个已结束日期的分站汇总。缺失日期按当前流水重建，今天只统计已发生的记录。到站人数按站点和日期去重后相加，排除宿舍配送。历史日报不套用今天的库存和当班数据。
        </p>
        <b>明日预测</b>
        <p>
          从首次有记录起，最多使用 42 个完整自然日。至少需要 14
          天历史，且同类指标最近两周有记录。用同星期加权与近两周均值分别预测，至少有 7
          天回测后选择平均绝对误差较低的结果。下午单独估算，结果不超过全天预测。
        </p>
        <b>排班缺口</b>
        <p>
          用同星期加权估算每小时到站人数，选营业时间内最高时段。按每位取件人 3
          分钟测算窗口数。已排只计覆盖完整时段、有库存权限且启用的站内人员，不含配送员。
        </p>
        <b>异常与容量</b>
        <p>
          近 7
          天按每个货架最近一次盘点检查差异。非营业时段按当前营业时间核对，排除配送及快递柜，可能包含延时营业。使用率达到
          85% 时提示分流，调拨目标为 78%，路程上限 2.4 公里。
        </p>
        <b>本地计算</b>
        <p>
          所有指标直接由业务记录计算。综合研判可由已配置的本地千问根据匿名汇总选择分析方向。无模型时使用规则，发送提醒或修改业务仍需人工确认。
        </p>
      </div>
    </Modal>
  </div>
</template>
<style scoped>
.studio {
  --space: clamp(18px, 2.1vw, 30px);
  --space-y: clamp(14px, 1.5vw, 20px);
  --sky: light-dark(#0072e0, #74bdff);
  --violet: light-dark(#766bdc, #b4aaff);
  --surface: color-mix(in srgb, var(--paper) 90%, var(--canvas));
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-y);
  container-type: inline-size;
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
.studio-top,
.studio-actions,
.date-line,
.comparison,
.main-stat,
.graph-key,
.graph-key span,
.axis,
.presets,
.title,
.source,
.controls,
.window span,
.totals .save,
.split button,
.studio h2,
.studio .link,
.ask-box form,
.presets button,
.station b,
.split span,
.roster,
.back {
  display: flex;
  align-items: center;
  gap: 8px;
}
.studio-top,
.title,
.axis,
.split .scroll-list button {
  justify-content: space-between;
}
.studio-top {
  margin-bottom: 3px;
}
.studio-top h1 {
  margin-top: 6px;
  font-size: clamp(29px, 3cqw, 40px);
  letter-spacing: -0.045em;
  line-height: 1.18;
}
.studio-top .btn,
.studio-top .icon-btn {
  border-radius: 99px;
  background: var(--paper);
  border: 0;
  min-height: 36px;
}
.studio-top .icon-btn {
  width: 36px;
}
.back {
  font-size: 13px;
  color: var(--accent);
  gap: 5px;
}
.studio .card {
  padding: var(--space);
}
.studio .link {
  font-size: 13px;
  gap: 4px;
  flex-shrink: 0;
}
.studio h2 {
  font-size: clamp(18px, 1.8cqw, 23px);
  letter-spacing: -0.04em;
  font-weight: 640;
  line-height: 1.35;
}
.studio h2 svg {
  color: var(--accent);
}
.studio p,
.studio small,
.studio em,
.source p {
  line-height: 1.55;
  font-size: 13px;
  color: var(--muted);
  font-style: normal;
}
.studio p {
  margin-top: 6px;
}
.studio .loading-panel {
  min-height: 240px;
}
.error-panel {
  padding: 16px;
  border-radius: 14px;
  background: var(--soft);
  display: flex;
  justify-content: space-between;
}
.digest {
  --hero-ink: light-dark(#101f3d, #f2f8ff);
  display: grid;
  align-items: center;
  grid-template-columns: minmax(300px, 0.83fr) 1.4fr;
  gap: clamp(20px, 4cqw, 96px);
  padding: clamp(22px, 3cqw, 44px);
  border-radius: 28px;
  color: var(--hero-ink);
  border: 1px solid light-dark(#fff, #344259);
  background:
    radial-gradient(70% 150% at 102% -12%, light-dark(#ddd8ff, #36346c), transparent 78%),
    radial-gradient(55% 206% at -5% 14%, light-dark(#d3ebff, #133968), transparent),
    linear-gradient(110deg, light-dark(#f0f6ff, #132b45), light-dark(#f5f7ff, #18283e));
  box-shadow:
    inset 0 1px #ffffff1f,
    0 6px 19px #17325407;
}
.date-line {
  font-weight: 580;
  font-size: 15px;
}
.date-line select {
  appearance: auto;
  background: light-dark(#ffffffab, #ffffff15);
  border-radius: 24px;
  padding: 3px 10px;
  border: 1px solid #ffffff3b;
  color: inherit;
  min-height: 30px;
  height: 31px;
  font-size: 13px;
  font-weight: 520;
  cursor: pointer;
}
.date-line option {
  color: var(--ink);
  background: var(--paper);
}
.main-stat {
  align-items: baseline;
  gap: 12px;
  flex-wrap: wrap;
  margin: 18px 0 12px;
  font-weight: 500;
}
.main-stat strong {
  font-weight: 600;
  font-size: clamp(48px, 5cqw, 74px);
  letter-spacing: -0.065em;
  line-height: 1.1;
}
.comparison {
  gap: 8px 14px;
  flex-wrap: wrap;
  font-size: 13px;
  opacity: 0.83;
}
.totals .save {
  font-size: 14px;
  font-weight: 550;
  color: var(--paper);
  background: var(--ink);
  border-radius: 40px;
  padding: 11px 17px;
  margin-top: 21px;
  box-shadow: 0 6px 10px #091c3710;
}
.totals .save:hover {
  transform: translateY(-2px);
}
.graph {
  min-width: 0;
}
.graph-key {
  font-size: 13px;
  gap: 16px;
}
.graph-key span:first-child {
  margin-right: auto;
  font-weight: 560;
}
.dot:before {
  content: '';
  width: 9px;
  height: 9px;
  border-radius: 4px;
  background: var(--sky);
}
.violet:before {
  background: var(--violet);
}
.bars {
  margin-top: 21px;
  display: flex;
  flex-direction: row-reverse;
  height: clamp(130px, 12cqw, 170px);
  background: linear-gradient(
      transparent calc(100% - 1px),
      color-mix(in srgb, var(--hero-ink) 9%, transparent) 0
    )
    top / 100% 25%;
}
.bars button {
  display: flex;
  align-items: flex-end;
  justify-content: center;
  gap: clamp(1px, 0.27cqw, 4px);
  height: 100%;
  flex: 1;
  min-width: 0;
  position: relative;
  border-radius: 9px;
}
.bars button[aria-pressed='true'],
.bars button:hover {
  background: light-dark(#fff8, #ffffff15);
}
.bars i {
  display: block;
  width: 28%;
  max-width: 15px;
  border-radius: 7px 7px 2px 2px;
  background: linear-gradient(var(--sky), color-mix(in srgb, var(--sky) 78%, transparent));
  opacity: 0.64;
  transition:
    height 0.38s ease,
    opacity 0.24s;
}
.bars i + i {
  background: linear-gradient(var(--violet), color-mix(in srgb, var(--violet) 60%, transparent));
}
.bars button[aria-pressed='true'] i,
.bars button:hover i {
  opacity: 1;
}
.axis {
  font-size: 12px;
  margin-top: 12px;
  opacity: 0.72;
  text-align: center;
}
.axis span {
  white-space: nowrap;
}
.ask-box.card {
  display: grid;
  align-items: center;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 16px;
  padding: 14px 18px;
}
.ask-box form {
  border-radius: 30px;
  background: var(--canvas);
  padding: 6px 6px 6px 17px;
  color: var(--accent);
}
.ask-box form:focus-within {
  box-shadow: 0 0 0 2px var(--accent);
}
.ask-box input {
  min-width: 0;
  flex: 1;
  background: transparent;
  border: none;
  outline: none;
  box-shadow: none;
  height: 34px;
  padding: 3px 5px;
  font-size: 14px;
}
.ask-box .send {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  color: white;
  background: var(--brand);
}
.presets {
  gap: 8px;
  flex-wrap: wrap;
}
.presets button,
.roster {
  border-radius: 22px;
  font-size: 13px;
  gap: 3px;
  padding: 8px 12px;
  font-weight: 540;
  color: var(--subtle);
  background: var(--tint);
}
.presets button:hover {
  color: var(--accent);
  background: var(--soft);
}
.title {
  margin-bottom: 18px;
}
.line,
.archived {
  display: grid;
  align-items: center;
  gap: 12px;
  grid-template-columns: 1.4fr 1fr 1fr 1fr 1.62fr auto;
  padding: 16px 0;
  border-bottom: 1px solid var(--line);
}
.keys {
  font-size: 12px;
  padding: 0 0 12px;
  color: var(--muted);
}
.keys span:last-child {
  min-width: 66px;
  text-align: center;
}
.station {
  text-align: left;
  overflow-wrap: anywhere;
}
.station b {
  font-size: 15px;
  font-weight: 590;
  gap: 5px;
}
.station:hover b {
  color: var(--accent);
}
.station svg {
  opacity: 0.63;
}
.line small {
  display: block;
  margin-top: 4px;
  font-size: 12px;
}
.line .estimate small:first-child {
  display: none;
}
.line span,
.line .station {
  font-weight: 540;
}
.line .window span {
  gap: 5px;
}
.line i {
  font-style: normal;
  margin-left: 3px;
  color: light-dark(#b34f0e, #ffb661);
  font-weight: 580;
}
.roster {
  color: var(--accent);
  background: var(--soft);
  justify-self: end;
}
.roster:hover {
  background: var(--accent);
  color: var(--paper);
}
.staff > p {
  margin-top: 16px;
}
.split {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-y);
}
.split .card {
  min-width: 0;
}
.scroll-list {
  max-height: 326px;
  overflow: auto;
  overscroll-behavior: contain;
  padding-right: 6px;
}
.scroll-list button {
  width: 100%;
  padding: 14px 0;
  border-top: 1px solid var(--line);
  text-align: left;
  overflow-wrap: anywhere;
}
.scroll-list button:hover,
.scroll-list button:hover > svg {
  color: var(--accent);
}
.scroll-list button > svg {
  color: var(--muted);
}
.scroll-list button small {
  display: block;
  margin-top: 5px;
}
.split .scroll-list span {
  font-weight: 560;
  flex-wrap: wrap;
  gap: 6px;
}
.lab {
  margin-top: 21px;
}
.source {
  flex-direction: column;
  align-items: stretch;
  margin-top: 13px;
}
.source b {
  margin-top: 10px;
}
.archived {
  grid-template-columns: 1.4fr 1fr 1fr 1fr;
  overflow-wrap: anywhere;
}
.review {
  margin-top: 18px;
  background: var(--tint);
  padding: 16px 18px;
  border-radius: 18px;
}
.archive .link {
  margin-top: 18px;
}
@container (max-width:1020px) {
  .ask-box.card {
    grid-template-columns: minmax(0, 1fr);
    gap: 11px;
  }
  .presets {
    justify-content: center;
  }
  .line {
    grid-template-columns: 1.3fr 1fr 1fr 1fr 1.85fr auto;
    gap: 8px;
    font-size: 13px;
  }
}
@container (max-width:855px) {
  .line.keys {
    display: none;
  }
  .line {
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }
  .line .estimate small:first-child {
    display: block;
    margin: 0 0 4px;
  }
  .line .station {
    grid-column: 1/3;
  }
  .roster {
    grid-row: 1;
    grid-column: 3;
  }
  .line .window {
    grid-column: 1/-1;
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .line .window small {
    margin: 0;
  }
  .staff .title {
    margin-bottom: 4px;
  }
  .digest {
    gap: 18px;
    grid-template-columns: minmax(260px, 1fr) 1.5fr;
  }
  .axis {
    font-size: 11px;
  }
}
@container (max-width:700px) {
  .split,
  .digest {
    grid-template-columns: minmax(0, 1fr);
  }
  .digest {
    gap: 23px;
  }
  .totals {
    position: relative;
  }
  .totals .save {
    position: absolute;
    right: 0;
    top: -3px;
    padding: 9px 14px;
    font-size: 13px;
    margin: 0;
  }
  .bars {
    height: 115px;
    margin-top: 13px;
  }
  .archive .archived {
    grid-template-columns: 1fr 1fr;
  }
}
@container (max-width:540px) {
  .ask-box.card {
    padding: 13px;
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 7px;
  }
  .presets button {
    justify-content: space-between;
  }
  .studio-actions {
    gap: 5px;
  }
  .studio-top .btn {
    font-size: 13px;
    padding: 8px 12px;
  }
  .title {
    align-items: start;
  }
  .title .link {
    font-size: 12px;
  }
  .studio .card {
    border-radius: 21px;
  }
  .main-stat {
    margin: 12px 0 10px;
  }
  .axis {
    gap: 3px;
  }
}
@container (max-width:405px) {
  .totals .save {
    position: static;
    margin-top: 16px;
  }
  .digest {
    padding: 18px;
  }
  .axis {
    font-size: 10px;
  }
  .comparison {
    font-size: 12px;
    gap: 5px 10px;
  }
  .staff h2 {
    font-size: 16px;
  }
  .staff .title,
  .staff .window {
    flex-wrap: wrap;
  }
  .studio-top h1 {
    font-size: 26px;
  }
  .studio-top .btn svg {
    display: none;
  }
  .line {
    font-size: 13px;
    gap: 13px 7px;
  }
  .line em {
    font-size: 12px;
  }
  .line .station b {
    font-size: 14px;
  }
  .presets button {
    padding: 7px 9px;
  }
}
</style>
