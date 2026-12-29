import * as T from 'three'
import { avenues } from './deliveryRoute'
import type { Layer } from './campusWorld'

// Street lights use instancing and additive pools, not hundreds of shadow maps.
// Rebuild the positions after edits so closed streets no longer carry lights.
function avenuesAtNight(scene: T.Scene) {
  const group = new T.Group()
  scene.add(group)
  const poleMat = new T.MeshLambertMaterial({ color: 0x536782 })
  const headMat = new T.MeshBasicMaterial()
  const map = document.createElement('canvas')
  map.width = map.height = 64
  const ctx = map.getContext('2d')!
  const g = ctx.createRadialGradient(32, 32, 1, 32, 32, 32)
  g.addColorStop(0, '#ffcd76ea')
  g.addColorStop(0.38, '#ffc66788')
  g.addColorStop(1, '#ffb75a00')
  ctx.fillStyle = g
  ctx.fillRect(0, 0, 64, 64)
  const image = new T.CanvasTexture(map)
  const poolMat = new T.MeshBasicMaterial({
    map: image,
    depthWrite: false,
    transparent: true,
    blending: T.AdditiveBlending,
  })
  const pole = new T.CylinderGeometry(0.095, 0.15, 4.6, 5)
  const head = new T.SphereGeometry(0.38, 8, 5)
  const pool = new T.PlaneGeometry(14, 14).rotateX(-Math.PI / 2)
  let lamps: T.InstancedMesh[] = []
  function clear() {
    for (const m of lamps) m.dispose()
    group.clear()
  }
  function rebuild() {
    clear()
    const points: T.Vector3[] = []
    for (const r of avenues) {
      for (let i = 1; i < r.length; i++) {
        const [x, z] = r[i - 1],
          dx = r[i][0] - x,
          dz = r[i][1] - z
        const l = Math.hypot(dx, dz)
        if (l < 24) continue
        for (let s = 15; s < l - 5; s += 43) {
          if (points.length >= 512) break
          points.push(new T.Vector3(x + (s * dx - 3.9 * dz) / l, 0, z + (s * dz + 3.9 * dx) / l))
        }
      }
    }
    lamps = [
      new T.InstancedMesh(pole, poleMat, points.length),
      new T.InstancedMesh(head, headMat, points.length),
      new T.InstancedMesh(pool, poolMat, points.length),
    ]
    const mat = new T.Matrix4()
    lamps.forEach((mesh, i) => {
      points.forEach(({ x, z }, n) => mesh.setMatrixAt(n, mat.makeTranslation(x, [2.8, 5.1, 0.85][i], z)))
      group.add(mesh)
    })
  }
  return {
    update(rebuildMap: boolean, lit: boolean) {
      if (rebuildMap || !lamps.length) rebuild()
      headMat.color.set(lit ? 0xffe2ae : 0xe4eff7)
      lamps[2].visible = lit
    },
    dispose() {
      clear()
      for (const r of [head, pool, pole, poleMat, headMat, poolMat, image]) r.dispose()
    },
  }
}

// Reflections use the actual campus elevations mirrored about y=0.17 m.
// Only elevated faces need a second pass. Shared GPU attributes avoid a second city model.
function reflections(geo: T.BufferGeometry) {
  const mirrored = new T.BufferGeometry()
  const p = geo.getAttribute('position')
  mirrored.setAttribute('position', p)
  mirrored.setAttribute('color', geo.getAttribute('color'))
  const indices: number[] = []
  for (let n = 0; n < p.count; n += 3)
    if (Math.max(p.getY(n), p.getY(n + 1), p.getY(n + 2)) > 2) indices.push(n, n + 1, n + 2)
  mirrored.setIndex(indices)
  const mirror = new T.Scene()
  const mesh = new T.Mesh(mirrored, new T.MeshBasicMaterial({ vertexColors: true, side: T.DoubleSide }))
  mesh.scale.y = -1
  mesh.position.y = 0.34
  mirror.add(mesh)
  const target = new T.WebGLRenderTarget(480, 300, { depthBuffer: true })
  let last = -Infinity
  const inverse = new T.Matrix4()
  const proj = new T.Matrix4()
  return {
    render(renderer: T.WebGLRenderer, camera: T.Camera, now: number, dirty: boolean) {
      camera.updateMatrixWorld()
      if (
        !dirty &&
        (now - last < 100 ||
          (inverse.equals(camera.matrixWorldInverse) && proj.equals(camera.projectionMatrix)))
      )
        return
      inverse.copy(camera.matrixWorldInverse)
      proj.copy(camera.projectionMatrix)
      last = now
      const old = renderer.getRenderTarget()
      renderer.setRenderTarget(target)
      renderer.render(mirror, camera)
      renderer.setRenderTarget(old)
    },
    texture: target.texture,
    dispose() {
      target.dispose()
      mirrored.deleteAttribute('position')
      mirrored.deleteAttribute('color')
      mirrored.dispose()
      mesh.material.dispose()
    },
  }
}

