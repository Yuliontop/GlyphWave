// Physical pixel dimensions: viewport.xy, cell.zw
@group(0) @binding(0) var<uniform> dims: vec4u;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) texel: vec2f,
    @location(1) @interpolate(flat) ink: vec3f,
    @location(2) @interpolate(flat) paper: vec3f,
    @location(3) @interpolate(flat) drift: vec2f,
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
    let uv = select(vec2f(corner), vec2f(corner + quadrant) * 0.5, (flags & 4u) != 0u);
    let scale = select(1., 2., (flags & 4u) != 0u);
    let size = vec2f(cell) * select(1., 2., (flags & 8u) != 0u);
    let drift = vec2f(f32(flags >> 4u) * size.y / (64. * scale), f32(tile.y) + size.y);
    return Out(vec4f(clip, 0., 1.), vec2f(tile) + uv * size, mix(paper, fg.rgb, fg.a), paper, drift);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    // Interpolate only moving lyrics, never sample the next glyph in the atlas.
    let uv = vec2i(in.texel) + vec2i(0, i32(in.drift.x));
    var coverage = textureLoad(atlas, uv, 0).r;
    if in.drift.x > 0. {
        let edge = i32(in.drift.y);
        let below = select(0., textureLoad(atlas, uv + vec2i(0, 1), 0).r, uv.y + 1 < edge);
        coverage = select(0., mix(coverage, below, fract(in.drift.x)), uv.y < edge);
    }
    let rgb = mix(in.paper, in.ink, coverage);
    return vec4f(select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045)), 1.);
}
