from pathlib import Path
from zipfile import ZipFile,ZIP_DEFLATED
import subprocess, tempfile, os
root=Path.cwd()
(root/'target').mkdir(exist_ok=True)
exe=root.parents[1]/'target/aarch64-pc-windows-msvc/release/artlab.exe'
out=root/'target/Nesos-Mira-Windows-ARM64.zip'
with ZipFile(out,'w',ZIP_DEFLATED,compresslevel=5) as z:
 z.write(exe,'artlab.exe')
 for file in ['assets/artlab/gouache.wgsl','assets/artlab/mira/mira.glb','assets/artlab/house/house.glb']:
  z.write(file)
 z.write('tools/artlab/mira/mpfb/LICENSE.ASSETS.md','MakeHuman-CC0.md')
 z.writestr('Start Mira.cmd','@echo off\r\ncd /d "%~dp0"\r\nset "WGPU_BACKEND=vulkan"\r\nartlab.exe --together --focus --smile --angle -0.19 --rise 0.045 --inspect\r\nif errorlevel 1 pause\r\n')
 z.writestr('README.txt','Windows ARM64 study. Extract everything and run Start Mira.cmd. Arrow keys orbit, Space changes expression, 1 and 2 change lighting, R resets, Esc exits. F switches between portrait and full figure. This standalone study uses the MakeHuman base and does not include Humanoit character files.')
with tempfile.TemporaryDirectory() as tmp:
 with ZipFile(out) as z:z.extractall(tmp)
 with open(root/'target/package-mira.log','w') as log:
  subprocess.run([str(Path(tmp)/'artlab.exe'),'--together','--focus','--smile','--angle','-0.19','--rise','0.045','--out','proof.png'],cwd=tmp,env=dict(os.environ,WGPU_BACKEND='vulkan'),stdout=log,stderr=subprocess.STDOUT,check=True,timeout=75)
 proof=Path(tmp)/'proof.png'
 assert proof.stat().st_size>100000
 (root/'docs/sea-remembers/artlab/mira-v3.png').write_bytes(proof.read_bytes())
print(out,out.stat().st_size)
