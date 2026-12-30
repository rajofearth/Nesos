import { chromium } from '../../../target/ref-humanoit/node_modules/playwright-core/index.mjs'
import { mkdir, writeFile, readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join } from 'node:path'
const browser = await chromium.launch({
  channel: 'msedge',
  headless: true,
  args: [
    '--ignore-gpu-blocklist',
    '--enable-unsafe-swiftshader',
    '--use-angle=swiftshader',
  ],
})
try {
  const p = await browser.newPage({
    viewport: { width: 920, height: 680 },
    acceptDownloads: true,
  })
  // The preset bakes its graphic into a shader. Keep the cotton and seams,
  // but omit the ink in this review session without modifying the checkout.
  if (process.argv.includes('--plain'))
    await p.route('**/night/tourTee-print.js*', async (route) => {
      const response = await route.fetch()
      const source = await response.text()
      const body = source.replace(
        'g_tourPrintSet={value:!!ink}',
        'g_tourPrintSet={value:false}',
      )
      if (source === body) throw Error('Tour tee shader has changed')
      await route.fulfill({ response, body })
    })
  p.on('pageerror', (e) => console.log('error', e.message))
  p.on('console', (m) => {
    if (m.type() === 'error') console.log(m.text().slice(0, 250))
  })
  await p.goto(
    'http://127.0.0.1:5848/editor.html?qa=1&preset=asian&motion=off&tab=Body',
    { waitUntil: 'domcontentloaded' },
  )
  p.on('response', (r) => {
    if (r.status() >= 400) console.log(r.status(), r.url())
  })
  await p.waitForFunction(
    () =>
      window.forma &&
      !forma.loading &&
      document.documentElement.dataset.ready === 'true',
    null,
    { timeout: 240000 },
  )
  const root = join(homedir(), 'Humanoit', 'Mira')
  const version = process.argv[2] || 'Tide'
  if (!/^[a-z0-9_-]+$/i.test(version))
    throw Error('Use a project name without a path or extension')
  await mkdir(root, { recursive: true })
  if (process.argv.includes('--fit')) await fit(p, root, version)
  if (!process.argv.includes('--fit') || process.argv.includes('--orbit'))
    await orbit(p, root, version)
} finally {
  await browser.close()
}

