import {test} from 'node:test'
import assert from 'node:assert/strict'
import {bindControls, sound} from '../web/controls.mjs'

function fire(target, type, fields) {
  const event = new Event(type, {cancelable:true})
  Object.defineProperty(event, 'timeStamp', {value:1})
  target.dispatchEvent(Object.assign(event, fields))
  return event.defaultPrevented
}

function devices() {
  const target = new EventTarget(), node = new EventTarget()
  const events = [], messages = [], pads = []
  target.navigator = {getGamepads:() => pads}
  node.setPointerCapture = id => { node.capture = id }
  node.hasPointerCapture = id => node.capture === id
  node.releasePointerCapture = () => { node.capture = null }
  node.classList = {
    toggle(name, value) { node[name] = value },
    remove(name) { node[name] = false }
  }
  const inputs = bindControls([{node, code:'ArrowLeft', keys:['ArrowLeft', 'KeyA']}], {
    send:event => { events.push(event); return true },
    toggle:() => events.push('switch'),
    audio:{clear() {}},
    devices:message => messages.push(message)
  }, target)
  return {target, node, events, inputs, pads, messages}
}

test('the display key consumes one press, ignores repeat and leaves browser shortcuts alone', () => {
  const {target, events} = devices()
  assert.ok(fire(target, 'keydown', {code:'F8'}))
  assert.ok(fire(target, 'keydown', {code:'F8', repeat:true}))
  assert.ok(fire(target, 'keyup', {code:'F8'}))
  assert.equal(fire(target, 'keydown', {code:'F8', ctrlKey:true}), false)
  assert.equal(fire(target, 'keydown', {code:'KeyA', metaKey:true}), false)
  assert.equal(fire(target, 'keydown', {code:'KeyB'}), false)
  fire(target, 'keydown', {code:'F8'})
  assert.deepEqual(events, ['switch', 'switch'])
})

test('a keyboard release cannot cancel a held touch and focus reset releases pointer capture', () => {
  const {target, node, events, inputs} = devices()
  fire(target, 'keydown', {code:'ArrowLeft'})
  fire(node, 'pointerdown', {pointerId:3, button:0})
  fire(target, 'keyup', {code:'ArrowLeft'})
  assert.equal(node.held, true)
  fire(node, 'pointercancel', {pointerId:3})
  assert.equal(node.held, false)
  assert.deepEqual(events, [
    {type:'key', code:'ArrowLeft', down:true, timeUs:1000, cancel:false},
    {type:'key', code:'ArrowLeft', down:false, timeUs:1000, cancel:true}
  ])
  fire(node, 'pointerdown', {pointerId:7, button:0})
  inputs.clear()
  assert.equal(node.capture, null)
  assert.equal(node.held, false)
  fire(node, 'pointerup', {pointerId:7})
  assert.equal(events.length, 3)
  fire(node, 'click', {detail:0})
  assert.deepEqual(events.slice(3).map(e => e.down), [true, false])
})

test('controller samples use a fresh connection after reset and report blocked access', () => {
  const {target, inputs, pads, messages, events} = devices()
  pads.push({id:'Pad', mapping:'standard', axes:[.25, .5], buttons:[{pressed:true}]})
  const poll = time => inputs.poll(time, event => events.push(event))
  poll(10)
  poll(11)
  inputs.clear()
  poll(12)
  target.navigator.getGamepads = () => { throw Error() }
  poll(13)
  assert.deepEqual(events.map(e => [e.type, e.timeUs]), [['connected', 10], ['connected', 12], ['disconnected', 13]])
  assert.equal(events[0].buttons, 1)
  assert.match(messages.at(-1), /blocked/)
})

test('optional sound activates on request and releases outstanding tones on pause', async () => {
  const changes = [], played = []
  const note = [{tones:[{hz:420, endHz:630, delayMs:0, ms:10, gain:.2}]}]
  const param = {setValueAtTime() {}, linearRampToValueAtTime() {}}
  class Context {
    currentTime = 1
    async resume() {}
    createGain() { return {gain:param, connect() {}, disconnect() { played.push('clear') }} }
    createOscillator() {
      return {frequency:param, connect() {}, start() { played.push('start') }, stop() { played.push('stop') }}
    }
  }
  const update = (on, reason) => changes.push([on, reason])
  const audio = sound(update, Context)
  audio.play(note)
  await audio.toggle()
  audio.play(note)
  audio.clear()
  assert.deepEqual(played, ['start', 'stop', 'clear'])
  assert.equal(changes[0][0], true)
  sound(update, null)
  assert.match(changes.at(-1)[1], /unavailable/)
})
