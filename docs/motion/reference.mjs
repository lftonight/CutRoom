// Documentation fixture only. Node 20+, no dependencies, no network.
// Run from any directory. --rgba writes a headerless stream to stdout.
import { readFileSync } from 'node:fs'
import { strict as assert } from 'node:assert'
import { once } from 'node:events'
const input = JSON.parse(readFileSync(new URL('./pulse.scene.json', import.meta.url), 'utf8'))
const fields = ['x', 'y', 'rx', 'ry', 'hole']
function validate(scene) {
  assert.equal(scene.schemaVersion, 1)
  assert.equal(scene.id, 'intro-orbit')
  assert.deepEqual([scene.width, scene.height, scene.durationFrames], [1920, 1080, 120])
  assert.deepEqual(scene.fps, {num: 30, den: 1})
  assert.equal(scene.background, '#FAFAF9')
  assert.equal(scene.layers.length, 1)
  const layer = scene.layers[0]
  assert.equal(layer.type, 'ring')
  assert.equal(layer.id, 'dot')
  assert.equal(layer.keys[0].frame, 0)
  const ids = new Set()
  let last = -1
  for (const k of layer.keys) {
    assert.ok(typeof k.id === 'string' && k.id.length && !ids.has(k.id))
    ids.add(k.id)
    assert.ok(Number.isInteger(k.frame) && k.frame > last && k.frame < scene.durationFrames)
    last = k.frame
    assert.ok(['hold', 'linear', 'smoothstep'].includes(k.ease))
    assert.ok(fields.every(p => Number.isFinite(k[p])))
    assert.ok(k.hole >= 0 && k.hole < 1 && k.rx > 0 && k.ry > 0)
    assert.ok(k.rgb.length === 3 && k.rgb.every(v => Number.isInteger(v) && v >= 0 && v <= 255))
  }
}
function evaluate(scene, f) {
  assert.ok(Number.isInteger(f) && f >= 0 && f < scene.durationFrames)
  const keys = scene.layers[0].keys
  const j = keys.findLastIndex(k => k.frame <= f)
  const a = keys[j], b = keys[j + 1] ?? a
  const t = b === a ? 0 : (f - a.frame) / (b.frame - a.frame)
  const u = a.ease === 'hold' ? 0 : a.ease === 'linear' ? t : t*t*(3-2*t)
  const mix = (x, y) => x + u*(y-x)
  const out = {rgb: a.rgb.map((v,i) => Math.round(mix(v,b.rgb[i])))}
  for (const p of fields) out[p] = mix(a[p], b[p])
  return out
}
// A deliberately small reference for a single atomic edit to a single scene.
const op = {op:'set_key_value', layer_id:'dot', key_id:'d', field:'x', value:1300}
function apply(state, expected, ops) {
  assert.equal(state.rev, expected, 'REV_CONFLICT')
  const next = structuredClone(state)
  assert.ok(ops.length > 0)
  for (const x of ops) {
    assert.ok(x.op === 'set_key_value' && fields.includes(x.field))
    const layer = next.scene.layers.find(l => l.id === x.layer_id)
    assert.ok(layer, 'MISSING_LAYER')
    const k = layer.keys.find(k => k.id === x.key_id)
    assert.ok(k, 'MISSING_KEY')
    k[x.field] = x.value
  }
  validate(next.scene)
  next.rev++
  return next
}
validate(input)
const original = {rev:7, scene:input}
const changed = apply(original, 7, [op])
assert.equal(changed.rev, 8)
assert.equal(evaluate(input, 0).hole, .36)
assert.equal(evaluate(input, 37).rx, 89.5)
assert.deepEqual(evaluate(input, 45).rgb, [14,115,241])
assert.equal(evaluate(input, 90).x, 1540)
assert.equal(evaluate(changed.scene, 119).x, 1300)
assert.throws(() => evaluate(input, 120))
assert.throws(() => apply(changed, 7, [op]), /REV_CONFLICT/)
assert.throws(() => apply(original, 7, [op, {...op, key_id:'missing'}]), /MISSING_KEY/)
assert.throws(() => apply(original, 7, [{...op, field:'rx', value:-1}]))
assert.equal(evaluate(original.scene,119).x,1540)
const expected = Array.from({length:120}, (_,f) => evaluate(input, f))
let dirty = []
for (let i=0; i<120; i++) {
  const f = i*37 % 120
  assert.deepEqual(evaluate(input, f), expected[f])
  if (evaluate(changed.scene,f).x !== expected[f].x) dirty.push(f)
}
assert.deepEqual(dirty.sort((a,b)=>a-b), Array.from({length:74},(_,i)=>i+46))
assert.equal([4,8,20,36,52,60,66,74].at(-1)*30, 2220)
assert.equal((14.125-14)*48000, 6000)
assert.equal((14.875-14.75)*48000, 6000)
assert.equal(74*48000,3552000)
// Pixel reference: opaque, sRGB, 1920x1080. The pixel centres are x+.5, y+.5.
function draw(f) {
  const buf = Buffer.allocUnsafe(1920*1080*4)
  buf.fill(Buffer.from([250,250,249,255]))
  const l = Math.max(0,Math.floor(f.x-f.rx)), r = Math.min(1920,Math.ceil(f.x+f.rx))
  const t = Math.max(0,Math.floor(f.y-f.ry)), b = Math.min(1080,Math.ceil(f.y+f.ry))
  for(let y=t;y<b;y++) for(let x=l;x<r;x++) {
    const d = ((x+.5-f.x)/f.rx)**2 + ((y+.5-f.y)/f.ry)**2
    if(d > 1 || d < f.hole*f.hole) continue
    const p = (y*1920+x)*4
    buf[p] = f.rgb[0]
    buf[p+1] = f.rgb[1]
    buf[p+2] = f.rgb[2]
  }
  return buf
}
const px = (buf,x,y) => [...buf.subarray(4*(1920*y+x),4*(1920*y+x)+3)]
assert.deepEqual(px(draw(expected[0]),960,490), [250,250,249])
assert.deepEqual(px(draw(expected[45]),960,530), [14,115,241])
assert.deepEqual(px(draw(expected[119]),1540,740), [14,115,241])
assert.deepEqual(px(draw(evaluate(changed.scene,119)),1300,740), [14,115,241])
if (process.argv.includes('--rgba')) {
  assert.ok(!process.stdout.isTTY, 'Pipe raw frames to an encoder')
  const scene = process.argv.includes('--after') ? changed.scene : input
  for (let f=0; f<scene.durationFrames; f++) {
    if (!process.stdout.write(draw(evaluate(scene,f)))) await once(process.stdout,'drain')
  }
} else {
  console.log('PASS | 120 random seeks | [46,120) changed | revision 7 -> 8 | 6000 samples')
}
