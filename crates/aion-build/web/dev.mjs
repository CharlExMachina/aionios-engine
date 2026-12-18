const GIB = 2 ** 30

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

export function mount({document = globalThis.document, device}) {
  document.title += ' (debug)'
  const label = document.createElement('div')
  label.textContent = `Debug build · ${line(device)}`
  label.dataset.build = 'aionios-build=dev'
  Object.assign(label.style, {
    position: 'fixed', right: '8px', bottom: '8px', zIndex: '2147483647',
    padding: '3px 6px', borderRadius: '4px', background: 'rgba(0, 0, 0, 0.55)', color: '#fff',
    maxWidth: 'calc(100vw - 16px)', boxSizing: 'border-box', whiteSpace: 'normal', overflowWrap: 'break-word',
    font: '11px system-ui, sans-serif', pointerEvents: 'none', userSelect: 'none',
  })
  document.body.append(label)
  return label
}
