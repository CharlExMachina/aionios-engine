import {bindKeyboard, bindPointer, BrowserGamepads, eventTimeUs} from '../../aion-input/web/input.mjs'

export function bindControls(bindings, {send, toggle, devices, audio}, target = window) {
  const pads = new BrowserGamepads({target, navigator:target.navigator})
  const aliases = new Map()
  const held = new Map()
  const pointers = []
  const listeners = []
  let padStatus = ''

  function edge(code, source, down, timeUs, cancel = false) {
    const active = held.get(code) ?? new Set()
    if (down) {
      held.set(code, active)
      active.add(source)
      if (active.size > 1) return true
    } else {
      if (!active.delete(source) || active.size) return
      held.delete(code)
    }
    const accepted = send({type:'key', code, down, timeUs, cancel})
    if (!accepted) held.delete(code)
    const binding = aliases.get(code)
    binding.node.classList.toggle('held', binding.keys.some(key => held.has(key)))
    return accepted
  }

  for (const binding of bindings) {
    const {node, code, keys} = binding
    for (const key of keys) aliases.set(key, binding)
    pointers.push(bindPointer(node, {
      down: (event, time) => edge(code, event.pointerId, true, time),
      up: (event, time, cancel) => edge(code, event.pointerId, false, time, cancel)
    }))
    const menu = event => event.preventDefault()
    const click = event => {
      if (event.detail !== 0) return
      const time = eventTimeUs(event)
      edge(code, node, true, time)
      edge(code, node, false, time)
    }
    node.addEventListener('contextmenu', menu)
    node.addEventListener('click', click)
    listeners.push(() => {
      node.removeEventListener('contextmenu', menu)
      node.removeEventListener('click', click)
    })
  }
  const keyboard = bindKeyboard({
    target,
    down(event, time) {
      if (event.ctrlKey || event.metaKey || event.altKey) return
      if (event.code === 'F8') {
        toggle()
        return true
      }
      if (event.code === 'Space' && event.target.closest?.('button')) return
      if (aliases.has(event.code)) return edge(event.code, 'keyboard', true, time)
    },
    up(event, time) {
      if (aliases.has(event.code)) edge(event.code, 'keyboard', false, time)
    }
  })

  return {
    dispose() {
      keyboard.dispose()
      pads.dispose()
      for (const pointer of pointers) pointer.dispose()
      for (const remove of listeners) remove()
    },
    clear() {
      held.clear()
      keyboard.reset()
      pads.reset()
      for (const pointer of pointers) pointer.reset()
      for (const {node} of bindings) node.classList.remove('held')
      audio.clear()
    },
    play:audio.play,
    poll(time, emit) {
      pads.poll(time, emit)
      const status = pads.access === 'blocked' ? 'Gamepad access is blocked.' :
        pads.access === 'unavailable' ? 'Gamepads are unavailable in this browser.' :
        pads.unsupported ? 'A controller needs a standard gamepad mapping.' :
        pads.connected ? 'Connected gamepads · ' + pads.connected :
        'Press a button on a standard gamepad to connect.'
      if (status !== padStatus) devices(padStatus = status)
    }
  }
}

export function sound(change, Audio = globalThis.AudioContext) {
  let context, gain, enabled = false
  function clear() {
    gain?.disconnect()
    gain = null
  }
  function unavailable() {
    clear()
    enabled = false
    change(false, 'Sound is unavailable. You can keep playing without audio.')
  }
  if (!Audio) unavailable()
  async function toggle() {
    try {
      if (enabled) {
        clear()
        enabled = false
      } else {
        context ??= new Audio()
        await context.resume()
        enabled = true
      }
      change(enabled)
    } catch {
      unavailable()
    }
  }
  function play(events) {
    if (!enabled || !events.length) return
    try {
      if (!gain) {
        gain = context.createGain()
        gain.connect(context.destination)
      }
      for (const event of events) {
        for (const {hz, endHz, ms, delayMs, gain:level} of event.tones) {
          const osc = context.createOscillator(), volume = context.createGain()
          const start = context.currentTime + delayMs * .001, end = start + ms * .001
          osc.frequency.setValueAtTime(hz, start)
          osc.frequency.linearRampToValueAtTime(endHz, end)
          volume.gain.setValueAtTime(0, start)
          volume.gain.linearRampToValueAtTime(level, start + Math.min(.005, ms * .0001))
          volume.gain.linearRampToValueAtTime(0, end)
          osc.connect(volume)
          volume.connect(gain)
          osc.start(start)
          osc.stop(end)
        }
      }
    } catch {
      unavailable()
    }
  }
  return {toggle, clear, play}
}
