import {paintToLinearGLSL} from '../../aion-color/web/output.mjs'
import {vertexBytes, skinBytes, spriteBytes} from './scene.mjs'

const glsl = String.raw
const background = [.055, .07, .14]
const linearBackground = background.map(c => c <= .04045 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4)
const spriteVertex = glsl`#version 300 es
layout(location=0) in vec4 box;
layout(location=1) in vec4 source;
layout(location=2) in vec4 tint;
layout(location=3) in vec2 corner;
out vec2 uv;
out vec4 color;
void main() {
  gl_Position = vec4(box.xy + box.zw * corner, 0., 1.);
  uv = source.xy + source.zw * corner;
  color = tint;
}`

const modelVertex = glsl`#version 300 es
layout(location=0) in vec3 position;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 coord;
layout(location=3) in vec4 tint;
layout(location=4) in vec4 joints;
layout(location=5) in vec4 weights;
layout(std140) uniform Pose { mat4 bone[256]; };
uniform bool skinned;
uniform mat4 model;
uniform vec4 camera;
out vec2 uv;
out vec3 color;
out vec3 direction;
void main() {
  mat4 skin = mat4(1.);
  if (skinned) {
    ivec4 j = ivec4(joints);
    skin = bone[j.x] * weights.x + bone[j.y] * weights.y
         + bone[j.z] * weights.z + bone[j.w] * weights.w;
  }
  vec3 world = (model * skin * vec4(position, 1.)).xyz;
  gl_Position = vec4(2. * (world.xy - camera.xy) / camera.zw, -world.z * .1, 1.);
  direction = normalize(transpose(inverse(mat3(model))) * mat3(skin) * normal);
  color = tint.rgb;
  uv = coord;
}`

const paint = glsl`
precision highp float;
uniform sampler2D art;
uniform bool linearOutput;
in vec2 uv;
out vec4 pixel;
${paintToLinearGLSL}
vec3 outputColor(vec3 c) {
  return linearOutput ? aionLinear(c) : c;
}`
const spriteFragment = glsl`#version 300 es
${paint}
in vec4 color;
void main() {
  vec4 c = texture(art, uv) * color;
  pixel = vec4(outputColor(c.rgb), c.a);
}`
const modelFragment = glsl`#version 300 es
${paint}
in vec3 direction;
in vec3 color;
void main() {
  vec3 base = texture(art, uv).rgb * pow(color, vec3(1./2.2));
  vec3 n = normalize(direction);
  vec3 key = normalize(vec3(-.27, .85, .51));
  float sun = dot(key, n);
  float rim = pow(max(0., 1. - abs(n.z)), 2.6);
  vec3 shade = mix(vec3(.89, .84, .985), vec3(1.075, 1.042, 1.01), smoothstep(-.48, .92, sun));
  vec3 light = vec3(.065, .045, .031) * smoothstep(.535, .58, sun);
  light += vec3(.15, .115, .07) * rim * max(0., -n.x + n.y * .5);
  vec3 lit = base * shade + light * smoothstep(.08, .42, max(base.r, base.g));
  pixel = vec4(outputColor(lit), 1.);
}`

function program(gl, vertex, fragment, uniforms) {
  const id = gl.createProgram()
  for (const [kind, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
    const shader = gl.createShader(kind)
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader))
    gl.attachShader(id, shader)
    gl.deleteShader(shader)
  }
  gl.linkProgram(id)
  if (!gl.getProgramParameter(id, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(id))
  const pass = {id}
  for (const name of ['linearOutput', ...uniforms]) pass[name] = gl.getUniformLocation(id, name)
  return pass
}

function buffer(gl, target, data, usage) {
  const id = gl.createBuffer()
  gl.bindBuffer(target, id)
  gl.bufferData(target, data, usage)
  return id
}

