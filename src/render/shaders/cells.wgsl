// Physical pixel dimensions: viewport.xy, cell.zw
@group(0) @binding(0) var<uniform> dims: vec4u;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) texel: vec2f,
    @location(1) @interpolate(flat) ink: vec3f,
    @location(2) @interpolate(flat) paper: vec3f,
    @location(3) @interpolate(flat) drift: vec2f,
    @location(4) @interpolate(flat) carousel: vec3f,
    @location(5) under: vec2f,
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
    let scroll = packed >> 24u;
    let ink = mix(paper, fg.rgb, fg.a);
    if scroll != 0u {
        let part = vec2f(f32(flags & 3u), f32((flags >> 2u) & 3u) - f32(scroll - 1u) / 254.);
        let zoom = f32((flags >> 4u) & 3u);
        let extent = vec2f(cell) * select(1., zoom, (flags & 64u) != 0u);
        let coord = vec2f(tile) + (vec2f(corner) + part) * extent / zoom;
        let under_id = u32(round(bg.a * 255.));
        let under = vec2f((vec2u(under_id % 32u, under_id / 32u) + corner) * cell);
        return Out(vec4f(clip,0.,1.), coord, fg.rgb, bg.rgb, vec2f(f32(tile.y), f32(tile.y)+extent.y),
            vec3f(1., f32(tile.x), select(0., 0.85, (flags & 128u) != 0u)), under);
    }
    return Out(vec4f(clip, 0., 1.), vec2f(tile) + uv * size, ink, paper, drift, vec3f(0.),vec2f(0.));
}

fn row_coverage(p: vec2i, bounds: vec2f, style: vec3f) -> f32 {
    if p.y < i32(bounds.x) || p.y >= i32(bounds.y) { return 0.; }
    let center = textureLoad(atlas, p, 0).r;
    if style.z > 0. && p.x > i32(style.y) {
        return max(center, style.z * textureLoad(atlas, p - vec2i(1,0), 0).r);
    }
    return center;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    var coverage: f32;
    var paper = in.paper;
    if in.carousel.x > 0. {
        paper = mix(vec3f(7.,12.,25.)/255., in.paper, textureLoad(atlas,vec2i(in.under),0).r);
        let y = in.texel.y - 0.5;
        let p = vec2i(i32(in.texel.x), i32(floor(y)));
        coverage = mix(row_coverage(p, in.drift, in.carousel),
            row_coverage(p + vec2i(0,1), in.drift, in.carousel), fract(y));
    } else {
    // Interpolate only moving lyrics, never sample the next glyph in the atlas.
    let uv = vec2i(in.texel) + vec2i(0, i32(in.drift.x));
    coverage = textureLoad(atlas, uv, 0).r;
    if in.drift.x > 0. {
        let edge = i32(in.drift.y);
        let below = select(0., textureLoad(atlas, uv + vec2i(0, 1), 0).r, uv.y + 1 < edge);
        coverage = select(0., mix(coverage, below, fract(in.drift.x)), uv.y < edge);
    }
    }
    let rgb = mix(paper, in.ink, coverage);
    return vec4f(select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045)), 1.);
}
