import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'

const bytes = readFileSync(process.env.AION_WASM_ECHO)
const { instance } = await WebAssembly.instantiate(bytes)
const wasm = instance.exports

function call(op, input) {
  const at = wasm.aion_input(input.length)
  new Uint8Array(wasm.memory.buffer, at, input.length).set(input)
  const len = wasm.aion_call(op)
  return new DataView(wasm.memory.buffer.slice(wasm.aion_output(), wasm.aion_output() + len))
}

test('a call reads the input written at aion_input and replies at aion_output', () => {
  const reply = call(7, [1, 2, 3])
  assert.equal(reply.byteLength, 11)
  assert.equal(reply.getUint32(0, true), 7)
  assert.equal(reply.getUint32(4, true), 1)
  assert.deepEqual([reply.getUint8(8), reply.getUint8(9), reply.getUint8(10)], [1, 2, 3])
})

test('the module keeps its state and each call starts with empty input', () => {
  const len = wasm.aion_call(9)
  const reply = new DataView(wasm.memory.buffer, wasm.aion_output(), len)
  assert.equal(len, 8)
  assert.equal(reply.getUint32(0, true), 9)
  assert.equal(reply.getUint32(4, true), 2)
})

test('the module exports exactly the boundary set', () => {
  const names = WebAssembly.Module.exports(new WebAssembly.Module(bytes)).map(e => `${e.kind}:${e.name}`).sort()
  assert.deepEqual(names, ['function:aion_call', 'function:aion_input', 'function:aion_output', 'memory:memory'])
})
