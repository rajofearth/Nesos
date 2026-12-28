import * as THREE from 'three/webgpu'
import * as TSL from 'three/tsl'

// Dense camera-wrapped meadow. Every blade lives at a fixed anchor inside a
// square that toroidally follows the camera, so no buffers are rebuilt while
// walking. Ground height comes from a half-float height field baked around the
// camera with the caller's height(x, z) sampler.

const HEIGHT_RES = 256
const HEIGHT_SPAN = 256
const HEIGHT_CELL = HEIGHT_SPAN / HEIGHT_RES
const REBAKE_DISTANCE = 20
const NEAR_RADIUS = 32
const NEAR_COUNT = 130000
const FAR_RADIUS = 70
const FAR_COUNT = 150000
const FLOWER_RADIUS = 28
const FLOWER_COUNT = 3400

function mulberry32(seed) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

function hash2(ix, iz) {
  let h = (Math.imul(ix | 0, 374761393) + Math.imul(iz | 0, 668265263)) | 0
  h = Math.imul(h ^ (h >>> 13), 1274126177)
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296
}

function vnoise(x, z) {
  const ix = Math.floor(x)
  const iz = Math.floor(z)
  let fx = x - ix
  let fz = z - iz
  fx = fx * fx * (3 - 2 * fx)
  fz = fz * fz * (3 - 2 * fz)
  const a = hash2(ix, iz)
  const b = hash2(ix + 1, iz)
  const c = hash2(ix, iz + 1)
  const d = hash2(ix + 1, iz + 1)
  return a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
}

function fbm(x, z) {
  return vnoise(x, z) * 0.55 + vnoise(x * 2.07 + 11.3, z * 2.07 - 7.1) * 0.3 + vnoise(x * 4.13 - 3.7, z * 4.13 + 19.4) * 0.15
}

function linearColor(r, g, b) {
  return new THREE.Color().setRGB(r, g, b)
}

function makeHeightField(height) {
  const data = new Uint16Array(HEIGHT_RES * HEIGHT_RES)
  const texture = new THREE.DataTexture(data, HEIGHT_RES, HEIGHT_RES, THREE.RedFormat, THREE.HalfFloatType)
  texture.minFilter = THREE.LinearFilter
  texture.magFilter = THREE.LinearFilter
  texture.wrapS = THREE.ClampToEdgeWrapping
  texture.wrapT = THREE.ClampToEdgeWrapping
  texture.generateMipmaps = false
  texture.colorSpace = THREE.NoColorSpace

  let centerX = NaN
  let centerZ = NaN

  function bake(cx, cz) {
    const originX = cx - HEIGHT_SPAN / 2
    const originZ = cz - HEIGHT_SPAN / 2
    for (let j = 0; j < HEIGHT_RES; j++) {
      const z = originZ + (j + 0.5) * HEIGHT_CELL
      const row = j * HEIGHT_RES
      for (let i = 0; i < HEIGHT_RES; i++) {
        let y = height(originX + (i + 0.5) * HEIGHT_CELL, z)
        if (!Number.isFinite(y)) y = 0
        y = Math.max(-60000, Math.min(60000, y))
        data[row + i] = THREE.DataUtils.toHalfFloat(y)
      }
    }
    centerX = cx
    centerZ = cz
    texture.needsUpdate = true
    return [originX, originZ]
  }

  return {
    texture,
    bake,
    needsBake(cx, cz) {
      return !Number.isFinite(centerX) || Math.hypot(cx - centerX, cz - centerZ) > REBAKE_DISTANCE
    }
  }
}

function makeGrassLayer(radius, count, seed, opts) {
  const rng = mulberry32(seed)
  const anchors = new Float32Array(count * 2)
  const shapes = new Float32Array(count * 4)
  const seeds = new Float32Array(count * 4)

  for (let i = 0; i < count; i++) {
    const x = (rng() * 2 - 1) * radius
    const z = (rng() * 2 - 1) * radius
    const clump = fbm(x * 0.085 + opts.offset, z * 0.085 - opts.offset)
    const patch = fbm(x * 0.028 - 4.1, z * 0.028 + 8.7)
    const roll = rng()
    let h = opts.minH + (opts.maxH - opts.minH) * Math.pow(roll, 1.35)
    h *= 0.72 + 0.58 * clump
    h *= 0.86 + 0.3 * patch
    let w = opts.minW + (opts.maxW - opts.minW) * (0.35 + 0.65 * rng())
    w *= 0.82 + 0.4 * clump
    const dry = Math.max(0, Math.min(1, (fbm(x * 0.045 + 31.7, z * 0.045 - 12.3) - 0.42) * 2.2 + (rng() - 0.5) * 0.25))

    anchors[i * 2] = x
    anchors[i * 2 + 1] = z
    shapes[i * 4] = w
    shapes[i * 4 + 1] = h
    shapes[i * 4 + 2] = rng()
    shapes[i * 4 + 3] = dry

    seeds[i * 4] = rng()
    seeds[i * 4 + 1] = rng()
    seeds[i * 4 + 2] = rng()
    seeds[i * 4 + 3] = 0
  }

  return { anchors, shapes, seeds, count, radius, kind: opts.kind, edge0: opts.edge0, edge1: opts.edge1 }
}

