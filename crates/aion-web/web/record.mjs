export function attach(scene, tools, notice) {
  const button = document.createElement('button')
  const dot = document.createElement('span')
  button.id = 'record'
  button.append(dot)
  function update() {
    const {recording, build} = scene.catalog()
    const description = recording ? 'Stop and download take' : 'Record gameplay'
    button.title = description + ' · ' + build
    button.setAttribute('aria-label', description)
    button.setAttribute('aria-pressed', String(recording))
    dot.style.cssText = 'display:block;width:13px;height:13px;background:#ff6a75;border-radius:' + (recording ? '2px' : '100%')
  }
  button.onclick = () => {
    try {
      notice.hidden = true
      if (scene.catalog().recording) {
        const bytes = scene.file(13)
        const link = document.createElement('a')
        link.href = URL.createObjectURL(new Blob([bytes], {type:'application/octet-stream'}))
        link.download = 'take.aion'
        link.click()
        requestAnimationFrame(() => URL.revokeObjectURL(link.href))
      } else {
        scene.file(12)
      }
    } catch (error) {
      notice.textContent = error.message
      notice.hidden = false
    }
    update()
  }
  update()
  tools.prepend(button)
}
