<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import {
  MapPin,
  PackageOpen,
  Search,
  Plus,
  ScanLine,
  RefreshCw,
  X,
  PackagePlus,
  PackageCheck,
  Hourglass,
  ScanBarcode,
} from '@lucide/vue'
import { go, state, carriers, api, dateTime, refresh, notify, type Parcel } from './store'
import { showParcel, parcelStatus, overdue } from './parcels'
import Carrier from './Carrier.vue'
import ListSkeleton from './ListSkeleton.vue'
import { masked } from './studentActivity'
import Pager from './Pager.vue'

const extra = {
  received: { name: '今日入库', key: 'receivedToday', icon: PackagePlus },
  collected: { name: '今日取件', key: 'pickedToday', icon: PackageCheck },
  overdue: { name: '超 72 小时未取', key: 'overdue', icon: Hourglass },
} as const
const focus = String(state.focus)
const filter = ref(focus in extra ? (focus as keyof typeof extra) : ('' as const))
const status = ref(focus in parcelStatus ? focus : '')
const query = ref(''),
  carrier = ref('')
const page = ref(1),
  busy = ref(false)
const size = 10
const rows = ref<Parcel[]>([])
const total = ref(0),
  loading = ref(true),
  loadError = ref('')
watch([query, status, carrier, filter], () => (page.value = 1))
watch(
  [query, status, carrier, filter, page, () => state.report],
  ([q, st, name, extra, pageNo], prior, onCleanup) => {
    let stale = false
    loading.value = true
    loadError.value = ''
    const timer = setTimeout(
      async () => {
        const params = new URLSearchParams({
          page: String(pageNo),
          size: String(size),
          q: q.trim(),
          status: st,
          filter: extra,
          carrier: name,
        })
        try {
          const result = await api<{ items: Parcel[]; total: number }>('/parcels/search?' + params)
          if (stale) return
          total.value = result.total
          rows.value = result.items
          page.value = Math.min(pageNo, Math.max(1, Math.ceil(result.total / size)))
        } catch (e) {
          if (!stale) loadError.value = (e as Error).message
        } finally {
          if (!stale) loading.value = false
        }
      },
      q && q !== prior[0] ? 180 : 0,
    )
    onCleanup(() => {
      stale = true
      clearTimeout(timer)
    })
  },
  { immediate: true },
)
async function reload() {
  busy.value = true
  await refresh()
  busy.value = false
  if (!state.failure) notify('包裹列表已更新')
}
onMounted(async () => {
  const serial = state.serial
  if (typeof state.focus === 'number' && state.focus > 0) {
    try {
      const item = await api<Parcel>('/parcels/' + state.focus)
      if (serial === state.serial) showParcel('detail', item)
    } catch (e) {
      notify((e as Error).message, 'error')
    }
  }
})
function reset() {
  status.value = filter.value = query.value = carrier.value = ''
}
function toggleFilter(key: keyof typeof extra) {
  filter.value = filter.value === key ? '' : key
  status.value = ''
}
</script>
<template>
  <div class="page-heading">
    <h1>{{ state.admin ? '包裹管理' : '我的包裹' }}</h1>
    <div v-if="state.admin" class="actions">
      <button class="btn batchlink" @click="go('intake')"><ScanBarcode :size="16" />批量扫码</button
      ><button class="btn" @click="showParcel('pickup')"><ScanLine :size="16" />取件核验</button>
      <button class="btn primary" @click="showParcel('create')"><Plus :size="17" />快递入库</button>
    </div>
  </div>
  <section class="card parcels">
    <div class="toolbar">
      <div class="tabs" role="group" aria-label="按包裹状态筛选">
        <button :class="{ active: !status }" :aria-pressed="!status" @click="status = ''">全部</button>
        <button
          v-for="(item, key) in parcelStatus"
          :key="key"
          :class="{ active: status === key }"
          :aria-pressed="status === key"
          @click="status = key"
        >
          {{ item.label }}
        </button>
      </div>
      <div class="controls">
        <select v-model="carrier" aria-label="筛选快递公司">
          <option value="">全部公司</option>
          <option v-for="name in carriers" :key="name">{{ name }}</option>
        </select>
        <label class="search-box"
          ><Search :size="16" /><input
            v-model="query"
            type="search"
            maxlength="128"
            aria-label="搜索包裹"
            :placeholder="state.admin ? '运单号、姓名、手机号、货架' : '运单号、货架'"
        /></label>
        <button class="btn" title="刷新包裹" :disabled="busy" aria-label="刷新包裹" @click="reload">
          <RefreshCw :size="15" />
        </button>
      </div>
    </div>
    <div class="shortcuts" v-if="state.admin">
      <button
        v-for="(label, key) in extra"
        :key="key"
        :class="[key, { on: filter === key }]"
        :aria-label="label.name"
        :aria-pressed="filter === key"
        @click="toggleFilter(key)"
      >
        <component :is="label.icon" :size="15" />{{ label.name }}
        <b>{{ state.report?.stats[label.key].toLocaleString() }}</b>
        <X v-if="filter === key" :size="13" />
      </button>
    </div>
    <div v-if="loadError" class="empty">
      {{ loadError }} <button class="link" @click="reload">重试</button>
    </div>
    <ListSkeleton v-else-if="loading" label="正在查询包裹" />
    <div v-else-if="!rows.length" class="empty">
      <PackageOpen :size="33" />{{
        status || filter || carrier || query ? '没有符合条件的包裹' : '暂无包裹'
      }}
      <p v-if="status || filter || carrier || query">
        <button class="link" @click="reset">清除筛选</button>
      </p>
    </div>
    <template v-else>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>快递公司</th>
              <th>运单号</th>
              <th>{{ state.admin ? '收件人' : '取件码' }}</th>
              <th>货架位置</th>
              <th>入库时间</th>
              <th>状态</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="p in rows" :key="p.id">
              <td><Carrier :name="p.carrier" /></td>
              <td>
                <button class="track truncate" @click="showParcel('detail', p)" :title="p.tracking">
                  {{ p.tracking }}
                </button>
              </td>
              <td v-if="state.admin">
                <span class="truncate name">{{ p.recipient }}</span><small>{{
                  p.phone.replace(/^(.{3}).+(.{3})$/, '$1••••$2') || '未填写'
                }}</small>
              </td>
              <td v-else>
                <button
                  v-if="p.pickupCode"
                  class="code"
                  @click="showParcel('detail', p)"
                  :aria-label="masked ? '查看取件码' : p.pickupCode"
                >
                  {{ masked ? '••••••' : p.pickupCode }}</button><b v-else>—</b>
              </td>
              <td>
                <button
                  v-if="state.admin && p.status === 'stored' && p.shelf"
                  class="find-shelf"
                  :aria-label="'在仓库定位 ' + p.shelf"
                  @click="go('warehouse', 'site:' + p.siteId + ':' + p.id)"
                >
                  <MapPin :size="13" />{{ p.shelf }}
                </button>
                <span v-else class="shelf">{{ p.shelf || '—' }}</span>
              </td>
              <td class="muted">{{ dateTime(p.receivedAt) }}</td>
              <td>
                <span class="badge red" v-if="p.blocked">{{
                  p.service ? '站点服务中' : '异常处理中'
                }}</span>
                <span v-else class="badge" :class="parcelStatus[p.status].color">{{
                  parcelStatus[p.status].label
                }}</span><small class="late" v-if="overdue(p)">超 72 小时</small>
              </td>
              <td>
                <div class="actions">
                  <button class="details" @click="showParcel('detail', p)">详情</button>
                  <button
                    class="link"
                    v-if="!p.blocked && state.admin && p.status === 'stored'"
                    @click="showParcel('pickup', p)"
                  >
                    核验
                  </button>
                  <button
                    class="link"
                    v-if="!p.blocked && state.admin && p.status === 'pending'"
                    @click="showParcel('shelve', p)"
                  >
                    入库
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <Pager v-model="page" :total="total" :size="size" />
    </template>
  </section>
