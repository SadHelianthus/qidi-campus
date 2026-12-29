import * as T from 'three'
import { avenues } from './deliveryRoute'
import { nearestStreet, type ViewKind, type Target } from './campusExplore'

// Perspective exploration is separate from the orthographic operations map.
// Returning to the map never discards its camera or changes the selected shipment.
export function roaming(signal: AbortSignal, request: () => void) {
  const camera = new T.PerspectiveCamera(62, 1, 0.15, 3300)
  const keys = new Set<string>()
  const commands = [
    'KeyW',
    'KeyS',
    'KeyA',
    'KeyD',
    'KeyQ',
    'KeyE',
    'ArrowLeft',
    'ArrowRight',
    'ArrowUp',
    'ArrowDown',
  ]
  let mode: ViewKind | undefined,
    yaw = 0,
    pitch = 0,
    radius = 80,
    aim = new T.Vector3(),
    paused = false
  const clear = () => keys.clear()
  function key(code: string, down: boolean) {
    if (!mode || !commands.includes(code)) return
    if (down) keys.add(code)
    else keys.delete(code)
    request()
  }
  function keyboard(e: KeyboardEvent) {
    if (!mode || !commands.includes(e.code) || e.altKey || e.metaKey || e.ctrlKey) return
    if (document.querySelector('dialog[open]') || e.target instanceof HTMLInputElement) return
    e.preventDefault()
    key(e.code, e.type === 'keydown')
  }
  window.addEventListener('keydown', keyboard, { signal })
  window.addEventListener('keyup', keyboard, { signal })
  window.addEventListener('blur', clear, { signal })
  document.addEventListener('visibilitychange', clear, { signal })
  function set(next?: ViewKind, target?: Target) {
    clear()
    mode = next
    paused = false
    request()
    if (!target || !mode) return
    const [x, z] = target.point
    aim.set(x, target.height * 0.42, z)
    radius = Math.max(target.height * 2.85, 72)
    yaw = 0.2
    pitch = mode === 'fly' ? 0.51 : 0.31
    if (mode === 'walk') {
      const [i, j] = nearestStreet([x, z], avenues).closest
      camera.position.set(i, 2.5, j)
      // Face along the road, with the destination just off-centre. Starting
      // directly toward a wall or tree makes the first step feel blocked.
      let best = 0
      for (const road of avenues) {
        for (let k = 1; k < road.length; k++) {
          const segment = [road[k - 1], road[k]]
          if (nearestStreet([i, j], [segment]).distance > 0.25) continue
          for (const [u, v] of segment) {
            const length = Math.hypot(u - i, v - j)
            if (length <= best) continue
            best = length
            yaw = Math.atan2(i - u, j - v)
          }
        }
      }
      pitch = -0.045
    } else camera.position.set(x + 22, 106, z + 183)
  }
  const clamp = T.MathUtils.clamp
  function look(dx: number, dy: number) {
    yaw += dx * 0.005
    pitch = clamp(pitch + dy * 0.004, mode === 'orbit' ? 0.08 : -1.35, 1.46)
    request()
  }
  function zoom(factor: number) {
    if (mode === 'orbit') radius = clamp(radius / factor, 25, 325)
    else if (mode === 'fly') camera.position.y = clamp(camera.position.y / factor, 4, 490)
    request()
  }
  function step(dt: number, width: number, height: number, quiet: boolean) {
    camera.aspect = width / height
    const axis = (a: string, b: string) => Number(keys.has(a)) - Number(keys.has(b))
    yaw += dt * axis('ArrowLeft', 'ArrowRight') * 1.28
    pitch = clamp(pitch + dt * axis('ArrowDown', 'ArrowUp'), mode === 'orbit' ? 0.08 : -1.35, 1.46)
    let spin = false
    if (mode === 'orbit') {
      spin = !paused && !quiet
      yaw += dt * ((spin ? 0.122 : 0) + axis('KeyA', 'KeyD'))
      zoomOrbit(dt * axis('KeyW', 'KeyS'))
      const r = radius * Math.cos(pitch)
      camera.position.set(
        aim.x + r * Math.sin(yaw),
        aim.y + radius * Math.sin(pitch),
        aim.z + r * Math.cos(yaw),
      )
    } else {
      const scale = dt * (mode === 'walk' ? 4 : 66),
        f = axis('KeyW', 'KeyS') * scale,
        s = axis('KeyD', 'KeyA') * scale
      const x = clamp(camera.position.x + Math.cos(yaw) * s - Math.sin(yaw) * f, -938, 938)
      const z = clamp(camera.position.z - Math.sin(yaw) * s - Math.cos(yaw) * f, -474, 474)
      if (mode === 'walk') {
        // Keep the eye inside the road corridor and out of adjacent buildings.
        const {
          closest: [u, v],
          distance,
        } = nearestStreet([x, z], avenues)
        const ratio = Math.min(1, 1.45 / (distance || 1))
        camera.position.set(u + (x - u) * ratio, 2.5, v + (z - v) * ratio)
      } else {
        const y = clamp(camera.position.y + axis('KeyE', 'KeyQ') * scale, 4, 490)
        camera.position.set(x, y, z)
      }
    }
    camera.rotation.set(-pitch, yaw, 0, 'YXZ')
    camera.updateProjectionMatrix()
    return spin || keys.size > 0
  }
  function zoomOrbit(speed: number) {
    radius = clamp(radius * Math.exp(-speed), 25, 325)
  }
  return {
    set,
    step,
    look,
    key,
    zoom,
    camera,
    get active() {
      return !!mode
    },
    pause(value: boolean) {
      paused = value
      request()
    },
  }
}
