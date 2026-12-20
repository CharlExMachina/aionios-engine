export function preference(id, resolve, storage = () => localStorage) {
  const key = 'aionios.' + id + '.vsync'
  let store, warning = '', on = false
  try {
    const candidate = storage()
    const saved = candidate.getItem(key)
    if (saved !== null && saved !== 'off' && saved !== 'on') throw Error()
    on = saved === 'on'
    store = candidate
  } catch {
    warning = 'The saved VSync setting could not be read. Changes apply to this session.'
  }
  let status = resolve(on)
  return {
    get on() { return on },
    get warning() { return warning },
    get pending() { return status.requested !== (on ? 'on' : 'off') },
    toggle() {
      on = !on
      if (!store) return
      try {
        store.setItem(key, on ? 'on' : 'off')
        warning = ''
      } catch {
        warning = 'VSync changed for this session. The browser could not save it.'
      }
    },
    apply() {
      if (this.pending) status = resolve(on)
      return status
    }
  }
}

export function drive(scene, controls, surface, clock) {
  let state = scene.focus(clock.now())
  let starting = true
  let ticket = null, visible = true, lost = false, failed = false
  let dirty = true, full = true, awaiting = null

  function cancel() {
    if (ticket) clock.cancel(ticket.id)
    ticket = awaiting = null
  }
  function guard(action) {
    return (...args) => {
      if (failed) return
      try {
        return action(...args)
      } catch (error) {
        failed = true
        cancel()
        controls.clear()
        surface.fail(error)
      }
    }
  }
  function update(next) {
    if (next.epoch !== state.epoch) full = true
    if (next.paused !== state.paused || next.epoch !== state.epoch) controls.clear()
    dirty ||= next.changed
    state = next
    surface.status(state, lost)
  }
  function schedule() {
    if (ticket || !visible || lost || failed || state.phase === 'inspectOnly') return
    const current = {}
    ticket = current
    current.id = clock.request(() => {
      if (ticket !== current) return
      step()
      ticket = null
      if (dirty || awaiting || state.phase === 'live') schedule()
    })
  }
  function redraw() {
    awaiting = null
    dirty = true
    schedule()
  }
  const input = guard(event => {
    if (starting || !visible || lost || state.phase !== 'live') return false
    update(scene.input(clock.now(), event))
    return state.accepted
  })
  const step = guard(() => {
    surface.configure()
    if (starting && !full) {
      if (!surface.ready()) return
      starting = false
      surface.started()
    }
    if (!starting && state.phase === 'live') {
      controls.poll(clock.now(), input)
      if (failed) return
      const next = scene.advance(clock.now())
      update(next)
      controls.play(next.events)
    }
    if (awaiting) {
      if (!surface.ready()) return
      const {epoch, tick} = awaiting
      awaiting = null
      update(scene.ready(epoch, tick))
      return
    }
    if (!dirty || !surface.ready() || state.phase === 'inspectOnly') return
    const frame = scene.frame({...surface.view(), full})
    if (frame.epoch !== state.epoch || frame.tick !== state.tick) throw Error('Stale scene frame')
    if (!surface.submit(frame)) return
    dirty = full = false
    if (state.phase === 'waitingForFrame') awaiting = {epoch:frame.epoch, tick:frame.tick}
  })

  surface.status(state, false)
  schedule()
  return {
    input, redraw,
    select: id => {
      if (!visible || lost || failed || state.phase !== 'live') return false
      update(scene.select(id, clock.now()))
      redraw()
      return state.accepted
    },
    visible: guard((show, timeUs = clock.now()) => {
      if (visible === show) return
      visible = show
      controls.clear()
      if (!show) {
        cancel()
        if (!starting || state.phase !== 'live') update(scene.suspend(clock.now(), timeUs))
      } else {
        update(scene.focus(clock.now()))
        redraw()
      }
    }),
    lost: guard(() => {
      if (lost) return
      lost = true
      cancel()
      controls.clear()
      update(scene.lost(clock.now(), state.epoch))
      surface.release()
    }),
    restored: guard(() => {
      if (!lost || state.phase === 'inspectOnly') return
      surface.restore(state.path)
      full = true
      lost = false
      surface.status(state, false)
      redraw()
    }),
    resume: guard(() => {
      if (!visible || lost || state.phase !== 'waitingForResume') return
      controls.clear()
      update(scene.resume(state.epoch, clock.now()))
      redraw()
    })
  }
}
