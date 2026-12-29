<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import {
  Activity,
  Database,
  Download,
  Upload,
  RotateCcw,
  CirclePlus,
  Cpu,
  ChevronRight,
  Smartphone,
  UsersRound,
  RefreshCw,
} from '@lucide/vue'
import { api, notify, go } from './store'
import Modal from './Modal.vue'

interface Status {
  routes: { route: string; count: number; errors: number; p95: number; rate: number }[]
  uptime: number
  bytes: number
  sessions: number
  mean: number
  samples: number
  p95: number
  model: boolean
  voice: boolean
  busy: boolean
  files: { file: string; bytes: number }[]
}
const info = ref<Status>(),
  error = ref(''),
  busy = ref(false),
  selected = ref(''),
  password = ref(''),
  upload = ref<HTMLInputElement>(),
  code = ref('')
function closeRestore() {
  if (busy.value) return
  selected.value = password.value = error.value = ''
}
const history = ref<number[]>([])
const size = (n: number) => (n / 1048576).toFixed(2) + ' MB'
const types: Record<string, string> = {
  import: '已导入',
  auto: '每日自动',
  manual: '手动备份',
  before: '恢复前保护',
}
const fmt = (n: string) => n.replace(/^(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d).*$/, '$1-$2-$3 $4:$5:$6')
let timer = 0,
  seq = 0
async function load() {
  const v = ++seq
  try {
    const s = await api<Status>('/system')
    if (v !== seq) return
    info.value = s
    history.value = [...history.value.slice(-35), s.mean]
    error.value = ''
  } catch (e) {
    if (seq === v) error.value = (e as Error).message
  }
}
function prepareRestore(file: string) {
  selected.value = file
  password.value = ''
  error.value = ''
}
async function run(action: 'save' | 'restore' | 'import', file?: File) {
  if (busy.value) return
  busy.value = true
  try {
    if (action === 'import') {
      if (!file) return
      if (file.size > 64 * 1024 * 1024) throw Error('上传文件不能超过 64 MB')
      const r = await fetch('/api/backup', { method: 'POST', body: file })
      if (!r.ok) throw Error((await r.json()).error)
      notify('备份已导入，尚未替换当前数据')
    } else {
      await api('/system', 'POST', { action, file: selected.value, password: password.value })
      if (action === 'restore') {
        location.replace('/')
        location.reload()
        return
      }
      notify('备份已创建')
    }
    await load()
  } catch (e) {
    notify((e as Error).message, 'error')
    if (selected.value) error.value = (e as Error).message
  } finally {
    busy.value = false
    password.value = ''
    if (upload.value) upload.value.value = ''
  }
}
onMounted(async () => {
  void load()
  timer = window.setInterval(() => {
    if (!document.hidden && !selected.value) void load()
  }, 10000)
  if (location.protocol === 'https:')
    code.value = await (await import('qrcode')).toDataURL(location.origin, { margin: 2 })
})
onUnmounted(() => clearInterval(timer))
</script>
<template>
  <div class="system">
    <div class="page-heading">
      <h1>系统中心</h1>
      <button class="btn" @click="load"><RefreshCw :size="15" />刷新</button>
    </div>
    <p v-if="error && !selected" class="error">{{ error }}</p>
    <div v-if="!info && !error" class="loading-panel"></div>
    <template v-if="info">
      <section class="metrics">
        <article class="card health" :class="{ unreachable: error && !selected }">
          <h2><Activity :size="19" />{{ error && !selected ? '状态更新失败' : '服务运行中' }}</h2>
          <b
            >{{ Math.floor(info.uptime / 3600) }}<small> 小时 </small>{{ Math.floor(info.uptime / 60) % 60
            }}<small> 分钟</small></b
          >
          <p>{{ error && !selected ? '上次成功获取的数据' : '每 10 秒刷新 · Rust / Axum' }}</p>
        </article>
        <article class="card">
          <h2><Database :size="18" />数据库</h2>
          <b>{{ size(info.bytes) }}</b>
          <p><UsersRound :size="14" />{{ info.sessions }} 个有效会话</p>
        </article>
        <article class="card">
          <h2><Activity :size="18" />平均响应时间</h2>
          <b>{{ info.mean.toFixed(1) }} <small>ms</small></b>
          <p>最近 {{ info.samples }} 次 · P95 为 {{ info.p95.toFixed(1) }} ms</p>
          <div v-if="history.length > 1" class="pulse">
            <i
              v-for="(v, i) in history"
              :key="i"
              :style="{ height: Math.max(3, (v / Math.max(...history, 1)) * 100) + '%' }"
            ></i>
          </div>
        </article>
        <article class="card">
          <h2><Cpu :size="20" />本地千问</h2>
          <b>{{ info.model ? (info.busy ? '推理中' : '已安装') : '未安装' }}</b>
          <p>语音识别{{ info.voice ? '已安装' : '未安装' }}</p>
        </article>
      </section>
      <section class="card perf">
        <h2>接口表现</h2>
        <p class="muted">服务启动以来的请求和错误数，P95 取各接口最近 200 次响应，含 4xx 和 5xx。</p>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>接口</th>
                <th>请求</th>
                <th>耗时 P95</th>
                <th>错误</th>
                <th>错误率</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="r in [...info.routes].sort((a, b) => b.count - a.count)" :key="r.route">
                <td>
                  <code>{{ r.route }}</code>
                </td>
                <td>{{ r.count }}</td>
                <td>{{ r.p95.toFixed(1) }} ms</td>
                <td>{{ r.errors }}</td>
                <td :class="{ alarm: r.errors }">{{ r.rate.toFixed(1) }}%</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
      <section class="backups card">
        <header>
          <h2>数据备份</h2>
          <div>
            <input
              hidden
              type="file"
              ref="upload"
              accept=".sqlite3"
              @change="run('import', upload?.files?.[0])"
            /><button class="btn" :disabled="busy" @click="upload?.click()">
              <Upload :size="16" />导入备份
            </button>
            <button class="btn primary" :disabled="busy" @click="run('save')">
              <CirclePlus :size="16" />立即备份
            </button>
          </div>
        </header>
        <p>
          每天运行时自动备份，保留近 7
          份自动快照。导出的文件含账号和业务数据，请妥善保管。导入后需要单独确认恢复。
        </p>
        <div class="row" v-for="f in info.files" :key="f.file">
          <div>
            <b>{{ types[f.file.split('-').at(-1)!.split('.')[0]] }}</b><small
              >{{ fmt(f.file) }}　{{ size(f.bytes) }}</small
            >
          </div>
          <div>
            <a class="link" :download="f.file" :href="'/api/backup/' + f.file"
              ><Download :size="15" />导出</a
            >
            <button class="link" @click="prepareRestore(f.file)"><RotateCcw :size="15" />恢复</button>
          </div>
        </div>
      </section>
      <article class="card phone">
        <div>
          <h2><Smartphone :size="19" />手机联动</h2>
          <p>
            {{
              code
                ? '请在同一局域网用手机扫描右侧二维码。'
                : '本机模式。双击「启动手机联动.command」可在独立的非演示库上启用 HTTPS 局域网访问。'
            }}使用受信任连接后，在浏览器菜单选择「添加到主屏幕」或「安装应用」。
          </p>
          <button @click="go('network')" class="link">管理站点与员工<ChevronRight :size="15" /></button>
        </div>
        <img v-if="code" :src="code" width="124" alt="访问当前站点" />
      </article>
    </template>
    <Modal v-if="selected" title="恢复整个数据库" @close="closeRestore">
      <p>
        即将替换为 {{ fmt(selected) }} 的快照，包括所有账号和密码。系统会先保存当前版本，并退出所有会话。
      </p>
      <label
        >当前超级管理员密码<input type="password" v-model="password" autocomplete="current-password"
      /></label>
      <p class="error" v-if="error">{{ error }}</p>
      <template #footer
        ><button class="btn" :disabled="busy" @click="closeRestore">取消</button
        ><button class="btn danger" :disabled="busy || !password" @click="run('restore')">
          确认恢复
        </button></template
      >
    </Modal>
  </div>
