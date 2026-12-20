import {test} from 'node:test'
import assert from 'node:assert/strict'
import {bindScene} from '../web/scene.mjs'
import {decodeImage, renderer} from '../web/render.mjs'

const encode = value => new TextEncoder().encode(JSON.stringify(value))

function packet(meta, ...parts) {
  const json = encode(meta)
  const align = n => Math.ceil(n / 4) * 4
  const size = [json, ...parts].reduce((n, part) => n + align(part.byteLength), 8)
  const bytes = new Uint8Array(size)
  const header = new DataView(bytes.buffer)
  header.setUint32(0, 2, true)
  header.setUint32(4, json.length, true)
  let offset = 8
  for (const part of [json, ...parts]) {
    bytes.set(new Uint8Array(part.buffer, part.byteOffset, part.byteLength), offset)
    offset += align(part.byteLength)
  }
  return bytes
}

function moduleFor(reply, output = 1024) {
  const memory = new WebAssembly.Memory({initial:1})
  let size
  return bindScene({
    memory,
    aion_input(length) {
      memory.grow(1)
      size = length
      return 8
    },
    aion_call(op) {
      const bytes = new Uint8Array(memory.buffer, 8, size)
      const args = op === 255 ? [...bytes] : JSON.parse(new TextDecoder().decode(bytes))
      const result = reply(op, args)
      memory.grow(1)
      new Uint8Array(memory.buffer, output, result.length).set(result)
      return result.length
    },
    aion_output() {
      memory.grow(1)
      return output
    }
  })
}

function vertices(...xs) {
  const data = new DataView(new ArrayBuffer(xs.length * 36))
  xs.forEach((x, i) => data.setFloat32(i * 36, x, true))
  return new Uint8Array(data.buffer)
}
const x = (bytes, vertex) => new DataView(bytes.buffer, bytes.byteOffset).getFloat32(vertex * 36, true)

const assets = packet({
  textures:[{mime:'image/png', bytes:3}],
  meshes:[{texture:0, vertices:3, joints:1, indices:3}, {texture:null, vertices:3, joints:0, indices:3}],
  controls:[], title:'Scène'
}, Uint8Array.of(8, 4, 2), vertices(1, 2, 3), new Uint8Array(60).fill(9), Uint32Array.of(0, 1, 2),
  vertices(7, 8, 9), Uint32Array.of(2, 1, 0))
const scene = {
  tick:7, epoch:1, camera:[1, 2, 3, 4],
  before:[{texture:0, count:1}], after:[{texture:0, count:2}],
  models:[{mesh:0, instance:4, joints:1, patches:[{start:1, count:1}]}],
  hud:{title:'Level 1', stats:'★ 4', hint:'Jump', banner:''}
}
const frame = packet(scene, new Uint8Array(48).fill(1), new Uint8Array(96).fill(2),
  new Float32Array(16).fill(3.5), new Float32Array(16).fill(-4), vertices(20))

