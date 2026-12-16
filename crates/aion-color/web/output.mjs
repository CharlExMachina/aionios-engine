// Aionios web output. Same relative linear Rec.709 source, reference white,
// shared highlight gain and PQ function as output.rs and video.rs.
// A physical output is renegotiated per surface. An offscreen target is
// independent of the OS setting, document visibility and animation clock.
export const whiteNits=203, peakNits=1000

export const paintToLinearGLSL=`
  vec3 aionLinear(vec3 c) {
    c=max(c,vec3(0.));
    return mix(c/12.92,pow((c+.055)/1.055,vec3(2.4)),step(vec3(.04045),c));
  }
`

// RGBA8 is a byte transport for pairs of P010 little-endian words here.
// No sRGB conversion, blending, dithering, 8-bit picture or multi-sampling.
// The first H rows are Y. The next H/2 rows are centered, interleaved CbCr.
// gl.readPixels starts at row 0, so row 0 of the destination stores the top.
export const p010FragmentGLSL=`
  precision highp float;
  precision highp int;
  uniform highp sampler2D scene;
  uniform highp sampler2D overlay;
  uniform ivec4 rect;
  uniform int height;
  ${paintToLinearGLSL}
  vec3 pq(vec3 nits) {
    vec3 p=pow(clamp(nits*.0001,0.,1.),vec3(2610./16384.));
    return pow((3424./4096.+2413./128.*p)/(1.+2392./128.*p),vec3(2523./32.));
  }
  vec3 source(ivec2 at) {
    ivec2 p=at-rect.xy;
    if(any(lessThan(p,ivec2(0)))||any(greaterThanEqual(p,rect.zw)))return vec3(0.);
    p.y=rect.w-1-p.y;
    vec3 c=max(texelFetch(scene,p,0).rgb,vec3(0.));
    vec4 hud=texelFetch(overlay,p,0);
    c=mix(c,aionLinear(hud.rgb),hud.a);
    const float span=${peakNits}./${whiteNits}.-1.;
    float h=max(1.,max(c.r,max(c.g,c.b))), e=h-1.;
    c*=(1.+span*e/(span+e))/h*${whiteNits}.;
    const mat3 to2020=mat3(.627403896,.069097289,.016391439,
                            .329283038,.919540395,.088013308,
                            .043313066,.011362316,.895595253);
    return pq(to2020*c);
  }
  float luma(vec3 c){return dot(c,vec3(.2627,.678,.0593));}
  vec2 word(float v){
    float code=floor(v+.5);
    return vec2(mod(code,4.)*64.,floor(code*.25))/255.;
  }
  void main(){
    ivec2 p=ivec2(gl_FragCoord.xy);
    p.x*=2;
    if(p.y<height){
      float a=luma(source(p)), b=luma(source(p+ivec2(1,0)));
      gl_FragColor=vec4(word(64.+876.*a),word(64.+876.*b));
    }else{
      p.y=2*(p.y-height);
      vec3 c=.25*(source(p)+source(p+ivec2(1,0))+source(p+ivec2(0,1))+source(p+ivec2(1,1)));
      float y=luma(c);
      gl_FragColor=vec4(word(512.+448.*(c.b-y)/.9407),word(512.+448.*(c.r-y)/.7373));
    }
  }
`

// Browser EDR uses a relative surface. 1 is diffuse white. Only the OS
// and display know the actual available headroom at the viewer's settings.
const displayWGSL=`
  @group(0) @binding(0) var image:texture_2d<f32>;
  @vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
    let xy=array<vec2f,3>(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3));
    return vec4f(xy[i],0,1);
  }
  @fragment fn fs(@builtin(position) p:vec4f)->@location(0) vec4f{
    let loc=vec2i(i32(p.x),i32(textureDimensions(image).y)-1-i32(p.y));
    let c=max(textureLoad(image,loc,0).rgb,vec3f(0.));
    let h=max(1.,max(c.x,max(c.y,c.z)));
    let e=h-1.;
    let span=${peakNits}./${whiteNits}.-1.;
    let mapped=c*((1.+span*e/(e+span))/h);
    return vec4f(mapped,1.);
  }`

