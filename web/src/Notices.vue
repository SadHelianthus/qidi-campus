<script setup lang="ts">
import { computed, reactive, ref, onMounted, watch } from 'vue'
import { ArrowUpRight, BellRing, CalendarClock, Megaphone, Pencil, Plus, Search, Trash2 } from '@lucide/vue'
import { api, dateTime, notify, refresh, state, type Notice } from './store'
import Modal from './Modal.vue'

const categories = {
  general: { label: '驿站公告', icon: Megaphone },
  schedule: { label: '营业调整', icon: CalendarClock },
  service: { label: '服务提醒', icon: BellRing },
}
function categoryOf(item: Notice) {
  return categories[item.category as keyof typeof categories] ?? categories.general
}

const category = ref('')
const query = ref('')
const filtered = computed(() => {
  const search = query.value.trim().toLowerCase()
  return state.notices.filter(
    (item) =>
      (!category.value || item.category === category.value) &&
      (!search || [item.title, item.body].some((text) => text.toLowerCase().includes(search))),
  )
})
function resetFilters() {
  query.value = ''
  category.value = ''
}

const mode = ref<'new' | 'edit' | 'view' | 'delete' | null>(null)
const selected = ref<Notice>()
const draft = reactive({ title: '', body: '', category: 'general' })
const busy = ref(false)
const error = ref('')

function openComposer() {
  Object.assign(draft, { title: '', body: '', category: category.value || 'general' })
  error.value = ''
  mode.value = 'new'
}
function edit(item: Notice) {
  const { title, body, category } = item
  Object.assign(draft, { title, body, category })
  error.value = ''
  mode.value = 'edit'
}
function read(item: Notice) {
  selected.value = item
  error.value = ''
  mode.value = 'view'
}
function close() {
  if (!busy.value) mode.value = null
}
onMounted(() => {
  if (state.admin && state.focus === 'new') openComposer()
  if (typeof state.focus === 'number' && state.focus > 0) {
    const item = state.notices.find((n) => n.id === state.focus)
    if (item) read(item)
    else notify('该公告已被删除', 'error')
  }
})

watch(
  () => state.notices,
  (items) => {
    if (mode.value !== 'view' || !selected.value) return
    selected.value = items.find((item) => item.id === selected.value?.id)
    if (!selected.value) {
      close()
      notify('公告已删除')
    }
  },
)

