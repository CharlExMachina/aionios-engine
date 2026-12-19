import {test} from 'node:test'
import assert from 'node:assert/strict'
import {drive, preference} from '../web/display.mjs'

const resolve = on => ({requested:on ? 'on' : 'off', active:{delivery:'managed'}})

test('unset is Off, explicit choices stay per app, and only the newest change is configured', () => {
  const table = new Map(), applied = []
  const read = id => preference(id, on => {
    applied.push(on)
    return resolve(on)
  }, () => ({
    getItem:key => table.get(key) ?? null,
    setItem:(key, value) => table.set(key, value)
  }))
  const settings = read('play')
  assert.equal(settings.on, false)
  assert.equal(table.size, 0)
  settings.toggle()
  assert.equal(settings.pending, true)
  settings.toggle()
  assert.equal(settings.pending, false)
  assert.equal(settings.apply().active.delivery, 'managed')
  assert.deepEqual(applied, [false])
  settings.toggle()
  assert.equal(settings.apply().requested, 'on')
  assert.equal(read('play').on, true)
  assert.equal(read('run').on, false)
  settings.toggle()
  assert.equal(table.get('aionios.play.vsync'), 'off')
})

test('blocked or unreadable preferences are preserved and a session choice still works', () => {
  let writes = 0
  for (const source of [
    () => { throw Error() },
    () => ({getItem:() => 'other', setItem:() => writes++})
  ]) {
    const settings = preference('play', resolve, source)
    assert.ok(settings.warning)
    assert.equal(settings.on, false)
    settings.toggle()
    assert.equal(settings.apply().requested, 'on')
  }
  assert.equal(writes, 0)
  const settings = preference('play', resolve, () => ({getItem:() => 'on', setItem() { throw Error() }}))
  settings.toggle()
  assert.equal(settings.apply().requested, 'off')
  assert.match(settings.warning, /could not save/)
})

function host() {
  const queued = new Map(), frames = [], events = [], faults = []
  const state = {
    tick:0, epoch:0, paused:false, changed:false, phase:'live', path:'preferred', accepted:true, events:[]
  }
  let seq = 0, now = 0
  const clock = {
    request(callback) {
      assert.equal(queued.size, 0)
      queued.set(seq, callback)
      return seq++
    },
    cancel:id => queued.delete(id),
    now:() => now
  }
  function step(time) {
    now = time
    const [id, callback] = [...queued][0]
    queued.delete(id)
    callback()
    return callback
  }
  const reply = change => ({...Object.assign(state, change)})
  const scene = {
    advance(time) { events.push(['advance', time]); return reply({}) },
    frame(view) { return {...view, epoch:state.epoch, tick:state.tick} },
    input(time, event) { events.push(['input', time, event]); return reply({}) },
    suspend(time, stamp) { events.push(['suspend', time, stamp]); return reply({}) },
    focus(time) { events.push(['focus', time]); return reply({}) },
    lost(time, epoch) {
      events.push(['lost', epoch])
      return reply({epoch:epoch + 1, phase:state.path === 'inspectOnly' ? 'inspectOnly' : 'waitingForFrame'})
    },
    ready(epoch, tick) {
      events.push(['ready', epoch, tick])
      return reply({phase:'waitingForResume'})
    },
    resume(epoch, time) { events.push(['resume', epoch, time]); return reply({phase:'live'}) }
  }
  const controls = {clear() {}, poll() {}, play() {}}
  const surface = {
    view:() => ({width:640, height:360}),
    ready:() => true,
    submit(frame) { frames.push(frame); return true },
    status() {}, configure() {},
    started() { events.push(['started']) },
    release() { events.push(['release']) },
    restore(path) { events.push(['restore', path]) },
    fail(error) { faults.push(error) }
  }
  const display = drive(scene, controls, surface, clock)
  return {state, scene, frames, events, display, step, queued, surface, faults}
}

