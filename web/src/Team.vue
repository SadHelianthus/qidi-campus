<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { CalendarDays, ChevronLeft, ChevronRight, Plus, ShieldCheck, UsersRound } from '@lucide/vue'
import { api, can, state, roles, today, go, notify } from './store'
import { useLive } from './station'
import Modal from './Modal.vue'
type Employee = {
  id: number
  name: string
  role: 'manager' | 'driver' | 'courier'
  enabled: number
  disabled: string[]
  intake: number
  pickup: number
  handoff: number
  tickets: number
  delivered: number
  assigned: number
  minutes: number | null
  rating: number | null
}
type Shift = { id: number; employee: number; day: string; start: number; end: number }
type Team = {
  employees: Employee[]
  shifts: Shift[]
  service: { complaints: number; total: number; rating: number | null } | null
}
const manager = state.admin || state.user.role === 'manager'
const edit = computed(() => manager && can('plan'))
const permissions = {
  manage_jobs: '配送调度',
  manage_tickets: '工单处理',
  manage_stock: '入库与库存',
  manage_queue: '预约与叫号',
  reports: '全景与预测',
  plan: '员工排班',
}
const day = ref(/^site:\d+:(\d{4}-\d{2}-\d{2})$/.exec(String(state.focus))?.[1] || today()),
  site = ref(state.user.site || Number(String(state.focus).split(':')[1]) || 1)
const team = ref<Team>(),
  sites = ref<{ id: number; name: string; campus: string }[]>([])
const { sync, error } = useLive(async () => {
  const date = day.value,
    id = site.value
  if (!date) return
  const [data, all] = await Promise.all([
    api<Team>('/team?site=' + id + '&day=' + date),
    api<typeof sites.value>('/branches'),
  ])
  if (date === day.value && id === site.value) {
    team.value = data
    sites.value = all
  }
})
watch([day, site], () => {
  team.value = undefined
  void sync()
})
function offset(n: number) {
  const d = new Date((day.value || today()) + 'T00:00:00Z')
  d.setUTCDate(d.getUTCDate() + n)
  return d.toISOString().slice(0, 10)
}
const days = computed(() => Array.from({ length: 7 }, (_, i) => offset(i)))
const time = (m: number) => [Math.floor(m / 60), m % 60].map((i) => String(i).padStart(2, '0')).join(':')
const min = (s: string) => Number(s.slice(0, 2)) * 60 + Number(s.slice(3))
const modal = ref<'add' | 'remove' | 'limits' | ''>(''),
  employee = ref<Employee>(),
  date = ref(''),
  start = ref('09:00'),
  end = ref('18:00'),
  shift = ref<Shift>(),
  disabled = ref<string[]>([])
const busy = ref(false),
  failure = ref('')