function makeFlowers(radius, count, seed) {
  const rng = mulberry32(seed)
  const anchors = new Float32Array(count * 2)
  const shapes = new Float32Array(count * 4)
  const seeds = new Float32Array(count * 4)
  const palette = [0, 0, 0, 1, 1, 1, 1, 2, 2, 0, 3, 0, 1, 2, 0, 1, 0, 0, 2, 1]
  let placed = 0
  let tries = 0

  while (placed < count && tries < count * 40) {
    tries++
    const x = (rng() * 2 - 1) * radius
    const z = (rng() * 2 - 1) * radius
    const drift = fbm(x * 0.095 + 17.3, z * 0.095 + 4.6)
    const fine = fbm(x * 0.42 - 2.2, z * 0.42 + 9.1)
    if (drift < 0.5 || fine + rng() * 0.35 < 0.72) continue

    const localDrift = Math.max(0, Math.min(1, (drift - 0.5) * 5))
    const h = 0.34 + rng() * 0.26 + localDrift * 0.12
    const w = 0.085 + rng() * 0.065 + localDrift * 0.025
    const pick = palette[Math.floor(rng() * palette.length)]

    anchors[placed * 2] = x
    anchors[placed * 2 + 1] = z
    shapes[placed * 4] = w
    shapes[placed * 4 + 1] = h
    shapes[placed * 4 + 2] = localDrift
    shapes[placed * 4 + 3] = 0

    seeds[placed * 4] = rng()
    seeds[placed * 4 + 1] = 0.75 + rng() * 0.5
    seeds[placed * 4 + 2] = Math.min(0.999, (pick + 0.5 + (rng() - 0.5) * 0.25) / 4)
    seeds[placed * 4 + 3] = 0
    placed++
  }

  return {
    anchors: anchors.subarray(0, placed * 2),
    shapes: shapes.subarray(0, placed * 4),
    seeds: seeds.subarray(0, placed * 4),
    count: placed,
    radius,
    kind: 'flower',
    edge0: 0.72,
    edge1: 0.96
  }
}

function bladeTemplate() {
  // A single tapered triangle rooted at y = 0, unit height.
  return new Float32Array([-0.5, 0, 0, 0.5, 0, 0, 0, 1, 0])
}

function flowerTemplate() {
  const out = []
  const tri = (a, b, c) => out.push(a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2])

  // Crossed stem blades so the stalk reads from every side.
  tri([-0.045, 0, 0], [0.045, 0, 0], [0, 1.0, 0])
  tri([0, 0, -0.045], [0, 0, 0.045], [0, 1.0, 0])

  // Five flat petals, slightly cupped downward at the tips.
  const petals = 5
  for (let k = 0; k < petals; k++) {
    const a = (k / petals) * Math.PI * 2 + 0.35
    const cx = Math.cos(a)
    const cz = Math.sin(a)
    const tx = -cz
    const tz = cx
    const r0 = 0.1
    const r1 = 0.58
    const r2 = 0.98
    const droop = 0.075
    const inner = [cx * r0, 1.005, cz * r0]
    const sideA = [cx * r1 + tx * 0.34, 1.0, cz * r1 + tz * 0.34]
    const sideB = [cx * r1 - tx * 0.34, 1.0, cz * r1 - tz * 0.34]
    const tip = [cx * r2, 1.0 - droop, cz * r2]
    tri(inner, sideA, tip)
    tri(inner, tip, sideB)
  }

  // Raised centre.
  const c0 = 1.04
  const cr = 0.17
  for (let k = 0; k < 3; k++) {
    const a = (k / 3) * Math.PI * 2
    const b = ((k + 1) / 3) * Math.PI * 2
    tri([0, c0, 0], [Math.cos(a) * cr, 1.005, Math.sin(a) * cr], [Math.cos(b) * cr, 1.005, Math.sin(b) * cr])
  }
  return new Float32Array(out)
}

