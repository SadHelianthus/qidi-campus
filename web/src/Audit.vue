<script setup lang="ts">
import { ref, watch } from 'vue'
import { Search, RefreshCw, ShieldCheck } from '@lucide/vue'
import { api, dateTime } from './store'
import Pager from './Pager.vue'
interface Entry {
  id: number
  actor: string
  area: string
  object: string
  action: string
  at: string
  detail: string
}
const q = ref(''),
  area = ref(''),
  page = ref(1),
  data = ref<{ items: Entry[]; total: number }>({ items: [], total: 0 }),
  version = ref(0),
  error = ref('')
watch([q, area], () => (page.value = 1))
watch(
  [q, area, page, version],
  (_, __, cleanup) => {
    let stale = false
    const timer = setTimeout(
      async () => {
        try {
          const result = await api<typeof data.value>(
            '/audit?' +
              new URLSearchParams({ q: q.value.trim(), area: area.value, page: String(page.value) }),
          )
          if (!stale) {
            data.value = result
            error.value = ''
          }
        } catch (e) {
          if (!stale) error.value = (e as Error).message
        }
      },
      q.value ? 170 : 0,
    )
    cleanup(() => {
      stale = true
      clearTimeout(timer)
    })
  },
  { immediate: true },
)
</script>
<template>
  <div class="page-heading">
    <h1>操作审计</h1>
    <button class="btn" @click="version++"><RefreshCw :size="15" />刷新</button>
  </div>
  <section class="card">
    <div class="toolbar">
      <ShieldCheck color="#14a77e" :size="19" /><b>操作日志</b
      ><select aria-label="操作分类" v-model="area">
        <option value="">全部模块</option>
        <option
          v-for="n in ['包裹', '授权', '异常', '寄件', '公告', '账户', '预约', '仓库', '助手']"
          :key="n"
        >
          {{ n }}
        </option>
      </select>
      <label class="search-box"
        ><Search :size="15" /><input type="search" placeholder="操作人、动作、运单号" v-model="q"
      /></label>
    </div>
    <p class="empty" v-if="error || !data.total">{{ error || '暂无匹配的操作记录' }}</p>
    <div v-else class="table-wrap">
      <table>
        <thead>
          <tr>
            <th>时间</th>
            <th>操作人</th>
            <th>模块</th>
            <th>动作</th>
            <th>对象</th>
            <th>变更摘要</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in data.items" :key="r.id">
            <td class="muted">{{ r.at.slice(0, 4) }}/{{ dateTime(r.at) }}{{ r.at.slice(16, 19) }}</td>
            <td>{{ r.actor }}</td>
            <td>
              <span
                class="badge"
                :class="
                  r.area === '异常'
                    ? 'red'
                    : r.area === '授权'
                      ? 'purple'
                      : r.area === '包裹'
                        ? 'orange'
                        : 'blue'
                "
                >{{ r.area }}</span
              >
            </td>
            <td>
              <b>{{ r.action }}</b>
            </td>
            <td>{{ r.object }}</td>
            <td>{{ r.detail || '—' }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <Pager v-model="page" :total="data.total" :size="15" />
  </section>
</template>
<style scoped>
select {
  margin-left: auto;
}
td:last-child,
td:nth-child(5),
td:nth-child(2) {
  max-width: 185px;
  overflow-wrap: anywhere;
  white-space: normal;
}
@media (max-width: 620px) {
  .search-box {
    width: 100%;
  }
}
</style>
