// Physical pixel dimensions: viewport.xy, cell.zw
@group(0) @binding(0) var<uniform> dims: vec4u;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) offset: vec2i,
    @location(1) @interpolate(flat) ink: vec3f,
    @location(2) @interpolate(flat) paper: vec3f,
}

@vertex
fn vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32,
          @location(0) packed: u32, @location(1) fg: vec4f, @location(2) bg: vec4f) -> Out {
    let cell = dims.zw;
    let cols = dims.x / cell.x;
    let origin = vec2u(i % cols, i / cols) * cell + (dims.xy % cell) / 2u;
    let corner = vec2u(v & 1u, v >> 1u);
    let pixel = vec2f(origin + corner * cell);
    let clip = pixel / vec2f(dims.xy) * vec2f(2., -2.) + vec2f(-1., 1.);
    let id = packed & 0xffffu;
    let tile = vec2u(id % 32u, id / 32u) * cell;
    let paper = bg.rgb * bg.a;
    return Out(vec4f(clip, 0., 1.), vec2i(tile) - vec2i(origin), mix(paper, fg.rgb, fg.a), paper);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let coverage = textureLoad(atlas, vec2i(in.pos.xy) + in.offset, 0).r;
    let rgb = mix(in.paper, in.ink, coverage);
    return vec4f(select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045)), 1.);
}