function vertexArray(gl, vertices, {skin, indices}) {
  const vao = gl.createVertexArray()
  gl.bindVertexArray(vao)
  function attribute(slot, size, stride, offset, bytes = false, normalized = false) {
    gl.enableVertexAttribArray(slot)
    gl.vertexAttribPointer(slot, size, bytes ? gl.UNSIGNED_BYTE : gl.FLOAT, normalized, stride, offset)
  }
  gl.bindBuffer(gl.ARRAY_BUFFER, vertices)
  attribute(0, 3, vertexBytes, 0)
  attribute(1, 3, vertexBytes, 12)
  attribute(2, 2, vertexBytes, 24)
  attribute(3, 4, vertexBytes, 32, true, true)
  if (skin) {
    gl.bindBuffer(gl.ARRAY_BUFFER, skin)
    attribute(4, 4, skinBytes, 0, true)
    attribute(5, 4, skinBytes, 4)
  }
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices)
  return vao
}

function meshBuffers(gl, mesh) {
  gl.bindVertexArray(null)
  const shared = {
    source:mesh.verticesData, texture:mesh.texture, count:mesh.indices,
    skin:mesh.joints ? buffer(gl, gl.ARRAY_BUFFER, mesh.skinData, gl.STATIC_DRAW) : null,
    indices:buffer(gl, gl.ELEMENT_ARRAY_BUFFER, mesh.indicesData, gl.STATIC_DRAW)
  }
  shared.vertices = buffer(gl, gl.ARRAY_BUFFER, mesh.verticesData, gl.STATIC_DRAW)
  shared.vao = vertexArray(gl, shared.vertices, shared)
  return shared
}

function texture(gl, image) {
  const id = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, id)
  if (image) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
  else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4).fill(255))
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
  gl.generateMipmap(gl.TEXTURE_2D)
  return id
}

export async function decodeImage(blob, limit, decode = createImageBitmap) {
  const options = {premultiplyAlpha:'none', colorSpaceConversion:'none'}
  const image = await decode(blob, options)
  const scale = limit / Math.max(image.width, image.height)
  if (scale >= 1) return image
  try {
    return await decode(image, {
      ...options, resizeQuality:'high',
      resizeWidth:Math.max(1, Math.round(image.width * scale)),
      resizeHeight:Math.max(1, Math.round(image.height * scale))
    })
  } finally {
    image.close()
  }
}

