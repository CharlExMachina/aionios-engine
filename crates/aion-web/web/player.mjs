import {onFocusLoss} from '../../aion-input/web/input.mjs'
import {bindScene} from './scene.mjs'
import {drive, preference} from './display.mjs'
import {colorOutput} from './color.mjs'
import {decodeImage, renderer} from './render.mjs'
import {bindControls, sound} from './controls.mjs'

const element = id => document.getElementById(id)
const game = element('game'), stage = element('stage'), canvas = element('world')
const details = element('details'), fullscreen = element('fullscreen')
const clock = {
  now: () => Math.round(performance.now() * 1000),
  request: draw => requestAnimationFrame(draw),
  cancel: id => cancelAnimationFrame(id)
}

function text(id, value) {
  const node = element(id)
  if (node.textContent !== value) node.textContent = value
}
function button(node, label) {
  node.title = label
  node.setAttribute('aria-label', label)
}
function cover(message, resume = false) {
  text('message', message)
  element('cover').hidden = !message
  element('resume').hidden = !resume
}
function fail(error) {
  game.setAttribute('aria-busy', 'false')
  element('hud').hidden = element('keys').hidden = true
  cover('Game unavailable. ' + error.message)
}
function keyName(code) {
  return ({ArrowLeft:'←', ArrowRight:'→', ArrowUp:'↑', ArrowDown:'↓', ShiftLeft:'Shift', ShiftRight:'Shift'})[code]
    ?? code.replace(/^Key/, '')
}
function binding(label, keys) {
  const row = document.createElement('div'), name = document.createElement('dt'), value = document.createElement('dd')
  name.textContent = label
  value.textContent = keys
  row.append(name, value)
  element('bindings').append(row)
}
function control(item) {
  const {role, label, keys, touch, code} = item
  const names = [...new Set(keys.map(keyName))].join('  /  ')
  binding(label, names)
  let node
  if (role === 'pause' || role === 'restart') {
    node = element(role)
    node.hidden = false
  } else {
    node = document.createElement('button')
    const key = document.createElement('kbd')
    key.textContent = keyName(code)
    node.append(key, label)
    if (touch) node.classList.add('touch')
    if (touch && role !== 'left' && role !== 'right') node.classList.add('action')
    element('keys').append(node)
  }
  node.dataset.code = code
  node.title = label + ' (' + names + ')'
  node.setAttribute('aria-label', label)
  return {...item, node}
}

