<script setup lang="ts">
import type { Phase, Weather } from './ambience'
defineProps<{ phase: Phase; weather: Weather; panorama?: boolean }>()
</script>
<template>
  <div class="campus-sky" :class="[phase, weather, { panorama }]" aria-hidden="true">
    <div class="horizon">
      <div v-if="phase === 'night'" class="stars"></div>
      <div class="disc"></div>
      <div class="vapor"></div>
      <svg viewBox="0 0 1000 190" preserveAspectRatio="none" fill="currentColor">
        <path
          opacity=".16"
          d="M0 67Q59 99 117 113C170 125 202 96 262 104S372 148 467 137C591 116 596 91 688 105S775 151 898 101Q950 70 1000 64V190H0Z"
        />
        <path
          opacity=".25"
          d="M0 112Q108 76 189 110C301 168 389 135 444 134Q528 114 662 132T827 116Q913 91 1000 116V190H0Z"
        />
        <path opacity=".29" d="M0 110Q113 135 200 130T387 143C547 164 673 151 793 130T1000 102V190H0Z" />
        <g opacity=".53">
          <g
            v-for="n in 28"
            :key="n"
            :transform="'translate(' + (n - 1) * 38 + ' ' + (133 + ((n * 23) % 21)) + ')'"
          >
            <path d="M0 45V1h4v-4h14v4h15v44" />
            <path class="light" v-if="n % 4" d="M4 6h4v4H4zM20 6h4v4h-4zM12 15h4v4h-4zM27 15h4v4h-4z" />
          </g>
        </g>
        <g transform="translate(854 176)" opacity=".8">
          <path d="M-100 0v-30l8-8h74v-39h-4l20-25v-8h4v8l20 25h-4v39h74l8 8V0Z" />
          <circle class="light" r="10" cy="-62" />
          <path d="M0-69v7l6 2" fill="none" stroke="currentColor" stroke-width="2" />
          <g v-for="n in 8" :key="n" :transform="'translate(' + (n * 12 - 54) + ' 0)'">
            <path class="light" d="M-52-23h5v7h-5zm106 0h5v7h-5z" />
          </g>
        </g>
        <path d="M0 168Q200 171 565 166T1000 164V190H0Z" />
        <path
          v-for="n in 78"
          :key="n"
          :transform="'translate(' + (n - 1) * 13 + ' 173) scale(' + (0.38 + ((n * 7) % 13) / 19) + ')'"
          d="M-11 0Q-18-11 0-32Q21-4 9 0Z"
        />
      </svg>
    </div>
    <div class="ground"></div>
    <div v-if="weather !== 'clear'" class="precipitation"><i></i><i></i></div>
  </div>
