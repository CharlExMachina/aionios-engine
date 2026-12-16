// Exercise only the public browser entry, using synthetic Web API samples.
// No window, game, network or JavaScript dependencies needed.
import assert from 'node:assert/strict'
import test from 'node:test'
import * as web from '../web/input.mjs'

function pad(id, x = 0, pressed = [], y = 0) {
  return {id, connected: true, mapping: 'standard', axes: [x, y],
    buttons: Array.from({length: 16}, (_, i) => ({pressed: pressed.includes(i)}))}
}

test('one sparse slot reports a connection, changed controls and disconnect at poll time', () => {
  const source = [null, pad('pad', -.25, [0, 9, 15], .5)]
  const gamepads = new web.BrowserGamepads({navigator: {getGamepads: () => source}})
  const events = []
  const read = time => gamepads.poll(time, event => events.push(event))
  read(1000)
  assert.equal(gamepads.connected, 1)
  read(2000)
  source[1].axes[0] = .75
  source[1].buttons[0].pressed = false
  read(3000)
  source[1].connected = false
  read(4000)
  read(5000)
  assert.equal(gamepads.connected, 0)
  assert.deepEqual(events, [
    {type:'connected', slot:1, timeUs:1000, x:-.25, y:.5, buttons:33281},
    {type:'changed', slot:1, timeUs:3000, x:.75, y:.5, buttons:33280},
    {type:'disconnected', slot:1, timeUs:4000}
  ])
})

test('blocked access cancels old slots once and allows a fresh connection after recovery', () => {
  const navigator = {}
  const pads = new web.BrowserGamepads({navigator})
  const events = []
  const read = t => pads.poll(t, e => events.push(e.type))
  read(1)
  assert.equal(pads.access, 'unavailable')
  const connected = () => [pad('a', 1, [0])]
  navigator.getGamepads = connected
  read(2)
  navigator.getGamepads = () => { throw new DOMException('Denied', 'SecurityError') }
  read(3)
  read(4)
  assert.equal(pads.access, 'blocked')
  assert.equal(pads.connected, 0)
  navigator.getGamepads = connected
  read(5)
  assert.equal(pads.access, 'available')
  assert.deepEqual(events, ['connected', 'disconnected', 'connected'])
})

test('a new device in the same slot cancels the old hold before reconnecting', () => {
  const source = [pad('a', 1, [0]), pad('b'), pad('outside the game limit')]
  const pads = new web.BrowserGamepads({slots:2, navigator:{getGamepads: () => source}})
  const events = []
  const read = t => pads.poll(t, e => events.push([e.type, e.slot]))
  read(1)
  source[0] = pad('c', 1, [0])
  read(2)
  source[0].mapping = ''
  read(3)
  assert.equal(pads.unsupported, 1)
  assert.equal(pads.connected, 1)
  assert.deepEqual(events, [
    ['connected', 0], ['connected', 1], ['disconnected', 0], ['connected', 0], ['disconnected', 0]
  ])
})

test('an unplug between polls still breaks ownership when the same model reuses the index', () => {
  const target = new EventTarget()
  const source = [pad('same model', 0, [0])]
  const pads = new web.BrowserGamepads({target, navigator:{getGamepads: () => source}})
  const seen = []
  const read = t => pads.poll(t, e => seen.push(e.type))
  read(5)
  target.dispatchEvent(Object.assign(new Event('gamepaddisconnected'), {gamepad:{index:0,id:'same model'}}))
  source[0] = pad('same model', 0, [0])
  read(10)
  assert.deepEqual(seen, ['connected', 'disconnected', 'connected'])
  pads.dispose()
  source[0].buttons[0].pressed = false
  read(11)
  assert.equal(seen.length, 3)
})

test('reset re-announces a held pad and reports one removed while suspended', () => {
  const source = [pad('a', .5), pad('b')]
  const pads = new web.BrowserGamepads({navigator:{getGamepads: () => source}})
  const seen = []
  pads.poll(0, () => {})
  pads.reset()
  source.pop()
  pads.poll(1, e => seen.push([e.type,e.slot]))
  pads.poll(2, e => seen.push([e.type,e.slot]))
  assert.deepEqual(seen, [['connected',0], ['disconnected',1]])
})

const send = (target, type, props = {}) => {
  const event = new Event(type, {cancelable:true})
  for (const [k,value] of Object.entries(props)) Object.defineProperty(event, k, {value})
  target.dispatchEvent(event)
  return event
}