function webgl() {
  const ARRAY_BUFFER = 0x8892, ELEMENT_ARRAY_BUFFER = 0x8893
  const live = new Set(), drawn = [], cleared = [], targets = new Map(), unbound = {attributes:[]}
  let array = unbound, color
  const bytes = data => typeof data === 'number' ? new Uint8Array(data)
    : new Uint8Array(data.buffer, data.byteOffset, data.byteLength).slice()
  const target = kind => kind === ELEMENT_ARRAY_BUFFER ? array.elements : targets.get(kind)
  function made(object) {
    live.add(object)
    return object
  }
  function memory(buffer) {
    assert.ok(live.has(buffer), 'a draw reads only live buffers')
    return new DataView(buffer.data.buffer)
  }
  const gl = {
    ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER, UNIFORM_BUFFER:0x8a11, TIMEOUT_EXPIRED:0x911b, WAIT_FAILED:0x911d,
    NO_ERROR:0, drawingBufferWidth:2, drawingBufferHeight:2,
    getShaderParameter:() => true, getProgramParameter:() => true, getError:() => 0, isContextLost:() => false,
    fenceSync:() => ({}), clientWaitSync:() => 0x911a, deleteSync() {},
    createBuffer:() => made({data:new Uint8Array(0)}),
    createVertexArray:() => made({attributes:[]}),
    deleteBuffer:object => live.delete(object),
    deleteVertexArray:object => live.delete(object),
    bindVertexArray(object) { array = object ?? unbound },
    bindBuffer(kind, buffer) {
      if (kind === ELEMENT_ARRAY_BUFFER) array.elements = buffer
      else targets.set(kind, buffer)
    },
    bindBufferBase(kind, index, buffer) { targets.set(kind, buffer) },
    bufferData(kind, data) { target(kind).data = bytes(data) },
    bufferSubData(kind, offset, data) {
      const into = target(kind).data, from = bytes(data)
      assert.ok(offset + from.length <= into.length, 'an upload stays inside its buffer')
      into.set(from, offset)
    },
    vertexAttribPointer(slot, size, type, normalized, stride, offset) {
      array.attributes[slot] = {buffer:targets.get(ARRAY_BUFFER), stride, offset}
    },
    clearColor(...rgba) { color = rgba },
    clear() { cleared.push(color) },
    drawArraysInstanced(mode, first, count, instances) { drawn.push(['sprites', instances]) },
    drawElements(mode, count) {
      assert.ok(live.has(array), 'a draw uses a live vertex array')
      const indices = memory(array.elements), {buffer, stride, offset} = array.attributes[0], data = memory(buffer)
      drawn.push(Array.from({length:count}, (_, i) =>
        data.getFloat32(indices.getUint32(i * 4, true) * stride + offset, true)))
    }
  }
  for (const method of [
    'createProgram', 'createShader', 'shaderSource', 'compileShader', 'attachShader', 'deleteShader',
    'linkProgram', 'getUniformLocation', 'uniformBlockBinding', 'getUniformBlockIndex', 'createTexture',
    'bindTexture', 'texImage2D', 'texParameteri', 'generateMipmap', 'enableVertexAttribArray',
    'vertexAttribDivisor', 'blendFuncSeparate', 'viewport', 'disable', 'enable', 'useProgram',
    'uniform1i', 'uniform4fv', 'uniformMatrix4fv'
  ]) gl[method] = () => ({})
  return {gl, drawn, cleared, live}
}

const actor = (instance, ...patches) => ({mesh:0, instance, patches})
const prop = instance => ({mesh:1, instance, patches:[]})

function session() {
  let reply, device = webgl()
  const game = moduleFor(op => op === 1 ? assets : reply)
  const config = game.open()
  let gpu = renderer(device.gl, config)
  return {
    get live() { return device.live.size },
    show(full, ...models) {
      const parts = []
      const meta = models.map(({mesh, instance, patches}) => {
        const joints = config.meshes[mesh].joints
        parts.push(new Float32Array(16), new Float32Array(16 * joints), ...patches.map(([, ...xs]) => vertices(...xs)))
        return {mesh, instance, joints, patches:patches.map(([start, ...xs]) => ({start, count:xs.length}))}
      })
      reply = packet({...scene, before:[], after:[], models:meta}, ...parts)
      const view = game.frame({full})
      const start = device.drawn.length
      assert.ok(gpu.submit(view, {present:draw => draw(false)}))
      return device.drawn.slice(start)
    },
    recover() {
      device = webgl()
      gpu = renderer(device.gl, config)
    }
  }
}

