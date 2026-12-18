import {test} from 'node:test'
import assert from 'node:assert/strict'
import {line, mount, probe} from '../web/dev.mjs'

const gl = renderer => ({
  getExtension: name => name === 'WEBGL_debug_renderer_info' && renderer !== undefined ? {UNMASKED_RENDERER_WEBGL: 37446} : null,
  getParameter: id => id === 37446 ? renderer : null,
})

test('a browser reports what it exposes and a reason for the rest', () => {
  assert.deepEqual(probe({navigator: {deviceMemory: 8}, gl: gl('ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Max)')}), {
    model: {reason: 'browsers do not expose the device model'},
    memory: {atLeast: 8 * 2 ** 30},
    cpu: {reason: 'browsers do not expose the CPU model'},
    gpu: {name: 'ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Max)'},
  })
  const bare = probe({navigator: {}, gl: gl(undefined)})
  assert.deepEqual(bare.memory, {reason: 'navigator.deviceMemory is unavailable'})
  assert.deepEqual(bare.gpu, {reason: 'WEBGL_debug_renderer_info is unavailable'})
  assert.deepEqual(probe({navigator: {deviceMemory: 4}, gl: gl('')}).gpu, {reason: 'WEBGL_debug_renderer_info is unavailable'})
  assert.deepEqual(probe({navigator: undefined}).gpu, {reason: 'no WebGL context was given to ask'})
})

test('the line matches the native device line', () => {
  const page = probe({navigator: {deviceMemory: 0.5}, gl: gl('ANGLE (Apple, Metal)')})
  assert.equal(line(page), 'model unknown · ≥ 0.5 GB RAM · CPU unknown · GPU ANGLE (Apple, Metal)')
  assert.equal(line(probe({navigator: {deviceMemory: 8}})), 'model unknown · ≥ 8 GB RAM · CPU unknown · GPU unknown')
  assert.equal(line(probe({})), 'model unknown · RAM unknown · CPU unknown · GPU unknown')
  for (const [memory, ram] of [[0.25, '0.25'], [0.5, '0.5'], [1, '1'], [8, '8'], [0.999, '0.99']]) {
    assert.equal(line(probe({navigator: {deviceMemory: memory}})).split(' · ')[1], `≥ ${ram} GB RAM`)
  }
})

test('mount marks the title and adds one fixed label that takes no input', () => {
  const body = {children: [], append(e) { this.children.push(e) }}
  const document = {title: 'Whiskers', body, createElement: tag => ({tag, style: {}, dataset: {}})}
  const label = mount({document, device: probe({navigator: {deviceMemory: 8}})})
  assert.equal(document.title, 'Whiskers (debug)')
  assert.deepEqual(body.children, [label])
  assert.equal(label.tag, 'div')
  assert.equal(label.textContent, 'Debug build · model unknown · ≥ 8 GB RAM · CPU unknown · GPU unknown')
  assert.equal(label.dataset.build, 'aionios-build=dev')
  assert.equal(label.style.position, 'fixed')
  assert.equal(label.style.right, '8px')
  assert.equal(label.style.bottom, '8px')
  assert.equal(label.style.pointerEvents, 'none')
  assert.equal(label.style.maxWidth, 'calc(100vw - 16px)')
  assert.equal(label.style.boxSizing, 'border-box')
  assert.equal(label.style.whiteSpace, 'normal')
  assert.equal(label.style.overflowWrap, 'break-word')
})

test('a long device line is shown whole and wraps inside the viewport', () => {
  const body = {children: [], append(e) { this.children.push(e) }}
  const document = {title: 'Whiskers', body, createElement: tag => ({tag, style: {}, dataset: {}})}
  const renderer = 'ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Max with an unusually long marketing name)'
  const label = mount({document, device: probe({navigator: {deviceMemory: 8}, gl: gl(renderer)})})
  assert.equal(label.textContent, `Debug build · model unknown · ≥ 8 GB RAM · CPU unknown · GPU ${renderer}`)
  assert.equal(label.style.right, '8px')
  assert.equal(label.style.maxWidth, 'calc(100vw - 16px)')
  assert.notEqual(label.style.whiteSpace, 'nowrap')
  assert.equal(label.style.overflow, undefined)
})
