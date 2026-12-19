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
  header.setUint32(0, 1, true)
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

const mesh = {texture:0, vertices:3, joints:1, indices:3}
const assets = packet({
  textures:[{mime:'image/png', bytes:3}], meshes:[mesh], controls:[], title:'Scène'
}, Uint8Array.of(8, 4, 2), new Uint8Array(108).fill(13), new Uint8Array(60).fill(9), Uint32Array.of(2, 1, 0))
const scene = {
  tick:7, epoch:1, camera:[1, 2, 3, 4],
  before:[{texture:0, count:1}], after:[{texture:0, count:2}],
  models:[{mesh:0, joints:1, patches:[{start:1, count:1}]}],
  hud:{title:'Level 1', stats:'★ 4', hint:'Jump', banner:''}
}
const frame = packet(scene, new Uint8Array(48).fill(1), new Uint8Array(96).fill(2),
  new Float32Array(16).fill(3.5), new Float32Array(16).fill(-4), new Uint8Array(36).fill(10))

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
    assert.equal(config.meshes[0].verticesData.at(-1), 13)
    assert.equal(config.meshes[0].skinData[0], 9)
    assert.deepEqual([...new Uint32Array(config.meshes[0].indicesData.buffer)], [2, 1, 0])
    assert.equal(view.before[0].data.at(-1), 1)
    assert.equal(view.after[0].data[95], 2)
    assert.equal(view.models[0].transform[15], 3.5)
    assert.equal(view.models[0].palette[0], -4)
    assert.equal(view.models[0].patches[0].data[35], 10)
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
  const wrong = assets.slice()
  wrong[0] = 2
  assert.throws(() => moduleFor(() => wrong).open(), /Unsupported scene packet/)
  assert.throws(() => moduleFor(() => packet({error:'Invalid viewport'})).open(), /Invalid viewport/)
  for (const [bad, reason] of [
    [frame.slice(0, -1), /Invalid scene data length/],
    [packet({...scene, before:[], after:[], models:[{mesh:0, joints:2}]}), /pose do not match/],
    [packet({...scene, before:[], after:[], models:[{mesh:0, joints:1, patches:[{start:3, count:1}]}]},
      new Float32Array(32)), /exceeds model bounds/],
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
  const rendered = [], uploads = []
  let finished = false, deleted = 0
  const gl = {
    ARRAY_BUFFER:1, UNIFORM_BUFFER:2, TIMEOUT_EXPIRED:3, WAIT_FAILED:4, NO_ERROR:0,
    getProgramParameter:() => true, getShaderParameter:() => true, getError:() => 0,
    isContextLost:() => false, fenceSync:() => ({}),
    clientWaitSync(sync, flags, wait) {
      assert.equal(wait, 0)
      return finished ? 5 : this.TIMEOUT_EXPIRED
    },
    deleteSync() { deleted++ },
    drawArraysInstanced(type, first, count, instances) { rendered.push(['sprites', count, instances]) },
    drawElements(type, count) { rendered.push(['triangles', count]) },
    bufferSubData(target, offset, data) { uploads.push([target, offset, data.byteLength]) }
  }
  for (const method of [
    'createProgram', 'createShader', 'shaderSource', 'compileShader', 'attachShader', 'deleteShader',
    'linkProgram', 'getUniformLocation', 'createBuffer', 'bindBuffer', 'bufferData',
    'uniformBlockBinding', 'getUniformBlockIndex', 'bindBufferBase', 'createTexture', 'bindTexture',
    'texImage2D', 'texParameteri', 'generateMipmap', 'createVertexArray', 'bindVertexArray',
    'enableVertexAttribArray', 'vertexAttribPointer', 'vertexAttribDivisor', 'blendFuncSeparate',
    'clearColor', 'viewport', 'clear', 'disable', 'enable', 'useProgram', 'uniform1i',
    'uniform4fv', 'uniformMatrix4fv'
  ]) gl[method] = () => ({})
  const gpu = renderer(gl, config)
  assert.ok(gpu.ready())
  assert.ok(gpu.submit(view, {present:draw => draw(false)}))
  assert.deepEqual(rendered, [['sprites', 4, 1], ['triangles', 3], ['sprites', 4, 2]])
  assert.deepEqual(uploads, [[gl.ARRAY_BUFFER, 36, 36], [gl.UNIFORM_BUFFER, 0, 64]])
  assert.equal(gpu.ready(), false)
  assert.equal(deleted, 0)
  finished = true
  assert.ok(gpu.ready())
  assert.ok(gpu.ready())
  assert.equal(deleted, 1)
})
