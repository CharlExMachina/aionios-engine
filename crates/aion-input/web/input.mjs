// Browser hosts import only the devices they use. No DOM access or global
// listeners at import time. All timestamps use the host's microsecond clock.

/** Snapshot the standard Gamepad layout. Slot numbers are browser indices.
 * Poll once before advancing the host clock, even when several ticks are due.
 * Each event owns its values, since browsers can mutate live Gamepad objects.
 */
export class BrowserGamepads {
  constructor({slots = 4, navigator = globalThis.navigator, target = globalThis.window} = {}) {
    this.navigator = navigator
    this.access = 'unavailable'
    this.slots = Array(slots).fill(null)
    this.target = target
    // Same-model replacements can have identical ids, axes and buttons.
    // Drain the interruption on the next poll alongside other game inputs.
    this.unplug = ({gamepad}) => {
      const last = this.slots[gamepad.index]
      if (last && last.id === gamepad.id) last.removed = true
    }
    target?.addEventListener('gamepaddisconnected', this.unplug)
    this.connected = 0
    this.unsupported = 0
  }

  // Re-sample on the next poll so the host can require neutral, preserving
  // enough identity to disconnect a pad that vanished during the pause.
  reset() {
    for (const last of this.slots) if (last) last.refresh = true
  }

  dispose() {
    this.target?.removeEventListener('gamepaddisconnected', this.unplug)
    this.slots.length = this.connected = this.unsupported = 0
  }

  poll(timeUs, emit) {
    if (!this.slots.length) return
    let states
    try {
      states = this.navigator?.getGamepads?.()
      this.access = states ? 'available' : 'unavailable'
    } catch {
      // Permission loss must also retire the last known held buttons.
      this.access = 'blocked'
    }
    this.connected = 0
    this.unsupported = 0
    for (let slot = 0; slot < this.slots.length; slot++) {
      let pad = states?.[slot], last = this.slots[slot]
      if (pad?.connected === false) pad = null
      if (pad && pad.mapping !== 'standard') {
        this.unsupported++
        pad = null
      }
      if (last && (last.removed || !pad || pad.id !== last.id)) {
        this.slots[slot] = last = null
        emit({type:'disconnected', slot, timeUs})
      }
      if (!pad) continue
      if (last?.refresh) last = null
      this.connected++
      let buttons = 0
      for (let i = 0; i < 16; i++) {
        if (pad.buttons[i]?.pressed) buttons |= 1 << i
      }
      const x = pad.axes[0] || 0, y = pad.axes[1] || 0
      if (last && last.x === x && last.y === y && last.buttons === buttons) continue
      const next = last ?? (this.slots[slot] = {id:pad.id})
      next.x = x
      next.y = y
      next.buttons = buttons
      emit({type:last ? 'changed' : 'connected', slot, timeUs, x, y, buttons})
    }
  }
}

/** Time in the page's performance.now() domain. Legacy epoch timestamps and
 * missing stamps use observation time instead of delaying an edge indefinitely. */
export function eventTimeUs(event, nowUs = Math.round(performance.now() * 1000)) {
  const stamp = Math.round(event.timeStamp * 1000)
  return stamp > 0 && stamp <= nowUs + 1000 ? stamp : nowUs
}

/** Return true from down to consume a key and receive its matching up.
 * A later change of focus, modifiers or binding context can't orphan the hold. */
export function bindKeyboard({down, up, target = globalThis.window}) {
  const held = new Set()
  function press(e) {
    if (held.has(e.code)) {
      e.preventDefault()
      return
    }
    if (!e.repeat && down(e, eventTimeUs(e))) {
      held.add(e.code)
      e.preventDefault()
    }
  }
  function lift(e) {
    if (!held.delete(e.code)) return
    e.preventDefault()
    up?.(e, eventTimeUs(e))
  }
  target.addEventListener('keydown', press)
  target.addEventListener('keyup', lift)
  return {
    reset() { held.clear() },
    dispose() {
      target.removeEventListener('keydown', press)
      target.removeEventListener('keyup', lift)
      held.clear()
    }
  }
}

/** Capture one pointer per control. Bind separate elements for multitouch. */
export function bindPointer(node, {accept, down, move, up}) {
  let owner = null
  function press(e) {
    if (e.button !== 0 || owner !== null || (accept && !accept(e))) return
    try { node.setPointerCapture(e.pointerId) } catch { return }
    owner = e.pointerId
    e.preventDefault()
    down(e, eventTimeUs(e))
  }
  function end(e) {
    if (e.pointerId !== owner) return
    owner = null
    up(e, eventTimeUs(e), e.type !== 'pointerup')
  }
  const events = {pointerdown:press, pointerup:end, pointercancel:end, lostpointercapture:end}
  if (move) events.pointermove = e => {
    if (e.pointerId !== owner) return
    for (const point of e.getCoalescedEvents?.() ?? []) move(point, eventTimeUs(point))
    move(e, eventTimeUs(e))
  }
  function reset() {
    const id = owner
    owner = null
    if (id !== null && node.hasPointerCapture(id)) node.releasePointerCapture(id)
  }
  for (const [type, fn] of Object.entries(events)) node.addEventListener(type, fn)
  return {
    reset,
    dispose() {
      reset()
      for (const [type, fn] of Object.entries(events)) node.removeEventListener(type, fn)
    }
  }
}

/** Let the host decide how to suspend or cancel active input. Blur and tab
 * visibility changes may both fire for one interruption. */
export function onFocusLoss(lose, target = globalThis.window) {
  const doc = target.document
  const blur = e => lose(e, eventTimeUs(e))
  const changed = e => { if (doc.hidden) blur(e) }
  target.addEventListener('blur', blur)
  doc.addEventListener('visibilitychange', changed)
  return () => {
    target.removeEventListener('blur', blur)
    doc.removeEventListener('visibilitychange', changed)
  }
}
