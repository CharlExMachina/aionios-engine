from pathlib import Path as P
import os
h=P(os.environ['LAB'])
d=P('pkg/kernel_race_vulkan')
p=d/'package.blood'
p.write_text((h/"mirror"/p).read_text().replace('    deps: [','    deps: [\n        Dep { name: "aion.rays" },\n        Dep { name: "aion.pack" },'))
p=P('pkg/ray_debug/shelf.blood')
s=(h/'run/pkg/ray_debug/shelf.blood').read_text()
s=s[s.index('fn Reader.form'):s.index('pub fn Shelf.assets')].replace('Shelf','District')
s=s.replace('if r.u32() != MARK { fail std.NotFound {} }','''let mark = r.u32()
    if mark != 0x53594152 {
        let count = mark.to_u64()
        let _ = r.take(8)
        let _ = r.take(r.u32().to_u64() * 12)
        let cards: Vec<Form> = []
        for _ in 0..count {
            let _ = r.take(24)
            let (n,m) = (r.u32().to_u64(),r.u32().to_u64())
            let form = Form { points: Vec.with_capacity(n), indices: Vec.with_capacity(m) }
            for _ in 0..n {
                let position = [r.f32(),r.f32(),r.f32()]
                let normal = [r.f32(),r.f32(),r.f32()]
                let uv = [r.f32(),r.f32()]
                let tint = r.u32()
                form.points.push(aion.scene.Vertex { position, normal, uv, tint: [tint.to_u8(), (tint >> 8).to_u8(), (tint >> 16).to_u8(), (tint >> 24).to_u8()] })
            }
            for _ in 0..m { form.indices.push(r.u32()) }
            if m > 0 { cards.push(form) }
        }
        return District { walls: Form { points: [], indices: [] }, cards, masks: [], places: [], asks: [], counts: [] }
    }''').replace('let _ = r.take(r.u32().to_u64() * 12)','let kinds = r.u32().to_u64()\n        let _ = r.take(kinds * 12)').replace('DENSE_BYTES','3145824').replace(', std.NotFound','')
s=s[:s.index('    let pixels:')]+'''    District { walls, cards: groups, masks: [[]], places: [], asks: [], counts: [] }
}

pub fn District.models(s: District) -> Vec<aion.scene.Mesh> from { s } {
    let out: Vec<aion.scene.Mesh> = []
    if !s.walls.indices.is_empty() { out.push(aion.scene.Mesh { texture: .None, vertices: s.walls.points.view_of(), indices: s.walls.indices.view_of(), skin: .None }) }
    for f in s.cards { if !f.indices.is_empty() { out.push(aion.scene.Mesh { texture: .None, vertices: f.points.view_of(), indices: f.indices.view_of(), holes: !s.masks.is_empty(), skin: .None }) } }
    out
}
'''
p.write_text((h/'mirror'/p).read_text()+'\n'+s)
held=(P('pkg/pack-make/held.blood')).read_text().replace('namespace aion.pack.make','namespace aion.kernel.race.vulkan')
(d/'held.blood').write_text(held)
p=d/'main.blood'
s=(h/'mirror'/p).read_text()
s=s.replace('rounds: u64, folder: str) needs','rounds: u64, folder: str, meshes: [aion.scene.Mesh], packed: Held) needs').replace('time(shelf, built, rounds)?','time(shelf, built, rounds, meshes, packed)?').replace('stage: aion.vulkan.Offscreen, rounds: u64) needs { Rig }','stage: aion.vulkan.Offscreen, rounds: u64, meshes: [aion.scene.Mesh], packed: Held) needs { Rig, std.sys.Clock }')
s=s[:s.index('    for round in 0..rounds')]+(h/'timber-time').read_text()+s[s.index('pub fn main'):]
s=s.replace('try { act(shelf, rounds, args[2])? }','''let district = aion.ray.debug.District.read(args[3])?
                let meshes = district.models()
                let start = std.perf.now_ns()
                let wood = aion.rays.Timber.new(meshes)
                let made = std.perf.now_ns()
                let raw = wood.packed()
                let held = Held.of(raw)
                std.sys.Stdio.write_out("meshes ${meshes.len()} raw ${raw.len()} packed ${held.bytes.len() + held.ends.len() * 4 + 16} build ${made - start} pack ${std.perf.now_ns() - made}\\n")?
                try { act(shelf, rounds, args[2], meshes, held)? }''')
p.write_text(s)