test('versioned sprites, poses, HUD and static assets survive memory growth at all three boundaries', async () => {
  const size = {width:640, height:360, full:true}
  for (const ptr of [1024, 1025]) {
    const game = moduleFor((op, args) => {
      if (op === 1) return assets
      assert.equal(op, 4)
      assert.deepEqual(args, size)
      return frame
    }, ptr)
    const config = game.open()
    const view = game.frame(size)
    assert.equal(config.title, 'Scène')
    assert.deepEqual([...new Uint8Array(await config.textures[0].arrayBuffer())], [8, 4, 2])
    assert.equal(x(config.meshes[0].verticesData, 2), 3)
    assert.equal(config.meshes[0].skinData[0], 9)
    assert.deepEqual([...new Uint32Array(config.meshes[0].indicesData.buffer)], [0, 1, 2])
    assert.equal(x(config.meshes[1].verticesData, 0), 7)
    assert.deepEqual([...new Uint32Array(config.meshes[1].indicesData.buffer)], [2, 1, 0])
    assert.equal(view.before[0].data.at(-1), 1)
    assert.equal(view.after[0].data[95], 2)
    assert.equal(view.models[0].instance, 4)
    assert.equal(view.models[0].transform[15], 3.5)
    assert.equal(view.models[0].palette[0], -4)
    assert.equal(x(view.models[0].patches[0].data, 0), 20)
    assert.deepEqual(view.hud, scene.hud)
  }
})

test('status calls marshal input times, epochs and sealed ticks separately from the display policy', () => {
  const calls = []
  const game = moduleFor((op, args) => {
    calls.push([op, args])
    return op === 255 ? encode({requested:args[0] ? 'on' : 'off'}) : packet({accepted:true})
  })
  const key = {type:'key', code:'KeyA', timeUs:42, down:true}
  assert.ok(game.input(50, key).accepted)
  game.advance(55)
  game.suspend(60, 56)
  game.focus(70)
  game.lost(72, 3)
  game.ready(4, 20)
  game.resume(4, 90)
  assert.equal(game.display(false).requested, 'off')
  assert.equal(game.display(true).requested, 'on')
  assert.deepEqual(calls, [
    [2, {now:50, event:key}], [3, {now:55}], [5, {now:60, timeUs:56}], [6, {now:70}],
    [7, {now:72, epoch:3}], [8, {epoch:4, tick:20}], [9, {now:90, epoch:4}], [255, [0]], [255, [1]]
  ])
})

test('a malformed packet cannot upload partial data or patch another model', () => {
  for (const version of [1, 3]) {
    const wrong = assets.slice()
    wrong[0] = version
    assert.throws(() => moduleFor(() => wrong).open(), /Unsupported scene packet/)
  }
  assert.throws(() => moduleFor(() => packet({error:'Invalid viewport'})).open(), /Invalid viewport/)
  const model = {mesh:0, instance:0, joints:1, patches:[]}
  for (const [bad, reason] of [
    [frame.slice(0, -1), /Invalid scene data length/],
    [packet({...scene, before:[], after:[], models:[{...model, joints:2}]}), /pose do not match/],
    [packet({...scene, before:[], after:[], models:[{...model, patches:[{start:3, count:1}]}]},
      new Float32Array(32)), /exceeds model bounds/],
    ...[undefined, -1, 1.5, '1', 2 ** 32].map(instance =>
      [packet({...scene, before:[], after:[], models:[{...model, instance}]}, new Float32Array(32)),
        /Invalid model instance/]),
    [packet({...scene, before:[], after:[], models:[model, model]}, new Float32Array(64)), /Invalid model instance/],
    [packet({...scene, after:[], before:[{texture:1, count:0}]}), /Missing sprite texture/],
    [new Uint8Array([...frame, 0]), /size mismatch/]
  ]) {
    const game = moduleFor(op => op === 1 ? assets : bad)
    game.open()
    assert.throws(() => game.frame({}), reason)
  }
})

test('a texture larger than device storage is scaled once at its original aspect ratio', async () => {
  let closed = 0
  const image = {width:4096, height:3072, close() { closed++ }}
  async function decode(source, options) {
    assert.equal(options.premultiplyAlpha, 'none')
    assert.equal(options.colorSpaceConversion, 'none')
    return source === image ? [options.resizeWidth, options.resizeHeight] : image
  }
  assert.equal(await decodeImage({}, 4096, decode), image)
  assert.equal(closed, 0)
  assert.deepEqual(await decodeImage({}, 2048, decode), [2048, 1536])
  assert.equal(closed, 1)
})