function makeGeometry(template, layer) {
  const geo = new THREE.InstancedBufferGeometry()
  geo.setAttribute('position', new THREE.BufferAttribute(template, 3))
  geo.setAttribute('aAnchor', new THREE.InstancedBufferAttribute(layer.anchors, 2))
  geo.setAttribute('aShape', new THREE.InstancedBufferAttribute(layer.shapes, 4))
  geo.setAttribute('aSeed', new THREE.InstancedBufferAttribute(layer.seeds, 4))
  geo.instanceCount = layer.count
  return geo
}

function makeMaterial(layer, uniforms, heightTexture) {
  const R = TSL.float(layer.radius)
  const period = R.mul(2)
  const slide = TSL.attribute('aAnchor', 'vec2').sub(uniforms.cam)
  const offset = TSL.fract(slide.add(R).div(period)).mul(period).sub(R)
  const worldXZ = uniforms.cam.add(offset)
  const p = TSL.positionLocal
  const shape = TSL.attribute('aShape', 'vec4')
  const seed = TSL.attribute('aSeed', 'vec4')
  const t = uniforms.time

  const uvH = worldXZ.sub(uniforms.origin).div(HEIGHT_SPAN)
  const ground = TSL.texture(heightTexture, uvH).x

  // Fade the population near the wrap boundary and right under the camera so
  // blades never pop or poke into the near plane.
  const edge = TSL.max(TSL.abs(offset.x), TSL.abs(offset.y)).div(R)
  const edgeFade = TSL.float(1).sub(TSL.smoothstep(layer.edge0, layer.edge1, edge))
  const footFade = TSL.smoothstep(0.3, 0.95, TSL.length(offset))
  const fade = edgeFade.mul(footFade).mul(TSL.smoothstep(.25,1.35,ground))

  const y = p.y
  const h = shape.y.mul(fade)
  const w = shape.x.mul(fade)

  // Travelling gusts plus a little per-blade flutter.
  const gust = TSL.sin(TSL.dot(worldXZ, TSL.vec2(0.16, 0.115)).sub(t.mul(1.45))).mul(0.5).add(0.5)
  const ripple = TSL.sin(TSL.dot(worldXZ, TSL.vec2(0.46, -0.3)).sub(t.mul(2.55)).add(seed.x.mul(6.2832))).mul(0.5).add(0.5)
  const flutter = TSL.sin(t.mul(3.4).add(seed.y.mul(6.2832)).add(worldXZ.x.mul(0.85)).add(worldXZ.y.mul(0.6)))
  const lift = TSL.sin(t.mul(5.3).add(seed.z.mul(6.2832))).mul(0.5)

  const gustStrength = layer.kind === 'grass' ? 0.31 : 0.45
  const bend = gust.mul(gust).mul(gustStrength).add(ripple.mul(gustStrength * 0.42)).add(flutter.mul(0.055)).add(0.1)
  const dirX = 0.864
  const dirZ = 0.504
  const curve = y.mul(y).mul(h)

  const localX = TSL.vec2(p.x.mul(w), p.z.mul(w))
  const bendX = bend.mul(dirX).add(flutter.mul(-dirZ * 0.075)).add(lift.mul(0.012))
  const bendZ = bend.mul(dirZ).add(flutter.mul(dirX * 0.075)).add(lift.mul(0.018))
  const pos = TSL.vec3(
    worldXZ.x.add(localX.x).add(bendX.mul(curve)),
    ground.add(y.mul(h)),
    worldXZ.y.add(localX.y).add(bendZ.mul(curve))
  )

  let color
  if (layer.kind === 'grass') {
    const yn = TSL.clamp(y, 0, 1)
    const variation = shape.z
    const dry = shape.w
    const root = uniforms.grassRoot
    const mid = TSL.mix(uniforms.grassMidA, uniforms.grassMidB, variation)
    const tip = TSL.mix(uniforms.grassTipA, uniforms.grassTipB, dry)
    const lower = TSL.mix(root, mid, TSL.smoothstep(0.0, 0.5, yn))
    const base = TSL.mix(lower, tip, TSL.smoothstep(0.42, 1.0, yn))
    const light = TSL.float(0.74).add(TSL.smoothstep(0.0, 1.0, yn).mul(0.32)).add(gust.mul(0.1)).add(variation.mul(0.1))
    color = base.mul(light).add(uniforms.warm.mul(TSL.smoothstep(0.55, 1.0, yn).mul(gust).mul(0.09)))
  } else {
    const stem = TSL.mix(uniforms.stemRoot, uniforms.stemTip, TSL.pow(TSL.clamp(y, 0, 1), 0.7))
    const petal = TSL.mix(uniforms.petalCream, uniforms.petalYellow, TSL.smoothstep(0.19, 0.31, seed.z))
    const petal2 = TSL.mix(petal, uniforms.petalPink, TSL.smoothstep(0.44, 0.56, seed.z))
    const petal3 = TSL.mix(petal2, uniforms.petalBlue, TSL.smoothstep(0.69, 0.81, seed.z))
    const isPetal = TSL.step(0.9, y)
    const isCentre = TSL.step(1.025, y)
    const head = TSL.mix(petal3.mul(seed.y), uniforms.flowerCentre, isCentre)
    const light = TSL.float(0.78).add(gust.mul(0.16)).add(shape.z.mul(0.1))
    color = TSL.mix(stem.mul(1.05), head.mul(light), isPetal)
  }

  const material = new THREE.MeshBasicNodeMaterial({
    side: THREE.DoubleSide,
    fog: true
  })
  material.positionNode = pos
  material.colorNode = TSL.varying(color.mul(TSL.texture(uniforms.shadeMap, worldXZ.add(512.5).div(1024)).r))
  return material
}

