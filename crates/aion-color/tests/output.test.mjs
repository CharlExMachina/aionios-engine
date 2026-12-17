import {test} from 'node:test'
import assert from 'node:assert/strict'
import {extendedDisplay,peakNits,whiteNits} from '../web/output.mjs'

Object.assign(globalThis,{
  GPUTextureUsage:{COPY_SRC:1,COPY_DST:2,TEXTURE_BINDING:4,RENDER_ATTACHMENT:16},
  GPUBufferUsage:{MAP_READ:1,COPY_DST:8},
  GPUMapMode:{READ:1},
  GPUShaderStage:{FRAGMENT:2},
})

const half=v=>new Uint16Array(new Float16Array([v]).buffer)[0]
const span=peakNits/whiteNits-1
const gain=(1+span*2/(span+2))/3
const surfaceWords=linear=>[3,.5,.25].map(v=>v*gain).map(v=>linear?v:1.055*v**(1/2.4)-.055).map(half).concat(half(1))
const copyRows=[[0x4200,0x3800,0x3400,0x3c00],[0x3400,0x4000,0x3800,0x3c00]]

function words(size,rows){
  const data=new Uint16Array(size/2)
  rows.forEach((row,i)=>data.set(row,128*i))
  return data.buffer
}

function fakeGl({float=true,storage=true,attributes=true,probe=true,probeOptions}={}){
  const gl={RGBA8:1,RGBA16F:2,NO_ERROR:0,COLOR:3,SCISSOR_TEST:4,error:0,
    drawingBufferColorSpace:'srgb',drawingBufferWidth:0,drawingBufferHeight:0,
    getError(){const e=this.error;this.error=0;return e},
    getExtension(name){
      if(name==='WEBGL_lose_context')return {loseContext(){}}
      return float?{}:null
    },
    getContextAttributes(){return {alpha:true}},
    clearBufferfv(){},enable(){},scissor(){},
    isContextLost(){return false},
  }
  if(storage)gl.drawingBufferStorage=function(format,w,h){
    if(storage==='rgba8-only'&&format===this.RGBA16F){this.error=1;return}
    this.format=format;this.drawingBufferWidth=w;this.drawingBufferHeight=h
  }
  if(!attributes)gl.getContextAttributes=()=>({alpha:false})
  gl.canvas={width:4,height:4,ownerDocument:{createElement:()=>({
    getContext:()=>probe?fakeGl(probeOptions):null,
  })}}
  return gl
}

function fakeGpu({adapter=true,context=true,linear=true,extended=true,surface,copy=copyRows,fault=null}={}){
  const log={codes:[],copies:0,writes:0,destroyed:false,textures:[],unconfigured:false}
  let config
  const device={
    lost:new Promise(()=>{}),
    addEventListener(){},
    pushErrorScope(){},
    popErrorScope:async()=>fault,
    createShaderModule({code}){log.codes.push(code);return {}},
    createBindGroupLayout:()=>({}),
    createPipelineLayout:()=>({}),
    createRenderPipelineAsync:async()=>({getBindGroupLayout:()=>({})}),
    createBindGroup:()=>({}),
    createTexture(desc){log.textures.push(desc.format);return {destroy(){},createView:()=>({})}},
    createBuffer:({size})=>({
      mapAsync:async()=>{},
      getMappedRange:()=>size===256?words(256,[surface??surfaceWords(config.colorSpace==='srgb-linear')]):words(512,copy),
      unmap(){},destroy(){},
    }),
    createCommandEncoder:()=>({
      beginRenderPass:()=>({setPipeline(){},setBindGroup(){},draw(){},end(){}}),
      copyTextureToBuffer(){},
      finish:()=>({}),
    }),
    queue:{
      writeTexture(){log.writes++},
      copyExternalImageToTexture(){log.copies++},
      submit(){},
      onSubmittedWorkDone:async()=>{},
    },
    destroy(){log.destroyed=true},
  }
  const ctx={
    configure(c){
      if(c.colorSpace==='srgb-linear'&&!linear)throw TypeError('srgb-linear unsupported')
      config=c
    },
    getConfiguration:()=>({...config,toneMapping:extended?config.toneMapping:{mode:'standard'}}),
    getCurrentTexture:()=>({createView:()=>({})}),
    unconfigure(){log.unconfigured=true},
  }
  const gpu={requestAdapter:async()=>adapter?{requestDevice:async()=>device}:null}
  const canvas={width:0,height:0,getContext:kind=>kind==='webgpu'&&context?ctx:null}
  return {gpu,canvas,log}
}

function install(gpu){
  Object.defineProperty(globalThis,'navigator',{value:gpu?{gpu}:{},configurable:true,writable:true})
}

async function open(options={},gl=null,half=true){
  const fake=fakeGpu(options)
  install(fake.gpu)
  const losses=[]
  const display=await extendedDisplay(fake.canvas,reason=>losses.push(reason),half,gl)
  return {display,losses,...fake}
}