</template>
<style scoped>
.perf {
  padding: 24px;
  min-width: 0;
}
.perf p {
  margin: 6px 0 15px;
}
.perf .table-wrap {
  max-height: 275px;
  overflow: auto;
}
.perf th {
  position: sticky;
  top: 0;
  z-index: 1;
}
.perf td {
  font-size: 13px;
  white-space: nowrap;
}
.perf .alarm {
  color: light-dark(#b95116, #ffb57c);
}
.system {
  max-width: 1150px;
  margin: auto;
}
.metrics {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 15px;
}
.card {
  padding: clamp(19px, 2vw, 32px);
  min-width: 0;
}
h2,
.row,
.row div,
header,
header div,
.metrics p,
.phone {
  display: flex;
  align-items: center;
  gap: 10px;
}
.metrics h2 {
  color: var(--subtle);
  font-size: 15px;
  font-weight: 500;
}
.metrics h2 svg {
  color: var(--accent);
}
.metrics b {
  font-size: clamp(24px, 2vw, 32px);
  display: block;
  letter-spacing: -0.04em;
  margin: 14px 0 5px;
}
small,
p {
  font-size: 13px;
  letter-spacing: 0;
  color: var(--muted);
  font-weight: 400;
  line-height: 1.8;
}
.metrics .health {
  background: linear-gradient(140deg, #085cd4, #2786f2 68%, #65b9fc);
  color: #fff;
}
.metrics .health * {
  color: #fff;
}
.metrics article {
  position: relative;
  overflow: hidden;
}
.pulse {
  position: absolute;
  inset: auto 0 0;
  display: flex;
  align-items: flex-end;
  height: 34px;
  gap: 2px;
  justify-content: flex-end;
}
.pulse i {
  width: 5px;
  background: var(--accent);
  opacity: 0.18;
  border-radius: 5px;
}
.backups,
.phone {
  margin-top: 18px;
}
header,
.row,
.phone {
  justify-content: space-between;
  flex-wrap: wrap;
}
.backups > p,
.phone p {
  margin: 12px 0 19px;
}
.row {
  padding: 16px 0;
  border-top: 1px solid var(--line);
}
.row div {
  gap: 20px;
  flex-wrap: wrap;
}
.row a {
  text-decoration: none;
}
.phone div {
  flex: 1 1 300px;
}
.phone img {
  border-radius: 18px;
}
label {
  display: grid;
  margin: 18px 0 8px;
  gap: 8px;
}
@media (max-width: 1000px) {
  .metrics {
    grid-template-columns: 1fr 1fr;
  }
}
@media (max-width: 550px) {
  .metrics {
    gap: 8px;
  }
  .metrics .card {
    padding: 16px 11px;
  }
  .metrics b {
    font-size: 20px;
  }
  .metrics h2 {
    font-size: 13px;
    gap: 6px;
  }
  .metrics p,
  small {
    font-size: 11px;
  }
  .row div {
    gap: 9px;
  }
  .row div:last-child {
    margin-left: auto;
    gap: 18px;
  }
}
.health.unreachable {
  background: var(--muted);
}
</style>
