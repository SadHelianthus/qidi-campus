<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Bell, CheckCheck, ChevronRight, Megaphone, MessagesSquare, Package, Truck } from '@lucide/vue'
import { api, dateTime, go, notify, state, unread, type Message } from './store'
import ReminderSettings from './ReminderSettings.vue'
import Pager from './Pager.vue'

const props = defineProps<{ compact?: boolean }>()
const kinds = {
  parcel: { name: '包裹动态', icon: Package, page: 'parcels' },
  order: { name: '寄件订单', icon: Truck, page: 'orders' },
  ticket: { name: '在线工单', icon: MessagesSquare, page: 'network' },
  notice: { name: '驿站公告', icon: Megaphone, page: 'notices' },
} as const
const filters = { all: '全部', unread: '未读', read: '已读' }
const status = ref<keyof typeof filters>('all')
const kind = ref('')
const page = ref(1)
const size = 10
const pending = ref(false)
const filtered = computed(() =>
  state.messages.filter(
    (m) =>
      (status.value === 'all' || (status.value === 'read') === m.read) &&
      (!kind.value || m.kind === kind.value),
  ),
)
const rows = computed(() =>
  props.compact
    ? state.messages.slice(0, 4)
    : filtered.value.slice((page.value - 1) * size, page.value * size),
)
watch([status, kind], () => {
  page.value = 1
})
watch(
  () => filtered.value.length,
  (n) => {
    page.value = Math.min(page.value, Math.max(1, Math.ceil(n / size)))
  },
)

