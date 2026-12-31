from pathlib import Path
import subprocess, shutil, os
os.chdir(Path(__file__).parent)
out=Path('dist')
out.mkdir(exist_ok=True)
b=Path('bake/src')
b.mkdir(parents=True,exist_ok=True)
(b.parent/'Cargo.toml').write_text('[package]\nname="downs_export"\nversion="0.1.0"\nedition="2021"\n[dependencies]\nglam="0.30"\n[workspace]\n')
m=Path('../src/downs/mod.rs').read_text(encoding='utf8')
w=Path('../src/downs/woods.rs').read_text(encoding='utf8')
(b/'main.rs').write_text('use glam::*; use std::io::Write;\n'+m[m.index('fn fract_gl'):m.index('pub const DAY_CYCLE_SECS')]+
'const STAND_RADIUS:f32=476.;\n'+w[w.index('struct Tree {'):w.index('fn mesh(')]+"""
fn main(){
 let mut f=std::io::BufWriter::new(std::fs::File::create("dist/island.bin").unwrap());
 for z in -512..=512 {for x in -512..=512 {
 let h=terrain_height(Vec2::new(x as f32,z as f32));
 f.write_all(&((h*100.).round() as i16).to_le_bytes()).unwrap();
 }}
 let mut o=std::fs::File::create("dist/trees.bin").unwrap();
 for t in stands(Vec2::ZERO){
 for n in [t.base.x,t.base.y,t.base.z,t.size,t.angle,t.breadth,t.kind as f32]{o.write_all(&n.to_le_bytes()).unwrap();}
 }
}
""",encoding='utf8')
subprocess.run(['cargo','run','--release','--manifest-path','bake/Cargo.toml'],check=True)
for p in Path('node_modules/three/build').glob('three.*.js'):
 if p.name in ['three.nodes.js','three.module.js','three.core.js','three.webgpu.js','three.tsl.js']:shutil.copy(p,out)
shutil.copy('node_modules/three/LICENSE',out/'THREE-LICENSE.txt')
for name in ['copse.png','mossy_rock.png','river_pebbles.png','grass_ground.png','breeze.ogg','brook.ogg','surf.ogg']:
 shutil.copy(Path('../assets')/name,out)
for p in Path('../assets').glob('*.mesh'):shutil.copy(p,out)
for p in [*Path('.').glob('*.js'),Path('index.html')]:
 if p.exists():shutil.copy(p,out)
