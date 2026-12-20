const encode = new TextEncoder()
const decode = new TextDecoder('utf-8', {fatal:true})

export const vertexBytes = 36
export const skinBytes = 20
export const spriteBytes = 48

function packet(bytes) {
  const header = new DataView(bytes.buffer, bytes.byteOffset, bytes.length)
  if (bytes.length < 8 || header.getUint32(0, true) !== 2) throw Error('Unsupported scene packet')
  let cursor = 8
  function take(count, stride = 1) {
    const end = cursor + count * stride
    if (!Number.isSafeInteger(count) || count < 0 || end > bytes.length) throw Error('Invalid scene data length')
    const part = bytes.subarray(cursor, end)
    cursor = Math.ceil(end / 4) * 4
    return part
  }
  const data = JSON.parse(decode.decode(take(header.getUint32(4, true))))
  if (data.error) throw Error(data.error)
  function matrices(count) {
    const raw = take(count, 64)
    return new Float32Array(raw.buffer, raw.byteOffset, count * 16)
  }
  function finish() {
    if (cursor !== bytes.length) throw Error('Scene packet size mismatch')
    return data
  }
  return {data, take, matrices, finish}
}

export function bindScene({memory, aion_input, aion_call, aion_output}) {
  function call(op, bytes) {
    const start = aion_input(bytes.length) >>> 0
    new Uint8Array(memory.buffer, start, bytes.length).set(bytes)
    const length = aion_call(op) >>> 0
    const output = aion_output() >>> 0
    return new Uint8Array(memory.buffer, output, length)
  }
  function request(op, args) {
    const reply = call(op, encode.encode(JSON.stringify(args)))
    return packet(reply.byteOffset % 4 ? reply.slice() : reply)
  }

  let assets
  function open() {
    const {data, take, finish} = request(1, {})
    data.textures = data.textures.map(({mime, bytes}) => new Blob([take(bytes)], {type:mime}))
    for (const mesh of data.meshes) {
      if (mesh.texture !== null && !data.textures[mesh.texture]) throw Error('Missing model texture')
      mesh.verticesData = take(mesh.vertices, vertexBytes).slice()
      if (mesh.joints) mesh.skinData = take(mesh.vertices, skinBytes).slice()
      mesh.indicesData = take(mesh.indices, 4).slice()
    }
    assets = finish()
    return assets
  }
  function frame(view) {
    const {data, take, matrices, finish} = request(4, view)
    for (const batches of [data.before, data.after]) {
      for (const batch of batches) {
        if (!assets.textures[batch.texture]) throw Error('Missing sprite texture')
        batch.data = take(batch.count, spriteBytes)
      }
    }
    const instances = assets.meshes.map(() => new Set())
    for (const model of data.models) {
      const mesh = assets.meshes[model.mesh]
      if (!mesh || mesh.joints !== model.joints) throw Error('Model and pose do not match')
      const seen = instances[model.mesh]
      if (model.instance >>> 0 !== model.instance || seen.has(model.instance)) throw Error('Invalid model instance')
      seen.add(model.instance)
      model.transform = matrices(1)
      model.palette = matrices(model.joints)
      for (const patch of model.patches) {
        if (!Number.isInteger(patch.start) || patch.start < 0 || patch.start + patch.count > mesh.vertices)
          throw Error('Pose exceeds model bounds')
        patch.data = take(patch.count, vertexBytes)
      }
    }
    data.full = view.full
    return finish()
  }
  return {
    open, frame,
    catalog: () => request(10, {}).finish(),
    select: (scene, now) => request(11, {scene, now}).finish(),
    file: op => {
      const {data, take, finish} = request(op, {})
      const bytes = take(data.bytes).slice()
      finish()
      return bytes
    },
    input: (now, event) => request(2, {now, event}).finish(),
    advance: now => request(3, {now}).finish(),
    suspend: (now, timeUs) => request(5, {now, timeUs}).finish(),
    focus: now => request(6, {now}).finish(),
    lost: (now, epoch) => request(7, {now, epoch}).finish(),
    ready: (epoch, tick) => request(8, {epoch, tick}).finish(),
    resume: (epoch, now) => request(9, {epoch, now}).finish(),
    display: enabled => JSON.parse(decode.decode(call(255, Uint8Array.of(enabled ? 1 : 0))))
  }
}
