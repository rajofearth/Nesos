import threading,http.server,os
from pathlib import Path
from playwright.sync_api import sync_playwright
os.chdir(Path(__file__).parent/'dist')
class Quiet(http.server.SimpleHTTPRequestHandler):
 def log_message(self,*a):pass
s=http.server.ThreadingHTTPServer(('127.0.0.1',0),Quiet)
threading.Thread(target=s.serve_forever,daemon=True).start()
with sync_playwright() as p:
 b=p.chromium.launch(executable_path=os.environ['LOCALAPPDATA']+'/imput/Helium/Application/chrome.exe',args=['--enable-unsafe-webgpu'])
 t=b.new_page(viewport={'width':960,'height':600})
 errors=[]
 t.on('pageerror',lambda e:errors.append(str(e)))
 t.on('console',lambda m:errors.append(m.text[:500]) if m.type=='error' else None)
 t.goto(os.getenv('PLAY_URL',f'http://127.0.0.1:{s.server_port}/'),timeout=90000)
 t.wait_for_selector('canvas[data-backend]',timeout=90000)
 t.wait_for_timeout(1800)
 print(errors[:3],t.locator('output').text_content(),flush=True)
 assert t.locator('canvas').get_attribute('data-backend')=='webgpu'
 for k in '12467':
  t.keyboard.press(k);t.wait_for_timeout(650);t.screenshot(path='../../target/three'+k+'.jpg')
 t.keyboard.press('2')
 t.mouse.move(360,300); t.mouse.down(); t.mouse.move(420,310); t.mouse.up()
 t.keyboard.down('w'); t.wait_for_timeout(1000); t.keyboard.up('w')
 print('river RAF',t.evaluate('''async()=>{const start=performance.now();let n=0;while(performance.now()-start<3000){await new Promise(requestAnimationFrame);n++}return n*1000/(performance.now()-start)}'''))
 print(errors[:3]);assert not errors
