import * as T from 'three'
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js'

// An orthographic tabletop studio. Units are relative to the 15 × 5 camera frame.
export function parcelStudio(canvas: HTMLCanvasElement) {
  const renderer = new T.WebGLRenderer({
    canvas,
    alpha: true,
    antialias: true,
    powerPreference: 'low-power',
  })
  const scene = new T.Scene()
  const camera = new T.OrthographicCamera(-7.5, 7.5, 2.5, -2.5, 0.1, 60)
  camera.position.z = 20
  const night = { value: 0 }
  const graphics = new Set<T.BufferGeometry | T.Material | T.Texture>()
  function keep<A extends T.BufferGeometry | T.Material | T.Texture>(resource: A) {
    graphics.add(resource)
    return resource
  }
  function mesh(parent: T.Object3D, geometry: T.BufferGeometry, material: T.Material) {
    const object = new T.Mesh(keep(geometry), keep(material))
    parent.add(object)
    return object
  }

  // Broad, camera-facing softboxes and a narrow strip along the bevels.
  // Colors here are specified in display space, including the reflected light.
  const positionShader = `
    varying vec3 pos, n;
    void main() {
      vec4 p = modelViewMatrix * vec4(position, 1.);
      pos = p.xyz;
      n = normalMatrix * normal;
      gl_Position = projectionMatrix * p;
    }`
  function foil(light: string, dark: string, gloss: number) {
    const tint = (color: string) => new T.Color(color).convertLinearToSRGB()
    return keep(
      new T.ShaderMaterial({
        uniforms: {
          night,
          dayTint: { value: tint(light) },
          darkTint: { value: tint(dark) },
          gloss: { value: gloss },
        },
        vertexShader: positionShader,
        side: T.DoubleSide,
        fragmentShader: `
        varying vec3 pos, n;
        uniform vec3 dayTint, darkTint;
        uniform float night, gloss;
        float soft(float t, float w) {return exp(-t*t/(w*w));}
        void main(){
          vec3 N = normalize(gl_FrontFacing?n:-n);
          vec3 R = reflect(vec3(0.,0.,-1.),N);
          vec3 paint = mix(dayTint,darkTint,night);
          float x=pos.x * .27, y=pos.y * .38;
          float key = .845 + .14*N.y - .18*N.x + .105*y + .045*sin(3.*x);
          key *= 1. - night*.24;
          key -= .086*max(N.y,0.);
          key += .02*sin(5.*pos.y+pos.x)*gloss;
          float rim = pow(1.-abs(N.z),3.);
          float panel = soft(R.x + x*.38 - y*.55 + .4, .36) + .55*soft(R.x+x*.55+.7*y-1.,.22);
          float strip = soft(R.y + .22*x + .08*y - .76, .065)
                      + soft(R.x + .22*x - .32*y - .31, .052);
          float grain=fract(52.982*fract(dot(gl_FragCoord.xy,vec2(.06711,.00583))))-.5;
          vec3 shine = mix(vec3(.87,.93,1.),vec3(.46,.70,1.),night);
          float edge = soft(R.x+.91,.24)*soft(R.y+.22,.51);
          float sheen = soft(x*.65+y*1.8+.34,.84);
          vec3 color = paint*key+shine*(panel*(.046+.23*gloss)+strip*(.105+.24*gloss)+rim*.12+edge*.135+sheen*.04);
          color-=vec3(.05,.032,.01)*(1.-gloss)*max(N.y,0.);
          color=mix(color,vec3(.88,.93,1.),max(0.,min(1.,(color.r-.87)*2.5)));
          color.b=min(color.b,1.);
          color+=.02*grain*(1.-gloss*.6);
          gl_FragColor=vec4(color,1.);
        }`,
      }),
    )
  }
  const silver = foil('#c7ddff', '#273e6a', 0.12)
  const ice = foil('#d0d4ea', '#536588', 0.17)
  const cobalt = foil('#485cfe', '#253acf', 0.38)
  const tape = foil('#0739ed', '#0634da', 0.91)
  const lilac = foil('#938cfa', '#546bf6', 0.72)
  const seam = foil('#607a99', '#0d1627', 0)
  function print(w: number, h: number, paint: (ctx: CanvasRenderingContext2D) => void) {
    const c = document.createElement('canvas')
    c.width = w
    c.height = h
    paint(c.getContext('2d')!)
    const map = keep(new T.CanvasTexture(c))
    map.colorSpace = T.SRGBColorSpace
    map.anisotropy = Math.min(4, renderer.capabilities.getMaxAnisotropy())
    return keep(new T.MeshBasicMaterial({ map, transparent: true, depthWrite: false }))
  }
  const label = print(512, 330, (c) => {
    c.fillStyle = '#f6f9ff'
    c.beginPath()
    c.roundRect(2, 2, 508, 326, 13)
    c.fill()
    c.fillStyle = '#132035'
    c.font = 'bold 42px sans-serif'
    c.fillText('QD', 26, 58)
    c.font = '24px monospace'
    c.fillText('CAMPUS EXPRESS', 267, 52)
    c.fillRect(25, 77, 461, 4)
    c.fillRect(25, 105, 273, 7)
    c.fillRect(25, 132, 170, 7)
    c.fillRect(347, 102, 138, 35)
    for (let i = 25; i < 480; i += 11) c.fillRect(i, 175, 2 + ((i * 13) % 8), 109)
    c.font = '20px monospace'
    c.fillText('Q D   0 8 6   0 2 1   7 1 3', 91, 312)
  })
  const word = print(640, 160, (c) => {
    c.fillStyle = 'white'
    c.font = 'bold 146px Helvetica Neue, sans-serif'
    c.textAlign = 'center'
    c.fillText('Q I D I', 320, 134)
  })
  const shadow = print(512, 128, (c) => {
    c.translate(256, 64)
    c.scale(4, 1)
    const g = c.createRadialGradient(0, 0, 0, 0, 0, 64)
    g.addColorStop(0, '#ffffffda')
    g.addColorStop(0.45, '#ffffff69')
    g.addColorStop(1, '#ffffff00')
    c.fillStyle = g
    c.fillRect(-64, -64, 128, 128)
  })
  function parcel(w: number, h: number, d: number, body: T.Material, band: T.Material, flat = false) {
    const box = new T.Group()
    scene.add(box)
    function panel(w: number, h: number, d: number, mat: T.Material, r = 0.046) {
      return mesh(box, new RoundedBoxGeometry(w, h, d, 3, r), mat)
    }
    const cap = Math.min(0.135, h * 0.24)
    panel(w, h - cap, d, body).position.y = -cap / 2
    panel(w - 0.045, 0.028, d - 0.045, seam, 0.01).position.y = h / 2 - cap
    panel(w + 0.01, cap - 0.009, d + 0.01, body, 0.032).position.y = h / 2 - cap / 2 + 0.004
    panel(w + 0.044, h + 0.044, d * 0.213, band, 0.025).position.z = -d * 0.09
    const decal = mesh(box, new T.PlaneGeometry(w * 0.208, w * 0.134), label)
    const logo = mesh(box, new T.PlaneGeometry(w * 0.22, w * 0.055), word)
    if (flat) {
      decal.rotation.x = logo.rotation.x = -Math.PI / 2
      decal.position.set(0.305 * w, h / 2 + 0.012, 0.208 * d)
      logo.position.set(-w * 0.32, h / 2 + 0.012, 0.24 * d)
    } else {
      decal.position.set(0.292 * w, -0.082 * h, d / 2 + 0.008)
      logo.position.set(-0.319 * w, 0.055 * h, d / 2 + 0.008)
    }
    const shade = mesh(scene, new T.PlaneGeometry(w * 1.65, 0.16 + w * 0.145), shadow)
    shade.position.z = -6
    shade.renderOrder = -2
    return { box, shade }
  }
  const center = parcel(4.95, 2.19, 2.37, silver, tape)
  const left = parcel(1.77, 1.48, 1.44, ice, lilac)
  const right = parcel(2.98, 0.52, 2.35, cobalt, tape, true)

  // A satin strip follows a spline. Rotating each cross-section gives it real twists.
  function ribbon(nodes: number[][], turns: number[], width: number) {
    const curve = new T.CatmullRomCurve3(nodes.map(([x, y, z]) => new T.Vector3(x, y, z)))
    const pos: number[] = [],
      indices: number[] = []
    const steps = 144
    for (let i = 0; i <= steps; i++) {
      const t = i / steps
      const tangent = curve.getTangent(t)
      const k = t * (turns.length - 1),
        j = Math.min(turns.length - 2, Math.floor(k))
      const twist = T.MathUtils.lerp(turns[j], turns[j + 1], k - j)
      const dir = new T.Vector3(-tangent.y, tangent.x, 0).normalize().applyAxisAngle(tangent, twist)
      const mid = curve.getPoint(t)
      for (const side of [-1, 1])
        pos.push(
          ...mid
            .clone()
            .addScaledVector(dir, (side * width) / 2)
            .toArray(),
        )
      const a = i * 2
      if (i) indices.push(a - 2, a, a - 1, a - 1, a, a + 1)
    }
    const geo = new T.BufferGeometry()
    geo.setAttribute('position', new T.Float32BufferAttribute(pos, 3))
    geo.setIndex(indices)
    geo.computeVertexNormals()
    return mesh(scene, geo, tape)
  }
  const back = ribbon(
    [
      [-7.44, -0.73, 0],
      [-6.53, -0.37, -0.6],
      [-5.29, -0.53, -1.1],
      [-3.72, 1.32, -0.78],
      [-2.28, 0.96, -0.35],
      [-1.85, -0.4, -0.3],
      [0.4, -0.73, -1],
      [2.57, -0.5, -1],
      [3.97, 0.98, -0.9],
      [5.37, 0.75, -0.68],
      [6.84, -0.56, -0.15],
      [7.07, -1.12, 0.1],
      [5.93, -1.42, 0.12],
      [4.58, -1.32, -0.37],
    ],
    [1.5, 0.22, -0.55, 0.27, 1.26, 2, 3.3, 3.7, 4.1, 3.63, 2.85, 2, 1, 0.5],
    0.284,
  )
  const sweep = ribbon(
    [
      [-5.24, 0.24, -1.1],
      [-4.04, 0.77, 0.09],
      [-3.31, -0.54, 1],
      [-2.34, -1.23, 2.3],
      [-0.38, -1.58, 2.9],
      [1.36, -1.62, 2.8],
      [2.33, -0.92, 1.6],
      [3.11, 0.62, 0.91],
      [3.67, 1.11, 0.5],
    ],
    [-1.32, -0.72, -0.3, 0.23, 0.46, 1.36, 2.19, 2.83, 1.54],
    0.27,
  )
  const aircraft = new T.Group()
  scene.add(aircraft)
  const nose = [0.91, 0.45, 0],
    fold = [-0.46, -0.13, 0.11]
  function wing(vertices: number[][], color: string) {
    const shape = new T.BufferGeometry()
    shape.setAttribute('position', new T.Float32BufferAttribute(vertices.flat(), 3))
    shape.computeVertexNormals()
    mesh(aircraft, shape, foil(color, color, 0.1))
  }
  wing([nose, [-0.82, 0.09, -0.5], fold], '#b3c6e8')
  wing([nose, fold, [-0.46, -0.47, 0.08]], '#828da6')
  wing([nose, [-0.46, -0.47, 0.08], [-0.25, -0.18, 0.18]], '#acb6ca')
  wing([nose, [-0.34, -0.15, 0.2], [-0.08, -0.4, 0.69]], '#b6c7ec')

  let lastNight: boolean | undefined
  function draw(scroll: number, px: number, py: number, dark: boolean) {
    if (lastNight !== dark) {
      lastNight = dark
      night.value = dark ? 1 : 0
      shadow.color.set(dark ? '#235edd' : '#35496d')
      shadow.opacity = dark ? 0.78 : 0.47
      word.color.set(dark ? '#dfeaff' : '#121e34')
      label.color.set(dark ? '#bacded' : '#ffffff')
    }
    const p = scroll
    function pose(
      { box, shade }: ReturnType<typeof parcel>,
      x: number,
      y: number,
      z: number,
      rx: number,
      ry: number,
      rz: number,
    ) {
      box.position.set(x, y, z)
      box.rotation.set(rx + 0.065 * py, ry + 0.1 * px, rz, 'ZXY')
      shade.position.set(x + 0.14, -2.01 + z * 0.06, -6)
      shade.scale.x = 1 - 0.18 * p
    }
    pose(
      center,
      -0.59 + 0.18 * p,
      0.265 - 0.15 * p,
      0.4,
      0.34 + 0.13 * p,
      -0.365 + 0.56 * p,
      -0.035 + 0.125 * p,
    )
    pose(
      left,
      -5.22 - 0.43 * p - 0.11 * px,
      0.03 + 0.48 * p,
      -0.2,
      0.38 + 0.4 * p,
      -0.47 - 0.57 * p,
      -0.19 + 0.21 * p,
    )
    pose(
      right,
      4.45 + 0.4 * p + 0.16 * px,
      -0.5 + 0.47 * p,
      0.91,
      0.64 + 0.27 * p,
      -0.33 + 0.55 * p,
      0.09 - 0.2 * p,
    )
    back.position.set(0.08 * px, 0.26 * p - 0.1 * py, -1.47)
    sweep.position.set(0.12 * px - 0.22 * p, 0.12 * p - 0.045 * py, -0.28)
    aircraft.position.set(4.39 + p * 2 + 0.25 * px, 1.714 + 0.165 * p - 0.145 * py, 1.37)
    aircraft.rotation.set(-0.031 + 0.28 * p, -0.28 * p, 0.068 - 0.27 * p)
    renderer.render(scene, camera)
  }
  return {
    draw,
    resize(w: number, h: number) {
      renderer.setPixelRatio(Math.min(2, Math.max(1.65, devicePixelRatio), 2100 / w))
      renderer.setSize(w, h, false)
    },
    dispose() {
      graphics.forEach((item) => item.dispose())
      renderer.dispose()
    },
  }
}