export function grass(scene, height, shadeMap) {
  if (typeof height !== 'function') throw new TypeError('grass(scene, height) needs a height(x, z) function')

  const field = makeHeightField(height)

  const uniforms = {
    shadeMap,
    time: TSL.uniform(0),
    cam: TSL.uniform(new THREE.Vector2()),
    origin: TSL.uniform(new THREE.Vector2()),
    grassRoot: TSL.uniform(linearColor(0.026, 0.068, 0.016)),
    grassMidA: TSL.uniform(linearColor(0.05, 0.15, 0.026)),
    grassMidB: TSL.uniform(linearColor(0.085, 0.195, 0.038)),
    grassTipA: TSL.uniform(linearColor(0.3, 0.43, 0.085)),
    grassTipB: TSL.uniform(linearColor(0.47, 0.43, 0.16)),
    warm: TSL.uniform(linearColor(0.95, 0.64, 0.24)),
    stemRoot: TSL.uniform(linearColor(0.028, 0.08, 0.02)),
    stemTip: TSL.uniform(linearColor(0.12, 0.25, 0.06)),
    petalCream: TSL.uniform(linearColor(0.95, 0.9, 0.76)),
    petalYellow: TSL.uniform(linearColor(0.96, 0.72, 0.14)),
    petalPink: TSL.uniform(linearColor(0.72, 0.31, 0.58)),
    petalBlue: TSL.uniform(linearColor(0.33, 0.4, 0.85)),
    flowerCentre: TSL.uniform(linearColor(0.95, 0.58, 0.07))
  }

  const near = makeGrassLayer(NEAR_RADIUS, NEAR_COUNT, 0x51f19a3b, {
    kind: 'grass', offset: 3.7, edge0: 0.72, edge1: 0.96,
    minH: 0.3, maxH: 0.62, minW: 0.028, maxW: 0.052
  })
  const far = makeGrassLayer(FAR_RADIUS, FAR_COUNT, 0x9c3d7e11, {
    kind: 'grass', offset: 41.9, edge0: 0.7, edge1: 0.96,
    minH: 0.5, maxH: 0.96, minW: 0.055, maxW: 0.105
  })
  const flowers = makeFlowers(FLOWER_RADIUS, FLOWER_COUNT, 0x2ad48f67)

  const blade = bladeTemplate()
  const bloom = flowerTemplate()
  const layers = [
    { data: far, template: blade, name: 'grass-far' },
    { data: near, template: blade, name: 'grass-near' },
    { data: flowers, template: bloom, name: 'grass-flowers' }
  ]

  const meshes = []
  for (const { data, template, name } of layers) {
    if (!data.count) continue
    const mesh = new THREE.Mesh(makeGeometry(template, data), makeMaterial(data, uniforms, field.texture))
    mesh.name = name
    mesh.frustumCulled = false
    mesh.matrixAutoUpdate = false
    mesh.castShadow = false
    mesh.receiveShadow = false
    scene.add(mesh)
    meshes.push(mesh)
  }

  function place(cx, cz) {
    const [ox, oz] = field.bake(cx, cz)
    uniforms.origin.value.set(ox, oz)
  }

  // Seed the field near the origin so a draw before the first update is valid.
  place(0, 0)

  return function updateGrass(camera, timeSeconds) {
    const t = Number.isFinite(timeSeconds) ? timeSeconds : 0
    uniforms.time.value = t
    const position = camera && camera.position
    if (!position) return
    const cx = Number.isFinite(position.x) ? position.x : 0
    const cz = Number.isFinite(position.z) ? position.z : 0
    uniforms.cam.value.set(cx, cz)
    if (field.needsBake(cx, cz)) place(cx, cz)
  }
}
