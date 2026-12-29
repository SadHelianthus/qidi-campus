<script setup lang="ts">
import { computed } from 'vue'
import { ArrowUpRight } from '@lucide/vue'
import { go, today, state } from './store'

const props = defineProps<{ kind: 'insights' | 'team' | 'command' | 'lab' }>()
const entries = {
  insights: ['运营洞察', '客流预测与日报', '查看未来七天客流'],
  team: ['排班绩效', '本周安排', '查看班次及工作量'],
  command: ['指挥中心', '全校运营实况', '打开运营指挥中心'],
  lab: ['调度实验室', '调拨与高峰模拟', '打开调度实验室'],
}
const entry = computed(() => entries[props.kind])
const date = computed(() => state.report?.trend.at(-1)?.date || today())
const day = computed(() => ['日', '一', '二', '三', '四', '五', '六'][new Date(date.value).getUTCDay()])
</script>
<template>
  <button class="portal card" :class="kind" :aria-label="entry[2]" @click="go(kind)">
    <div class="labels">
      <h3>{{ entry[0] }}</h3>
      <p>{{ entry[1] }}<ArrowUpRight :size="13" /></p>
    </div>
    <div v-if="kind === 'team'" class="calendar" aria-hidden="true">
      <small>星期{{ day }}</small
      ><strong>{{ Number(date.slice(-2)) }}</strong>
    </div>
    <svg
      v-if="kind === 'insights'"
      class="waves"
      viewBox="0 0 260 118"
      fill="none"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="insightLine">
          <stop stop-color="#7de1f4" />
          <stop offset=".5" stop-color="#1989ff" />
          <stop offset="1" stop-color="#9256ef" />
        </linearGradient>
        <linearGradient id="insightFill" x1="0" x2="0" y1="0" y2="1">
          <stop stop-color="#3f8dff" stop-opacity=".42" />
          <stop offset="1" stop-color="#7f84ff" stop-opacity="0" />
        </linearGradient>
      </defs>
      <path
        d="M3 112C44 108 71 119 98 97 S135 99 157 62 S184 67 211 39 S235 21 264 4V119H3Z"
        fill="url(#insightFill)"
      />
      <path
        v-for="i in 10"
        :key="i"
        :d="
          'M3 112C44 108 71 119 98 ' +
          (97 + i) +
          ' S135 ' +
          (99 - i * 2) +
          ' 157 ' +
          (62 + i * 2) +
          ' S184 ' +
          (67 + i) +
          ' 211 ' +
          (39 + i * 2) +
          ' S235 21 264 ' +
          (4 + i * 6)
        "
        stroke="url(#insightLine)"
        :opacity="i === 1 ? 1 : 0.38 - i * 0.022"
        :stroke-width="i === 1 ? 2 : 0.9"
      />
      <circle cx="157" cy="64" r="5.5" fill="#238dff" stroke="white" stroke-width="2.6" />
    </svg>
    <svg v-if="kind === 'command'" class="radar" viewBox="0 0 130 130" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="ray" x1="0" x2="0" y1="0" y2="1">
          <stop stop-color="#78fff2" stop-opacity=".75" />
          <stop offset="1" stop-color="#0fd2fc" stop-opacity="0" />
        </linearGradient>
      </defs>
      <g stroke="currentColor" stroke-width=".8">
        <circle v-for="r in [17, 31, 44, 58]" :key="r" cx="65" cy="65" :r="r" />
        <path d="M65 0V130M0 65H130M20 20L110 110M20 110L110 20" stroke-dasharray="3 4" />
      </g>
      <path fill="url(#ray)" d="M65 65L35 16A58 58 0 0 1 116 38Z" />
      <path stroke="#8efff6" stroke-width="2" d="M65 65L116 38" />
      <g fill="#39ffe3">
        <circle cx="65" cy="65" r="4" />
        <circle cx="88" cy="39" r="3" />
        <circle cx="34" cy="90" r="3" />
        <circle cx="97" cy="79" r="2" />
      </g>
    </svg>
    <svg v-if="kind === 'lab'" class="layers" viewBox="0 0 144 132" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="sheet" x1="0" x2="1" y1="0" y2=".8">
          <stop stop-color="#bfeaff" />
          <stop offset=".5" stop-color="#73bcff" />
          <stop offset="1" stop-color="#5374ec" />
        </linearGradient>
      </defs>
      <g
        v-for="n in 3"
        :key="n"
        :transform="'translate(0 ' + (3 - n) * 20 + ')'"
        :opacity="0.45 + n * 0.15"
      >
        <path
          d="M63 9Q72 4 81 9L132 38Q141 44 132 50L81 79Q72 84 63 79L12 50Q3 44 12 38Z"
          stroke="#e6f5ff"
          stroke-width="2"
          fill="url(#sheet)"
        />
      </g>
      <path
        d="M36 48L55 38L79 51L111 33M94 34L111 33L108 43"
        stroke="#fff"
        stroke-width="4"
        stroke-linejoin="round"
        stroke-linecap="round"
      />
    </svg>
  </button>