async function markRead(item?: Message, open = false) {
  if (pending.value) return
  const owner = state.user.id
  const view = state.serial
  pending.value = true
  try {
    if (!item?.read) {
      const ids = new Set(item ? [item.id] : state.messages.map((m) => m.id))
      await api(item ? '/messages/' + item.id : '/messages', 'PATCH', {})
      if (state.user.id !== owner) return
      for (const message of state.messages) {
        if (ids.has(message.id)) message.read = true
      }
      if (!item) notify('已将全部消息标为已读')
    }
    if (open && item && state.serial === view) {
      if (
        item.kind === 'notice' &&
        !item.targetId &&
        ['失物招领有新线索', '失物线索已确认'].includes(item.title)
      )
        go('home', 'lost')
      else if (item.kind === 'ticket') go('network', 'tickets')
      else if (item.kind === 'notice' && !item.targetId && item.title === '预约即将开始')
        go('queue', item.site ? 'site:' + item.site : 0)
      else if (item.kind === 'notice' && !item.targetId && item.title === '站点容量预警')
        go('insights', item.site ? 'site:' + item.site : 0)
      else go(kinds[item.kind].page, item.targetId)
    }
  } catch (e) {
    notify((e as Error).message, 'error')
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <section class="inbox" :class="{ compact }" aria-label="消息中心">
    <div :class="compact ? 'compact-heading' : 'page-heading'">
      <h3 v-if="compact">
        消息通知 <span v-if="unread">{{ unread }}</span>
      </h3>
      <h1 v-else>消息中心</h1>
      <button :class="compact ? 'link' : 'btn'" :disabled="pending || !unread" @click="markRead()">
        <CheckCheck :size="16" /> 全部已读
      </button>
    </div>
    <ReminderSettings v-if="!compact" />
    <div :class="{ card: !compact }">
      <div v-if="!compact" class="toolbar">
        <div class="tabs" role="group" aria-label="阅读状态">
          <button
            v-for="(label, key) in filters"
            :key="key"
            :aria-pressed="status === key"
            :class="{ active: status === key }"
            @click="status = key"
          >
            {{ label }}<span v-if="key === 'unread' && unread"> {{ unread }}</span>
          </button>
        </div>
        <select v-model="kind" aria-label="按消息类型筛选">
          <option value="">全部类型</option>
          <option v-for="(item, key) in kinds" :key="key" :value="key">{{ item.name }}</option>
        </select>
      </div>
      <div v-if="rows.length" class="items">
        <div v-for="item in rows" :key="item.id" class="item" :class="{ fresh: !item.read }">
          <button class="open" :disabled="pending" @click="markRead(item, true)">
            <span :class="['icon', item.kind]"
              ><component :is="kinds[item.kind].icon" :size="compact ? 16 : 20"
            /></span>
            <span class="copy">
              <span class="title">
                <span v-if="!item.read" class="dot" aria-label="未读"></span>
                <strong class="truncate">{{ item.title }}</strong>
                <time :datetime="item.createdAt">{{ dateTime(item.createdAt) }}</time>
              </span>
              <span class="body">{{ item.body }}</span>
            </span>
          </button>
          <button v-if="!compact && !item.read" class="mark" :disabled="pending" @click="markRead(item)">
            标为已读
          </button>
        </div>
      </div>
      <div v-else class="empty">
        <Bell :size="26" />
        {{ status === 'unread' ? '没有未读消息' : status === 'read' ? '没有已读消息' : '暂无消息' }}
      </div>
      <Pager
        v-if="!compact && filtered.length > size"
        v-model="page"
        :total="filtered.length"
        :size="size"
      />
    </div>
    <button v-if="compact" class="all" @click="go('messages')">
      查看全部消息 <ChevronRight :size="15" />
    </button>
  </section>
</template>

<style scoped>
.inbox,
.copy {
  min-width: 0;
}
.toolbar select {
  margin-left: auto;
  width: auto;
  font-size: 13px;
}
.tabs span {
  margin-left: 4px;
}
.item {
  position: relative;
  border-top: 1px solid var(--line);
}
.open {
  display: flex;
  gap: 16px;
  align-items: flex-start;
  text-align: left;
  width: 100%;
  padding: 21px 24px;
}
.item:last-child .open {
  border-radius: 0 0 16px 16px;
}
.open:focus-visible {
  outline-offset: -3px;
}
.open:hover {
  background: light-dark(#fffbf7, var(--tint));
}
.icon {
  display: grid;
  place-items: center;
  width: 42px;
  height: 42px;
  border-radius: 13px;
  flex-shrink: 0;
}
.parcel {
  color: var(--accent);
  background: var(--soft);
}
.order {
  color: var(--blue);
  background: light-dark(#edf3ff, var(--tint));
}
.notice {
  color: var(--green);
  background: light-dark(#e5f8f1, var(--tint));
}
.copy {
  flex: 1;
}
.title {
  display: flex;
  align-items: center;
  gap: 8px;
}
.title strong {
  font-size: 15px;
  font-weight: 500;
  color: light-dark(#646b75, var(--secondary));
}
.fresh strong {
  color: var(--ink);
  font-weight: 630;
}
.open:hover strong {
  color: var(--accent);
}
.dot {
  width: 7px;
  height: 7px;
  background: var(--accent);
  border-radius: 50%;
  flex-shrink: 0;
}
time {
  font-size: 12px;
  margin-left: auto;
  flex-shrink: 0;
  color: var(--muted);
}
.body {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  color: light-dark(#717989, var(--muted));
  margin-top: 6px;
  overflow-wrap: anywhere;
  overflow: hidden;
}
.fresh .body {
  margin-right: 76px;
}
.mark {
  position: absolute;
  right: 24px;
  bottom: 22px;
  font-size: 12px;
  color: var(--accent);
}
.mark:hover {
  text-decoration: underline;
}
.compact {
  max-height: calc(100dvh - 86px);
  overflow: auto;
  overscroll-behavior: contain;
}
.compact-heading,
.all {
  display: flex;
  align-items: center;
}
.compact-heading {
  justify-content: space-between;
  padding: 16px 18px;
}
.compact-heading span {
  margin-left: 4px;
  font-size: 13px;
  color: var(--accent);
}
.compact-heading .link {
  font-size: 12px;
  gap: 5px;
}
.compact .open {
  padding: 14px 18px;
  gap: 10px;
}
.compact .icon {
  width: 32px;
  height: 32px;
  border-radius: 10px;
}
.compact .title strong {
  font-size: 14px;
}
.compact .body {
  margin: 3px 0 0;
  font-size: 12px;
  -webkit-line-clamp: 1;
}
.compact .dot {
  width: 6px;
  height: 6px;
}
.compact time {
  font-size: 11px;
}
.all {
  width: 100%;
  padding: 12px;
  gap: 4px;
  justify-content: center;
  color: light-dark(#686f7d, var(--secondary));
  font-size: 13px;
  border-top: 1px solid var(--line);
}
.all:hover {
  color: var(--accent);
}
@media (max-width: 600px) {
  .inbox .open {
    padding: 16px;
    gap: 10px;
  }
  .inbox .icon {
    width: 32px;
    height: 32px;
    border-radius: 10px;
  }
  .title strong {
    font-size: 14px;
  }
  .body {
    font-size: 13px;
  }
  .inbox:not(.compact) .fresh .open {
    padding-bottom: 43px;
  }
  .fresh .body {
    margin-right: 0;
  }
  .mark {
    right: 16px;
    bottom: 14px;
  }
  .toolbar select {
    height: 36px;
    padding-inline: 6px;
  }
}
</style>