</template>
<style scoped>
.actions,
.controls,
.shortcuts,
.shortcuts button {
  display: flex;
  align-items: center;
  gap: 10px;
}
.toolbar {
  justify-content: space-between;
}
.controls {
  max-width: 100%;
}
.controls select,
.controls .btn {
  height: 38px;
  font-size: 13px;
}
.controls .btn {
  padding: 0 11px;
}
.search-box {
  width: 243px;
  font-size: 13px;
}
.shortcuts {
  padding: 0 24px 18px;
  gap: 9px;
  flex-wrap: wrap;
}
.shortcuts button {
  color: var(--subtle);
  font-size: 12px;
  --tone: var(--blue);
  background: var(--tint);
  padding: 7px 11px;
  border-radius: 9px;
  gap: 7px;
}
.shortcuts button b {
  color: var(--tone);
  font-size: 13px;
}
.shortcuts button svg:first-child {
  color: var(--tone);
}
.shortcuts .overdue {
  --tone: var(--accent);
}
.shortcuts .collected {
  --tone: var(--green);
}
.shortcuts button.on {
  box-shadow: inset 0 0 0 1px var(--brand);
}
.shortcuts .on,
.shortcuts button:hover {
  color: var(--accent);
  background: var(--soft);
}
.find-shelf {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 12px;
  color: var(--subtle);
  font-weight: 520;
  padding: 4px 7px;
  border-radius: 6px;
  background: var(--tint);
  border: 1px solid var(--line);
}
.find-shelf svg {
  color: var(--muted);
}
.find-shelf:hover,
.find-shelf:hover svg {
  color: var(--accent);
  border-color: currentColor;
}
.late {
  color: var(--accent);
}
td {
  padding-block: 12px;
}
.track {
  font-weight: 610;
  max-width: 180px;
  display: block;
  text-align: left;
}
.name {
  max-width: 110px;
  display: block;
}
.track:hover,
.details:hover {
  color: var(--accent);
}
td small {
  display: block;
  font-size: 12px;
  margin-top: 2px;
}
td small:not(.late) {
  color: var(--muted);
}
.code {
  color: var(--accent);
  letter-spacing: 0.1em;
  font-size: 16px;
}
.parcels {
  container-type: inline-size;
}
@container (max-width:905px) {
  .shortcuts button {
    gap: 4px;
  }
  .shortcuts button svg:first-child {
    display: none;
  }
  .toolbar {
    padding: 14px;
  }
  .controls {
    width: 100%;
    gap: 7px;
  }
  .controls select {
    padding-inline: 6px;
    flex-shrink: 0;
  }
  .controls .search-box {
    flex: 1;
  }
  .shortcuts {
    padding: 0 14px 14px;
    gap: 5px;
  }
  .shortcuts button {
    font-size: 11px;
    padding: 5px 8px;
  }
  table,
  tbody {
    display: block;
  }
  thead {
    display: none;
  }
  tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 9px;
    padding: 15px 18px;
    border-block: 1px solid var(--line);
    margin-bottom: -1px;
  }
  .parcels td {
    padding: 0;
    height: auto;
    border: 0;
    align-content: center;
  }
  td:nth-child(2) {
    grid-row: 2;
  }
  .track {
    max-width: 100%;
  }
  td:nth-child(3) {
    grid-row: 3;
  }
  td:nth-child(4) {
    grid-row: 2;
    text-align: right;
  }
  .shelf:before {
    content: '货架 ';
    color: var(--muted);
  }
  td:nth-child(5) {
    grid-row: 3;
    text-align: right;
    font-size: 12px;
  }
  td:nth-child(6) {
    text-align: right;
  }
  td:last-child {
    grid-column: 1/-1;
  }
  .actions {
    gap: 8px;
    justify-content: flex-end;
  }
  .actions button {
    font-size: 13px;
  }
  .name {
    max-width: min(5em, 22vw);
  }
  .name,
  td small {
    display: inline-block;
    vertical-align: middle;
    margin: 0 7px 0 0;
  }
}
@media (max-width: 460px) {
  .page-heading {
    gap: 8px;
  }
  .page-heading .btn {
    padding-inline: 8px;
    gap: 4px;
    height: 34px;
  }
  .page-heading h1 {
    font-size: 19px;
  }
}
@media (max-width: 610px) {
  .batchlink {
    display: none;
  }
}
@container (max-width:905px) {
  .shortcuts button {
    min-height: 31px;
  }
  .find-shelf {
    min-height: 31px;
  }
  td .actions button {
    padding-inline: 13px;
    min-height: 34px;
    border-radius: 8px;
    background: var(--canvas);
  }
  td .actions button.link {
    background: var(--soft);
  }
}
@container (max-width:365px) {
  .shortcuts {
    padding-inline: 10px;
    gap: 4px;
  }
  .shortcuts button {
    padding-inline: 6px;
  }
  .shortcuts button b {
    font-size: 11px;
  }
  .shortcuts button svg {
    display: none;
  }
  .parcels tr {
    padding: 14px;
  }
  td .name {
    display: block;
    max-width: 100%;
  }
  .late {
    display: block;
    margin: 3px 0 0;
  }
}
</style>
