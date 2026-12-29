import * as T from 'three'
import {
  activePlan,
  avenues,
  baseRoads,
  baseSitePoint,
  roadBetween,
  sitePoint,
  type Point,
} from './deliveryRoute'

export type Climate = 'clear' | 'cloud' | 'rain' | 'snow'
export type Phase = 'day' | 'dawn' | 'dusk' | 'night'
export interface Load {
  id: number
  used: number
  capacity: number
  waiting?: number
}
export interface Flow {
  from: number
  to: number
  count: number
  end?: Point
}
export interface Layer {
  phase?: Phase
  weather?: Climate
  loads?: Load[]
  paths?: Flow[]
  animate?: boolean
  rev?: number
  tour?: boolean
}
export type Storefront = [number[], number[]]
function clear(group: T.Group) {
  group.traverse((m) => {
    if (m instanceof T.Mesh || m instanceof T.Points) {
      m.geometry.dispose()
      m.material.dispose()
      if (m instanceof T.InstancedMesh) m.dispose()
    }
  })
  group.clear()
}
// Every data layer is rebuilt on a changed snapshot only. The static building
// mesh and the foliage remain GPU resident when parcels or the weather change.
export function campusWorld(
  scene: T.Scene,
  geo: T.BufferGeometry,
  trees: T.InstancedMesh,
  shops: Storefront[],
  lite: boolean,
  van: T.Group,
) {
  const sites = new T.Group(),
    traffic = new T.Group(),
    hot = new T.Group()
  scene.add(sites, traffic, hot)
  const offsets = shops.map(() => [0, 0])
  let revision = -1,
    previous = '',
    previousHeat = '',
    previousPaths = ''
  const seconds = { value: 0 },
    wind = { value: 0.08 }
  const treeMaterial = trees.material as T.MeshLambertMaterial
  treeMaterial.onBeforeCompile = (shader) => {
    shader.uniforms.qidiTime = seconds
    shader.uniforms.breeze = wind
    shader.vertexShader =
      'uniform float qidiTime; uniform float breeze;\n' +
      shader.vertexShader.replace(
        '#include <begin_vertex>',
        '#include <begin_vertex>\n transformed.x+=breeze*(position.y+1.0)*sin(1.9*qidiTime+instanceMatrix[3].x*.12+instanceMatrix[3].z*.04);',
      )
  }
  const particles = lite ? 1600 : 4100,
    positions = new Float32Array(particles * 3)
  for (let i = 0; i < particles; i++) {
    positions[3 * i] = Math.random() * 1880 - 940
    positions[3 * i + 1] = Math.random() * 120
    positions[3 * i + 2] = Math.random() * 954 - 477
  }
  const drops = new T.BufferGeometry()
  drops.setAttribute('position', new T.BufferAttribute(positions, 3))
  const precipitation = new T.Points(
    drops,
    new T.ShaderMaterial({
      uniforms: { clock: seconds, snow: { value: 0 } },
      depthWrite: false,
      transparent: true,
      vertexShader: `uniform float clock,snow;
   void main(){
    vec3 p=position;
    p.y=mod(p.y-clock*mix(63.,9.,snow),120.);
    p.x+=sin(clock*.8+p.z)*3.*snow+p.y*.17;
    gl_Position=projectionMatrix*modelViewMatrix*vec4(p,1.);
    gl_PointSize=mix(11.,3.6,snow);
   }`,
      fragmentShader: `uniform float snow;
   void main(){vec2 q=gl_PointCoord-.5;q.x+=.17*q.y;q.x*=mix(10.,1.,snow);
    gl_FragColor=vec4(.89,.96,1.,(1.-smoothstep(.05,.5,length(q)))*mix(.53,.88,snow));}`,
    }),
  )
  precipitation.frustumCulled = false
  precipitation.visible = false
  scene.add(precipitation)
  const tex = document.createElement('canvas')
  tex.width = tex.height = 128
  const ctx = tex.getContext('2d')!,
    g = ctx.createRadialGradient(64, 64, 0, 64, 64, 64)
  for (const [stop, opacity] of [
    [0, 0.96],
    [0.3, 0.7],
    [0.65, 0.32],
    [1, 0],
  ])
    g.addColorStop(stop, 'rgba(255,255,255,' + opacity + ')')
  ctx.fillStyle = g
  ctx.fillRect(0, 0, 128, 128)
  const texture = new T.CanvasTexture(tex)
  const moving: { body: T.Group; curve: T.Curve<T.Vector3>; phase: number }[] = []
  function edits() {
    clear(sites)
    const attribute = geo.getAttribute('position')
    shops.forEach(([start, end], i) => {
      const origin = baseSitePoint(i + 1),
        p = sitePoint(i + 1)
      const x = p[0] - origin[0],
        z = p[1] - origin[1],
        v = lite ? 1 : 0
      for (let j = start[v] * 3; j < end[v] * 3; j++) {
        attribute.setX(j, attribute.getX(j) + x - offsets[i][0])
        attribute.setZ(j, attribute.getZ(j) + z - offsets[i][1])
      }
      offsets[i] = [x, z]
    })
    attribute.needsUpdate = true
    geo.computeBoundingSphere()
    const blocks: {
      x: number
      y: number
      z: number
      w: number
      h: number
      d: number
      angle: number
      color: string
    }[] = []
    const box = (
      x: number,
      y: number,
      z: number,
      w: number,
      h: number,
      d: number,
      color: string,
      angle = 0,
    ) => blocks.push({ x, y, z, w, h, d, color, angle })
    for (const {
      point: [x, z],
      width: w,
      depth: d,
      floors: n,
    } of activePlan.buildings) {
      const h = n * 3.55
      box(x, h / 2, z, w, h, d, '#e8eef8')
      for (let i = 0; i < n; i++) box(x, i * 3.55 + 2.1, z, w + 0.18, 1.62, d + 0.18, '#6799b8')
      box(x, h + 0.4, z, w + 1, 0.8, d + 1, '#f2f6ff')
      box(x, h + 1, z, w * 0.5, 0.5, d * 0.4, '#b3c5d6')
    }
    for (const [i, r] of [...activePlan.roads, ...activePlan.closed.map((n) => baseRoads[n])].entries()) {
      for (let k = 1; k < r.length; k++) {
        const [x, z] = r[k - 1],
          [a, b] = r[k],
          l = Math.hypot(a - x, b - z),
          angle = -Math.atan2(b - z, a - x)
        const blocked = i >= activePlan.roads.length
        box(
          (x + a) / 2,
          0.99,
          (z + b) / 2,
          l + 0.6,
          0.23,
          blocked ? 4 : 6,
          blocked ? '#d35947' : '#688ba8',
          angle,
        )
        for (let t = 4; t < l; t += 10)
          box(x + ((a - x) * t) / l, 1.14, z + ((b - z) * t) / l, 3, 0.1, 0.55, '#ffffff', angle)
      }
    }
    if (blocks.length) {
      const mesh = new T.InstancedMesh(new T.BoxGeometry(), new T.MeshLambertMaterial(), blocks.length)
      const o = new T.Object3D()
      blocks.forEach(({ x, y, z, w, h, d, angle, color }, i) => {
        o.position.set(x, y, z)
        o.scale.set(w, h, d)
        o.rotation.y = angle
        o.updateMatrix()
        mesh.setMatrixAt(i, o.matrix)
        mesh.setColorAt(i, new T.Color(color))
      })
      mesh.castShadow = mesh.receiveShadow = true
      sites.add(mesh)
    }
  }
  function update(layer: Layer) {
    const rev = activePlan.rev
    const geometryKey = JSON.stringify(activePlan)
    const changed = revision !== rev || geometryKey !== previous
    if (changed) {
      edits()
      revision = rev
      previous = geometryKey
    }
    const weather = layer.weather
    precipitation.visible = weather === 'rain' || weather === 'snow'
    precipitation.material.uniforms.snow.value = Number(weather === 'snow')
    wind.value = weather === 'rain' ? 0.13 : 0.05
    const heat = JSON.stringify(layer.loads || [])
    if (changed || heat !== previousHeat) {
      previousHeat = heat
      clear(hot)
      for (const s of layer.loads || []) {
        const [x, z] = sitePoint(s.id),
          v = Math.min(1, s.used / Math.max(1, s.capacity)),
          r = 115 + v * 165
        const color = v >= 0.85 ? '#ff443b' : v >= 0.65 || (s.waiting || 0) >= 5 ? '#ffaa18' : '#1fd6a5'
        const m = new T.Mesh(
          new T.PlaneGeometry(r, r),
          new T.MeshBasicMaterial({
            map: texture,
            color,
            transparent: true,
            opacity: 0.89,
            depthTest: false,
            depthWrite: false,
          }),
        )
        m.rotation.x = -Math.PI / 2
        m.position.set(x, 3, z)
        m.renderOrder = 1
        hot.add(m)
      }
    }
    const paths = JSON.stringify(layer.paths || [])
    if (changed || paths !== previousPaths) {
      previousPaths = paths
      clear(traffic)
      moving.length = 0
      for (const [i, f] of (layer.paths || []).slice(0, 32).entries()) {
        const pts = roadBetween(sitePoint(f.from), f.end || sitePoint(f.to))
        if (pts.length < 2 || !f.count) continue
        const curve = new T.CurvePath<T.Vector3>()
        for (let j = 1; j < pts.length; j++)
          curve.add(
            new T.LineCurve3(
              new T.Vector3(pts[j - 1][0], 3, pts[j - 1][1]),
              new T.Vector3(pts[j][0], 3, pts[j][1]),
            ),
          )
        const color = f.end ? '#11bbff' : '#af7dff'
        const m = new T.Mesh(
          new T.TubeGeometry(curve, 180, 2.4 + Math.min(3, Math.log(f.count + 1)), 6, false),
          new T.MeshBasicMaterial({
            color,
            transparent: true,
            opacity: 0.98,
            depthTest: false,
            depthWrite: false,
          }),
        )
        m.renderOrder = 2
        traffic.add(m)
        const body = van.clone()
        body.visible = true
        body.children.forEach((child, k) => {
          const part = child as T.Mesh<T.BufferGeometry, T.MeshLambertMaterial>
          part.geometry = part.geometry.clone()
          part.material = part.material.clone()
          if (!k) part.material.color.set(color)
          part.renderOrder = 3
        })
        traffic.add(body)
        moving.push({ body, curve, phase: (i * 0.38 + 0.29) % 1 })
      }
    }
    return changed
  }
  // Local illustration of movement, independent of actual orders or identities.
  const riders = lite ? 12 : 27
  const actors = new T.InstancedMesh(new T.BoxGeometry(), new T.MeshLambertMaterial(), riders * 9)
  actors.frustumCulled = false
  scene.add(actors)
  const tyres = new T.InstancedMesh(
    new T.TorusGeometry(0.42, 0.065, 4, 12),
    new T.MeshLambertMaterial({ color: 0x223245 }),
    Math.ceil(riders / 3) * 2,
  )
  tyres.frustumCulled = false
  scene.add(tyres)
  const o = new T.Object3D(),
    bodyMatrix = new T.Matrix4(),
    axis = new T.Vector3(0, 1, 0)
  function pedestrians(t: number) {
    let i = 0,
      wheels = 0
    for (let n = 0; n < riders; n++) {
      const r = avenues[(n * 13 + 2) % avenues.length]
      if (!r || r.length < 2) continue
      const k = (n * 19) % (r.length - 1),
        a = r[k],
        b = r[k + 1],
        x = b[0] - a[0],
        z = b[1] - a[1],
        l = Math.hypot(x, z)
      if (l < 2) continue
      const bike = n % 3 === 0,
        cycle = ((t * (bike ? 4.5 : 1.35)) / l + n * 0.37) % 2,
        amount = cycle > 1 ? 2 - cycle : cycle,
        dir = cycle > 1 ? -1 : 1
      bodyMatrix
        .makeRotationAxis(axis, -Math.atan2(z * dir, x * dir))
        .setPosition(a[0] + x * amount, 0.96, a[1] + z * amount)
      const stride = Math.sin(t * 7 + n),
        tone = ['#2c71db', '#f08a40', '#a1519d', '#07857c', '#f8f6dc'][n % 5]
      function part(
        px: number,
        y: number,
        pz: number,
        sx: number,
        sy: number,
        sz: number,
        color: string,
        tilt = 0,
      ) {
        o.position.set(px, y, pz)
        o.scale.set(sx, sy, sz)
        o.rotation.set(0, 0, tilt)
        o.updateMatrix()
        actors.setMatrixAt(i, o.matrix.premultiply(bodyMatrix))
        actors.setColorAt(i++, new T.Color(color))
      }
      const dy = bike ? 0.27 : 0.035 * Math.abs(stride)
      part(0, 1.23 + dy, 0, 0.45, 0.79, 0.56, tone, bike ? -0.24 : 0)
      part(bike ? 0.17 : 0, 1.86 + dy, 0, 0.42, 0.44, 0.44, '#674a40')
      for (const side of [-1, 1]) {
        part(
          bike ? 0.2 : side * stride * 0.21,
          0.5 + dy,
          side * 0.15,
          0.19,
          0.92,
          0.2,
          '#234062',
          bike ? 0.5 + side * stride * 0.25 : side * stride * 0.48,
        )
        part(
          bike ? 0.34 : -side * stride * 0.11,
          1.15 + dy,
          side * 0.36,
          0.18,
          0.72,
          0.18,
          tone,
          bike ? 0.76 : -side * stride * 0.46,
        )
        if (bike) {
          o.position.set(side * 0.63, 0.45, 0)
          o.rotation.set(0, 0, 0)
          o.scale.setScalar(1)
          o.updateMatrix()
          tyres.setMatrixAt(wheels++, o.matrix.premultiply(bodyMatrix))
        }
      }
      if (bike) {
        part(0, 0.72, 0, 1.3, 0.12, 0.14, '#2076ad')
        part(0.56, 1.03, 0, 0.1, 1.1, 0.12, '#253643')
      }
    }
    actors.count = i
    tyres.count = wheels
    actors.instanceMatrix.needsUpdate = tyres.instanceMatrix.needsUpdate = true
    if (actors.instanceColor) actors.instanceColor.needsUpdate = true
  }
  function draw(t: number, scale: number, show: boolean) {
    seconds.value = t
    actors.visible = tyres.visible = show
    if (show) pedestrians(t)
    for (const { body, curve, phase } of moving) {
      const p = (t / 22 + phase) % 1,
        v = curve.getTangentAt(p)
      body.position.copy(curve.getPointAt(p))
      body.rotation.y = -Math.atan2(v.z, v.x)
      body.scale.setScalar(Math.min(6, Math.max(1, scale * 1.9)))
    }
    return precipitation.visible || show || !!moving.length
  }
  return {
    update,
    draw,
    seconds,
    dispose: () => {
      texture.dispose()
      clear(hot)
      clear(traffic)
      clear(sites)
      precipitation.material.dispose()
      drops.dispose()
    },
  }
}
