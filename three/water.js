import * as THREE from 'three/webgpu';
import {
  attribute, clamp, color, cos, dot, exp, float, length, max, mix, normalize,
  positionLocal, positionWorld, sin, smoothstep, uniform, vec2, vec3,
} from 'three/tsl';

export function water(scene, height) {
  const ground = typeof height === 'function' ? height : () => -12;
  const uTime = uniform(0);
  const uCam = uniform(new THREE.Vector3());
  const t = uTime;

  const depth = clamp(attribute('aDepth', 'float'), 0, 30);
  const p = positionWorld.xz;
  const camDist = length(p.sub(uCam.xz));
  const detail = max(exp(camDist.mul(-0.0035)), 0.12);

  // Animated ripple normals: layered directional waves + fine chop, fading with distance.
  let grad = vec2(0, 0);
  const waves = [
    [0.8, 0.6, 0.22, 1.1, 0.55], [-0.5, 0.9, 0.45, 1.5, 0.3],
    [0.3, -0.9, 0.9, 2.0, 0.16], [-0.9, -0.4, 1.6, 2.6, 0.09],
    [0.7, -0.7, 2.8, 3.2, 0.05],
  ];
  for (const [dx, dz, freq, speed, amp] of waves) {
    const phase = dot(p, vec2(dx, dz)).mul(freq).sub(t.mul(speed));
    grad = grad.add(vec2(dx, dz).mul(cos(phase).mul(amp).mul(freq * 0.12)));
  }
  grad = grad.add(vec2(
    sin(p.x.mul(2.1).add(t.mul(1.4))).mul(0.035),
    cos(p.y.mul(1.8).sub(t.mul(1.1))).mul(0.035),
  )).mul(detail);

  // Depth-driven colour: pale turquoise shallows -> teal -> deep ocean blue.
  let col = mix(color(0x8fe8d2), color(0x1fa8b5), smoothstep(0.0, 2.5, depth));
  col = mix(col, color(0x0b5e99), smoothstep(2.0, 9.0, depth));
  col = mix(col, color(0x06305f), smoothstep(8.0, 24.0, depth));

  // Shoreline foam: pulsing bands warped by noise, hugging the depth contour.
  const pulse = sin(t.mul(1.4).sub(depth.mul(3.0))).mul(0.5).add(0.5);
  const n1 = sin(p.x.mul(1.9).add(sin(p.y.mul(1.3).add(t.mul(0.5))).mul(2.0)).add(t.mul(0.8)));
  const n2 = sin(p.y.mul(2.3).sub(t.mul(0.6)).add(sin(p.x.mul(0.7)).mul(1.5)));
  const foamNoise = mix(0.5, 1.0, n1.mul(n2).mul(0.5).add(0.5));
  const shore = float(1).sub(smoothstep(0.05, 0.8, depth.add(pulse.sub(0.5).mul(0.35))));
  let foam = clamp(shore.mul(foamNoise).mul(pulse.mul(0.35).add(0.65)), 0, 1);
  const crest = smoothstep(0.8, 1.0, sin(dot(p, vec2(0.06, 0.04)).add(t.mul(0.9))).mul(0.5).add(0.5))
    .mul(smoothstep(3.0, 10.0, depth)).mul(0.25);
  foam = clamp(foam.add(crest.mul(foamNoise)), 0, 1);

  col = mix(col, color(0xf4fbfa), foam.mul(0.92));

  const material = new THREE.MeshPhysicalNodeMaterial({
    transparent: true,
    depthWrite: false,
    side: THREE.FrontSide,
  });
  material.colorNode = col;
  material.normalNode = normalize(vec3(grad.x, grad.y, 1.0));
  material.roughnessNode = mix(0.12, 0.6, foam);
  material.metalnessNode = float(0);
  material.opacityNode = mix(
    mix(0.6, 0.94, smoothstep(0.0, 10.0, depth)), 1.0, foam,
  );
  if ('envMapIntensity' in material) material.envMapIntensity = 0.7;
  if ('positionNode' in material) {
    const lp = positionLocal.xz;
    const h = sin(dot(lp, vec2(0.05, 0.03)).add(t.mul(0.9))).mul(0.07)
      .add(sin(dot(lp, vec2(-0.11, 0.07)).sub(t.mul(1.3))).mul(0.045));
    material.positionNode = positionLocal.add(vec3(0, h, 0));
  }

  const bakeDepth = (geo, fixed) => {
    const pos = geo.attributes.position;
    const arr = new Float32Array(pos.count);
    for (let i = 0; i < pos.count; i++) {
      arr[i] = fixed !== undefined
        ? fixed
        : THREE.MathUtils.clamp(-ground(pos.getX(i), pos.getZ(i)), 0, 30);
    }
    geo.setAttribute('aDepth', new THREE.BufferAttribute(arr, 1));
    return geo;
  };

  // One y=0 plane covers ocean and river alike (both sit at 0 in the original);
  // the detailed inner sheet carries real bathymetry, the outer sheet is open sea to the horizon.
  const innerGeo = bakeDepth(
    new THREE.PlaneGeometry(1024, 1024, 512, 512).rotateX(-Math.PI / 2),
  );
  const inner = new THREE.Mesh(innerGeo, material);
  inner.name = 'Water';
  inner.frustumCulled = false;

  const outerGeo = bakeDepth(
    new THREE.PlaneGeometry(14000, 14000, 24, 24).rotateX(-Math.PI / 2), 28,
  );
  const outer = new THREE.Mesh(outerGeo, material);
  outer.name = 'WaterHorizon';
  outer.position.y = -0.2;
  outer.frustumCulled = false;

  if (scene && typeof scene.add === 'function') scene.add(inner, outer);

  return (camera, timeSeconds) => {
    uTime.value = typeof timeSeconds === 'number' ? timeSeconds : 0;
    const cp = camera && camera.position;
    if (cp && uCam.value && typeof uCam.value.copy === 'function') uCam.value.copy(cp);
  };
}

export default water;
