<script setup lang="ts">
import { reducedMotion } from './theme'
import * as T from 'three'
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js'
import { onMounted, onUnmounted, ref, watch } from 'vue'
const emit = defineEmits<{ unavailable: [] }>()
const host = ref<HTMLDivElement>()
let dispose: () => void
onMounted(() => {
  const el = host.value!
  let renderer: T.WebGLRenderer
  try {
    renderer = new T.WebGLRenderer({ antialias: true, alpha: true })
  } catch {
    emit('unavailable')
    return
  }
  el.appendChild(renderer.domElement)
  el.classList.add('ready')
  const scene = new T.Scene(),
    camera = new T.OrthographicCamera(-4, 4, 3, -3, 0.1, 50)
  camera.position.set(4, 3.1, 7)
  camera.lookAt(0, 0, 0)
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2))
  renderer.shadowMap.enabled = true
  renderer.shadowMap.type = T.PCFShadowMap
  scene.add(new T.HemisphereLight(0xf5f8ff, 0xb2cbe8, 1.95))
  const sun = new T.DirectionalLight(0xf3f7ff, 3.6)
  sun.position.set(-4, 6, 4)
  sun.castShadow = true
  sun.shadow.mapSize.set(1024, 1024)
  sun.shadow.normalBias = 0.018
  scene.add(sun)
  const rim = new T.DirectionalLight(0xa4b9ff, 2)
  rim.position.set(3, 5, -4)
  scene.add(rim)
  const platform = new T.Group()
  scene.add(platform)
  function add(parent: T.Group, geo: T.BufferGeometry, c: string, x: number, y: number, z: number) {
    const mesh = new T.Mesh(geo, new T.MeshStandardMaterial({ color: c, roughness: 0.52 }))
    mesh.position.set(x, y, z)
    mesh.castShadow = mesh.receiveShadow = true
    parent.add(mesh)
    return mesh
  }
  for (let i = 0; i < 3; i++)
    add(
      platform,
      new T.CylinderGeometry(2.66 - i * 0.025, 2.66 - i * 0.025, i === 1 ? 0.04 : 0.19, 90),
      ['#252b37', '#0071e3', '#7b8baa'][i],
      0,
      -1.46 + i * 0.117,
      0,
    )
  function pack(x: number, y: number, z: number, size: number, angle: number, c: string) {
    const g = new T.Group()
    platform.add(g)
    g.position.set(x, y, z)
    g.rotation.y = angle
    g.scale.setScalar(size)
    function block(w: number, h: number, d: number, c: string, x: number, y: number, z: number, r = 0.025) {
      return add(g, new RoundedBoxGeometry(w, h, d, 3, r), c, x, y, z)
    }
    block(1.68, 1.33, 1.48, c, 0, 0.665, 0, 0.08)
    block(0.36, 1.34, 1.49, '#305ae0', 0, 0.665, 0, 0.022)
    block(0.63, 0.46, 0.022, '#f9fbff', 0.38, 0.55, 0.743)
    for (let i = 0; i < 13; i++)
      block(i % 3 ? 0.015 : 0.032, 0.135, 0.016, '#203346', 0.139 + i * 0.04, 0.49, 0.76)
    block(0.42, 0.028, 0.016, '#7d8790', 0.334, 0.673, 0.76)
    block(0.34, 0.036, 0.03, '#e5eeff', -0.56, 0.35, 0.75)
    return g
  }
  pack(-1.03, -1.12, 0, 1.16, 0.06, '#8dabe4')
  pack(0.97, -1.12, -0.56, 1.04, -0.1, '#c4cad8')
  pack(1.05, -1.12, 1, 0.67, 0.18, '#5a65db')
  const top = pack(-0.53, 0.49, -0.03, 1.01, 0.14, '#c6d9fa')
  const ring = add(platform, new T.TorusGeometry(2.95, 0.012, 8, 90), '#8abdd9', 0, -1.27, 0)
  ring.rotation.x = Math.PI / 2
  const resize = new ResizeObserver(() => {
    const w = el.clientWidth,
      h = el.clientHeight
    if (!w || !h) return
    const k = Math.max(3.45, (2.55 * w) / h)
    camera.left = -k
    camera.right = k
    camera.top = (k * h) / w
    camera.bottom = (-k * h) / w
    camera.updateProjectionMatrix()
    renderer.setSize(w, h)
    renderer.render(scene, camera)
  })
  resize.observe(el)
  let frame = 0,
    x = 0
  el.onpointermove = (e) => {
    x = (e.clientX - el.getBoundingClientRect().left) / el.clientWidth - 0.5
  }
  el.onpointerleave = () => {
    x = 0
  }
  function animate(t: number) {
    platform.rotation.y += (-x * 0.85 + Math.sin(t / 2200) * 0.15 - platform.rotation.y) * 0.04
    top.position.y = 0.61 + Math.sin(t / 850) * 0.09
    renderer.render(scene, camera)
    frame = requestAnimationFrame(animate)
  }
  const stop = watch(
    reducedMotion,
    (reduce) => {
      cancelAnimationFrame(frame)
      if (!reduce) frame = requestAnimationFrame(animate)
    },
    { immediate: true },
  )
  dispose = () => {
    stop()
    cancelAnimationFrame(frame)
    resize.disconnect()
    scene.traverse((obj) => {
      if (obj instanceof T.Mesh) {
        obj.geometry.dispose()
        obj.material.dispose()
      }
    })
    sun.shadow.dispose()
    renderer.dispose()
  }
})
onUnmounted(() => dispose?.())
</script>
<template><div ref="host" class="welcome-scene"></div></template>
<style scoped>
.welcome-scene {
  position: absolute;
  inset: 0;
  background: center/contain no-repeat url('/mark.svg');
}
.ready {
  background: none;
}
</style>
