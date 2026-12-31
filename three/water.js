import * as THREE from 'three/webgpu';
import {
  attribute, clamp, color, cos, dot, exp, float, length, max, mix, mx_noise_float,
  normalize, positionLocal, positionWorld, pow, reflect, sin, smoothstep,
  transformNormalToView, uniform, vec2, vec3,
} from 'three/tsl';

export function water(scene, height) {
  const ground = typeof height === 'function' ? height : () => -12;
  const uTime = uniform(0);
  const uCam = uniform(new THREE.Vector3());
  const t = uTime;

  // Dawn sun (direction toward the sun), peach horizon into blue zenith.
  const sunDir = normalize(vec3(0.53, 0.24, -0.81));

  const depth = clamp(attribute('aDepth', 'float'), 0, 30);
  const p = positionWorld.xz;
  const camDist = length(p.sub(uCam.xz));
  const detail = max(exp(camDist.mul(-0.004)), 0.12);
  const fineDetail = max(exp(camDist.mul(-0.012)), 0);

  // River current runs downstream (+z): fine detail is sampled on a
  // flow-advected coordinate so ripples and streaks travel with it.
  const pf = vec2(p.x, p.y.sub(t.mul(0.55)));

  // Layered ripple slope: downstream wave trains plus cross-chop, calmer in the shallows.
  let grad = vec2(0, 0);
  const waves = [
    [0.12, 1.0, 0.55, 0.9, 0.5], [-0.35, 0.94, 0.95, 1.35, 0.34],
    [0.6, 0.8, 1.45, 1.9, 0.22], [-0.8, 0.35, 2.2, 2.6, 0.14],
    [0.9, -0.45, 3.1, 3.4, 0.08], [0.2, 0.98, 4.6, 4.4, 0.05],
  ];
  for (const [dx, dz, freq, speed, amp] of waves) {
    const phase = dot(p, vec2(dx, dz)).mul(freq).sub(t.mul(speed));
    grad = grad.add(vec2(dx, dz).mul(cos(phase).mul(amp).mul(freq * 0.16)));
  }

  // Fine near-field chop on domain-warped, flow-advected coords, plus
  // longitudinal streaks stretched along the current.
  const warp = vec2(
    sin(pf.y.mul(0.35).add(t.mul(0.4))),
    sin(pf.x.mul(0.3).sub(t.mul(0.3))),
  ).mul(0.6);
  const pc = pf.add(warp);
  const chop = vec2(
    sin(pc.x.mul(2.3).add(t.mul(1.5))).mul(0.045)
      .add(sin(pc.y.mul(1.9).sub(t.mul(1.2)).add(pc.x.mul(0.7))).mul(0.03)),
    cos(pc.y.mul(2.0).sub(t.mul(1.3))).mul(0.045)
      .add(cos(pc.x.mul(1.6).add(t.mul(1.0))).mul(0.03)),
  ).mul(fineDetail);
  const streakSlope = sin(p.x.mul(2.6).add(sin(pf.y.mul(0.55)).mul(2.0)).sub(t.mul(0.8)))
    .mul(0.05).mul(fineDetail.add(0.25));
  grad = grad.add(chop).add(vec2(streakSlope, 0));
  const calm = mix(float(0.6), float(1.0), smoothstep(0.0, 3.0, depth));
  grad = grad.mul(detail.mul(calm));

  const nWorld = normalize(vec3(grad.x.mul(-1), 1, grad.y.mul(-1)));
  const viewDir = normalize(uCam.sub(positionWorld));
  const ndv = max(dot(nWorld, viewDir), 0);
  const fres = float(0.02).add(float(0.98).mul(pow(float(1).sub(ndv), float(5))));

  // Sky reflection off the perturbed normal: peach at the horizon, blue overhead,
  // warmed toward the sun's azimuth.
  const rDir = reflect(viewDir.mul(-1), nWorld);
  const ry = max(rDir.y, 0);
  let skyRef = mix(color(0xffbe8f), color(0x9fbad9), smoothstep(0.0, 0.16, ry));
  skyRef = mix(skyRef, color(0x5f97cc), smoothstep(0.14, 0.65, ry));
  const rds = max(dot(rDir, sunDir), 0);
  skyRef = mix(skyRef, color(0xffa267), pow(rds, float(5)).mul(0.55));

  // Depth-driven body colour: warm translucent shallows over the beach -> dawn teal -> deep blue.
  let col = mix(color(0xa9dcc6), color(0x2e8296), smoothstep(0.0, 2.5, depth));
  col = mix(col, color(0x17506f), smoothstep(2.0, 9.0, depth));
  col = mix(col, color(0x0a2f56), smoothstep(8.0, 24.0, depth));

  // Subtle light streaks drifting downstream in the shallows.
  const streakN = mx_noise_float(vec3(p.x.mul(1.3), pf.y.mul(0.22), 11.3)).mul(0.5).add(0.5);
  const shallowMask = float(1).sub(smoothstep(0.15, 2.5, depth));
  col = mix(col, color(0xd9efe0), shallowMask.mul(smoothstep(0.62, 0.95, streakN)).mul(0.4));

  // Restrained shoreline foam: a narrow lapping band broken up by warped noise.
  const foamN1 = mx_noise_float(vec3(p.x.mul(0.55), pf.y.mul(0.35), t.mul(0.04))).mul(0.5).add(0.5);
  const foamN2 = mx_noise_float(vec3(p.x.mul(1.7).add(31.7), pf.y.mul(1.1), t.mul(0.07))).mul(0.5).add(0.5);
  const foamPat = clamp(foamN1.mul(0.75).add(foamN2.mul(0.4)), 0, 1);
  const pulse = sin(t.mul(0.7).sub(depth.mul(4.0)).add(foamPat.mul(1.5))).mul(0.5).add(0.5);
  const shore = float(1).sub(smoothstep(0.05, 0.5, depth.add(pulse.sub(0.5).mul(0.18))));
  let foam = shore.mul(smoothstep(0.42, 0.78, foamPat)).mul(pulse.mul(0.35).add(0.65));
  const crest = smoothstep(0.94, 1.0, sin(dot(p, vec2(0.05, 0.035)).add(t.mul(0.7))).mul(0.5).add(0.5))
    .mul(smoothstep(4.0, 12.0, depth)).mul(smoothstep(0.55, 0.9, foamPat)).mul(0.12);
  foam = clamp(foam.add(crest), 0, 1).mul(0.9);
  col = mix(col, color(0xfff5e8), foam.mul(0.88));

  // Unlit dawn contribution: fresnel sky reflection, broken-up sun glitter and a
  // faint warm glow through the shallows when looking toward the sun.
  const reflStrength = mix(float(0.55), float(1.05), smoothstep(0.0, 4.0, depth))
    .mul(float(1).sub(foam.mul(0.7)));
  const sparkle = mx_noise_float(vec3(pc.x.mul(1.4), pc.y.mul(1.4), t.mul(0.35))).mul(0.5).add(0.5);
  const glitter = pow(rds, float(300)).mul(1.6).add(pow(rds, float(36)).mul(0.14))
    .mul(sparkle.mul(0.55).add(0.45))
    .mul(float(1).sub(foam.mul(0.85)))
    .mul(mix(float(0.4), float(1.0), detail));
  const emissive = skyRef.mul(fres.mul(reflStrength))
    .add(color(0xffc490).mul(glitter))
    .add(color(0xffb37c).mul(pow(rds, float(3)).mul(shallowMask).mul(0.16)));

  const material = new THREE.MeshPhysicalNodeMaterial({
    transparent: true,
    depthWrite: false,
    side: THREE.FrontSide,
  });
  material.colorNode = col;
  material.emissiveNode = emissive;
  material.normalNode = transformNormalToView(nWorld);
  material.roughnessNode = mix(mix(float(0.32), float(0.1), smoothstep(0.0, 5.0, depth)), float(0.55), foam);
  material.metalnessNode = float(0);
  const baseOpacity = mix(float(0.62), float(0.96), smoothstep(0.0, 6.0, depth));
  material.opacityNode = mix(mix(baseOpacity, float(1.0), fres.mul(0.85)), float(1.0), foam);
  if ('envMapIntensity' in material) material.envMapIntensity = 0.7;
  if ('positionNode' in material) {
    const lp = positionLocal.xz;
    const h = sin(dot(lp, vec2(0.03, 0.1)).sub(t.mul(0.85))).mul(0.045)
      .add(sin(dot(lp, vec2(-0.09, 0.05)).add(t.mul(1.25))).mul(0.026))
      .add(sin(dot(lp, vec2(0.16, -0.06)).sub(t.mul(1.7))).mul(0.012));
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
