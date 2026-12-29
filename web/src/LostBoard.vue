<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Check, ChevronLeft, CircleCheck, MapPin, Plus, Search, ShieldCheck } from '@lucide/vue'
import Modal from './Modal.vue'
import { api, dateTime, notify } from './store'
import { useLive } from './station'
import { studentActivity } from './studentActivity'

defineEmits<{ close: [] }>()
const kinds = { lost: '我丢失了', found: '我捡到了', mistaken: '我误拿了' }
const labels = { lost: '寻物', found: '招领', mistaken: '误拿' }
const categories = ['纸箱', '快递袋', '文件袋', '保温箱', '其他包装']
type Kind = keyof typeof kinds
type Claim = { id: number; evidence: string; approved: boolean }
type Post = {
  id: number
  mine: boolean
  kind: Kind
  category: string
  site: string
  at: string
  status: 'open' | 'resolved'
  claims: Claim[]
}
const posts = ref<Post[]>([])
const loading = ref(true),
  mine = ref(false),
  adding = ref(false)
const site = ref(0),
  kind = ref<Kind>('lost'),
  category = ref('纸箱')
const selected = ref(0),
  evidence = ref(''),
  busy = ref(false),
  problem = ref('')
const action = ref<{ post: number; id: number; name: 'withdraw' | 'confirm' }>()
const { sync, error } = useLive(async () => {
  const data = await api<{ posts: Post[] }>('/student/found')
  posts.value = data.posts
  loading.value = false
})
const sites = computed(() => studentActivity.sites)
watch(
  sites,
  (s) => {
    if (s.length && !s.some((item) => item.id === site.value)) site.value = s[0].id
  },
  { immediate: true },
)
const list = computed(() =>
  posts.value.filter((p) => (mine.value ? p.mine || p.claims.length : p.status === 'open')),
)
function reset() {
  problem.value = ''
  selected.value = 0
  evidence.value = ''
  adding.value = false
  action.value = undefined
}
function choose(personal: boolean) {
  reset()
  mine.value = personal
}
function toggleClaim(id: number) {
  const next = id === selected.value ? 0 : id
  reset()
  selected.value = next
}
function ask(post: number, id: number, name: 'withdraw' | 'confirm') {
  reset()
  action.value = { post, id, name }
}
async function update(name: 'publish' | 'claim' | 'confirm' | 'withdraw', id?: number) {
  if (busy.value) return
  busy.value = true
  problem.value = ''
  try {
    const payload =
      name === 'publish'
        ? { site: site.value, kind: kind.value, category: category.value }
        : name === 'claim'
          ? { id, evidence: evidence.value.trim() }
          : { id }
    await api('/student/found', 'POST', { action: name, ...payload })
    choose(true)
    await sync()
    notify(
      {
        publish: '登记已发布',
        claim: '已向登记人提交线索',
        confirm: '已确认，请携带凭证到站核对',
        withdraw: '已撤回登记',
      }[name],
    )
  } catch (e) {
    problem.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <Modal title="失物招领" :width="510" @close="$emit('close')">
    <section class="board">
      <div class="info">
        <ShieldCheck :size="20" />
        <p>
          公告只展示类别、驿站和时间。请勿提交姓名、联系方式、完整运单号或取件码。交接时请携带原始凭证到站核对。
        </p>
      </div>
      <template v-if="adding">
        <button class="link" @click="reset"><ChevronLeft :size="17" />返回列表</button>
        <div class="switch">
          <button v-for="(title, k) in kinds" :key="k" :aria-pressed="kind === k" @click="kind = k">
            {{ title }}
          </button>
        </div>
        <label
          >包装类型
          <select v-model="category">
            <option v-for="c in categories" :key="c">{{ c }}</option>
          </select>
        </label>
        <label
          >交接驿站
          <select v-model="site">
            <option v-for="s in sites" :key="s.id" :value="s.id">{{ s.campus }} · {{ s.name }}</option>
          </select>
        </label>
        <small>发布后学生可在大厅查看 30 天，也可随时在「我的」中撤回。</small>
        <button class="btn primary" :disabled="!site || busy" @click="update('publish')">发布登记</button>
      </template>
      <template v-else>
        <div class="row">
          <div class="switch">
            <button :aria-pressed="!mine" @click="choose(false)">大厅</button>
            <button :aria-pressed="mine" @click="choose(true)">我的</button>
          </div>
          <button
            class="btn primary"
            @click="
              () => {
                reset()
                adding = true
              }
            "
          >
            <Plus :size="16" />登记
          </button>
        </div>
        <p v-if="error" role="alert">{{ error }} <button class="link" @click="sync">重试</button></p>
        <p v-else-if="loading">正在同步登记…</p>
        <div v-else-if="!list.length" class="blank">
          <Search :size="30" />{{ mine ? '还没有参与的登记' : '最近 30 天没有待处理的登记' }}
        </div>
        <article v-for="p in list" :key="p.id">
          <div class="row">
            <strong>{{ labels[p.kind] }} · {{ p.category }}</strong
            ><small>{{ p.mine ? '我发布的 · ' : '' }}{{ dateTime(p.at) }}</small>
          </div>
          <small><MapPin :size="14" />{{ p.site }} · 编号 {{ p.id }}</small>
          <template v-if="p.status === 'resolved'">
            <b
              ><CircleCheck :size="16" />
              {{ p.mine || p.claims.some((c) => c.approved) ? '已确认线索，请到站核对' : '登记已结束' }}</b
            >
          </template>
          <template v-else-if="p.mine">
            <div class="row proof" v-for="c in p.claims" :key="c.id">
              <span>{{ c.evidence }}</span>
              <button class="link" @click="ask(p.id, c.id, 'confirm')"><Check :size="16" />确认线索</button>
            </div>
            <button class="link" @click="ask(p.id, p.id, 'withdraw')">撤回登记</button>
          </template>
          <b v-else-if="p.claims.length">已提交线索，等待核对</b>
          <template v-else>
            <button class="link" @click="toggleClaim(p.id)">
              {{ p.id === selected ? '取消提交' : p.kind === 'lost' ? '提供线索' : '申请认领' }}
            </button>
            <template v-if="selected === p.id">
              <input
                v-model="evidence"
                aria-label="核对线索"
                maxlength="60"
                placeholder="例如，蓝色胶带，右上角有折痕"
              />
              <small>线索仅本人和登记人可见。</small>
              <button
                class="btn primary"
                :disabled="busy || evidence.trim().length < 2"
                @click="update('claim', p.id)"
              >
                提交线索
              </button>
            </template>
          </template>
          <div v-if="action?.post === p.id" class="confirm">
            <p>
              {{
                action.name === 'withdraw'
                  ? '撤回后将删除相关线索，确定撤回吗？'
                  : '确认后将通知对方并结束登记，仍需当面核对。'
              }}
            </p>
            <div class="row">
              <button class="link" @click="reset">取消</button>
              <button class="btn primary" :disabled="busy" @click="update(action.name, action.id)">
                {{ action.name === 'withdraw' ? '确定撤回' : '确认并结束' }}
              </button>
            </div>
          </div>
        </article>
      </template>
      <p class="error" v-if="problem" role="alert">{{ problem }}</p>
    </section>
  </Modal>
</template>
<style scoped>
.board,
article,
label,
.confirm,
.blank {
  display: grid;
  gap: 12px;
  grid-template-columns: minmax(0, 1fr);
  font-size: 14px;
}
.row,
.info,
.switch,
button,
b,
small {
  display: flex;
  align-items: center;
  gap: 7px;
}
.info,
.confirm {
  padding: 14px;
  border-radius: 17px;
  background: var(--soft);
  color: var(--accent);
  line-height: 1.6;
  font-size: 13px;
}
.info {
  align-items: flex-start;
  gap: 12px;
}
.row {
  justify-content: space-between;
  flex-wrap: wrap;
}
.switch {
  gap: 2px;
  background: var(--tint);
  padding: 4px;
  border-radius: 16px;
}
button {
  justify-content: center;
}
.switch button {
  flex: 1;
  padding: 7px 13px;
  border-radius: 12px;
  white-space: nowrap;
  font-size: 13px;
}
.switch [aria-pressed='true'] {
  background: var(--paper);
  color: var(--accent);
  box-shadow: 0 2px 6px #22385414;
}
article {
  background: var(--paper);
  border-radius: 19px;
  padding: 17px;
  box-shadow: inset 0 0 0 1px var(--line);
}
small {
  font-size: 13px;
  color: var(--muted);
  line-height: 1.5;
}
b {
  font-weight: 540;
  color: var(--green);
  font-size: 13px;
}
.link {
  justify-self: start;
}
.btn {
  padding: 10px 16px;
  font-size: 14px;
}
input,
select {
  width: 100%;
  min-width: 0;
}
.proof {
  border-top: 1px solid var(--line);
  padding-top: 10px;
}
span {
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.blank {
  justify-items: center;
  color: var(--muted);
  padding: 36px 0;
}
.error {
  position: sticky;
  bottom: 0;
  background: var(--paper);
  padding: 12px;
  border-radius: 16px;
  color: light-dark(#be2437, #f08080);
}
@media (max-width: 380px) {
  .switch button {
    padding: 7px 10px;
  }
  .btn {
    padding: 10px 12px;
  }
}
</style>