</template>
<style scoped>
.portal {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  isolation: isolate;
  overflow: hidden;
  padding: 20px clamp(19px, 8cqw, 34px);
  width: 100%;
  height: 100%;
  min-height: 132px;
  text-align: left;
  background: var(--portal);
}
.command {
  --portal:
    radial-gradient(circle at 84% 56%, #035d75, transparent 60%), linear-gradient(125deg, #07182e, #0e3550);
  color: #f5feff;
}
.insights {
  --portal: linear-gradient(135deg, light-dark(#fff, #232733), light-dark(#ebefff, #20254b));
}
.team {
  --portal: linear-gradient(115deg, var(--paper), light-dark(#ffeadc, #3e2826));
}
.lab {
  --portal: linear-gradient(115deg, light-dark(#fff, #1c2336), light-dark(#deebff, #293f63));
}
h3 {
  font-size: clamp(18px, 7cqw, 24px);
  letter-spacing: -0.04em;
  line-height: 1.3;
}
p {
  display: flex;
  align-items: center;
  gap: 2px;
  font-size: 13px;
  color: var(--subtle);
  margin-top: 5px;
  font-weight: 460;
}
.command p {
  color: #a3cbe5;
}
.calendar,
.radar,
.layers,
.waves {
  position: absolute;
  z-index: -1;
  pointer-events: none;
  transition: transform 0.5s var(--ease-out);
}
.calendar {
  background: white;
  color: #172030;
  box-shadow:
    0 2px 2px #ced3da,
    0 4px 0 white,
    0 6px 2px #c5c5c5,
    0 14px 26px #9d412835;
  border-radius: 20%;
  right: 10%;
  top: 50%;
  transform: translateY(-53%) rotate(10deg);
  text-align: center;
  width: clamp(54px, 27cqw, 88px);
  aspect-ratio: 1;
  display: grid;
  place-content: center;
}
.calendar small {
  font-weight: 650;
  font-size: clamp(10px, 4cqw, 14px);
  color: #ff3d34;
}
.calendar strong {
  font-size: clamp(26px, 13cqw, 45px);
  font-weight: 450;
  line-height: 1;
  letter-spacing: -0.045em;
}
.waves {
  inset: 0;
  width: 100%;
  height: 100%;
}
.radar {
  width: min(55%, 168px);
  right: 0;
  color: #55f2ff80;
}
.layers {
  width: min(41%, 131px);
  right: 4%;
  filter: drop-shadow(0 10px 9px #3d6ffd40);
}
@media (hover: hover) {
  .command:hover .radar {
    transform: rotate(26deg) scale(1.12);
  }
  .lab:hover .layers {
    transform: translateY(-4px) rotate(-7deg);
  }
  .insights:hover .waves {
    transform: scale(1.08) translateY(-5%);
  }
  .team:hover .calendar {
    transform: translateY(-55%) rotate(-5deg);
  }
}
@container (max-width:215px) {
  .portal {
    min-height: 135px;
    justify-content: flex-start;
    padding: 15px 12px;
  }
  h3 {
    font-size: 16px;
  }
  p {
    font-size: 11px;
    margin-top: 3px;
  }
  .calendar {
    width: 45px;
    top: auto;
    bottom: 13px;
    transform: rotate(9deg);
  }
  .calendar small {
    font-size: 8px;
  }
  .calendar strong {
    font-size: 23px;
  }
  .waves {
    height: 64%;
    inset: auto 0 0;
  }
  .radar {
    width: 98px;
    bottom: -25px;
  }
  .layers {
    width: 71px;
    bottom: 2px;
  }
  .team:hover .calendar {
    transform: rotate(-3deg);
  }
}
</style>