const choices = computed(() =>
  Object.entries(permissions).filter(
    ([k]) =>
      employee.value?.role === 'manager' ||
      k === (employee.value?.role === 'driver' ? 'manage_jobs' : 'manage_stock'),
  ),
)
function open(e: Employee, d: string, s?: Shift, limits = false) {
  if (!edit.value) return
  employee.value = e
  date.value = d
  shift.value = s
  disabled.value = [...e.disabled]
  failure.value = ''
  modal.value = limits ? 'limits' : s ? 'remove' : 'add'
}
function toggle(k: string) {
  disabled.value = disabled.value.includes(k)
    ? disabled.value.filter((i) => i !== k)
    : [...disabled.value, k]
}
async function submit() {
  if (!employee.value || busy.value) return
  busy.value = true
  failure.value = ''
  try {
    await api('/team', 'POST', {
      action: modal.value,
      employee: employee.value.id,
      id: shift.value?.id,
      day: date.value,
      start: shift.value?.start ?? min(start.value),
      end: shift.value?.end ?? min(end.value),
      disabled: disabled.value,
    })
    notify(modal.value === 'limits' ? '权限已更新' : '排班已更新')
    modal.value = ''
    await sync()
  } catch (e) {
    failure.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
const pct = (x: number, y: number) => (y ? Math.round((x / y) * 100) + '%' : '—')
const scheduled = computed(
  () => new Set(team.value?.shifts.filter((s) => s.day === day.value).map((s) => s.employee)).size,
)
</script>
<template>
  <div class="team">
    <header class="page-heading">
      <h1>{{ manager ? '排班绩效' : '我的班次' }}</h1>
      <select aria-label="员工所属站点" v-model="site" v-if="sites.length > 1">
        <option v-for="s in sites" :value="s.id" :key="s.id">{{ s.campus }} · {{ s.name }}</option>
      </select>
    </header>
    <div class="line">
      <div class="date">
        <button aria-label="上一周" @click="day = offset(-7)"><ChevronLeft :size="17" /></button
        ><input type="date" aria-label="排班起始日期" v-model="day" @blur="day ||= today()" /><button
          aria-label="下一周"
          @click="day = offset(7)"
        >
          <ChevronRight :size="17" />
        </button>
      </div>
      <button class="link" @click="day = today()">回到今天</button>
      <button class="btn primary" v-if="state.admin" @click="go('network', 'site:' + site)">
        <UsersRound :size="16" />管理员工
      </button>
    </div>
    <p role="alert" v-if="error">{{ error }} <button class="link" @click="sync">重试</button></p>
    <template v-if="team">
      <section v-if="team.service" class="facts">
        <div>
          <span>当日排班</span
          ><strong
            >{{ scheduled }}<small> / {{ team.employees.length }} 人</small></strong
          >
        </div>
        <div>
          <span>新建工单</span><strong>{{ team.service.total }}</strong>
        </div>
        <div>
          <span>投诉占比</span><strong>{{ pct(team.service.complaints, team.service.total) }}</strong>
        </div>
        <div>
          <span>工单满意度</span><strong>{{ team.service.rating ?? '—' }}<small> / 5</small></strong>
        </div>
      </section>
      <section class="card schedule">
        <div class="heading">
          <h2><CalendarDays :size="19" />七天排班</h2>
          <span class="muted">{{
            edit ? '点击日期格安排班次，点击已有班次撤销' : '仅查看已安排的班次'
          }}</span>
        </div>
        <div v-if="team.employees.length" class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>成员</th>
                <th v-for="d in days" :class="{ today: d === today() }" :key="d">
                  {{ d.slice(5).replace('-', '/') }} 周{{ '日一二三四五六'[new Date(d).getUTCDay()] }}
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="e in team.employees" :key="e.id">
                <td>
                  <b>{{ e.name }}</b
                  ><small>{{ e.enabled ? roles[e.role] : '已停用' }}</small>
                </td>
                <td v-for="d in days" :key="d">
                  <button
                    v-for="s in team.shifts.filter((s) => s.day === d && s.employee === e.id)"
                    class="shift"
                    :class="e.role"
                    :key="s.id"
                    :disabled="!edit"
                    @click="open(e, d, s)"
                  >
                    {{ time(s.start) }} – {{ time(s.end) }}
                  </button>
                  <button
                    v-if="e.enabled && edit"
                    class="add"
                    :aria-label="e.name + ' ' + d + ' 排班'"
                    @click="open(e, d)"
                  >
                    <Plus :size="14" />
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else class="empty">
          <UsersRound :size="32" /><b>此站点还没有员工</b
          ><button v-if="state.admin" class="link" @click="go('network', 'site:' + site)">
            前往站点服务添加员工
          </button>
        </div>
      </section>
      <section class="card" v-if="team.employees.length">
        <div class="heading">
          <h2>当日工作量</h2>
          <span class="muted">{{ day }}</span>
        </div>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>成员</th>
                <th>交接</th>
                <th>入库</th>
                <th>取件</th>
                <th>结单</th>
                <th>配送完成率</th>
                <th>平均用时</th>
                <th>配送评分</th>
                <th v-if="state.admin">操作权限</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="e in team.employees" :key="e.id">
                <td>{{ e.name }}</td>
                <td>{{ e.handoff }}</td>
                <td>{{ e.intake }}</td>
                <td>{{ e.pickup }}</td>
                <td>{{ e.tickets }}</td>
                <td>
                  {{ pct(e.delivered, e.assigned) }}
                  <span class="muted" v-if="e.assigned">({{ e.delivered }}/{{ e.assigned }})</span>
                </td>
                <td>{{ e.minutes === null ? '—' : e.minutes + ' 分钟' }}</td>
                <td>{{ e.rating ?? '—' }}</td>
                <td v-if="state.admin">
                  <button class="link" @click="open(e, day, undefined, true)">
                    <ShieldCheck :size="16" />{{ e.disabled.length ? '已限制' : '设置权限' }}
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p class="muted">
          配送完成率按当日办结及当日申请仍在途的任务统计。平均用时从申请至签收。无数据时显示横线。
        </p>
      </section>
    </template>
    <Modal
      v-if="modal && employee"
      :title="modal === 'limits' ? '操作权限' : modal === 'add' ? '安排班次' : '撤销班次'"
      @close="!busy && (modal = '')"
    >
      <form id="shift" @submit.prevent="submit">
        <h3>{{ employee.name }} · {{ roles[employee.role] }}</h3>
        <template v-if="modal === 'add'"
          ><p>{{ date }}</p>
          <div class="hours">
            <label class="field">开始时间<input required type="time" v-model="start" /></label
            ><label class="field">结束时间<input required type="time" v-model="end" /></label></div
        ></template>
        <p v-else-if="modal === 'remove' && shift">
          确定撤销 {{ date }} 的 {{ time(shift.start) }} – {{ time(shift.end) }} 班次吗？
        </p>
        <template v-else
          ><p>仅可限制此角色已有的操作权限。保存后立即生效。</p>
          <label class="limit" v-for="[key, title] in choices" :key="key"
            >{{ title
            }}<input type="checkbox" :checked="!disabled.includes(key)" @change="toggle(key)" /></label
        ></template>
        <p class="error" role="alert" v-if="failure">{{ failure }}</p>
      </form>
      <template #footer
        ><button class="btn" :disabled="busy" @click="modal = ''">取消</button
        ><button class="btn primary" form="shift" :disabled="busy">
          {{ modal === 'remove' ? '撤销班次' : modal === 'limits' ? '保存权限' : '保存班次' }}
        </button></template
      >
    </Modal>
  </div>
</template>
<style scoped>
.team {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 18px;
  container-type: inline-size;
}
.page-heading {
  margin: 0;
  flex-wrap: wrap;
  gap: 9px;
}
.page-heading select {
  max-width: 100%;
}
.line,
.date,
.heading,
h2,
.limit {
  display: flex;
  align-items: center;
  gap: 10px;
}
.line,
.heading {
  flex-wrap: wrap;
}
.date {
  background: var(--paper);
  border-radius: 30px;
  padding: 3px 8px;
  gap: 3px;
}
.date input {
  border: none;
  padding: 0;
  height: 34px;
  width: 143px;
  text-align: center;
  background: transparent;
}
.date button {
  width: 31px;
  display: grid;
  place-items: center;
  height: 30px;
  border-radius: 50%;
}
.date button:hover {
  background: var(--soft);
  color: var(--accent);
}
.line .btn {
  margin-left: auto;
}
.facts {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 15px;
}
.facts > div {
  background: var(--paper);
  border-radius: 22px;
  display: grid;
  padding: 22px 25px;
  gap: 6px;
}
.facts > div:first-child {
  background:
    radial-gradient(ellipse at 98% 15%, #8cb4ff55, transparent 78%),
    linear-gradient(120deg, #1663ce, #2867e3);
  color: white;
}
.facts span {
  font-size: 14px;
  opacity: 0.85;
}
.facts strong {
  font-size: 34px;
  letter-spacing: -0.035em;
  line-height: 1.24;
}
.facts small {
  font-size: 14px;
  opacity: 0.65;
  font-weight: 500;
}
.card {
  padding: 0;
  overflow: hidden;
  min-width: 0;
}
.heading {
  padding: 21px 24px;
  justify-content: space-between;
}
.schedule h2 svg {
  color: var(--accent);
}
.muted {
  font-size: 13px;
}
.card p {
  padding: 16px 22px;
}
th,
td {
  white-space: nowrap;
}
.schedule td,
.schedule th {
  padding: 13px 9px;
  text-align: center;
}
td:first-child,
th:first-child {
  position: sticky;
  left: 0;
  background: var(--paper);
  z-index: 1;
  box-shadow: 1px 0 var(--line);
  padding-inline: 20px;
  text-align: left;
}
.today {
  color: var(--accent);
  background: var(--soft);
}
td small {
  display: block;
  color: var(--muted);
}
.shift,
.add {
  display: block;
  margin: 3px auto;
  width: 100%;
  min-width: 100px;
  border-radius: 9px;
  font-size: 12px;
  padding: 7px;
  color: var(--accent);
  background: var(--soft);
  font-weight: 540;
}
.shift.driver {
  background: light-dark(#e5f8f3, #18423a);
  color: light-dark(#007757, #97e6c4);
}
.shift.courier {
  background: light-dark(#f6efff, #372353);
  color: light-dark(#7745bd, #c9afff);
}
.shift:disabled {
  opacity: 1;
}
.add {
  color: var(--muted);
  background: none;
  display: grid;
  place-items: center;
  height: 32px;
}
.add:hover {
  color: var(--accent);
  background: var(--soft);
}
.hours {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}
#shift p {
  margin: 13px 0;
}
.limit {
  justify-content: space-between;
  padding: 12px 0;
  border-top: 1px solid var(--line);
}
.limit input {
  width: 19px;
  height: 19px;
  accent-color: var(--brand);
}
@container (max-width:660px) {
  .facts {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 9px;
  }
  .facts > div {
    padding: 15px 17px;
  }
  .facts strong {
    font-size: 28px;
  }
  .heading {
    padding: 16px;
  }
  .line .btn {
    margin-left: 0;
  }
  td:first-child,
  th:first-child {
    padding-inline: 10px;
  }
  .line {
    gap: 7px;
  }
  .date input {
    width: 133px;
  }
}
</style>
