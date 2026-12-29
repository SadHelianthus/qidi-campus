import { position, walkable, desk, type Point } from './route'
import type { Phase, Weather } from './ambience'
import { reducedMotion } from './theme'
import * as T from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import type { Rack, Box } from './station'

export function warehouseScene(
  host: HTMLElement,
  select: (code: string, id?: number) => void,
  layout: Rack[],
) {
  const scene = new T.Scene()
  const renderer = new T.WebGLRenderer({ alpha: true, antialias: true, preserveDrawingBuffer: true })
  renderer.localClippingEnabled = true
  renderer.shadowMap.enabled = true
  renderer.shadowMap.type = T.PCFShadowMap
  renderer.shadowMap.autoUpdate = false
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2))
  const canvas = renderer.domElement
  canvas.setAttribute('aria-label', '三维货架图，可拖动旋转、滚轮缩放、点击货架')
  host.appendChild(canvas)
  const camera = new T.OrthographicCamera(-10, 10, 7, -7, 0.1, 120)
  const controls = new OrbitControls(camera, canvas)
  controls.minZoom = 0.65
  controls.maxZoom = 4
  controls.minPolarAngle = 0.12
  controls.maxPolarAngle = 1.36
  controls.enableDamping = false
  controls.screenSpacePanning = true
  const eye = new T.PerspectiveCamera(65, 1, 0.04, 70)
  const blocks = layout.filter((r) => r.position !== null).map((r) => position(r.position!))
  let closeCode = ''
  let walking = false,
    yaw = 0,
    pitch = -0.11,
    tween = 0
  const draw = () => renderer.render(scene, walking ? eye : camera)
  const look = () => {
    eye.rotation.set(pitch, yaw, 0, 'YXZ')
    draw()
  }
  function walk(on: boolean) {
    if (on) {
      cancelAnimationFrame(tween)
      reveal('')
    }
    walking = on
    controls.enabled = !on
    if (on) {
      eye.position.set(desk.x, 1.18, desk.z)
      yaw = 0
      pitch = -0.11
      look()
      canvas.focus()
    } else draw()
  }
  function step(direction: string) {
    if (!walking) return
    if (direction === 'left') yaw += 0.16
    if (direction === 'right') yaw -= 0.16
    if (direction === 'back' || direction === 'forward') {
      const d = direction === 'forward' ? 0.2 : -0.2
      const x = eye.position.x + Math.sin(yaw) * d,
        z = eye.position.z + Math.cos(yaw) * d
      if (walkable({ x, z }, blocks)) eye.position.set(x, 1.18, z)
    }
    look()
  }
  canvas.tabIndex = 0
  const moves: Record<string, string> = {
    w: 'forward',
    s: 'back',
    a: 'left',
    d: 'right',
    ArrowUp: 'forward',
    ArrowDown: 'back',
    ArrowLeft: 'left',
    ArrowRight: 'right',
  }
  canvas.onkeydown = (e) => {
    if (walking && moves[e.key]) {
      e.preventDefault()
      step(moves[e.key])
    }
  }
  controls.addEventListener('start', () => cancelAnimationFrame(tween))
  function reset() {
    cancelAnimationFrame(tween)
    reveal('')
    camera.position.set(6, 17, 20)
    controls.target.set(0, 0.6, 0)
    camera.zoom = 1
    camera.updateProjectionMatrix()
    controls.update()
    draw()
  }
  reset()
  const resize = new ResizeObserver(() => {
    const w = host.clientWidth,
      h = host.clientHeight
    if (!w || !h) return
    const width = Math.max(19.35, (12.4 * w) / h)
    camera.left = -width / 2
    camera.right = width / 2
    camera.top = (width * h) / w / 2
    camera.bottom = -camera.top
    camera.updateProjectionMatrix()
    eye.aspect = w / h
    eye.updateProjectionMatrix()
    renderer.setSize(w, h)
    draw()
  })
  resize.observe(host)
  controls.addEventListener('change', draw)
  const sky = new T.HemisphereLight()
  scene.add(sky)
  const sun = new T.DirectionalLight(0xfff6e4, 2.03)
  sun.position.set(-6, 14, 7)
  sun.castShadow = true
  sun.shadow.mapSize.set(2048, 2048)
  Object.assign(sun.shadow.camera, { left: -10, right: 10, top: 10, bottom: -10, near: 0.2, far: 36 })
  sun.shadow.camera.updateProjectionMatrix()
  sun.shadow.normalBias = 0.014
  sun.shadow.bias = -0.00018
  scene.add(sun)
  const fill = new T.DirectionalLight(0xe1edff, 0.58)
  fill.position.set(7, 6, -8)
  scene.add(fill)
  const taskLight = new T.DirectionalLight(0xffecd3, 0)
  taskLight.position.set(1, 4, 7)
  scene.add(taskLight)
  const cube = new T.BoxGeometry(),
    mat = new T.MeshStandardMaterial({ roughness: 0.82 })
  const dummy = new T.Object3D()
  // Each parcel uses four instances. A branch may hold up to 5,000 parcels.
  const capacity = layout.reduce((n, r) => n + r.capacity, 0)
  const parts = new T.InstancedMesh(cube, mat, 1024 + 4 * capacity)
  parts.frustumCulled = false
  parts.castShadow = parts.receiveShadow = true
  scene.add(parts)
  const slots = new Map<string, { x: number; z: number }>()
  const colors = ['#da9856', '#e5ad67', '#da9e65', '#eebe86', '#d79953', '#ca8648']
  const targets: T.Object3D[] = []
  const labels = new Map<string, T.Sprite>()
  const sheets = new Map<string, T.SpriteMaterial>()
  function signMaterial(text: string, bg: string) {
    const key = text + bg
    if (!sheets.has(key)) {
      const c = document.createElement('canvas')
      c.width = 256
      c.height = 96
      const ctx = c.getContext('2d')!
      ctx.fillStyle = bg
      ctx.beginPath()
      ctx.roundRect(2, 2, 252, 92, 22)
      ctx.fill()
      ctx.font = 'bold 69px -apple-system, sans-serif'
      ctx.textAlign = 'center'
      ctx.textBaseline = 'middle'
      ctx.fillStyle = '#fff'
      ctx.fillText(text, 128, 51)
      const map = new T.CanvasTexture(c)
      map.colorSpace = T.SRGBColorSpace
      sheets.set(key, new T.SpriteMaterial({ map, transparent: true, depthTest: false, depthWrite: false }))
    }
    return sheets.get(key)!
  }
  let index = 0
  const floor = new T.InstancedMesh(cube, mat.clone(), 100)
  floor.receiveShadow = true
  scene.add(floor)
  let batch = floor
  function block(x: number, y: number, z: number, w: number, h: number, d: number, color: string) {
    dummy.position.set(x, y, z)
    dummy.scale.set(w, h, d)
    dummy.updateMatrix()
    batch.setMatrixAt(index, dummy.matrix)
    batch.setColorAt(index++, new T.Color(color))
  }
  function carton(x: number, y: number, z: number, w: number, h: number, d: number, c: string) {
    block(x, y + h / 2, z, w, h, d, c)
    block(x, y + h + 0.004, z, w * 0.19, 0.01, d, '#f0c68e')
    block(x, y + h * 0.7, z + d / 2, w * 0.19, h * 0.6, 0.009, '#efc68d')
    block(x + w * 0.21, y + h * 0.33, z + d / 2, w * 0.32, h * 0.22, 0.012, '#fff6e4')
  }
  const blue = '#354961',
    orange = '#fc7526'
  block(0, -0.245, 0, 15.84, 0.18, 11.96, '#bdcbd8')
  block(0, -0.104, 0, 15.9, 0.22, 12, '#f5f6f8')
  for (let i = -7; i <= 7; i++) block(i, 0.009, 0, 0.012, 0.005, 12, '#dfe5ec')
  for (let j = -5; j <= 5; j++) block(0, 0.009, j, 15.9, 0.006, 0.012, '#dfe5ec')
  for (const x of [-0.66, 0.66]) block(x, 0.016, 0, 0.043, 0.015, 11.5, '#f6ae55')
  for (let i = -8; i <= 8; i++) block(0, 0.018, i * 0.66, 0.074, 0.021, 0.32, '#fbad51')
  for (const x of [-7.65, 7.65]) {
    block(x, 0.064, 0, 0.1, 0.12, 11.7, '#d3dce7')
    for (let j = -5; j <= 5; j++) block(x, 0.144, j, 0.11, 0.05, 0.42, '#f5a128')
  }
  floor.count = index
  index = 0
  batch = parts
  // Soft contact shadows are geometry-aligned and remain attached as the camera orbits.
  const shadowCanvas = document.createElement('canvas')
  shadowCanvas.width = 256
  shadowCanvas.height = 128
  const ctx = shadowCanvas.getContext('2d')!
  ctx.filter = 'blur(11px)'
  ctx.fillStyle = '#344762'
  ctx.fillRect(28, 26, 200, 76)
  const shadow = new T.MeshBasicMaterial({
    map: new T.CanvasTexture(shadowCanvas),
    transparent: true,
    opacity: 0.23,
    depthWrite: false,
  })
  const plane = new T.PlaneGeometry(1, 1)
  function shade(x: number, z: number, w: number, d: number, y = 0.028) {
    const s = new T.Mesh(plane, shadow)
    s.position.set(x, y, z)
    s.rotation.x = -Math.PI / 2
    s.scale.set(w, d, 1)
    scene.add(s)
  }
  shade(0.18, 0.23, 20.9, 20.4, -0.35)
  function ambience(phase: Phase, weather: Weather) {
    const night = phase === 'night',
      dusk = phase === 'dusk',
      cloudy = weather !== 'clear'
    taskLight.intensity = night ? 0.97 : cloudy ? 0.33 : 0
    sky.color.set(night ? '#bed6ff' : dusk ? '#ffe3d6' : '#f4f9ff')
    sky.groundColor.set(night ? '#596db0' : dusk ? '#d7c1fc' : '#e7ecff')
    sky.intensity = night ? 1.53 : 1.76
    sun.position.set(dusk ? 12 : -6, dusk ? 7 : 15, 7)
    sun.color.set(night ? '#91b3ff' : dusk ? '#ffaf6e' : cloudy ? '#dce9fd' : '#fff4dc')
    sun.intensity = (night ? 1.26 : dusk ? 2.36 : 1.73) * (cloudy ? 0.47 : 1)
    fill.color.set(night ? '#ffcd94' : dusk ? '#9dacf5' : '#cddfff')
    fill.intensity = night ? 1.19 : 0.65
    floor.material.color.set(night ? '#919fc2' : dusk ? '#f9ebff' : '#f3f6fc')
    shadow.opacity = night ? 0.55 : dusk ? 0.4 : 0.27
    renderer.shadowMap.needsUpdate = true
    draw()
  }
  const hitMaterial = new T.MeshBasicMaterial({ visible: false })
  for (const rack of layout) {
    if (rack.position === null) continue
    const code = rack.code,
      { x, z } = position(rack.position)
    slots.set(code, { x, z })
    shade(x + 0.12, z - 0.02, 2.85, 1.77)
    for (let l = 0; l <= 3; l++) {
      const y = 0.13 + l * 0.45
      block(x, y, z, 1.92, 0.054, 0.76, l === 3 ? '#596e82' : '#8092a1')
      block(x, y, z + 0.39, 1.89, 0.075, 0.047, orange)
    }
    for (const dx of [-0.93, 0.93]) {
      for (const dz of [-0.36, 0.36]) {
        block(x + dx, 0.765, z + dz, 0.064, 1.54, 0.064, blue)
        block(x + dx, 0.08, z + dz, 0.12, 0.115, 0.114, '#62758a')
      }
      block(x + dx, 0.87, z, 0.05, 0.046, 0.78, blue)
    }
    const sign = new T.Sprite(signMaterial(code, blue))
    sign.scale.set(0.94, 0.35, 1)
    sign.renderOrder = 4
    sign.position.set(x, 1.68, z + 0.02)
    sign.userData.code = code
    scene.add(sign)
    labels.set(code, sign)
    targets.push(sign)
    const hit = new T.Mesh(cube, hitMaterial)
    hit.position.set(x, 0.8, z)
    hit.scale.set(1.96, 1.6, 0.88)
    hit.userData.code = code
    scene.add(hit)
    targets.push(hit)
  }
  // Low front counter, monitor, label printer, rolling cart, packed parcels.
  shade(-3.15, 5.07, 4.7, 1.48)
  block(-3.15, 0.35, 5.08, 3.35, 0.67, 0.76, '#e0e5eb')
  block(-3.15, 0.72, 5.08, 3.44, 0.11, 0.83, blue)
  block(-3.15, 0.34, 5.471, 3.15, 0.39, 0.03, orange)
  for (const x of [-3.84, -2.55]) {
    block(x, 0.94, 5.05, 0.08, 0.38, 0.08, blue)
    block(x, 1.16, 5.12, 0.58, 0.36, 0.06, '#35485b')
    block(x, 1.16, 5.153, 0.5, 0.28, 0.02, '#a6d5ea')
    block(x, 0.79, 5.35, 0.52, 0.036, 0.15, '#b7c5d0')
  }
  for (const x of [1.92, 2.84]) {
    block(x, 0.32, 5.08, 0.048, 0.59, 0.046, blue)
    for (const z of [4.88, 5.3]) block(x, 0.087, z, 0.13, 0.16, 0.09, blue)
  }
  block(2.38, 0.2, 5.08, 1.1, 0.09, 0.67, orange)
  carton(2.39, 0.255, 5.09, 0.63, 0.39, 0.53, colors[0])
  for (let i = 0; i < 5; i++)
    carton(4.2 + (i % 3) * 0.69, 0.04 + Math.floor(i / 3) * 0.48, 5, 0.66, 0.46, 0.65, colors[i])
  const base = index
  const highlight = new T.Mesh(
    cube,
    new T.MeshBasicMaterial({ color: 0xff852e, transparent: true, opacity: 0.25, depthWrite: false }),
  )
  highlight.scale.set(2.09, 1.56, 0.98)
  scene.add(highlight)
  const selectedMarker = new T.Mesh(
    cube,
    new T.MeshBasicMaterial({
      color: '#ff872f',
      transparent: true,
      opacity: 0.32,
      depthTest: false,
      depthWrite: false,
    }),
  )
  selectedMarker.visible = false
  selectedMarker.renderOrder = 5
  const edge = new T.LineSegments(
    new T.EdgesGeometry(cube),
    new T.LineBasicMaterial({ color: 0xffefc2, depthTest: false, depthWrite: false }),
  )
  edge.renderOrder = 6
  selectedMarker.add(edge)
  scene.add(selectedMarker)
  const pathMat = new T.MeshBasicMaterial({ color: 0x008e85 })
  const path = new T.InstancedMesh(cube, pathMat, 8000)
  path.count = 0
  path.frustumCulled = false
  scene.add(path)
  const outlines = new Map<number, { pos: T.Vector3; scale: T.Vector3 }>()
  const cartons = new Map<number, { id: number; code: string }>()
  const fx = new T.InstancedMesh(
    cube,
    new T.MeshBasicMaterial({ color: 0x38beaa, transparent: true, opacity: 0.6 }),
    540,
  )
  fx.count = 0
  fx.frustumCulled = false
  scene.add(fx)
  let frame = 0,
    initialized = false,
    selectedId = 0
  // Cut away the desk and nearer rows when looking directly at a parcel.
  // Keep the floor intact and apply the same cut to pointer hits.
  let cut: T.Plane | undefined
  function reveal(code: string) {
    if (closeCode === code) return
    closeCode = code
    const pos = slots.get(code)
    cut = pos ? new T.Plane(new T.Vector3(0, 0, -1), pos.z + 0.58) : undefined
    mat.clippingPlanes = cut ? [cut] : null
    mat.clipShadows = !!cut
    shadow.clippingPlanes = mat.clippingPlanes
    renderer.shadowMap.needsUpdate = true
    for (const [key, label] of labels) {
      label.visible = !code || code === key
      label.scale.set(code ? 0.6 : 0.94, code ? 0.224 : 0.35, 1)
    }
  }
  function fly(code: string, id?: number) {
    if (walking) walk(false)
    cancelAnimationFrame(tween)
    const p = slots.get(code)
    if (!p) return
    reveal(code)
    const dest = (id && outlines.get(id)?.pos) || new T.Vector3(p.x, 0.8, p.z)
    const from = controls.target.clone(),
      offset = camera.position.clone().sub(from),
      zoom = camera.zoom
    const start = performance.now()
    function animate(t: number) {
      const k = reducedMotion.value ? 1 : Math.min(1, (t - start) / 650),
        s = k * k * (3 - 2 * k)
      controls.target.lerpVectors(from, dest, s)
      camera.position
        .copy(offset)
        .lerp(new T.Vector3(1.6, 4.2, 19), s)
        .add(controls.target)
      camera.zoom = zoom + (3.65 - zoom) * s
      camera.updateProjectionMatrix()
      controls.update()
      draw()
      if (k < 1) tween = requestAnimationFrame(animate)
    }
    tween = requestAnimationFrame(animate)
  }
  function update(racks: Rack[], parcels: Box[], selected: string, focus: number, points: Point[]) {
    if (!focus || selected !== closeCode) reveal('')
    index = base
    highlight.visible = false
    selectedMarker.visible = false
    selectedId = focus
    const old = new Map(outlines)
    outlines.clear()
    cartons.clear()
    const byRack = new Map<string, Box[]>()
    for (const parcel of parcels) {
      const group = byRack.get(parcel.rack)
      if (group) group.push(parcel)
      else byRack.set(parcel.rack, [parcel])
    }
    for (const r of racks) {
      const p = slots.get(r.code)
      if (!p) continue
      const { x, z } = p
      const stock = byRack.get(r.code) || []
      if (r.code === selected) {
        highlight.visible = !focus
        highlight.position.set(x, 0.8, z)
      }
      const badge =
        r.code === selected
          ? '#fc671e'
          : stock.some((b) => b.blocked)
            ? '#d4485e'
            : r.used >= r.capacity
              ? '#a57135'
              : blue
      labels.get(r.code)!.material = signMaterial(r.code, badge)
      // Stack additional positions on the 18 physical cells of larger branch racks.
      const countByCell = new Uint16Array(18),
        seen = new Uint16Array(18)
      const cells = stock.map((box, j) => {
        const cell = (box.slot >= 1 && box.slot <= r.capacity ? box.slot - 1 : j) % 18
        countByCell[cell]++
        return cell
      })
      for (const [j, b] of stock.entries()) {
        const n = cells[j],
          layer = seen[n]++,
          count = countByCell[n]
        const h = (0.26 + ((b.id * 13) % 11) * 0.011) / count
        const pos = new T.Vector3(
          x + ((n % 6) - 2.5) * 0.298,
          0.161 + Math.floor(n / 6) * 0.45 + (layer * 0.38) / count + h / 2,
          z + 0.06,
        )
        const scale = new T.Vector3(0.278, h, 0.58)
        const color =
          b.id === focus
            ? '#ff6a1d'
            : b.blocked
              ? '#d6485a'
              : Date.now() - Date.parse(b.receivedAt) > 259200000
                ? '#478ff8'
                : colors[b.id % 6]
        if (b.id === focus) {
          selectedMarker.visible = true
          selectedMarker.position.copy(pos)
          selectedMarker.scale.copy(scale).multiplyScalar(1.09)
        }
        outlines.set(b.id, { pos, scale })
        for (let i = 0; i < 4; i++) cartons.set(index + i, { id: b.id, code: r.code })
        carton(pos.x, pos.y - h / 2, pos.z, 0.278, h, 0.58, color)
      }
    }
    parts.count = index
    parts.instanceMatrix.needsUpdate = true
    parts.instanceColor!.needsUpdate = true
    parts.computeBoundingSphere()
    path.count = 0
    for (let i = 1; i < points.length && path.count < 8000; i++) {
      const a = points[i - 1],
        b = points[i]
      dummy.position.set((a.x + b.x) / 2, 0.064, (a.z + b.z) / 2)
      dummy.scale.set(Math.abs(a.x - b.x) + 0.088, 0.026, Math.abs(a.z - b.z) + 0.088)
      dummy.updateMatrix()
      path.setMatrixAt(path.count++, dummy.matrix)
    }
    path.instanceMatrix.needsUpdate = true
    renderer.shadowMap.needsUpdate = true
    const change = [...outlines]
      .filter(([id, b]) => !old.get(id)?.pos.equals(b.pos))
      .map(([, b]) => ({ ...b, into: true }))
    for (const [id, b] of old) if (!outlines.has(id)) change.push({ ...b, into: false })
    cancelAnimationFrame(frame)
    const start = performance.now()
    const effects = initialized && !reducedMotion.value ? change.slice(0, 540) : []
    initialized = true
    function tick(t: number) {
      const k = Math.min((t - start) / 780, 1)
      fx.count = k === 1 ? 0 : effects.length
      effects.forEach(({ into, pos, scale }, i) => {
        dummy.position.copy(pos)
        dummy.position.y += (into ? (1 - k) ** 2 : k) * 1.25
        dummy.scale.copy(scale)
        dummy.updateMatrix()
        fx.setMatrixAt(i, dummy.matrix)
      })
      fx.instanceMatrix.needsUpdate = true
      fx.material.opacity = 1 - k
      if (selectedMarker.visible && !reducedMotion.value) {
        selectedMarker.position.y = outlines.get(selectedId)!.pos.y + 0.028 * Math.sin((t - start) / 210)
        selectedMarker.material.opacity = 0.35 + 0.2 * Math.sin((t - start) / 210)
      }
      draw()
      if (
        !reducedMotion.value &&
        ((effects.length && k < 1) || (selectedMarker.visible && t - start < 2400))
      )
        frame = requestAnimationFrame(tick)
    }
    tick(start)
  }
  const ray = new T.Raycaster()
  function pick(e: PointerEvent, precise = false) {
    const r = canvas.getBoundingClientRect()
    ray.setFromCamera(
      new T.Vector2((2 * (e.clientX - r.left)) / r.width - 1, 1 - (2 * (e.clientY - r.top)) / r.height),
      walking ? eye : camera,
    )
    const hit = ray
      .intersectObjects(targets, false)
      .find((h) => h.object.visible && (!cut || cut.distanceToPoint(h.point) >= 0))
    if (precise && (!(hit?.object instanceof T.Sprite) || walking)) {
      const first = ray.intersectObject(parts, false).find((h) => !cut || cut.distanceToPoint(h.point) >= 0)
      if (first?.instanceId !== undefined && cartons.has(first.instanceId))
        return cartons.get(first.instanceId)
    }
    return hit ? { code: hit.object.userData.code as string, id: undefined } : undefined
  }
  let sx = 0,
    sy = 0,
    angle = 0,
    tilt = 0
  canvas.onpointerdown = (e) => {
    sx = e.clientX
    sy = e.clientY
    angle = yaw
    tilt = pitch
    if (walking) canvas.setPointerCapture(e.pointerId)
  }
  canvas.onpointermove = (e) => {
    if (walking && e.buttons) {
      yaw = angle - (e.clientX - sx) * 0.006
      pitch = T.MathUtils.clamp(tilt - (e.clientY - sy) * 0.004, -1, 1)
      look()
      return
    }
    if (closeCode && e.buttons && Math.hypot(e.clientX - sx, e.clientY - sy) > 5) {
      reveal('')
      draw()
    }
    canvas.style.cursor = e.buttons ? 'grabbing' : pick(e) ? 'pointer' : 'grab'
  }
  canvas.onpointerup = (e) => {
    if (Math.hypot(e.clientX - sx, e.clientY - sy) > 5) return
    const hit = pick(e, true)
    if (hit) select(hit.code, hit.id)
  }
  return {
    update,
    ambience,
    reset,
    fly,
    walk,
    step,
    zoom(f: number) {
      camera.zoom = T.MathUtils.clamp(camera.zoom * f, 0.65, 4)
      camera.updateProjectionMatrix()
      draw()
    },
    dispose() {
      cancelAnimationFrame(frame)
      cancelAnimationFrame(tween)
      resize.disconnect()
      controls.dispose()
      floor.dispose()
      floor.material.dispose()
      parts.dispose()
      path.dispose()
      fx.dispose()
      fx.material.dispose()
      pathMat.dispose()
      sun.shadow.dispose()
      selectedMarker.material.dispose()
      edge.material.dispose()
      edge.geometry.dispose()
      cube.dispose()
      mat.dispose()
      shadow.map?.dispose()
      shadow.dispose()
      plane.dispose()
      hitMaterial.dispose()
      highlight.material.dispose()
      sheets.forEach((m) => {
        m.map?.dispose()
        m.dispose()
      })
      renderer.dispose()
      canvas.remove()
    },
  }
}
