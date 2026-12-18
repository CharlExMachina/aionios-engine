import {test} from 'node:test'
import assert from 'node:assert/strict'
import {lastRun, line, mount, probe} from '../web/dev.mjs'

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

const page = width => {
  const listeners = {}
  const body = {children: [], append(e) { this.children.push(e) }}
  const document = {
    title: 'Whiskers', body, documentElement: {clientWidth: width},
    createElement: tag => ({
      tag, style: {}, dataset: {}, textContent: '',
      getBoundingClientRect() { return {width: 12 + 6 * Math.max(...this.textContent.split('\n').map(row => [...row].length))} },
    }),
  }
  const view = {addEventListener: (type, fit) => { listeners[type] = fit }}
  return {document, view, body, listeners}
}

const left = (document, label) => document.documentElement.clientWidth - 8 - label.getBoundingClientRect().width

const holds = (text, want) => {
  let rest = want
  for (const row of text.split('\n')) {
    if (!rest.startsWith(row)) return false
    rest = rest.slice(row.length)
    if (rest.startsWith(' ')) rest = rest.slice(1)
  }
  return rest === ''
}

test('mount marks the title and adds one fixed label that takes no input', () => {
  const {document, view, body, listeners} = page(1280)
  const label = mount({document, view, device: probe({navigator: {deviceMemory: 8}})})
  assert.equal(document.title, 'Whiskers (debug)')
  assert.deepEqual(body.children, [label])
  assert.equal(label.tag, 'div')
  assert.equal(label.textContent, 'Debug build · model unknown · ≥ 8 GB RAM · CPU unknown · GPU unknown')
  assert.equal(label.dataset.build, 'aionios-build=dev')
  assert.equal(label.style.position, 'fixed')
  assert.equal(label.style.right, '8px')
  assert.equal(label.style.bottom, '8px')
  assert.equal(label.style.pointerEvents, 'none')
  assert.equal(label.style.whiteSpace, 'pre')
  assert.equal(typeof listeners.resize, 'function')
})

test('a long device line breaks between words inside the viewport', () => {
  const renderer = 'ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Max with an unusually long marketing name)'
  const want = `Debug build · model unknown · ≥ 8 GB RAM · CPU unknown · GPU ${renderer}`
  const shown = width => {
    const {document, view} = page(width)
    const label = mount({document, view, device: probe({navigator: {deviceMemory: 8}, gl: gl(renderer)})})
    assert.equal(label.textContent.replace(/\n/g, ' '), want)
    assert.ok(left(document, label) >= 8, `${label.textContent} in ${width}`)
    return label.textContent.split('\n').length
  }
  assert.ok(shown(320) > shown(1280))
  assert.equal(shown(1280), 1)
})

test('a name wider than the viewport breaks between measured characters and refits on resize', () => {
  const token = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'.repeat(2)
  const want = `Debug build · model unknown · ≥ 8 GB RAM · CPU unknown · GPU ${token}`
  const device = probe({navigator: {deviceMemory: 8}, gl: gl(token)})
  const shown = width => {
    const {document, view, listeners} = page(width)
    const label = mount({document, view, device})
    assert.ok(holds(label.textContent, want), label.textContent)
    assert.ok(left(document, label) >= 8, `${label.textContent} in ${width}`)
    return {document, label, listeners}
  }
  const narrow = shown(320)
  assert.ok(!narrow.label.textContent.split('\n').some(row => row.includes(token)), narrow.label.textContent)
  const wide = shown(480).label.textContent
  narrow.document.documentElement.clientWidth = 480
  narrow.listeners.resize()
  assert.equal(narrow.label.textContent, wide)
  assert.ok(left(narrow.document, narrow.label) >= 8)
})

test('a page keeps no last run and reports the manual export as the fallback', () => {
  assert.deepEqual(lastRun, {
    feature: 'last_run',
    wanted: 'preferred',
    selected: 'manual_export',
    satisfied: false,
    reasons: ['a page cannot write to a fixed path that an agent can read'],
  })
})