async function fit(p, root, version) {
  const path = join(root, version + '.humanoit')
  await p.exposeFunction('saveProof', async (bytes) =>
    writeFile(path, Buffer.from(bytes, 'base64'), { flag: 'wx' }),
  )
  await p.evaluate(async () => {
    const ctx = window.forma
    const { runEditorCommand } = await import('/src/automation/editor.js')
    const call = (name, input) =>
      runEditorCommand(ctx, 'control', 'humanoit_' + name, input, {
        files: true,
      })
    const inspect = await call('inspect', {})
    if (inspect.busy) throw Error('Editor busy')
    const { addGarmentPreset } = await import('/src/clothing/atelier.js')
    ctx.edit(
      (s) => {
        s.name = 'Mira tide'
        s.globalScale = 0.926
        s.pose = 'contrapposto'
        s.head.scale = 1.218
        Object.assign(s.head.values, {
          eyeSpace: -14,
          eyeOpen: -19,
          eyeSize: 9,
          eyeTilt: 6,
          browArch: -15,
          browHeight: 14,
          noseLength: -32,
          noseWidth: -24,
          noseDepth: -17,
          bridge: -20,
          tipAngle: 9,
          cheekVolume: 71,
          cheekbone: 13,
          chinLength: -57,
          chinWidth: -53,
          faceWidth: 22,
          forehead: 14,
          jawWidth: -65,
          jawHeight: 52,
          cornerLift: 17,
          cheekHeight: 14,
          mouthWidth: 4,
          lowerLip: 5,
        })
        Object.assign(s.look, {
          skin: '#cc8866',
          skinFreckles: 100,
          skinFlush: 68,
          eyeColor: '#60371e',
          browColor: '#34241e',
          browDensity: 100,
          browLength: 32,
          hairColor: '#38231d',
          showHair: true,
          clothing: true,
          top: '#c67657',
          shorts: '#43576a',
          light: 'day',
        })
        s.head.expression = { smile: 0.14 }
        s.wardrobe.items.find((i) => i.type === 'sandTop').visible = false
        const shorts = s.wardrobe.items.find((i) => i.type === 'sandShorts')
        for (const r of Object.values(shorts.regions))
          r.material.color = '#425970'
        shorts.regions.whole.fit.offset = 7
        shorts.regions.whole.fit.length = 184
        shorts.regions.whole.fit.ease = 14
        shorts.regions.waistband.fit.height = 62
        addGarmentPreset(s, 'tourTee')
        addGarmentPreset(s, 'highTops')
        const top = s.wardrobe.items.find((i) => i.type === 'tourTee')
        const shoes = s.wardrobe.items.find((i) => i.type === 'highTops')
        for (const [k, r] of Object.entries(top.regions))
          r.material.color = ['trim', 'collar'].includes(k)
            ? '#b86145'
            : '#cd7857'
        for (const [k, r] of Object.entries(shoes.regions))
          if (['whole', 'canvas', 'tongue', 'piping'].includes(k))
            r.material.color = '#684335'
        top.regions.whole.fit.ease = 10
        top.regions.whole.fit.length = 106
        top.regions.sleeves.fit.length = 90
      },
      'commit',
      { panel: true },
    )
    const design = {
      family: 'bob',
      part: 30,
      fringe: 'open',
      tuck: 'right',
      ends: [-151, -142],
      backEnd: -161,
      lift: 34,
      wave: 20,
      period: 123,
      spread: 39,
      variation: 0.78,
      turnIn: 7,
      curl: {
        preset: 'beach',
        radius: 10,
        pitch: 122,
        start: 0.17,
        variation: 0.55,
        roll: 16,
      },
      frizz: 31,
      gloss: 26,
      color: '#39251e',
      rootColor: '#281916',
      accent: '#815139',
      front: [
        [55, -91, 92],
        [0, -113, 107],
        [-54, -138, 124],
        [-93, -112, 106],
      ],
    }
    const { proposal } = await call('design_hair', { design })
    await call('apply_hair_design', { proposal })
    ctx.edit((s) => {
      Object.assign(s.look.groom, { density: 11500, width: 98 })
    }, 'commit', { panel: true })
    const { bundle } = await import('/src/app/storage.js')
    const bytes = await bundle(ctx.snapshot(true))
    const data = await new Promise((resolve) => {
      let r = new FileReader()
      r.onload = () => resolve(r.result.split(',')[1])
      r.readAsDataURL(new Blob([bytes]))
    })
    await window.saveProof(data)
  })
  console.log('Saved', path)
}

async function orbit(p, root, version) {
  const out = join(
    root,
    version + (process.argv.includes('--plain') ? '-plain' : '') + '-views',
  )
  await mkdir(out, { recursive: true })
  const data = await readFile(join(root, version + '.humanoit'))
  await p.exposeFunction('saveView', async (name, bytes) => {
    if (!/^(body|face)-[0-7]\.png$/.test(name))
      throw Error('Unexpected capture name')
    await writeFile(join(out, name), Buffer.from(bytes, 'base64'))
    console.log('saved', name)
  })
  await p.evaluate(async (data) => {
    const ctx = window.forma
    await ctx.importDocument(
      new File(
        [Uint8Array.from(atob(data), (c) => c.charCodeAt(0))],
        'Mira.humanoit',
      ),
    )
    if (!ctx.s.name.startsWith('Mira')) throw Error('Project reload failed')
    const { photo } = await import('/src/app/photo.js')
    const { stage } = ctx,
      { renderer, orbit } = stage
    ctx.view.stop()
    stage.setProjection(true)
    for (const kind of ['face', 'body']) {
      const span = kind === 'face' ? 0.445 : 1.86
      ctx.view.focus(kind === 'face' ? 'head' : 'full', 'front', false)
      const center = orbit.target.clone()
      if (kind === 'face') center.y += 0.018
      const { camera } = stage
      const distance = span / (2 * Math.tan((camera.fov * Math.PI) / 360))
      const width = kind === 'face' ? 600 : 384,
        height = kind === 'face' ? 600 : 700
      renderer.setDrawingBufferSize(width, height, 1)
      camera.aspect = width / height
      camera.up.set(0, 1, 0)
      for (let i = 0; i < 8; i++) {
        const a = (i * Math.PI) / 4
        orbit.target.copy(center)
        camera.position
          .set(Math.sin(a), 0, Math.cos(a))
          .multiplyScalar(distance)
          .add(center)
        orbit.update()
        const png = photo(ctx, Infinity, false, false).toDataURL('image/png')
        await window.saveView(kind + '-' + i + '.png', png.split(',')[1])
      }
    }
  }, data.toString('base64'))
}