async function open() {
  let player, gpu, view, reduced = false, focused = true, intersecting = true
  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault()
    player?.lost()
  })
  canvas.addEventListener('webglcontextrestored', () => player?.restored())
  const gl = canvas.getContext('webgl2', {alpha:true, premultipliedAlpha:false, antialias:true})
  if (!gl) throw Error('WebGL 2 is required. Check browser graphics acceleration or try another browser.')
  const textureLimit = gl.getParameter(gl.MAX_TEXTURE_SIZE)
  const bufferLimit = gl.getParameter(gl.MAX_RENDERBUFFER_SIZE)
  const response = await fetch('./game.wasm')
  if (!response.ok) throw Error('Could not load game.wasm (HTTP ' + response.status + ').')
  const {instance} = await WebAssembly.instantiate(await response.arrayBuffer())
  const scene = bindScene(instance.exports)
  const query = new URLSearchParams(location.search).get('scene')
  if (query !== null && query !== scene.catalog().active) {
    scene.select(query, clock.now())
    scene.suspend(clock.now(), clock.now())
  }
  let directory = scene.catalog()
  const picker = element('scene')
  for (const [id, title] of directory.scenes) picker.add(new Option(title, id))
  picker.value = directory.active
  picker.onchange = () => {
    details.close()
    visible()
    try {
      player.select(picker.value)
    } catch (error) {
      text('warning', error.message)
      element('warning').hidden = false
    }
    picker.value = scene.catalog().active
  }
  element('scene-picker').hidden = directory.scenes.length < 2
  if (directory.recording !== null) {
    const {attach} = await import('./record.mjs')
    attach(scene, element('tools'), element('warning'))
  }
  async function load() {
    const assets = scene.open()
    assets.textures = await Promise.all(assets.textures.map(blob => decodeImage(blob, textureLimit)))
    return assets
  }
  let assets = await load()
  text('title', directory.title)
  stage.setAttribute('aria-label', directory.title)

  const prefs = preference(game.dataset.app, scene.display)
  const vsync = element('vsync')
  let delivery, reason
  function showSetting() {
    const label = prefs.on ? 'On' : 'Off'
    vsync.setAttribute('aria-pressed', String(prefs.on))
    vsync.title = 'VSync ' + label + ' requested · ' + delivery + ' (F8)'
    text('policy', vsync.title + '. ' + reason)
    text('setting', label)
    text('warning', prefs.warning)
    element('warning').hidden = !prefs.warning
  }
  function configure() {
    const {active, requested} = prefs.apply()
    const report = active.capabilities.features.find(item => item.feature === 'vsync')
    delivery = active.path[0].toUpperCase() + active.path.slice(1) + ' ' + active.delivery
    reason = report.reasons.join(' ')
    text('delivery-name', delivery)
    game.dataset.delivery = active.delivery
    game.dataset.vsync = requested
    showSetting()
  }
  function toggle() {
    prefs.toggle()
    showSetting()
    player.redraw()
  }
  configure()
  vsync.onclick = toggle
  vsync.disabled = false
  const audio = sound((on, issue) => {
    const node = element('sound')
    node.setAttribute('aria-pressed', String(on))
    node.disabled = !!issue
    node.title = issue || (on ? 'Mute sound' : 'Enable sound')
    text('audio', issue || '')
    element('audio').hidden = !issue
  })
  element('sound').onclick = audio.toggle
  function bind() {
    element('keys').replaceChildren()
    element('bindings').replaceChildren()
    element('pause').hidden = element('restart').hidden = true
    const inputs = bindControls(assets.controls.map(control), {
      send: event => player.input(event), toggle, audio, devices: status => text('devices', status)
    })
    binding('VSync', 'F8')
    return inputs
  }
  let inputs = bind()
  const controls = {
    clear: () => inputs.clear(),
    poll: (time, emit) => inputs.poll(time, emit),
    play: events => inputs.play(events)
  }
  let loading = false, currentEpoch
  async function replace() {
    loading = true
    visible()
    const next = await load()
    inputs.dispose()
    for (const texture of assets.textures) texture.close()
    assets = next
    inputs = bind()
    text('title', directory.title)
    stage.setAttribute('aria-label', directory.title)
    gpu?.dispose()
    if (!gl.isContextLost()) gpu = renderer(gl, assets)
    loading = false
    resize()
  }

  const high = matchMedia('(dynamic-range: high)'), hdr = element('hdr')
  const output = colorOutput(gl, (mode, reason) => {
    text('signal', mode)
    text('color', mode + ' · ' + reason)
    element('signal').title = reason
  }, () => player?.redraw())
  function select() {
    if (gpu) output.select(high.matches, reduced, hdr.checked)
  }
  function visible(timeUs) {
    player.visible(!loading && focused && intersecting && !document.hidden && !details.open && !!view.width && !!view.height, timeUs)
  }
  function resize() {
    const width = stage.clientWidth, height = stage.clientHeight
    const cap = reduced ? 900000 : 8400000
    const scale = Math.min(devicePixelRatio || 1, Math.sqrt(cap / (width * height)), bufferLimit / Math.max(width, height))
    const hud = element('hud')
    view = {
      width:Math.round(width * scale), height:Math.round(height * scale),
      top:height ? Math.min(.4, (hud.offsetTop + hud.offsetHeight) / height) : 0, bottom:0
    }
    if (player) {
      visible()
      player.redraw()
    }
  }
  function restore(path) {
    reduced = path === 'reduced'
    if (gl.drawingBufferColorSpace) gl.drawingBufferColorSpace = 'srgb'
    gpu = renderer(gl, assets)
    resize()
    select()
  }
  function status(state, lost) {
    if (state.epoch !== currentEpoch) {
      currentEpoch = state.epoch
      const previous = directory
      directory = scene.catalog()
      picker.value = directory.active
      if (directory.bank !== previous.bank) replace().catch(fail)
    }
    const paused = state.paused
    const pause = element('pause')
    if (pause.getAttribute('aria-pressed') !== String(paused)) {
      pause.setAttribute('aria-pressed', String(paused))
      button(pause, paused ? 'Continue' : 'Pause')
    }
    const phase = state.phase
    if (phase === 'inspectOnly') cover('The graphics device could not recover. Reload the page to start a new run.')
    else if (lost) cover('Graphics connection lost. Your run is paused.')
    else if (phase === 'waitingForFrame') cover('Restoring the scene…')
    else if (phase === 'waitingForResume') cover(reduced ? 'Graphics restored at reduced resolution.' : 'Graphics restored. Your run is ready.', true)
    else if (!element('cover').hidden && game.hasAttribute('data-tick')) cover('')
  }
  function submit(frame) {
    if (canvas.width !== view.width) canvas.width = view.width
    if (canvas.height !== view.height) canvas.height = view.height
    if (!gpu.submit(frame, output)) return false
    const {title, stats, hint, banner} = frame.hud
    text('mode', title)
    text('stats', stats)
    text('hint', hint)
    text('banner', banner)
    element('banner').hidden = !banner
    game.dataset.tick = frame.tick
    return true
  }
  element('hud').hidden = false
  resize()
  if (!gl.isContextLost()) restore('preferred')
  player = drive(scene, controls, {
    status, submit, restore, fail,
    started() {
      game.setAttribute('aria-busy', 'false')
      cover('')
    },
    view:() => view,
    configure:() => { if (prefs.pending) configure() },
    ready:() => !loading && !gl.isContextLost() && gpu.ready() && output.ready(),
    release() {
      gpu = null
      output.release()
    }
  }, clock)
  if (!gpu) player.lost()
  visible()

  element('resume').onclick = player.resume
  element('info').disabled = false
  element('info').onclick = () => {
    details.showModal()
    visible()
  }
  element('close').onclick = () => details.close()
  details.onclose = () => visible()
  game.addEventListener('click', event => {
    if (event.detail && !details.open) stage.focus({preventScroll:true})
  })
  onFocusLoss((event, timeUs) => {
    if (event.type === 'blur') focused = false
    visible(timeUs)
  })
  window.addEventListener('focus', () => { focused = true; visible() })
  document.addEventListener('visibilitychange', () => visible())
  new IntersectionObserver(entries => {
    intersecting = entries.at(-1).isIntersecting
    visible()
  }).observe(stage)
  const observer = new ResizeObserver(resize)
  observer.observe(stage)
  observer.observe(element('hud'))
  hdr.onchange = select
  high.addEventListener('change', select)
  function monitor() {
    matchMedia('(resolution: ' + devicePixelRatio + 'dppx)').addEventListener('change', () => {
      monitor()
      resize()
      select()
    }, {once:true})
  }
  monitor()
  if (document.fullscreenEnabled && game.requestFullscreen) {
    fullscreen.hidden = false
    fullscreen.onclick = async () => {
      try {
        if (document.fullscreenElement) await document.exitFullscreen()
        else await game.requestFullscreen()
      } catch {
        text('screen', 'The browser denied fullscreen. Windowed play is available.')
      }
    }
    document.addEventListener('fullscreenchange', () => {
      button(fullscreen, document.fullscreenElement ? 'Exit fullscreen' : 'Fullscreen')
      resize()
      select()
    })
  } else text('screen', 'Fullscreen is unavailable in this browser.')
}

open().catch(fail)