</template>
<style scoped>
.campus-sky {
  --sky: #76b8f4;
  --glow: #d3ecff;
  --mist: #fff4d5;
  --hill: #7098b8;
  --land: #dfeef9;
  --base: #ebf1fa;
  --light: #fff9db;
  --line: 84%;
  --celestial: 62%;
  --sun: 28%;
  --radius: 38px;
  position: absolute;
  inset: 0;
  pointer-events: none;
  overflow: hidden;
  background: linear-gradient(
    to bottom,
    var(--sky),
    var(--glow) calc(var(--line) * 0.72),
    var(--mist) var(--line)
  );
}
.panorama {
  --line: 38%;
  --sun: 40%;
  --radius: clamp(30px, 3vw, 56px);
}
.dusk {
  --sky: #5765b4;
  --glow: #f4aa96;
  --mist: #ffdc94;
  --hill: #624e80;
  --land: #9889ab;
  --base: #545988;
  --light: #ffe09a;
  --sun: 58%;
}
.night {
  --sky: #090d27;
  --glow: #20376c;
  --mist: #4d77bc;
  --hill: #172847;
  --land: #1e3258;
  --base: #09112b;
  --light: #ffc87b;
}
.rain {
  filter: saturate(0.55) brightness(0.87);
}
.snow {
  filter: saturate(0.77);
}
.horizon {
  position: absolute;
  inset: 0 0 auto;
  height: var(--line);
}
.disc {
  position: absolute;
  left: var(--celestial);
  top: var(--sun);
  width: var(--radius);
  aspect-ratio: 1;
  border-radius: 50%;
  background: linear-gradient(#fff, #ffffe0);
  box-shadow:
    0 0 16px #fffacfbd,
    0 0 57px 16px #ffefd491;
  transform: translate(-50%, -50%);
}
.night .disc {
  background: linear-gradient(135deg, #fff, #bddeff);
  box-shadow:
    0 0 15px #edfaff91,
    0 0 65px 13px #7ab5ff63;
}
.rain .disc {
  opacity: 0.3;
}
.stars {
  position: absolute;
  inset: 0;
  background-image:
    radial-gradient(circle at 23% 53%, #ffffffe8 0.75px, transparent 1px),
    radial-gradient(circle at 51% 17%, #fff9 0.61px, transparent 1.2px),
    radial-gradient(circle at 32% 68%, #ffffffcf 0.6px, transparent 1px);
  background-size:
    129px 103px,
    81px 117px,
    213px 62px;
}
.vapor {
  position: absolute;
  inset: 0 -12%;
  background:
    radial-gradient(ellipse 25% 13% at 18% 44%, #fffc, transparent),
    radial-gradient(ellipse 23% 11% at 35% 47%, #fffa, transparent),
    radial-gradient(ellipse 18% 18% at 87% 33%, #fffb, transparent),
    radial-gradient(ellipse 20% 9% at 72% 41%, #fff9, transparent);
  opacity: 0.67;
  animation: drift 28s ease-in-out infinite alternate;
}
.night .vapor {
  opacity: 0.09;
}
.rain .vapor {
  filter: blur(8px);
  opacity: 0.42;
}
@keyframes drift {
  from {
    transform: translateX(-6%);
  }
  to {
    transform: translateX(6%);
  }
}
svg {
  position: absolute;
  inset: auto 0 0;
  width: 100%;
  height: min(100%, 24vw);
  color: var(--hill);
}
.light {
  fill: var(--light);
}
.ground {
  position: absolute;
  inset: calc(var(--line) * 0.88) 0 0;
  background: linear-gradient(transparent, var(--land) calc(var(--line) * 0.17), var(--base));
}
.precipitation {
  position: absolute;
  inset: -60px;
  overflow: hidden;
}
.rain .precipitation {
  transform: skewX(-12deg);
}
.precipitation i {
  position: absolute;
  inset: -180px 0 0 0;
  background-size: 180px 180px;
  animation: fall 0.86s linear infinite;
  opacity: 0.6;
}
.precipitation i + i {
  background-position: 80px 49px;
  animation-duration: 1.29s;
  opacity: 0.3;
}
.rain i {
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 180 180'%3E%3Cpath stroke='white' stroke-width='.8' opacity='.79' d='M21 20v16M106 97v12M64 54v24M80 156v15M167 83v11M152 24v21M28 119v17M125 136v12M50 100v9M174 119v19M109 7v9'/%3E%3C/svg%3E");
  left: -55px;
  right: -55px;
}
.snow i {
  background-image:
    radial-gradient(circle at 12% 6%, white 2px, transparent 2.6px),
    radial-gradient(circle at 40% 40%, white 1px, transparent 2px),
    radial-gradient(circle at 34% 77%, white 1px, transparent 1.5px),
    radial-gradient(circle at 83% 57%, white 2px, transparent 2.6px),
    radial-gradient(circle at 78% 21%, white 1px, transparent 2.2px),
    radial-gradient(circle at 67% 82%, white 1.6px, transparent 2.4px);
  animation-duration: 5s;
  opacity: 0.9;
  inset-inline: -45px;
  rotate: -5deg;
}
.snow i + i {
  animation-duration: 8s;
  opacity: 0.62;
  rotate: 4deg;
}
@keyframes fall {
  to {
    transform: translateY(180px);
  }
}
</style>