test('the WebGL submission draws both sprite layers around posed geometry and retires the fence once', () => {
  const game = moduleFor(op => op === 1 ? assets : frame)
  const config = game.open(), view = game.frame({})
  const {gl, drawn} = webgl()
  let finished = false, deleted = 0
  gl.clientWaitSync = (sync, flags, wait) => {
    assert.equal(wait, 0)
    return finished ? 0x911a : gl.TIMEOUT_EXPIRED
  }
  gl.deleteSync = () => deleted++
  const gpu = renderer(gl, config)
  assert.ok(gpu.ready())
  assert.ok(gpu.submit(view, {present:draw => draw(false)}))
  assert.deepEqual(drawn, [['sprites', 1], [1, 20, 3], ['sprites', 2]])
  assert.equal(gpu.ready(), false)
  assert.equal(deleted, 0)
  finished = true
  assert.ok(gpu.ready())
  assert.ok(gpu.ready())
  assert.equal(deleted, 1)
})

test('extended output clears to the linear SDR background and redraws the same poses', () => {
  const game = moduleFor(op => op === 1 ? assets : frame)
  const config = game.open(), view = game.frame({})
  const {gl, drawn, cleared} = webgl()
  assert.ok(renderer(gl, config).submit(view, {present(draw) { draw(true); draw(false) }}))
  assert.deepEqual(cleared.map(rgba => rgba.map(c => Math.round(c * 1e5) / 1e5)),
    [[.0044, .00598, .01739, 1], [.055, .07, .14, 1]])
  const layers = [['sprites', 1], [1, 20, 3], ['sprites', 2]]
  assert.deepEqual(drawn, [...layers, ...layers])
})

test('instances of one skinned mesh never see each other\'s pose in any draw order or later frame', () => {
  const play = session()
  assert.deepEqual(play.show(true, actor(1, [1, 20]), actor(2)), [[1, 20, 3], [1, 2, 3]])
  assert.deepEqual(play.show(false, actor(2), actor(1)), [[1, 2, 3], [1, 20, 3]])
  assert.deepEqual(play.show(false, actor(2, [2, 30]), actor(1, [0, 10])), [[1, 2, 30], [10, 20, 3]])
  assert.deepEqual(play.show(false, actor(1), actor(2)), [[10, 20, 3], [1, 2, 30]])
})

test('new and returning instances start from the clean mesh while shared meshes and memory stay bounded', () => {
  const play = session()
  const shared = play.live
  assert.deepEqual(play.show(true, prop(1), prop(2), actor(1)), [[9, 8, 7], [9, 8, 7], [1, 2, 3]])
  assert.equal(play.live, shared)
  play.show(false, actor(1, [1, 20]))
  const held = play.live
  for (let instance = 2; instance < 40; instance++)
    assert.deepEqual(play.show(false, actor(instance, [2, instance])), [[1, 2, instance]])
  assert.equal(play.live, held)
  assert.deepEqual(play.show(false, actor(1), actor(39)), [[1, 2, 3], [1, 2, 39]])
  assert.deepEqual(play.show(false, prop(1)), [[9, 8, 7]])
  assert.equal(play.live, shared)
})

test('full frames and graphics recovery rebuild every pose from the clean mesh', () => {
  const play = session()
  play.show(true, actor(1, [1, 20]))
  assert.deepEqual(play.show(true, actor(1, [0, 5])), [[5, 2, 3]])
  play.show(false, actor(1, [2, 6]), actor(2, [0, 8]))
  play.recover()
  assert.deepEqual(play.show(true, actor(2), actor(1, [0, 4])), [[1, 2, 3], [4, 2, 3]])
  assert.deepEqual(play.show(false, actor(1), actor(2)), [[4, 2, 3], [1, 2, 3]])
})

test('a rejected frame leaves every pose as it was', () => {
  const play = session()
  play.show(true, actor(1, [1, 20]), prop(1))
  assert.throws(() => play.show(false, actor(1, [0, 99]), actor(1)), /Invalid model instance/)
  assert.throws(() => play.show(false, actor(1, [0, 99]), actor(2, [3, 1])), /exceeds model bounds/)
  assert.deepEqual(play.show(false, actor(1), prop(1)), [[1, 20, 3], [9, 8, 7]])
})
