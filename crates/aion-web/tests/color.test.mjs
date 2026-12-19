import {test} from 'node:test'
import assert from 'node:assert/strict'
import {colorOutput} from '../web/color.mjs'

function surface() {
  const messages = [], draws = [], calls = []
  const canvas = {setAttribute() {}, remove() { calls.push('remove') }}
  const gl = {canvas:{
    width:640, height:360,
    ownerDocument:{createElement:() => canvas},
    after(node) { assert.equal(node, canvas); calls.push('attach') }
  }, getExtension:() => ({})}
  const screen = {
    info:{transfer:'float-canvas'},
    close() { calls.push('close') },
    prepare:() => true,
    draw(source, width, height) {
      calls.push('transfer')
      assert.equal(source, gl.canvas)
      assert.deepEqual([width, height], [640, 360])
    },
    ready:async () => {}
  }
  let lose, probe = async () => screen
  const output = colorOutput(gl, (mode, reason) => messages.push([mode, reason]), () => {}, (node, lost) => {
    assert.equal(node, canvas)
    lose = lost
    return probe()
  })
  return {
    output, gl, screen, messages, calls, draws, canvas,
    draw:() => output.present(linear => draws.push(linear)),
    lose:message => lose(message),
    probe:fn => { probe = fn }
  }
}

test('SDR stays drawable when the screen, floating-point attachment or WebGPU probe refuses extended color', async () => {
  const h = surface()
  for (const args of [[false, false], [true, true], [true, false, false]]) {
    await h.output.select(...args)
    h.draw()
  }
  h.gl.getExtension = () => null
  await h.output.select(true, false)
  h.draw()
  h.gl.getExtension = () => ({})
  h.probe(async () => { throw Error('No device') })
  await h.output.select(true, false)
  h.draw()
  h.screen.info = {transfer:'readback', transferReason:'No float transfer'}
  h.probe(async () => h.screen)
  await h.output.select(true, false)
  h.draw()
  assert.deepEqual(h.draws, [false, false, false, false, false, false])
  assert.deepEqual(h.calls, ['close'])
  assert.ok(h.messages.every(([mode, reason]) => mode === 'SDR' && reason))
  assert.deepEqual(h.messages.at(-1), ['SDR', 'No float transfer'])
})

test('a successful probe reveals the second canvas only after submission and bounds GPU work', async () => {
  const h = surface()
  const completed = Promise.withResolvers()
  h.screen.ready = () => completed.promise
  await h.output.select(true, false)
  assert.ok(h.canvas.hidden)
  h.draw()
  assert.equal(h.output.ready(), false)
  assert.equal(h.canvas.hidden, false)
  assert.equal(h.messages.at(-1)[0], 'HDR')
  completed.resolve()
  await completed.promise
  assert.ok(h.output.ready())
  h.lose('Device lost')
  h.draw()
  assert.deepEqual(h.calls, ['attach', 'transfer', 'close', 'remove'])
  assert.deepEqual(h.draws, [true, false])
  assert.deepEqual(h.messages.at(-1), ['SDR', 'Device lost'])
})

test('a failed live transfer redraws in SDR inside the same callback', async () => {
  const h = surface()
  await h.output.select(true, false)
  h.screen.draw = () => { throw Error('Copy failed') }
  h.draw()
  assert.deepEqual(h.draws, [true, false])
  assert.deepEqual(h.messages.at(-1), ['SDR', 'Copy failed'])
  assert.deepEqual(h.calls, ['attach', 'close', 'remove'])
})

test('a retired color negotiation cannot replace the current surface', async () => {
  const h = surface()
  const pending = Promise.withResolvers()
  h.probe(() => pending.promise)
  const first = h.output.select(true, false)
  await h.output.select(false, false)
  pending.resolve(h.screen)
  await first
  h.draw()
  assert.deepEqual(h.calls, ['close'])
  assert.deepEqual(h.draws, [false])
})