async function refused(options,message){
  const fake=fakeGpu(options)
  install(fake.gpu)
  await assert.rejects(extendedDisplay(fake.canvas,()=>{},true,null),{message})
  return fake.log
}

test('a browser without WebGPU leaves the host on its SDR view',async()=>{
  install(null)
  await assert.rejects(extendedDisplay({},()=>{}),{message:'WebGPU unavailable for extended output'})
})

test('a missing adapter or canvas context refuses extended output',async()=>{
  await refused({adapter:false},'No WebGPU display adapter')
  const log=await refused({context:false},'WebGPU canvas unavailable')
  assert.ok(log.destroyed)
})

test('a canvas without extended tone mapping refuses extended output',async()=>{
  const log=await refused({extended:false},'Extended canvas mode unavailable')
  assert.ok(log.destroyed&&log.unconfigured)
})

test('a surface that clamps highlights fails its readback probe',async()=>{
  const log=await refused({surface:[half(1),half(.5*gain),half(.25*gain),half(1)]},'Surface failed extended-range readback')
  assert.ok(log.destroyed)
})

test('a validation error during negotiation refuses extended output',async()=>{
  await refused({fault:{message:'invalid pipeline'}},'invalid pipeline')
})

test('a linear sRGB canvas presents without a transfer function',async()=>{
  const {display,log}=await open()
  assert.equal(display.info.space,'srgb-linear')
  assert.equal(display.info.toneMapping,'extended')
  assert.ok(!log.codes[0].includes('1.055*pow'))
  display.info.probe.forEach((v,i)=>assert.ok(Math.abs(v-[3,.5,.25][i]*gain)<=.005))
  assert.equal(display.info.transfer,'readback')
  assert.equal(display.info.transferReason,'Float canvas copy not requested')
  assert.equal(display.prepare(4,4),false)
  display.close()
  assert.ok(log.destroyed)
  assert.throws(()=>display.draw(new Uint16Array(4),1,1),{message:'Extended output retired'})
})

test('an extended sRGB canvas applies the transfer function in the shader',async()=>{
  const {display,log}=await open({linear:false})
  assert.equal(display.info.space,'srgb')
  assert.ok(log.codes[0].includes('1.055*pow(mapped,vec3f(1./2.4))'))
  display.close()
})

test('single-precision input uses an rgba32float source texture',async()=>{
  const {display,log}=await open({},null,false)
  assert.equal(display.info.half,false)
  assert.deepEqual(log.textures,['rgba32float'])
  assert.equal(display.info.transferReason,'Float canvas copy not requested')
  display.close()
})

test('a WebGL float canvas that survives the copy probe is copied directly',async()=>{
  const gl=fakeGl()
  const {display,log}=await open({},gl)
  assert.equal(display.info.transfer,'float-canvas')
  assert.equal(display.info.transferReason,null)
  assert.equal(display.prepare(4,4),true)
  assert.equal(gl.format,gl.RGBA16F)
  assert.equal(gl.drawingBufferColorSpace,'srgb-linear')
  const copies=log.copies
  display.draw(gl.canvas,4,4)
  assert.equal(log.copies,copies+1)
  display.draw(new Uint16Array(64),4,4)
  assert.equal(log.writes,2)
  display.close()
  assert.equal(gl.format,gl.RGBA8)
  assert.equal(gl.drawingBufferColorSpace,'srgb')
})

test('each failed WebGL copy probe selects float readback',async()=>{
  for(const [gl,reason] of [
    [fakeGl({storage:false}),'No floating-point canvas storage'],
    [fakeGl({attributes:false}),'No floating-point canvas storage'],
    [fakeGl({probe:false}),'No probe context'],
    [fakeGl({probeOptions:{float:false}}),'Float canvas unavailable'],
    [fakeGl({probeOptions:{storage:'rgba8-only'}}),'Float canvas unavailable'],
  ]){
    const {display}=await open({},gl)
    assert.equal(display.info.transfer,'readback')
    assert.equal(display.info.transferReason,reason)
    assert.equal(display.prepare(4,4),false)
    display.close()
  }
  const {display}=await open({copy:[copyRows[1],copyRows[0]]},fakeGl())
  assert.equal(display.info.transferReason,'Float copy failed range, gamma or orientation probe')
  display.close()
})

test('a float canvas that cannot be allocated at frame size falls back to readback',async()=>{
  const gl=fakeGl({storage:'rgba8-only'})
  const {display}=await open({},gl)
  assert.equal(display.info.transfer,'float-canvas')
  assert.equal(display.prepare(4,4),false)
  assert.equal(display.info.transfer,'readback')
  assert.equal(display.info.transferReason,'Float canvas allocation failed')
  assert.equal(display.prepare(4,4),false)
  display.close()
})
