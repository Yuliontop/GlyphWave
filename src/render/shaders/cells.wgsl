// Physical pixel dimensions: viewport.xy, cell.zw
@group(0) @binding(0) var<uniform> dims: vec4u;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) texel: vec2f,
    @location(1) @interpolate(flat) ink: vec3f,
    @location(2) @interpolate(flat) paper: vec3f,
    @location(3) tile_y: f32,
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
    // Four adjacent cells can display quadrants of a single large glyph.
    let flags = (packed >> 16u) & 255u;
    let quadrant = vec2u(flags & 1u, (flags >> 1u) & 1u);
    var uv = select(vec2f(corner), vec2f(corner + quadrant) * 0.5, (flags & 4u) != 0u);
    // Clip the drifting letter at the fragment, without stretching either half.
    let fine = i32(flags >> 4u);
    let scale = select(1., 2., (flags & 4u) != 0u);
    if fine != 0 { uv.y += (8. - f32(fine)) / (16. * scale); }
    return Out(vec4f(clip, 0., 1.), vec2f(tile) + uv * vec2f(cell) * select(1., 2., (flags & 8u) != 0u), mix(paper, fg.rgb, fg.a), paper, uv.y);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let coverage = select(0., textureLoad(atlas, vec2i(in.texel), 0).r, in.tile_y >= 0. && in.tile_y < 1.);
    let rgb = mix(in.paper, in.ink, coverage);
    return vec4f(select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045)), 1.);
}
