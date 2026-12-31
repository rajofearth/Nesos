import * as T from 'three/webgpu'
import {positionLocal,positionWorld,mx_noise_float,mix,color,time,vec3,smoothstep,dot,texture,uv,attribute} from 'three/tsl'

export function dawn(scene){
 const sun=new T.DirectionalLight(0xffda9e,4.3)
 sun.position.set(53,24,-81)
 scene.add(sun,new T.HemisphereLight(0xc4dcff,0x9c806a,1.14))
 scene.fog=new T.FogExp2(0xe5cfc1,.0042)
 const sky=new T.MeshBasicNodeMaterial({side:T.BackSide,fog:false})
 const d=positionLocal.normalize(),h=d.y.max(0),s=vec3(.53,.24,-.81).normalize()
 const facing=dot(d,s).max(0)
 const warm=facing.pow(5)
 const horizon=mix(color(0xe9cebe),color(0xffce96),warm)
 const air=mix(horizon,color(0x46749c),smoothstep(0,.84,h.pow(.7)))
 const p=d.div(h.add(.13)).mul(1.8).add(vec3(time.mul(.008),0,0))
 const n=mx_noise_float(p).add(mx_noise_float(p.mul(2.3)).mul(.48))
 const detail=mx_noise_float(p.mul(6)).mul(.23).add(mx_noise_float(p.mul(15)).mul(.095))
 const density=n.add(detail)
 const cover=smoothstep(-.04,.29,density).mul(smoothstep(.015,.16,h))
 const rim=mix(color(0xffe2d0),color(0xffc074),warm)
 const cloud=mix(rim,color(0x827f97),smoothstep(.08,.7,density).mul(.8))
 const halo=facing.pow(20).mul(.24).add(facing.pow(210).mul(.78)).add(smoothstep(.9998,.99992,facing).mul(4))
 sky.colorNode=mix(air,cloud,cover).add(color(0xffcd88).mul(halo).mul(cover.mul(-.73).add(1)))
 const dome=new T.Mesh(new T.SphereGeometry(1350,48,32),sky)
 scene.add(dome)
 // Vertical ridge strips with independent silhouettes and atmospheric colour.
 for(let k=0;k<3;k++){
  const geo=new T.PlaneGeometry(1,1,1536,20),v=geo.attributes.position,cols=[]
  for(let i=0;i<v.count;i++){
   const a=v.getX(i)*Math.PI*2,t=v.getY(i)+.5
   let y=.115+.04*k
   for(let j=0;j<8;j++)y+=Math.sin(a*(7+k*2)*2**j+3*k+j*3.7)*.064*.57**j
   const r=620+k*175+140*(1-t),exposure=Math.max(0,Math.cos(a)+.16)
   const peak=y*exposure*(.95+.05*Math.sin(a*85+t*5))
   v.setXYZ(i,Math.sin(a)*r,t*(peak*r+24)-24,-Math.cos(a)*r)
   const c=new T.Color([0x646e82,0x99909c,0xc4a6a1][k])
   c.multiplyScalar(1+.09*Math.sin(65*a+t*8)+.05*Math.cos(142*a+t*9))
   c.lerp(new T.Color(0xf2cfb0),1-T.MathUtils.smoothstep(t*peak,0,.19)*.91)
   cols.push(c.r,c.g,c.b)
  }
  geo.setAttribute('color',new T.Float32BufferAttribute(cols,3))
  scene.add(new T.Mesh(geo,new T.MeshBasicMaterial({side:T.DoubleSide,vertexColors:true,fog:false})))
 }
 return dome
}

export async function banks(scene,loader,height,river){
 const [stone,pebbles]=await Promise.all(['mossy_rock.png','river_pebbles.png'].map(n=>loader.loadAsync(n)))
 for(const tex of [stone,pebbles]){
  tex.wrapS=tex.wrapT=T.RepeatWrapping;tex.colorSpace=T.SRGBColorSpace;tex.anisotropy=4
 }
 let seed=491
 const rand=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)
 const g=new T.IcosahedronGeometry(1,2),p=g.attributes.position
 for(let i=0;i<p.count;i++){
  const x=p.getX(i),y=p.getY(i),z=p.getZ(i)
  const f=1+.11*Math.sin(x*5+z*4)*Math.cos(y*6)+.045*Math.sin(z*12+y*5)
  p.setXYZ(i,x*f,y*f,z*f)
 }
 g.computeVertexNormals()
 const rocks=new T.InstancedMesh(g,new T.MeshStandardMaterial({map:stone,roughness:.88}),2500)
 const obj=new T.Object3D()
 rocks.count=0
 for(let i=0;i<145;i++){
  const z=rand()*350-235,side=rand()<.5?-1:1
  const x=river(z)+side*(14+4.2*Math.sin(z*.011+1.2)+rand()*3-2)
  const size=.24+rand()**2*1.45
  for(let j=0;j<15;j++){
   const a=x+(rand()-.5)*5,b=z+(rand()-.5)*8,h=height(a,b)
   const scale=size*(j===0?1:.09+rand()**4*.67)
   if(h<-.65||h>1.45)continue
   obj.position.set(a,h-.07*scale,b)
   obj.rotation.set(rand()*.6,rand()*6,rand()*.4)
   obj.scale.set(scale,scale*(.45+rand()*.42),scale*(.7+rand()))
   obj.updateMatrix();rocks.setMatrixAt(rocks.count,obj.matrix)
   rocks.setColorAt(rocks.count++,new T.Color().setScalar(.52+rand()*.54))
  }
 }
 scene.add(rocks)
 return pebbles
}

export function terrain(ground,pebbles){
 const mat=new T.MeshLambertNodeMaterial()
 const p=positionWorld
 const edge=smoothstep(.12,1.18,p.y.add(mx_noise_float(p.mul(.65)).mul(.32)))
 const soil=texture(pebbles,p.xz.mul(.36)).rgb.mul(.79)
 const turf=texture(ground,uv().mul(14)).rgb.mul(attribute('color','vec3'))
 mat.colorNode=mix(soil,turf,edge)
 return mat
}