test('a captured key ignores repeats and ends once even when a modifier or focus target changes', () => {
  const target = new EventTarget(), seen = []
  const keys = web.bindKeyboard({
    target,
    down(e, t) {
      if (e.code !== 'KeyQ' || e.ctrlKey) return false
      seen.push(['down', t])
      return true
    },
    up(e, t) { seen.push(['up', t]) }
  })
  const key = (type, code='KeyQ', more={}) => send(target, type, {code, timeStamp:1.25, ...more})
  assert(!key('keydown','KeyA').defaultPrevented)
  assert(key('keydown').defaultPrevented)
  assert(key('keydown','KeyQ',{repeat:true}).defaultPrevented)
  assert(key('keyup','KeyQ',{ctrlKey:true}).defaultPrevented)
  key('keyup')
  key('keydown')
  keys.reset()
  key('keydown','KeyQ',{repeat:true})
  key('keyup')
  keys.dispose()
  key('keydown')
  assert.deepEqual(seen, [['down',1250], ['up',1250], ['down',1250]])
})

test('pointer capture distinguishes lift from cancellation and tracks two controls independently', () => {
  const seen = []
  function button(label) {
    const node = new EventTarget()
    node.setPointerCapture = () => {}
    const binding = web.bindPointer(node, {
      down(e,t) { seen.push([label,e.pointerId,'down',t]) },
      up(e,t,cancel) { seen.push([label,e.pointerId,cancel?'cancel':'up',t]) }
    })
    return {binding, send:(type, id) => send(node, type, {button:0, pointerId:id, timeStamp:1})}
  }
  const a = button('a'), b = button('b')
  a.send('pointerdown', 1)
  a.send('pointerdown', 3)
  b.send('pointerdown', 2)
  b.send('pointercancel', 2)
  b.send('lostpointercapture', 2)
  a.send('pointerup', 1)
  b.send('pointerdown', 3)
  b.send('lostpointercapture', 3)
  b.send('pointerup', 3)
  a.binding.dispose()
  a.send('pointerdown', 1)
  assert.deepEqual(seen, [
    ['a',1,'down',1000],['b',2,'down',1000],['b',2,'cancel',1000],
    ['a',1,'up',1000],['b',3,'down',1000],['b',3,'cancel',1000]
  ])
})

test('a captured rail streams coalesced samples in order, reset releases capture silently', () => {
  const node = new EventTarget(), seen = []
  let capture = null
  node.setPointerCapture = id => { capture = id }
  node.hasPointerCapture = id => capture === id
  node.releasePointerCapture = id => {
    capture = null
    send(node, 'lostpointercapture', {pointerId:id})
  }
  const pointer = web.bindPointer(node, {
    accept:e => e.pointerId !== 3,
    down() { seen.push('press') },
    move(e,t) { seen.push([e.clientX,t]) },
    up() { seen.push('end') }
  })
  send(node, 'pointerdown', {button:0, pointerId:3})
  send(node, 'pointerdown', {button:0, pointerId:1})
  send(node, 'pointermove', {pointerId:2,clientX:100})
  send(node, 'pointermove', {pointerId:1,clientX:50,timeStamp:1.5,
    getCoalescedEvents: () => [{clientX:20,timeStamp:1},{clientX:40,timeStamp:1.2}]})
  pointer.reset()
  assert.equal(capture, null)
  send(node, 'pointerup', {pointerId:1})
  assert.deepEqual(seen,['press',[20,1000],[40,1200],[50,1500]])
})

test('focus loss uses event time, ignores return to the page and can be detached', () => {
  const win = new EventTarget(), seen = []
  win.document = new EventTarget()
  const dispose = web.onFocusLoss((e,t) => seen.push([e.type,t]), win)
  send(win, 'blur', {timeStamp:1})
  win.document.hidden = true
  send(win.document, 'visibilitychange', {timeStamp:1.25})
  win.document.hidden = false
  send(win.document, 'visibilitychange', {timeStamp:1.5})
  dispose()
  send(win, 'blur', {timeStamp:2})
  assert.deepEqual(seen,[['blur',1000],['visibilitychange',1250]])
})

test('clocks outside the document timebase fall back to observation time', () => {
  for (const timeStamp of [undefined, NaN, 0, -1, Infinity, 1724423400000]) {
    assert.equal(web.eventTimeUs({timeStamp}, 30_000), 30_000)
  }
  assert.equal(web.eventTimeUs({timeStamp:23.456}, 30_000), 23_456)
})