export async function extendedDisplay(canvas,onLoss,half=true){
  if(!navigator.gpu)throw Error('WebGPU unavailable for extended output')
  const adapter=await navigator.gpu.requestAdapter()
  if(!adapter)throw Error('No WebGPU display adapter')
  const device=await adapter.requestDevice()
  const ctx=canvas.getContext('webgpu')
  const format='rgba16float'
  let alive=true,texture,group
  const close=()=>{
    if(!alive)return
    alive=false
    ctx?.unconfigure()
    texture?.destroy()
    device.destroy()
  }
  const lost=reason=>{if(alive){close();onLoss(reason)}}
  device.lost.then(info=>lost(info.message||'display device lost'))
  device.addEventListener('uncapturederror',e=>lost(e.error.message))
  try {
    if(!ctx)throw Error('WebGPU canvas unavailable')
    const setup=colorSpace=>ctx.configure({device,format,colorSpace,alphaMode:'opaque',
      toneMapping:{mode:'extended'},usage:GPUTextureUsage.RENDER_ATTACHMENT|GPUTextureUsage.COPY_SRC})
    try{setup('srgb-linear')}catch{setup('srgb')}
    const cfg=ctx.getConfiguration?.()
    if(cfg?.toneMapping?.mode!=='extended'||cfg.format!==format||
        !['srgb','srgb-linear'].includes(cfg.colorSpace))throw Error('Extended canvas mode unavailable')
    const linear=cfg.colorSpace==='srgb-linear'
    const code=linear?displayWGSL:displayWGSL.replace('return vec4f(mapped,1.);',
      'return vec4f(select(mapped*12.92,1.055*pow(mapped,vec3f(1./2.4))-.055,mapped>vec3f(.0031308)),1.);')
    device.pushErrorScope('validation')
    const shader=device.createShaderModule({code})
    const bindLayout=device.createBindGroupLayout({entries:[{binding:0,visibility:GPUShaderStage.FRAGMENT,
      texture:{sampleType:'unfilterable-float'}}]})
    const pipeline=await device.createRenderPipelineAsync({
      layout:device.createPipelineLayout({bindGroupLayouts:[bindLayout]}),vertex:{module:shader,entryPoint:'vs'},
      fragment:{module:shader,entryPoint:'fs',targets:[{format}]}})
    function draw(pixels,w,h,probe=false){
      if(!alive)throw Error('Extended output retired')
      if(!texture||w!==canvas.width||h!==canvas.height){
        texture?.destroy()
        canvas.width=w;canvas.height=h
        texture=device.createTexture({size:[w,h],format:half?format:'rgba32float',usage:GPUTextureUsage.TEXTURE_BINDING|GPUTextureUsage.COPY_DST})
        group=device.createBindGroup({layout:pipeline.getBindGroupLayout(0),entries:[{binding:0,resource:texture.createView()}]})
      }
      device.queue.writeTexture({texture},pixels,{bytesPerRow:w*(half?8:16)},[w,h])
      const target=ctx.getCurrentTexture(), e=device.createCommandEncoder()
      const pass=e.beginRenderPass({colorAttachments:[{view:target.createView(),loadOp:'clear',clearValue:[0,0,0,1],storeOp:'store'}]})
      pass.setPipeline(pipeline);pass.setBindGroup(0,group);pass.draw(3);pass.end()
      let result
      if(probe){
        result=device.createBuffer({size:256,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ})
        e.copyTextureToBuffer({texture:target},{buffer:result,bytesPerRow:256},[1,1])
      }
      device.queue.submit([e.finish()])
      return result
    }
    // Exercise the real final pass on the configured surface. Check a 3x
    // highlight and two midtones so both clamping and double gamma fail.
    const test=draw(half?new Uint16Array([0x4200,0x3800,0x3400,0x3c00]):new Float32Array([3,.5,.25,1]),1,1,true)
    await test.mapAsync(GPUMapMode.READ)
    const words=Array.from(new Uint16Array(test.getMappedRange()).slice(0,4))
    test.unmap();test.destroy()
    const fault=await device.popErrorScope()
    if(fault)throw Error(fault.message)
    const span=peakNits/whiteNits-1
    const gain=(1+span*2/(span+2))/3
    const unpack=x=>2**((x>>10)-15)*(1+(x&1023)/1024)
    const expected=[3,.5,.25].map(v=>v*gain).map(v=>linear?v:1.055*v**(1/2.4)-.055)
    if(!alive||expected.some((v,i)=>Math.abs(unpack(words[i])-v)>.005))
      throw Error('Surface failed extended-range readback')
    return {draw,close,ready:()=>device.queue.onSubmittedWorkDone(),info:{half,format,space:cfg.colorSpace,toneMapping:'extended',probe:words.slice(0,3).map(unpack)}}
  }catch(e){close();throw e}
}
