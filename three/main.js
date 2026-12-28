import {positionLocal, mx_noise_float, mix, color, time, vec3, smoothstep, attribute} from 'three/tsl'
import * as T from 'three/webgpu'
import {grass} from './grass.js'
import {water} from './water.js'
import {forest} from './forest.js'
const renderer=new T.WebGPURenderer({antialias:true})
await renderer.init()
const scene=new T.Scene(), camera=new T.PerspectiveCamera(65,1,.07,2000)
const canvas=renderer.domElement
document.body.append(canvas)
function resize(){
 camera.aspect=innerWidth/innerHeight
 camera.updateProjectionMatrix()
 renderer.setPixelRatio(Math.min(devicePixelRatio,1344/innerWidth))
 renderer.setSize(innerWidth,innerHeight)
}
onresize=resize
resize()
const binary=async name=>{
 const r=await fetch(name)
 if(!r.ok)throw Error(name+' failed to load')
 return r.arrayBuffer()
}
const samples=new Int16Array(await binary('island.bin'))
function height(x,z){
 x+=512; z+=512
 if(x<0||x>=1024||z<0||z>=1024)return -12
 const i=Math.floor(z)*1025+Math.floor(x),u=x%1,v=z%1
 return ((samples[i]*(1-u)+samples[i+1]*u)*(1-v)+(samples[i+1025]*(1-u)+samples[i+1026]*u)*v)/100
}
const loader=new T.TextureLoader()
// Project each crown onto a shared one-metre shade map for grass and terrain.
const trees=new Float32Array(await binary('trees.bin'))
const shade=new Uint8Array(1024*1024).fill(255)
for(let i=0;i<trees.length;i+=7){
 const [x,,z,s,,breadth]=trees.subarray(i,i+7)
 const r=2.15*s*breadth,cx=512+x+2.5*s,cz=512+z-1.4*s
 for(let a=Math.floor(cx-r);a<=cx+r;a++)for(let b=Math.floor(cz-r);b<=cz+r;b++){
  const d=((a-cx)**2+(b-cz)**2)/(r*r),j=a+b*1024
  if(d<1)shade[j]=Math.min(shade[j],85+170*d*d)
 }
}
const shadeMap=new T.DataTexture(shade,1024,1024,T.RedFormat)
shadeMap.magFilter=shadeMap.minFilter=T.LinearFilter
shadeMap.needsUpdate=true
const ground=await loader.loadAsync('grass_ground.png')
ground.wrapS=ground.wrapT=T.RepeatWrapping
ground.colorSpace=T.SRGBColorSpace
ground.repeat.set(14,14)
ground.anisotropy=4
const mat=new T.MeshLambertMaterial({map:ground,vertexColors:true})
const tint=new T.Color()
for(let z=-512;z<512;z+=128)for(let x=-512;x<512;x+=128){
 const g=new T.PlaneGeometry(128,128,128,128).rotateX(-Math.PI/2)
 const p=g.attributes.position,c=new Float32Array(p.count*3)
 for(let i=0;i<p.count;i++){
  const a=x+64+p.getX(i),b=z+64+p.getZ(i),h=height(a,b)
  p.setY(i,h)
  const n=Math.sin(a*.075+Math.sin(b*.1))+Math.cos(b*.048+a*.025)
  tint.setRGB(.85+n*.14,1.12+n*.11,.86)
  if(h<1.7)tint.lerp(new T.Color(3.9,2.65,2.1),T.MathUtils.smoothstep(1.7-h,0,1.7))
  if(h>28)tint.lerp(new T.Color(1.3,1.05,1.2),T.MathUtils.smoothstep(h,28,55))
  tint.multiplyScalar((shade[a+512+(b+512)*1024]??255)/255).toArray(c,i*3)
 }
 g.setAttribute('color',new T.BufferAttribute(c,3));g.computeVertexNormals()
 const tile=new T.Mesh(g,mat);tile.position.set(x+64,0,z+64);scene.add(tile)
}
scene.fog=new T.FogExp2(0xd5e3e5,.0036)
const sky=new T.SphereGeometry(1150,48,48),colors=[]
for(let i=0;i<sky.attributes.position.count;i++){
 const h=sky.attributes.position.getY(i)/1150
 colors.push(...new T.Color(0xe3ecea).lerp(new T.Color(0x467fb8),Math.sqrt(Math.max(0,h))).toArray())
}
sky.setAttribute('color',new T.Float32BufferAttribute(colors,3))
const skyMat=new T.MeshBasicNodeMaterial({side:T.BackSide,fog:false})
const direction=positionLocal.normalize()
const cloudCoord=direction.div(direction.y.max(.08)).mul(1.5).add(vec3(time.mul(.012),0,0))
const noise=mx_noise_float(cloudCoord).add(mx_noise_float(cloudCoord.mul(2.7)).mul(.42)).add(mx_noise_float(cloudCoord.mul(7)).mul(.19))
const coverage=smoothstep(.025,.43,noise).mul(smoothstep(.045,.25,direction.y))
skyMat.colorNode=mix(attribute('color','vec3'),mix(color(0xd6deea),color(0xfffcf4),smoothstep(.12,.55,noise)),coverage)
const dome=new T.Mesh(sky,skyMat)
scene.add(dome)
const sun=new T.DirectionalLight(0xffebc5,2.05),ambient=new T.HemisphereLight(0xe1f2ff,0xbfa980,1.6)
sun.position.set(-75,60,36);scene.add(sun,ambient)
const waves=water(scene,height),meadow=grass(scene,height,shadeMap),woods=await forest(scene,binary,loader,trees)
const river=z=>44*Math.sin(z*.0068+.35)+19*Math.sin(z*.0155-.8)
const views=[[-58,42,2,18,-52,-.5],[river(-8)-24.27,-8,1.65,river(-63)+2,-63,.5],[-94,68,2.8,22,-45,1],[-54,34,1.7,-59,28,3.5],[-56.1,31.7,1.27,-58,27.5,.9],[-38,351,1.85,14,412,.35],[72,278,56,-32,392,.3]]
const pos=camera.position,keys=new Set()
camera.rotation.order='YXZ'
function jump(i){
 const [x,z,y,a,b,c]=views[i]
 pos.set(x,Math.max(height(x,z),.5)+y,z)
 camera.lookAt(a,Math.max(0,height(a,b))+c,b)
}
jump(0)
const audio=['breeze','brook','surf'].map(n=>{const a=new Audio(n+'.ogg');a.loop=true;a.volume=0;return a})
let muted=false
canvas.onpointerdown=e=>{canvas.setPointerCapture(e.pointerId);for(const a of audio)a.play().catch(()=>{})}
canvas.onpointermove=e=>{
 if(!e.buttons)return
 camera.rotation.y-=e.movementX*.003
 camera.rotation.x=T.MathUtils.clamp(camera.rotation.x-e.movementY*.003,-1.48,1.48)
}
onkeydown=e=>{
 keys.add(e.code)
 if(e.repeat)return
 if(/^[1-7]$/.test(e.key))jump(+e.key-1)
 if(e.code==='KeyM')muted=!muted
}
onkeyup=e=>keys.delete(e.code)
onblur=()=>keys.clear()
const hint=document.querySelector('output')
hint.textContent='WASD walk · Shift run · Drag to look · 1–7 views · M sound'
setTimeout(()=>hint.hidden=true,8000)
let last=performance.now()
const motion=new T.Vector3()
renderer.setAnimationLoop(now=>{
 const dt=Math.min(.08,(now-last)/1000);last=now
 motion.set(keys.has('KeyD')-keys.has('KeyA'),0,keys.has('KeyS')-keys.has('KeyW'))
 if(motion.lengthSq()){
  motion.normalize().applyAxisAngle(camera.up,camera.rotation.y)
  pos.addScaledVector(motion,dt*(keys.has('ShiftLeft')?10:3.6))
  pos.clampScalar(-465,465);pos.y=Math.max(height(pos.x,pos.z),-.8)+1.67
 }
 const gains=[.36,.55*Math.exp(-Math.abs(pos.x-river(pos.z))/35),.65*T.MathUtils.smoothstep(pos.z,295,380)]
 audio.forEach((a,i)=>a.volume=muted?0:gains[i])
 dome.position.copy(pos)
 for(const update of [waves,meadow,woods])update(camera,now/1000)
 renderer.render(scene,camera)
 canvas.dataset.backend=renderer.backend.isWebGPUBackend?'webgpu':'webgl'
})