async function submit() {
  if (busy.value || !state.admin) return
  const action = mode.value
  if (
    (action === 'new' || action === 'edit') &&
    (draft.title.trim().length < 2 || draft.body.trim().length < 2)
  ) {
    error.value = '标题和正文都至少需要 2 个字'
    return
  }
  busy.value = true
  error.value = ''
  try {
    if (action === 'new' || (action === 'edit' && selected.value)) {
      if (action === 'new') await api('/notices', 'POST', draft)
      else await api('/notices/' + selected.value!.id, 'PATCH', draft)
      resetFilters()
    } else if (action === 'delete' && selected.value) {
      await api('/notices/' + selected.value.id, 'DELETE')
    } else return
    mode.value = null
    notify({ new: '公告已发布', edit: '公告已更新', delete: '公告已删除' }[action])
    await refresh()
  } catch (e) {
    if (mode.value) error.value = (e as Error).message
    else notify((e as Error).message, 'error')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="page-heading">
    <h1>驿站公告</h1>
    <button v-if="state.admin" class="btn primary" @click="openComposer">
      <Plus :size="17" /> 发布公告
    </button>
  </div>
  <section class="card">
    <div class="toolbar">
      <div class="tabs" role="group" aria-label="公告分类">
        <button :class="{ active: !category }" :aria-pressed="!category" @click="category = ''">
          全部
        </button>
        <button
          v-for="(item, key) in categories"
          :key="key"
          :class="{ active: category === key }"
          :aria-pressed="category === key"
          @click="category = key"
        >
          {{ item.label }}
        </button>
      </div>
      <label class="search-box">
        <Search :size="16" />
        <input v-model="query" type="search" aria-label="搜索公告" placeholder="搜索标题或正文" />
      </label>
    </div>

    <div class="bulletins">
      <button v-for="item in filtered" :key="item.id" class="bulletin" @click="read(item)">
        <span class="symbol" :class="item.category"
          ><component :is="categoryOf(item).icon" :size="21"
        /></span>
        <span class="copy">
          <span class="metadata">
            <span :class="item.category">{{ categoryOf(item).label }}</span>
            <time :datetime="item.createdAt">{{ dateTime(item.createdAt) }}</time>
          </span>
          <strong>{{ item.title }}</strong>
          <span class="excerpt">{{ item.body }}</span>
        </span>
        <ArrowUpRight class="arrow" :size="19" />
      </button>
    </div>
    <div v-if="!filtered.length" class="empty">
      <template v-if="state.notices.length">
        暂无匹配的公告
        <button class="link" @click="resetFilters">清除筛选</button>
      </template>
      <template v-else>暂无驿站公告</template>
    </div>
  </section>

  <Modal
    v-if="mode === 'new' || mode === 'edit'"
    :title="mode === 'new' ? '发布公告' : '编辑公告'"
    :width="540"
    @close="close"
  >
    <form id="publish" class="form-grid" @submit.prevent="submit">
      <label class="field span-2">
        公告分类
        <select v-model="draft.category">
          <option v-for="(item, key) in categories" :key="key" :value="key">{{ item.label }}</option>
        </select>
      </label>
      <label class="field span-2">
        标题
        <input v-model="draft.title" required minlength="2" maxlength="60" placeholder="输入公告标题" />
      </label>
      <label class="field span-2">
        <span class="counter"
          >正文 <small class="muted">{{ draft.body.length }} / 800</small></span
        >
        <textarea
          v-model="draft.body"
          required
          rows="7"
          minlength="2"
          maxlength="800"
          placeholder="请输入要通知全体用户的内容"
        />
      </label>
      <p v-if="error" class="error span-2" role="alert">{{ error }}</p>
    </form>
    <template #footer>
      <button class="btn" :disabled="busy" @click="close">取消</button>
      <button class="btn primary" form="publish" :disabled="busy">
        {{ busy ? '提交中…' : mode === 'new' ? '确认发布' : '保存修改' }}
      </button>
    </template>
  </Modal>

  <Modal v-else-if="mode === 'view' && selected" title="公告详情" :width="560" @close="close">
    <div class="metadata">
      <span :class="selected.category">{{ categoryOf(selected).label }}</span>
      <time :datetime="selected.createdAt"
        >{{ selected.createdAt.slice(0, 4) }}/{{ dateTime(selected.createdAt) }}</time
      >
    </div>
    <h2 class="title">{{ selected.title }}</h2>
    <p class="body">{{ selected.body }}</p>
    <template #footer>
      <button v-if="state.admin" class="remove" @click="mode = 'delete'">
        <Trash2 :size="15" /> 删除公告
      </button>
      <button v-if="state.admin" class="btn" @click="edit(selected)"><Pencil :size="15" /> 编辑</button>
      <button class="btn primary" @click="close">关闭</button>
    </template>
  </Modal>

  <Modal v-else-if="mode === 'delete' && selected" title="删除公告" :width="430" @close="close">
    <p class="body">确定删除《{{ selected.title }}》吗？删除后，所有人都无法再查看这条公告。</p>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <template #footer>
      <button class="btn" :disabled="busy" @click="mode = 'view'">取消</button>
      <button class="btn danger" :disabled="busy" @click="submit">
        {{ busy ? '删除中…' : '确认删除' }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.search-box {
  margin-left: auto;
}
.bulletin {
  width: 100%;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: 18px;
  align-items: start;
  padding: 24px;
  text-align: left;
  border-top: 1px solid var(--line);
  transition: background 0.15s;
}
.bulletin:last-child {
  border-radius: 0 0 16px 16px;
}
.symbol {
  background: var(--tint);
  width: 46px;
  height: 46px;
  display: grid;
  place-items: center;
  border-radius: 14px;
}
.general {
  --tint: var(--soft);
  color: var(--accent);
}
.schedule {
  --tint: #edf3ff;
  color: var(--blue);
}
.service {
  --tint: #e6f7f2;
  color: var(--green);
}
.copy {
  display: grid;
  gap: 8px;
}
.metadata {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 13px;
}
.metadata time {
  color: var(--muted);
  font-size: 12px;
}
.copy strong {
  font-size: 16px;
  line-height: 1.45;
  overflow-wrap: anywhere;
  color: var(--ink);
}
.excerpt {
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
  overflow: hidden;
}
.arrow {
  color: var(--muted);
  align-self: center;
}
.bulletin:hover {
  background: light-dark(#fffaf6, var(--tint));
}
.bulletin:hover :is(strong, .arrow) {
  color: var(--accent);
}
.counter {
  display: flex;
  justify-content: space-between;
}
.title {
  margin: 14px 0;
  line-height: 1.45;
  overflow-wrap: anywhere;
}
.body {
  white-space: pre-wrap;
  line-height: 1.9;
  overflow-wrap: anywhere;
}
.remove {
  margin-right: auto;
  display: flex;
  gap: 6px;
  align-items: center;
  color: light-dark(#bf3932, #ff9a8f);
}
.remove:hover {
  text-decoration: underline;
}
@media (max-width: 800px) {
  .search-box {
    width: 100%;
  }
  .bulletin {
    gap: 12px;
    padding: 18px 16px;
  }
  .symbol {
    width: 36px;
    height: 36px;
    border-radius: 11px;
  }
  .copy strong {
    font-size: 15px;
  }
  .excerpt {
    font-size: 13px;
  }
  .metadata {
    font-size: 12px;
  }
  .tabs {
    width: 100%;
  }
  .tabs button {
    padding-inline: 6px;
    flex-grow: 1;
    font-size: 12px;
  }
}
</style>