export function atmosphere(
  scene: T.Scene,
  geo: T.BufferGeometry,
  terrain: T.MeshLambertMaterial,
  data: DataView,
  seconds: { value: number },
) {
  const lamps = avenuesAtNight(scene)
  // A view-centred sky is limited to ground-level and aerial exploration;
  // the overview retains the transparent edges of the scale model.
  const skyUniforms = {
    seconds,
    skyColor: { value: new T.Color() },
    horizonColor: { value: new T.Color() },
    clouds: { value: 0 },
    night: { value: 0 },
  }
  const sky = new T.Mesh(
    new T.SphereGeometry(2400, 24, 14),
    new T.ShaderMaterial({
      uniforms: skyUniforms,
      side: T.BackSide,
      depthWrite: false,
      vertexShader: `varying vec3 direction;
      void main(){direction=position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
      fragmentShader: `varying vec3 direction;
      uniform float clouds,night,seconds;
      uniform vec3 skyColor,horizonColor;
      float randomCell(vec2 p){return fract(sin(dot(p,vec2(41.37,117.1)))*3924.76);}
      float puff(vec2 p){
        vec2 u=fract(p);u=u*u*(3.-2.*u);
        vec2 s=floor(p);
        return mix(mix(randomCell(s),randomCell(s+vec2(1.,0.)),u.x),
          mix(randomCell(s+vec2(0.,1.)),randomCell(s+vec2(1.)),u.x),u.y);
      }
      void main(){
        vec3 ray=normalize(direction);
        vec3 color=mix(horizonColor,skyColor,smoothstep(-.09,.51,ray.y));
        if(ray.y>.01){
          vec2 uv=ray.xz/(.09+ray.y)*1.76+vec2(seconds*.025,0.);
          float noise=.58*puff(uv)+.29*puff(uv*2.18)+.13*puff(uv*4.5);
          float layer=smoothstep(.6-.34*clouds,.9-.2*clouds,noise)*smoothstep(.02,.13,ray.y);
          float star=step(.9987,randomCell(floor(ray.xy*487.)))*smoothstep(.1,.4,ray.y);
          color+=vec3(.25,.33,.46)*star*night;
          color=mix(color,mix(vec3(.99,.98,.96),vec3(.065,.108,.16),night),layer*.76);
        }
        gl_FragColor=vec4(color,1.);
        #include <colorspace_fragment>
      }`,
    }),
  )
  sky.visible = false
  sky.renderOrder = -2
  scene.add(sky)
  const zones = new Float32Array(geo.getAttribute('position').count)
  for (let n = 18, k = 0; n < data.byteLength; n += 19, k += 3) {
    const i = data.getUint8(n)
    const kind =
      i === 10 || i === 21
        ? 1
        : i === 15 || i === 1 || i === 13
          ? 2
          : i === 0 || i === 11 || i === 12
            ? 3
            : 0
    zones.fill(kind, k, k + 3)
  }
  geo.setAttribute('zone', new T.BufferAttribute(zones, 1))
  const uniforms = {
    qidiTime: seconds,
    rain: { value: 0 },
    evening: { value: 0 },
    clouds: { value: 0.24 },
    waterImage: { value: null as T.Texture | null },
    drawReflection: { value: 0 },
    pixelSize: { value: new T.Vector2() },
  }
  terrain.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms)
    shader.vertexShader =
      'attribute float zone; varying vec4 district;\n' +
      shader.vertexShader.replace(
        '#include <begin_vertex>',
        '#include <begin_vertex>\ndistrict=vec4(position,zone);',
      )
    shader.fragmentShader =
      `
      varying vec4 district;
      uniform float qidiTime,rain,evening,clouds,drawReflection;
      uniform sampler2D waterImage;
      uniform vec2 pixelSize;
      float hashTile(vec2 tile){return fract(sin(dot(tile,vec2(17.45,27.18)))*2068.2);}
    ` +
      shader.fragmentShader.replace(
        '#include <color_fragment>',
        `#include <color_fragment>
      vec2 p=district.xz;
      float time=qidiTime;
      float shade=sin(.016*p.x+.07*time+sin(.027*p.y))*.5+sin(.011*p.y+.05*time)*.4;
      diffuseColor.rgb*=1.-clouds*.18*smoothstep(-.45,.42,shade);
      if(district.w>.5 && district.w<1.5){
        float wave=sin(.57*p.y+1.2*time+sin(.14*p.x))*.5+.5;
        float crest=sin(.32*p.y+.18*p.x+time*.93)*.5+.5;
        float drop=length(fract(p*.09)-.5);
        vec3 sparkle=mix(vec3(.19,.24,.25),vec3(.16,.25,.48),evening);
        diffuseColor.rgb+=sparkle*(pow(wave,9.)*pow(crest,2.)+rain*.32*max(0.,sin(drop*37.-time*8.)));
        if(drawReflection>.5){
          vec2 uv=gl_FragCoord.xy/pixelSize + vec2(crest-.5,wave-.5)*vec2(.006,.022);
          vec4 sampleColor=texture2D(waterImage,uv);
          diffuseColor.rgb=mix(diffuseColor.rgb,sampleColor.rgb,.48*sampleColor.a);
        }
      }
      if(district.w>1.5 && abs(normalize(cross(dFdx(district.xyz),dFdy(district.xyz))).y)<.12){
        float u=abs(dFdx(district.x))+abs(dFdy(district.x))>abs(dFdx(district.z))+abs(dFdy(district.z)) ? district.x : district.z;
        float clarity=1.-smoothstep(.2,1.05,fwidth(u));
        if(district.w<2.5){
          vec2 bay=vec2(u/2.4,district.y/3.42);
          float glass=(1.-smoothstep(.448,.495,abs(fract(bay.x)-.5)))*(1.-smoothstep(.45,.49,abs(fract(bay.y)-.5)));
          float light=step(.68,hashTile(floor(bay)));
          vec3 glazing=diffuseColor.rgb*mix(.68,1.2,fract(bay.y)) + vec3(.04,.087,.103)*sin(.22*u);
          glazing+=light*evening*vec3(4.2,1.45,.28);
          diffuseColor.rgb=mix(diffuseColor.rgb,mix(vec3(.19,.23,.27),glazing,glass),clarity);
        }else{
          float joint=step(.94,fract(district.y*2.6));
          diffuseColor.rgb*=1.-clarity*.14*joint;
        }
      }`,
      )
  }
  let mirror: ReturnType<typeof reflections> | undefined,
    dirty = true
  return {
    update(next: Layer, changed: boolean) {
      const lit = next.phase === 'dawn' || next.phase === 'dusk' || next.phase === 'night'
      const level = next.phase === 'night' ? 1 : lit ? 0.58 : 0
      dirty ||= changed || uniforms.evening.value !== level
      lamps.update(changed, lit)
      skyUniforms.skyColor.value.set(next.phase === 'night' ? 0x0a1735 : lit ? 0x977fa6 : 0x5ca5ed)
      skyUniforms.horizonColor.value.set(next.phase === 'night' ? 0x2b496f : lit ? 0xffcf98 : 0xd5eafa)
      skyUniforms.night.value = next.phase === 'night' ? 1 : 0
      skyUniforms.clouds.value = ['rain', 'cloud', 'snow'].includes(next.weather || '') ? 1 : 0.26
      uniforms.evening.value = level
      uniforms.rain.value = next.weather === 'rain' ? 1 : 0
      uniforms.clouds.value = next.weather === 'cloud' || next.weather === 'rain' ? 1 : 0.31
    },
    draw(renderer: T.WebGLRenderer, camera: T.Camera, now: number, near: boolean) {
      sky.visible = camera instanceof T.PerspectiveCamera
      if (sky.visible) sky.position.copy(camera.position)
      uniforms.drawReflection.value = Number(near)
      if (!near) return
      mirror ??= reflections(geo)
      renderer.getDrawingBufferSize(uniforms.pixelSize.value)
      uniforms.waterImage.value = mirror.texture
      mirror.render(renderer, camera, now, dirty)
      dirty = false
    },
    dispose() {
      mirror?.dispose()
      lamps.dispose()
      scene.remove(sky)
      sky.geometry.dispose()
      sky.material.dispose()
    },
  }
}