export function renderer(gl, assets) {
  const sprites = program(gl, spriteVertex, spriteFragment, [])
  const models = program(gl, modelVertex, modelFragment, ['camera', 'model', 'skinned'])
  const pose = buffer(gl, gl.UNIFORM_BUFFER, 256 * 64, gl.DYNAMIC_DRAW)
  gl.uniformBlockBinding(models.id, gl.getUniformBlockIndex(models.id, 'Pose'), 0)
  gl.bindBufferBase(gl.UNIFORM_BUFFER, 0, pose)
  const textures = assets.textures.map(image => texture(gl, image))
  const white = texture(gl, null)
  const meshes = assets.meshes.map(mesh => meshBuffers(gl, mesh))
  const quads = gl.createVertexArray()
  gl.bindVertexArray(quads)
  const corners = buffer(gl, gl.ARRAY_BUFFER, new Float32Array([0,0, 1,0, 0,1, 1,1]), gl.STATIC_DRAW)
  gl.enableVertexAttribArray(3)
  gl.vertexAttribPointer(3, 2, gl.FLOAT, false, 0, 0)
  const instances = gl.createBuffer()
  gl.bindBuffer(gl.ARRAY_BUFFER, instances)
  for (let i = 0; i < 3; i++) {
    gl.enableVertexAttribArray(i)
    gl.vertexAttribPointer(i, 4, gl.FLOAT, false, spriteBytes, i * 16)
    gl.vertexAttribDivisor(i, 1)
  }
  gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  if (gl.getError() !== gl.NO_ERROR) throw Error('Could not load the scene into graphics memory')

  let posed = meshes.map(() => new Map())
  function poses({models, full}) {
    const next = meshes.map(() => new Map())
    const arrays = models.map(({mesh, instance, patches}) => {
      let own = full ? undefined : posed[mesh].get(instance)
      if (!own && patches.length) {
        const vertices = buffer(gl, gl.ARRAY_BUFFER, meshes[mesh].source, gl.DYNAMIC_DRAW)
        own = {vertices, vao:vertexArray(gl, vertices, meshes[mesh])}
      }
      if (!own) return meshes[mesh].vao
      gl.bindBuffer(gl.ARRAY_BUFFER, own.vertices)
      for (const {start, data} of patches) gl.bufferSubData(gl.ARRAY_BUFFER, start * vertexBytes, data)
      next[mesh].set(instance, own)
      return own.vao
    })
    posed.forEach((table, mesh) => table.forEach((own, instance) => {
      if (next[mesh].get(instance) === own) return
      gl.deleteVertexArray(own.vao)
      gl.deleteBuffer(own.vertices)
    }))
    posed = next
    return arrays
  }

  function batch(list, linear) {
    if (!list.length) return
    gl.disable(gl.DEPTH_TEST)
    gl.enable(gl.BLEND)
    gl.useProgram(sprites.id)
    gl.uniform1i(sprites.linearOutput, linear)
    gl.bindVertexArray(quads)
    gl.bindBuffer(gl.ARRAY_BUFFER, instances)
    for (const {texture, data, count} of list) {
      gl.bindTexture(gl.TEXTURE_2D, textures[texture])
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW)
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count)
    }
  }

  function draw(frame, arrays, linear) {
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight)
    gl.clearColor(...(linear ? linearBackground : background), 1)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
    batch(frame.before, linear)
    gl.enable(gl.DEPTH_TEST)
    gl.disable(gl.BLEND)
    gl.useProgram(models.id)
    gl.uniform1i(models.linearOutput, linear)
    gl.uniform4fv(models.camera, frame.camera)
    for (const [i, model] of frame.models.entries()) {
      const mesh = meshes[model.mesh]
      gl.bindVertexArray(arrays[i])
      gl.uniformMatrix4fv(models.model, false, model.transform)
      gl.uniform1i(models.skinned, model.joints > 0)
      if (model.joints) gl.bufferSubData(gl.UNIFORM_BUFFER, 0, model.palette)
      gl.bindTexture(gl.TEXTURE_2D, textures[mesh.texture] ?? white)
      gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0)
    }
    batch(frame.after, linear)
  }

  let fence
  return {
    dispose() {
      if (fence) gl.deleteSync(fence)
      gl.deleteProgram(sprites.id)
      gl.deleteProgram(models.id)
      for (const map of posed) for (const actor of map.values()) {
        gl.deleteVertexArray(actor.vao)
        gl.deleteBuffer(actor.vertices)
      }
      for (const mesh of meshes) {
        gl.deleteVertexArray(mesh.vao)
        gl.deleteBuffer(mesh.vertices)
        gl.deleteBuffer(mesh.indices)
        if (mesh.skin) gl.deleteBuffer(mesh.skin)
      }
      for (const image of [...textures, white]) gl.deleteTexture(image)
      gl.deleteVertexArray(quads)
      for (const id of [pose, corners, instances]) gl.deleteBuffer(id)
    },
    ready() {
      if (!fence) return true
      const result = gl.clientWaitSync(fence, 0, 0)
      if (result === gl.TIMEOUT_EXPIRED) return false
      gl.deleteSync(fence)
      fence = null
      if (result === gl.WAIT_FAILED && !gl.isContextLost()) throw Error('Graphics submission failed')
      return true
    },
    submit(frame, output) {
      const arrays = poses(frame)
      output.present(linear => draw(frame, arrays, linear))
      if (gl.isContextLost()) return false
      fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0)
      return true
    }
  }
}
