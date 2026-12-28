import {texture, color, mix, vec4} from 'three/tsl'
import * as T from 'three/webgpu'
export async function forest(scene,binary,loader,data){
 const atlas=await loader.loadAsync('copse.png')
 atlas.colorSpace=T.NoColorSpace
 const obj=new T.Object3D(),groups=[]
 const bark=new T.MeshLambertMaterial({vertexColors:true,side:T.DoubleSide})
 // copse stores premultiplied tone, leaf mask and depth, not display RGB.
 const leaves=new T.MeshBasicNodeMaterial({alphaTest:.38,side:T.DoubleSide})
 const tex=texture(atlas),decoded=tex.rgb.div(tex.a.max(.001))
 const shade=decoded.r.mul(.85).add(decoded.b.mul(.35)).add(.18)
 leaves.colorNode=vec4(mix(color(0x604831),color(0x69813d),decoded.g).mul(shade),tex.a)
 const names=['copse','copse_spreading','copse_leaning','birch','alder','maple','pine']
 await Promise.all(names.map(async(name,k)=>{
  const bytes=await binary(name+'.mesh'),v=new DataView(bytes)
  const n=bytes.byteLength/16,g=new T.BufferGeometry()
  const positions=new Float32Array(n*3),colors=new Float32Array(n*3)
  const tint=new T.Color()
  for(let i=0;i<n;i++){
   for(let j=0;j<3;j++)positions[i*3+j]=v.getFloat32(16*i+4*j,true)
   const value=v.getUint8(i*16+15)
   tint.set(value?(k===6?0x365836:0x779440):(k===3?0xb7ae95:0x65513a))
   tint.multiplyScalar(value?.5+value/320:1).toArray(colors,i*3)
  }
  g.setAttribute('position',new T.BufferAttribute(positions,3))
  g.setAttribute('color',new T.BufferAttribute(colors,3))
  g.computeVertexNormals()
  const plane=new T.PlaneGeometry(5.333,5.12).translate(0,2.3,0),uv=plane.attributes.uv
  for(let i=0;i<4;i++)uv.setXY(i,uv.getX(i)/2,1-(2*k+1-uv.getY(i))/14)
  const rows=[]
  for(let i=0;i<data.length;i+=7)if(data[i+6]===k)rows.push(data.subarray(i,i+7))
  const near=new T.InstancedMesh(g,bark,48),far=new T.InstancedMesh(plane,leaves,rows.length)
  scene.add(near,far);near.frustumCulled=far.frustumCulled=false
  groups.push({near,far,rows})
 }))
 const prev=new T.Vector3(1e4,0,0)
 return camera=>{
  const p=camera.position
  if(p.distanceToSquared(prev)<1)return
  prev.copy(p)
  for(const {near,far,rows} of groups){
   near.count=far.count=0
   for(const [x,y,z,s,a,b] of rows){
    const d=(p.x-x)**2+(p.z-z)**2
    if(d>435**2)continue
    const mesh=d<23**2&&near.count<48?near:far
    obj.position.set(x,y,z);obj.scale.set(s*b,s,s*b)
    obj.rotation.y=mesh===near?a:Math.atan2(p.x-x,p.z-z)
    obj.updateMatrix();mesh.setMatrixAt(mesh.count++,obj.matrix)
   }
   near.instanceMatrix.needsUpdate=far.instanceMatrix.needsUpdate=true
  }
 }
}