test('one callback consumes a changed scene, coalescing redraws while the GPU is busy', () => {
  const {display, step, state, surface, queued, frames, faults} = host()
  for (let n = 0; n < 10; n++) display.redraw()
  const duplicate = step(1)
  duplicate()
  step(2)
  assert.equal(frames.length, 1)
  surface.ready = () => false
  for (const tick of [3, 6, 9]) {
    state.tick = tick
    display.redraw()
    step(tick)
  }
  surface.ready = () => true
  state.tick = 15
  step(15)
  assert.deepEqual(frames.map(f => [f.tick, f.full]), [[0, true], [15, false]])
  assert.equal(queued.size, 1)
  assert.deepEqual(faults, [])
})

test('a slow first draw cannot put the game into a stall pause before play', () => {
  const {display, step, surface, events, frames} = host()
  step(1)
  surface.ready = () => false
  step(500000)
  assert.equal(display.input({type:'key'}), false)
  assert.equal(frames.length, 1)
  assert.deepEqual(events, [['focus', 0]])
  surface.ready = () => true
  step(700000)
  assert.deepEqual(events, [['focus', 0], ['started'], ['advance', 700000]])
})

test('hiding cancels input and callbacks, and showing reanchors the clock without catch-up frames', () => {
  const {display, step, queued, frames, events} = host()
  step(0)
  step(1)
  const stale = [...queued.values()][0]
  display.visible(false, 1)
  assert.equal(display.input({type:'key'}), false)
  display.redraw()
  assert.equal(queued.size, 0)
  display.visible(true)
  stale()
  step(2)
  assert.deepEqual(events, [['focus', 0], ['started'], ['advance', 1], ['suspend', 1, 1], ['focus', 1], ['advance', 2]])
  assert.equal(frames.length, 2)
})

test('a restored context needs a visible full frame at the sealed tick and an explicit resume', () => {
  const {display, step, state, surface, queued, events, frames, faults} = host()
  step(0)
  state.tick = 27
  state.paused = true
  step(1)
  state.path = 'reduced'
  display.lost()
  display.lost()
  assert.equal(queued.size, 0)
  display.visible(false)
  display.restored()
  display.resume()
  assert.equal(queued.size, 0)
  display.visible(true)
  const submit = surface.submit
  surface.submit = () => false
  step(2)
  assert.equal(state.phase, 'waitingForFrame')
  surface.submit = submit
  step(3)
  assert.deepEqual(frames.at(-1), {width:640, height:360, tick:27, epoch:1, full:true})
  surface.ready = () => false
  step(4)
  display.resume()
  assert.equal(state.phase, 'waitingForFrame')
  surface.ready = () => true
  step(5)
  assert.equal(queued.size, 0)
  assert.equal(display.input({type:'key'}), false)
  display.resume()
  display.resume()
  assert.equal(state.paused, true)
  assert.deepEqual(events.slice(3), [
    ['lost', 0], ['release'], ['suspend', 1, 1], ['restore', 'reduced'],
    ['focus', 1], ['ready', 1, 27], ['resume', 1, 5]
  ])
  assert.deepEqual(faults, [])
})

test('a hidden recovery frame cannot authorize resume after showing a different surface', () => {
  const h = host()
  h.display.lost()
  h.display.restored()
  h.step(1)
  const stale = [...h.queued.values()][0]
  h.display.visible(false)
  h.display.visible(true)
  stale()
  h.step(2)
  assert.equal(h.state.phase, 'waitingForFrame')
  assert.equal(h.frames.length, 2)
  h.step(3)
  assert.equal(h.state.phase, 'waitingForResume')
})

test('inspection-only loss parks the driver and a mismatched frame cannot resume play', () => {
  const h = host()
  h.state.path = 'inspectOnly'
  h.display.lost()
  h.display.restored()
  h.display.resume()
  assert.equal(h.queued.size, 0)
  assert.equal(h.frames.length, 0)
  const stale = host()
  stale.display.lost()
  stale.display.restored()
  stale.scene.frame = () => ({epoch:0, tick:0})
  stale.step(1)
  assert.match(stale.faults[0].message, /Stale scene/)
  assert.equal(stale.frames.length, 0)
  assert.equal(stale.queued.size, 0)
})
