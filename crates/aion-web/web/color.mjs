import {extendedDisplay} from '../../aion-color/web/output.mjs'

export function colorOutput(gl, report, redraw, probe = extendedDisplay) {
  let generation = 0, active = null
  function release() {
    generation++
    if (active) {
      active.screen.close()
      active.canvas.remove()
      active = null
    }
  }
  function fallback(message) {
    release()
    report('SDR', message)
    redraw()
  }
  async function select(highRange, reduced, enabled = true) {
    release()
    if (!enabled) return fallback('Extended output is disabled.')
    if (reduced) return fallback('Reduced graphics mode uses SDR.')
    if (!highRange) return fallback('The browser reports a standard dynamic range display.')
    if (!gl.getExtension('EXT_color_buffer_float') && !gl.getExtension('EXT_color_buffer_half_float'))
      return fallback('Floating-point color is unavailable.')
    const token = generation
    const canvas = gl.canvas.ownerDocument.createElement('canvas')
    const lost = reason => {
      if (generation === token) fallback(reason)
    }
    report('SDR', 'Checking extended color support.')
    redraw()
    try {
      const screen = await probe(canvas, lost, true, gl)
      if (generation !== token) return screen.close()
      if (screen.info.transfer !== 'float-canvas') {
        screen.close()
        return fallback(screen.info.transferReason)
      }
      canvas.hidden = true
      canvas.setAttribute('aria-hidden', 'true')
      gl.canvas.after(canvas)
      active = {canvas, screen, busy:false}
      redraw()
    } catch (error) {
      lost(error.message)
    }
  }
  function present(draw) {
    const entry = active
    if (!entry) return draw(false)
    const {width, height} = gl.canvas
    const {screen, canvas} = entry
    try {
      if (!screen.prepare(width, height)) throw Error(screen.info.transferReason)
      draw(true)
      screen.draw(gl.canvas, width, height)
      entry.busy = true
      screen.ready().then(() => { entry.busy = false }, error => {
        if (entry === active) fallback(error.message)
      })
      if (canvas.hidden) {
        canvas.hidden = false
        report('HDR', 'Extended WebGPU output with linear color transfer.')
      }
    } catch (error) {
      fallback(error.message)
      draw(false)
    }
  }
  return {select, release, present, ready:() => !active?.busy}
}
