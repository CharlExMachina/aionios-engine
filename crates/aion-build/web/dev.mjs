const GIB = 2 ** 30
const INSET = 8
const SEPARATOR = '·'

export const lastRun = {
  feature: 'last_run',
  wanted: 'preferred',
  selected: 'manual_export',
  satisfied: false,
  reasons: ['a page cannot write to a fixed path that an agent can read'],
}

function renderer(gl) {
  if (!gl) return {reason: 'no WebGL context was given to ask'}
  const info = gl.getExtension('WEBGL_debug_renderer_info')
  const name = info && gl.getParameter(info.UNMASKED_RENDERER_WEBGL)
  return name ? {name} : {reason: 'WEBGL_debug_renderer_info is unavailable'}
}

export function probe({navigator = globalThis.navigator, gl} = {}) {
  const memory = navigator?.deviceMemory
  return {
    model: {reason: 'browsers do not expose the device model'},
    memory: memory > 0 ? {atLeast: memory * GIB} : {reason: 'navigator.deviceMemory is unavailable'},
    cpu: {reason: 'browsers do not expose the CPU model'},
    gpu: renderer(gl),
  }
}

function gigabytes(bytes) {
  const hundredths = Math.floor(bytes * 100 / GIB)
  const fraction = String(hundredths % 100).padStart(2, '0').replace(/0+$/, '')
  return fraction ? `${Math.floor(hundredths / 100)}.${fraction}` : `${hundredths / 100}`
}

function named(probe, prefix, what) {
  return 'name' in probe ? prefix + probe.name : `${what} unknown`
}

export function line({model, memory, cpu, gpu}) {
  const ram = 'atLeast' in memory ? `≥ ${gigabytes(memory.atLeast)} GB RAM` : 'RAM unknown'
  return [named(model, '', 'model'), ram, named(cpu, 'CPU ', 'CPU'), named(gpu, 'GPU ', 'GPU')].join(' · ')
}

function words(text) {
  const out = []
  for (const word of text.split(' ')) {
    if (word === SEPARATOR && out.length) out[out.length - 1] += ` ${word}`
    else out.push(word)
  }
  return out
}

function wrap(text, room, width) {
  const fits = part => width(part) <= room
  const lines = []
  let row = ''
  for (const word of words(text)) {
    const joined = row ? `${row} ${word}` : word
    if (fits(joined)) {
      row = joined
      continue
    }
    if (row) lines.push(row)
    row = ''
    if (fits(word)) {
      row = word
      continue
    }
    for (const ch of word) {
      if (!row || fits(row + ch)) {
        row += ch
      } else {
        lines.push(row)
        row = ch === ' ' ? '' : ch
      }
    }
  }
  lines.push(row)
  return lines.join('\n')
}

export function mount({document = globalThis.document, view = globalThis, device}) {
  document.title += ' (debug)'
  const label = document.createElement('div')
  const text = `Debug build · ${line(device)}`
  label.dataset.build = 'aionios-build=dev'
  Object.assign(label.style, {
    position: 'fixed', right: `${INSET}px`, bottom: `${INSET}px`, zIndex: '2147483647',
    padding: '3px 6px', borderRadius: '4px', background: 'rgba(0, 0, 0, 0.55)', color: '#fff',
    whiteSpace: 'pre', font: '11px system-ui, sans-serif', pointerEvents: 'none', userSelect: 'none',
  })
  document.body.append(label)
  const width = part => {
    label.textContent = part
    return label.getBoundingClientRect().width
  }
  const fit = () => {
    label.textContent = wrap(text, document.documentElement.clientWidth - 2 * INSET, width)
  }
  fit()
  view.addEventListener('resize', fit)
  return label
}
