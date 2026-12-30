import * as T from 'three'
import { atmosphere } from './campusAtmosphere'
import { roaming } from './campusRoam'
import type { SceneStats, Target } from './campusExplore'
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js'
type Point = [number, number]
import { destinations, landmarks, pinPoint as stationAt } from './deliveryRoute'
import { campusWorld, type Layer, type Storefront } from './campusWorld'
export type MapState = Layer & {
  sheetOffset?: boolean
  viewTarget?: Target
  timeOfDay?: number
  wheelZoom?: boolean
  focus: number
  night: boolean
  quiet: boolean
  moving: boolean
  transfer: boolean
  road: Point[]
}
// Immutable model assets are shared when entering the map from the home screen.
// Only the latest quality tier is retained. Never cache a user's map or API data.
let resident:
  { lite: boolean; buffer: ArrayBuffer; avenues: { trees: number[][]; shops: Storefront[] } } | undefined
export async function preloadCampus(lite: boolean, signal: AbortSignal) {
  if (resident?.lite === lite) return resident
  const [buffer, avenues] = await Promise.all([
    fetch(import.meta.env.BASE_URL + (lite ? 'campus-lite.bin?hbeu5' : 'campus.bin?hbeu5'), {
      signal,
    }).then((r) => {
      if (!r.ok || !r.body) throw new Error('模型加载失败')
      return new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer()
    }),
    fetch(import.meta.env.BASE_URL + 'avenues.json?hbeu5', { signal }).then((r) => r.json()),
  ])
  signal.throwIfAborted()
  if (
    !buffer.byteLength ||
    buffer.byteLength % 19 ||
    !Array.isArray(avenues?.trees) ||
    !Array.isArray(avenues?.shops)
  )
    throw new Error('模型文件不完整')
  resident = { lite, buffer, avenues }
  return resident
}
export async function createCampus(
  canvas: HTMLCanvasElement,
  signal: AbortSignal,
  project: (screen: (p: Point, height?: number) => number[], progress: number) => void,
  manual: () => void,
) {
  const lite = innerWidth < 760 || navigator.hardwareConcurrency <= 4
  const {
    buffer,
    avenues: { trees, shops },
  } = await preloadCampus(lite, signal)
  signal.throwIfAborted()
  const renderer = new T.WebGLRenderer({ canvas, antialias: true, alpha: true })
  const maximum = Math.min(devicePixelRatio, lite ? 1.35 : 1.8)
  let scale = 1
  renderer.setPixelRatio(maximum)
  const stats: SceneStats = {
    meshBytes: 0,
    triangles: 0,
    calls: 0,
    geometries: 0,
    textures: 0,
    fps: 0,
    scale: 1,
    lite,
  }
  let frames = 0,
    frameTime = 0,
    high = 0,
    predicting = false,
    stamp = 0
  // Assess throughput only during uninterrupted rendering. The intentionally
  // throttled idle loop and background-tab pauses do not count as dropped frames.
  function sample(now: number, continuous: boolean) {
    const dt = now - stamp
    stamp = now
    if (predicting && dt > 0 && dt < 500) {
      frames++
      frameTime += dt
      if (frameTime >= 1200) {
        stats.fps = Math.round((1000 * frames) / frameTime)
        high = stats.fps >= 48 ? high + 1 : 0
        const next =
          stats.fps < 24 ? Math.max(0.6, scale - 0.2) : high >= 3 ? Math.min(1, scale + 0.2) : scale
        if (Math.abs(next - scale) > 0.01) {
          stats.scale = scale = Math.round(next * 10) / 10
          renderer.setPixelRatio(maximum * scale)
          high = 0
        }
        frames = frameTime = 0
      }
    } else {
      frames = frameTime = 0
      if (!continuous) stats.fps = 0
    }
    predicting = continuous
    stats.geometries = renderer.info.memory.geometries
    stats.textures = renderer.info.memory.textures
    stats.triangles = renderer.info.render.triangles
    stats.calls = renderer.info.render.calls
  }
  renderer.shadowMap.enabled = true
  renderer.shadowMap.type = T.PCFShadowMap
  renderer.shadowMap.autoUpdate = false
  renderer.shadowMap.needsUpdate = true
  const baseWidth = 1880,
    baseDepth = 954
  const scene = new T.Scene(),
    camera = new T.OrthographicCamera(-1, 1, 1, -1, 50, 4800)
  const hemi = new T.HemisphereLight(0xf2faff, 0xb8c8de, 1.67),
    sun = new T.DirectionalLight(0xfff6e9, 2.18)
  sun.position.set(-880, 1420, 730)
  sun.castShadow = true
  Object.assign(sun.shadow.camera, {
    left: -1080,
    right: 1080,
    top: 890,
    bottom: -890,
    near: 350,
    far: 3200,
  })
  sun.shadow.camera.updateProjectionMatrix()
  sun.shadow.mapSize.setScalar(lite ? 1024 : 2048)
  sun.shadow.normalBias = 0.52
  sun.shadow.bias = lite ? -0.00075 : -0.00038
  sun.shadow.radius = 2
  scene.add(hemi, sun)
  const basic = (color: string) => new T.MeshLambertMaterial({ color })
  function block(geometry: T.BufferGeometry, material: T.Material, y: number, cast = true) {
    const mesh = new T.Mesh(geometry, material)
    mesh.position.y = y
    mesh.castShadow = cast
    mesh.receiveShadow = true
    scene.add(mesh)
    return mesh
  }
  block(new RoundedBoxGeometry(baseWidth + 6, 23, baseDepth + 6, 4, 11), basic('#d7e2f4'), -15)
  block(new RoundedBoxGeometry(baseWidth, 9, baseDepth, 3, 4), basic('#e2e8ed'), -4.72)
  const ground = block(
    new T.PlaneGeometry(3400, 2600),
    new T.ShadowMaterial({ opacity: 0.14, color: 0x254986 }),
    -28,
    false,
  )
  ground.rotation.x = -Math.PI / 2
  const data = new DataView(buffer)
  const palette = [
    '#f8f8f4',
    '#48779e',
    '#dbdfdf',
    '#98aebb',
    '#a7c7ef',
    '#ec987b',
    '#86c8a4',
    '#90d9e6',
    '#bccde1',
    '#73ba95',
    '#4bb6d5',
    '#f3eddb',
    '#cb7862',
    '#325675',
    '#a6cfb3',
    '#638bab',
    '#e8ae65',
    '#70ae89',
    '#bcdbbc',
    '#e1e7ed',
    '#c9d4df',
    '#88d2db',
    '#6daee0',
    '#eeacb3',
  ].map((x) => new T.Color(x))
  const positions = new Float32Array((buffer.byteLength / 19) * 9),
    colors = new Float32Array(positions.length)
  for (let n = 0, k = 0; n < buffer.byteLength; n += 19, k += 9) {
    const color = palette[data.getUint8(n + 18)]
    for (let j = 0; j < 9; j++) positions[k + j] = data.getInt16(n + j * 2, true) / (j % 3 === 1 ? 600 : 32)
    for (let j = 0; j < 9; j += 3) color.toArray(colors, k + j)
  }
  const geo = new T.BufferGeometry()
  geo.setAttribute('position', new T.BufferAttribute(positions, 3))
  geo.setAttribute('color', new T.BufferAttribute(colors, 3))
  geo.computeVertexNormals()
  stats.meshBytes =
    Object.values(geo.attributes).reduce((sum, attribute) => sum + attribute.array.byteLength, 0) +
    data.byteLength
  const terrain = new T.MeshLambertMaterial({ vertexColors: true, side: T.DoubleSide })
  block(geo, terrain, 0)
  const crowns = new T.InstancedMesh(
    new T.IcosahedronGeometry(1, lite ? 0 : 1),
    basic('#ffffff'),
    trees.length,
  )
  const trunks = new T.InstancedMesh(
    new T.CylinderGeometry(0.46, 0.62, 1, 5),
    basic('#a09c89'),
    trees.length,
  )
  const obj = new T.Object3D()
  trees.forEach(([x, z, h, v], i) => {
    const r = Math.max(1.5, h * 0.56)
    obj.position.set(x, h * 0.4, z)
    obj.scale.set(1, h * 0.78, 1)
    obj.updateMatrix()
    trunks.setMatrixAt(i, obj.matrix)
    obj.position.y = h
    obj.scale.set(r, r * (v === 1 ? 1.7 : 1.15), r)
    obj.rotation.y = i
    obj.updateMatrix()
    crowns.setMatrixAt(i, obj.matrix)
    crowns.setColorAt(i, new T.Color(['#63b49c', '#71b2a5', '#92c59e', '#8dccbb'][v]))
  })
  crowns.castShadow = crowns.receiveShadow = true
  scene.add(crowns, trunks)
  // Recolour lit windows in-place, only when the theme actually changes.
  const evening = new T.Color(6.4, 2.7, 0.85)
  function switchLights(night: boolean) {
    const tint = night ? evening : palette[15]
    for (let n = 18, k = 0; n < buffer.byteLength; n += 19, k += 9) {
      if (data.getUint8(n) !== 15) continue
      for (let j = 0; j < 9; j += 3) tint.toArray(colors, k + j)
    }
    geo.attributes.color.needsUpdate = true
  }
  const van = new T.Group()
  function part(
    x: number,
    y: number,
    z: number,
    w: number,
    h: number,
    d: number,
    color: string,
    wheel = false,
  ) {
    const mesh = new T.Mesh(
      wheel ? new T.CylinderGeometry(1.6, 1.6, 1, 12) : new RoundedBoxGeometry(w, h, d, 2, 0.64),
      basic(color),
    )
    mesh.position.set(x, y, z)
    if (wheel) mesh.rotation.x = Math.PI / 2
    mesh.renderOrder = 2
    van.add(mesh)
    return mesh
  }
  const body = part(-2, 5, 0, 11, 7, 7, '#1267fa')
  part(5, 4, 0, 5, 5, 6.6, '#ffffff')
  part(5, 5.65, 0, 5.15, 2.3, 6.8, '#123761')
  part(5, 7, 0, 5.4, 0.8, 7, '#ffffff')
  for (const x of [-4.7, 4.7]) for (const z of [-3.3, 3.3]) part(x, 1.65, z, 0, 0, 0, '#182642', true)
  scene.add(van)
  const world = campusWorld(scene, geo, crowns, shops, lite, van)
  const environment = atmosphere(scene, geo, terrain, data, world.seconds)
  const explore = roaming(signal, request)
  let thumbnail: ((url: string) => void) | undefined
  function capture() {
    if (!thumbnail) return
    const image = document.createElement('canvas')
    image.width = 504
    image.height = 270
    const context = image.getContext('2d')
    if (!context) return
    context.fillStyle = state.night ? '#263956' : '#d0e3fd'
    context.fillRect(0, 0, image.width, image.height)
    const w = Math.min(canvas.width, (canvas.height * image.width) / image.height)
    const h = (w * image.height) / image.width
    context.drawImage(
      canvas,
      (canvas.width - w) / 2,
      Math.max(0, (canvas.height * (state.sheetOffset && width <= 560 && height > 550 ? 0.73 : 1) - h) / 2),
      w,
      h,
      0,
      0,
      image.width,
      image.height,
    )
    thumbnail(image.toDataURL('image/jpeg', 0.86))
    thumbnail = undefined
  }
  let route: T.Mesh | undefined, curve: T.CatmullRomCurve3 | undefined
  let state: MapState = { focus: 0, night: false, quiet: false, moving: false, transfer: false, road: [] }
  let width = 0,
    height = 0,
    frame = 0,
    time = 0,
    progress = 0.23,
    seen = true
  const home = { yaw: 0.16, pitch: 0.66, zoom: 1, x: 0, y: 0, z: 0 },
    view = { ...home, zoom: 0.94 },
    goal = { ...home }
  const overheadPitch = Math.PI / 2
  // Fit the projected corners of the entire model. In plan view keep both toolbars off the map.
  function metresPerPixel({ yaw, pitch, zoom }: typeof view) {
    const s = Math.abs(Math.sin(yaw)),
      c = Math.abs(Math.cos(yaw))
    const span = baseWidth * c + baseDepth * s
    const depth = (baseWidth * s + baseDepth * c) * Math.sin(pitch) + 80 * Math.cos(pitch)
    const inset = Math.min(height * 0.36, 48 + 84 * Math.sin(pitch) ** 8)
    return Math.max(span / (width * 0.96), depth / (height - inset)) / zoom
  }
  function request() {
    if (!frame && seen && !signal.aborted && !document.hidden) frame = requestAnimationFrame(draw)
  }
  // The east-west model fits upright on a phone. Only reframe a resting
  // overview on orientation changes. Manual views and north-up stay untouched.
  function adaptHome(enabled: boolean) {
    const portrait = enabled && height > width * 1.36
    const yaw = portrait ? -1.42 : 0.16
    if (home.yaw === yaw) return
    const atHome = goal.yaw === home.yaw && goal.pitch === home.pitch && goal.x === 0 && goal.z === 0
    Object.assign(home, { yaw, pitch: portrait ? 1 : 0.66 })
    if (atHome) {
      goal.yaw = view.yaw = home.yaw
      goal.pitch = view.pitch = home.pitch
    }
  }
  function frameView(target: typeof view) {
    // Take the shorter turn even after repeated manual rotations.
    view.yaw -= Math.round((view.yaw - target.yaw) / (2 * Math.PI)) * 2 * Math.PI
    Object.assign(goal, target)
    request()
  }
  // Frame the entire road in projected metres. Keep room around the
  // endpoints for labels, the route selector and the mobile camera controls.
  let fitted = false
  function frameRoad(road: Point[]) {
    if (!width || !height) return
    const pitch = goal.pitch === overheadPitch ? overheadPitch : 0.82
    const yaw = pitch === overheadPitch ? 0 : -0.13
    const c = Math.cos(yaw),
      s = Math.sin(yaw)
    const bounds = new T.Box2()
    for (const [x, z] of road) bounds.expandByPoint(new T.Vector2(c * x - s * z, s * x + c * z))
    const center = bounds.getCenter(new T.Vector2())
    const span = bounds.getSize(new T.Vector2())
    const target = {
      x: center.x * c + center.y * s,
      z: center.y * c - center.x * s,
      y: 0,
      pitch,
      yaw,
      zoom: 1,
    }
    const scale = Math.max(span.x / (width * 0.65), (span.y * Math.sin(pitch)) / (height * 0.44), 1e-3)
    target.zoom = Math.min(6, Math.max(1, metresPerPixel(target) / scale))
    frameView(target)
  }
  function update(next: MapState) {
    adaptHome(!!next.wheelZoom)
    const changed = world.update(next)
    environment.update(next, changed)
    if (next.viewTarget) {
      if (next.viewTarget !== state.viewTarget) {
        const [x, z] = next.viewTarget.point
        frameView({ x, z, y: 6, zoom: 5.3, yaw: 0.22, pitch: 0.61 })
      }
    } else if (state.viewTarget || next.focus !== state.focus || (changed && next.focus !== 0)) {
      if (!next.focus) frameView(home)
      else {
        const [x, z] = stationAt(next.focus)
        frameView(
          next.focus < 0
            ? {
                x,
                y: destinations[-next.focus - 1].height * 0.4,
                z,
                zoom: -next.focus > landmarks.length ? 3 : 4.6,
                yaw: 0.24,
                pitch: 0.5,
              }
            : { x, y: 0, z, zoom: 2.7, yaw: -0.36, pitch: 0.73 },
        )
      }
    }
    const warm = next.phase === 'dusk' || next.phase === 'dawn',
      dim = next.weather === 'cloud' || next.weather === 'rain'
    if ((next.night || warm) !== (state.night || state.phase === 'dusk' || state.phase === 'dawn'))
      switchLights(next.night || warm)
    if (changed || next.phase !== state.phase || next.night !== state.night)
      renderer.shadowMap.needsUpdate = true
    sun.position.set(next.phase === 'dusk' ? 1320 : -880, warm ? 780 : 1420, 730)
    hemi.intensity = next.night ? 1.02 : dim ? 1.48 : 1.67
    hemi.color.set(next.night ? 0x709fef : warm ? 0xfed5dc : 0xf2faff)
    sun.color.set(next.night ? 0x96c8ff : warm ? 0xffb071 : dim ? 0xb5d8ff : 0xfff6e9)
    sun.intensity = (dim ? 0.64 : 1) * (next.night ? 1.12 : warm ? 2.66 : 2.18)
    // Let the sun move continuously through a preview day, independent of the server clock.
    if (next.timeOfDay !== undefined) {
      const angle = (next.timeOfDay / 720 - 0.5) * Math.PI
      const elevation = Math.max(0, Math.sin(angle))
      sun.position.set(-1250 * Math.cos(angle), 640 + 940 * elevation, 720)
      if (next.timeOfDay !== state.timeOfDay) renderer.shadowMap.needsUpdate = true
      if (!next.night) {
        const warmMix = 1 - Math.min(1, elevation * 2.1)
        sun.color.set(dim ? 0xb5d8ff : 0xfff6e9).lerp(new T.Color(0xffac76), warmMix)
        sun.intensity = (dim ? 0.65 : 1) * (1.92 + 0.29 * elevation)
      }
    }
    if (JSON.stringify(next.road) !== JSON.stringify(state.road)) {
      fitted = next.road.length > 1
      if (fitted) frameRoad(next.road)
      else if (!next.focus && !next.viewTarget && goal.pitch !== overheadPitch) frameView(home)
      if (route) {
        scene.remove(route)
        route.geometry.dispose()
        ;(route.material as T.Material).dispose()
        route = undefined
      }
      curve = undefined
      progress = 0.23
      if (next.road.length > 1) {
        const controls: T.Vector3[] = []
        next.road.forEach(([x, z], i) => {
          const pt = new T.Vector3(x, 2, z)
          if (i > 0) {
            const prev = controls.at(-1)!
            controls.push(prev.clone().lerp(pt, 0.1), prev.clone().lerp(pt, 0.9))
          }
          controls.push(pt)
        })
        curve = new T.CatmullRomCurve3(controls)
        route = new T.Mesh(
          new T.TubeGeometry(curve, 230, 2.25, 7, false),
          new T.MeshBasicMaterial({ color: '#0075ff', depthWrite: false, depthTest: false }),
        )
        route.renderOrder = 1
        scene.add(route)
      }
    }
    const color = next.transfer ? '#7840ec' : '#0075ff'
    body.material.color.set(color)
    if (route) (route.material as T.MeshBasicMaterial).color.set(color)
    van.visible = !!curve && next.moving
    state = next
    request()
  }
  function resize() {
    width = canvas.clientWidth
    height = canvas.clientHeight
    adaptHome(!!state.wheelZoom)
    renderer.setSize(width, height, false)
    if (fitted) frameRoad(state.road)
    request()
  }
  let elapsed = 0,
    delay = 0
  let lastCapture = 0
  function draw(now: number) {
    frame = 0
    if (!seen || document.hidden || !height || !width || signal.aborted) return
    const delta = Math.min(60, now - time)
    time = now
    if (!state.quiet) elapsed += delta * 0.001
    const factor = state.quiet ? 1 : 1 - Math.exp(-delta / (state.tour ? 550 : 145))
    if (state.tour && !state.quiet) goal.yaw += 0.000065 * delta
    let moving = false
    for (const key of Object.keys(view) as (keyof typeof goal)[]) {
      view[key] += (goal[key] - view[key]) * factor
      if (Math.abs(goal[key] - view[key]) > 0.0008) moving = true
      else view[key] = goal[key]
    }
    const range = (metresPerPixel(view) * width) / 2
    camera.right = range
    camera.left = -range
    camera.top = (range * height) / width
    // In portrait, the selected destination sits above the details sheet.
    const lift = state.sheetOffset && width <= 560 && height > 550 ? 0.27 : 0
    camera.bottom = -camera.top * (1 + lift)
    camera.top *= 1 - lift
    const r = 2400 * Math.cos(view.pitch)
    camera.position.set(
      view.x + r * Math.sin(view.yaw),
      view.y + 2400 * Math.sin(view.pitch),
      view.z + r * Math.cos(view.yaw),
    )
    // +x is east, +z is south. Explicit rotation stays well defined at a true 90° tilt.
    camera.rotation.set(-view.pitch, view.yaw, 0, 'YXZ')
    camera.updateProjectionMatrix()
    const perspective = explore.active
    const cruising = perspective && explore.step(delta * 0.001, width, height, state.quiet)
    const activeCamera = perspective ? explore.camera : camera
    if (perspective) {
      if (!scene.fog) scene.fog = new T.FogExp2(0xc0d8e9, 0.00135)
      scene.fog.color.set(
        state.night ? 0x263b5e : state.phase === 'dawn' || state.phase === 'dusk' ? 0xefcdac : 0xc5dcec,
      )
    } else scene.fog = null
    if (curve && state.moving) {
      if (!state.quiet) progress = (progress + delta / 27000) % 1
      van.position.copy(curve.getPointAt(progress))
      van.position.y = 2.3
      const dir = curve.getTangentAt(progress)
      van.rotation.y = -Math.atan2(dir.z, dir.x)
      van.scale.setScalar(Math.max(1, Math.min(6, (range * 4.3) / width)))
      for (const wheel of van.children.slice(-4)) wheel.rotation.y = -progress * 96
    }
    const alive = world.draw(
      elapsed,
      perspective ? 0.25 : (range * 2) / width,
      !!state.animate && (perspective || view.zoom > 1.65),
    )
    environment.draw(
      renderer,
      activeCamera,
      now,
      !lite && scale > 0.65 && (perspective || view.zoom > 1.85),
    )
    renderer.render(scene, activeCamera)
    if (thumbnail && !perspective && (!moving || now - lastCapture > 1200)) capture()
    if (!perspective)
      project(([x, z], elevation = 2) => {
        const pt = new T.Vector3(x, elevation, z).project(camera)
        return [((pt.x + 1) * width) / 2, ((1 - pt.y) * height) / 2]
      }, progress)
    clearTimeout(delay)
    const continuous = perspective ? cruising : moving || (!!state.tour && !state.quiet)
    sample(now, continuous)
    if (continuous) request()
    else if (!state.quiet && (alive || state.animate || (curve && state.moving)))
      delay = window.setTimeout(request, lite ? 55 : 32)
  }
  const clamp = T.MathUtils.clamp
  const pointers = new Map<number, Point>()
  const zoomBy = (factor: number) => clamp(goal.zoom * factor, 0.65, 10)
  function pan(dx: number, dy: number) {
    const s = Math.sin(goal.yaw),
      c = Math.cos(goal.yaw)
    const depth = dy / Math.sin(goal.pitch)
    goal.x = clamp(goal.x + dx * c + depth * s, -baseWidth / 2, baseWidth / 2)
    goal.z = clamp(goal.z - dx * s + depth * c, -baseDepth / 2, baseDepth / 2)
  }
  canvas.addEventListener(
    'wheel',
    (event) => {
      if (!state.wheelZoom || event.ctrlKey) return
      event.preventDefault()
      manual()
      fitted = false
      const factor = Math.exp(-clamp(event.deltaY, -120, 120) * 0.003)
      if (explore.active) explore.zoom(factor)
      else goal.zoom = zoomBy(factor)
      request()
    },
    { signal, passive: false },
  )
  canvas.addEventListener('contextmenu', (event) => event.preventDefault(), { signal })
  canvas.onpointerdown = (e) => {
    if (pointers.size >= 2) return
    pointers.set(e.pointerId, [e.clientX, e.clientY])
    canvas.setPointerCapture(e.pointerId)
  }
  canvas.onlostpointercapture = (e) => pointers.delete(e.pointerId)
  canvas.onpointermove = (e) => {
    const prev = pointers.get(e.pointerId)
    if (!prev || !width || !height) return
    fitted = false
    manual()
    const dx = prev[0] - e.clientX,
      dy = prev[1] - e.clientY
    const other = [...pointers.values()].find((point) => point !== prev)
    pointers.set(e.pointerId, [e.clientX, e.clientY])
    if (explore.active) {
      if (other) {
        const d = Math.hypot(prev[0] - other[0], prev[1] - other[1])
        if (d > 6) explore.zoom(Math.max(0.5, Math.hypot(e.clientX - other[0], e.clientY - other[1]) / d))
      } else explore.look(-dx, dy)
      return
    }
    if (other) {
      // Keep the ground point between the fingers fixed during a pinch.
      const before = metresPerPixel(goal)
      const distance = Math.hypot(prev[0] - other[0], prev[1] - other[1])
      if (distance > 6)
        goal.zoom = zoomBy(Math.hypot(e.clientX - other[0], e.clientY - other[1]) / distance)
      const change = before - metresPerPixel(goal)
      const rect = canvas.getBoundingClientRect()
      pan(
        (dx * before) / 2 + change * ((e.clientX + other[0] - width) / 2 - rect.left),
        (dy * before) / 2 + change * ((e.clientY + other[1] - height) / 2 - rect.top),
      )
    } else if (goal.pitch === overheadPitch || e.shiftKey || e.buttons & 2) {
      const scale = metresPerPixel(goal)
      pan(dx * scale, dy * scale)
    } else {
      goal.yaw += dx * 0.006
      goal.pitch = clamp(goal.pitch - dy * 0.005, 0.3, 1.42)
    }
    request()
  }
  const sizes = new ResizeObserver(resize)
  const visible = new IntersectionObserver(([entry]) => {
    seen = entry.isIntersecting
    request()
  })
  sizes.observe(canvas)
  visible.observe(canvas)
  document.addEventListener('visibilitychange', request, { signal })
  signal.addEventListener(
    'abort',
    () => {
      cancelAnimationFrame(frame)
      clearTimeout(delay)
      environment.dispose()
      thumbnail = undefined
      world.dispose()
      sizes.disconnect()
      visible.disconnect()
      pointers.clear()
      canvas.onpointermove = canvas.onpointerdown = canvas.onlostpointercapture = null
      scene.traverse((m) => {
        if (m instanceof T.Mesh) {
          m.geometry.dispose()
          m.material.dispose()
          if (m instanceof T.InstancedMesh) m.dispose()
        }
      })
      sun.shadow.dispose()
      renderer.dispose()
    },
    { once: true },
  )
  resize()
  return {
    update,
    explore,
    stats: () => ({
      ...stats,
      heap: (performance as Performance & { memory?: { usedJSHeapSize?: number } }).memory?.usedJSHeapSize,
    }),
    picture: (cb?: (url: string) => void) => {
      thumbnail = cb
      lastCapture = performance.now()
      request()
    },
    zoom: (factor: number) => {
      fitted = false
      goal.zoom = zoomBy(factor)
      request()
    },
    reset: () => {
      fitted = false
      frameView(home)
    },
    overhead: () => {
      fitted = false
      frameView({ ...home, yaw: 0, pitch: overheadPitch })
    },
  }
}
