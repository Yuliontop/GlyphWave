// Physical pixel dimensions: viewport.xy, cell.zw
struct Display { dims:vec4u, options:vec4u }
@group(0) @binding(0) var<uniform> display: Display;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) texel: vec2f,
    @location(1) @interpolate(flat) ink: vec3f,
    @location(2) @interpolate(flat) paper: vec3f,
    @location(3) @interpolate(flat) drift: vec2f,
    @location(4) @interpolate(flat) carousel: vec3f,
    @location(5) under: vec2f,
    @location(6) @interpolate(flat) effect: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32,
          @location(0) packed: u32, @location(1) fg: vec4f, @location(2) bg: vec4f) -> Out {
    let dims=display.dims;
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
        // Only carousel ink repurposes alpha as a local text effect.
        let code = round(fg.a * 255.);
        let swell = select((255. - code) / 127., 0., code < 128.);
        let split = max(0., (127. - code) / 127.);
        let pivot = vec2f(0.5, 0.63);
        let local = (vec2f(corner) + part) / zoom;
        let coord = vec2f(tile) + (pivot + (local - pivot) / (1. + vec2f(0.10, 0.245) * swell)) * extent;
        let under_id = u32(round(bg.a * 255.));
        let under = vec2f((vec2u(under_id % 32u, under_id / 32u) + corner) * cell);
        return Out(vec4f(clip,0.,1.), coord, fg.rgb, bg.rgb, vec2f(f32(tile.y), f32(tile.y)+extent.y),
            vec3f(1., f32(tile.x), select(0., 0.85, (flags & 128u) != 0u)), under,
            vec2f(extent.x, swell - split));
    }
    return Out(vec4f(clip, 0., 1.), vec2f(tile) + uv * size, ink, paper, drift, vec3f(0.),vec2f(0.), vec2f(0.));
}

fn row_coverage(p: vec2i, bounds: vec2f, style: vec3f) -> f32 {
    if p.y < i32(bounds.x) || p.y >= i32(bounds.y) { return 0.; }
    let center = textureLoad(atlas, p, 0).r;
    if style.z > 0. && p.x > i32(style.y) {
        return max(center, style.z * textureLoad(atlas, p - vec2i(1,0), 0).r);
    }
    return center;
}

fn column_coverage(p: vec2i, frac: f32, in: Out) -> f32 {
    if p.x < i32(in.carousel.y) || p.x >= i32(in.carousel.y + in.effect.x) { return 0.; }
    return mix(row_coverage(p, in.drift, in.carousel),
        row_coverage(p + vec2i(0,1), in.drift, in.carousel), frac);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    var coverage: f32;
    var paper = in.paper;
    var ink = in.ink;
    if in.carousel.x > 0. {
        paper = mix(vec3f(7.,12.,25.)/255., in.paper, textureLoad(atlas,vec2i(in.under),0).r);
        let y = in.texel.y - 0.5;
        let x = in.texel.x - 0.5;
        let p = vec2i(i32(floor(x)), i32(floor(y)));
        let f = fract(y);
        if in.effect.y > 0. {
            coverage = mix(column_coverage(p, f, in), column_coverage(p + vec2i(1,0), f, in), fract(x));
        } else {
            let q = vec2i(i32(in.texel.x), p.y);
            coverage = column_coverage(q, f, in);
            if in.effect.y < 0. {
                // Tear two narrow bands inside the stutter. The base stays
                // legible and every displaced sample stays in this glyph.
                let strength = -in.effect.y;
                let v = (in.texel.y - in.drift.x) / (in.drift.y - in.drift.x);
                let dy = v + strength * 0.085;
                let band = select(0., 1., dy > 0.35 && dy < 0.44)
                         - select(0., 1., dy > 0.62 && dy < 0.70);
                let offset = vec2i(i32(round(in.effect.x * strength * 0.20)), 0);
                let cyan = column_coverage(q - offset, f, in);
                let pink = column_coverage(q + offset, f, in);
                let shifted = select(pink, cyan, band > 0.);
                coverage = mix(coverage, shifted, abs(band) * strength * 0.87);
                paper = mix(paper, vec3f(0.23,0.98,1.), cyan * strength * 0.88);
                paper = mix(paper, vec3f(1.,0.23,0.61), pink * strength * 0.84);
                ink = mix(ink, vec3f(1.,0.9,1.), strength * 0.6);
            }
        }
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
    let flags = display.options.w;
    var rgb = mix(paper, ink, coverage);
    // Sample the neighbouring texels of this glyph for a local phosphor glow.
    if (flags & 1u) != 0u && coverage < 1. && dot(ink,vec3f(0.333))>0.20 {
        let p = vec2i(in.texel);
        let size = vec2i(display.dims.zw);
        let low = select((p / size) * size,vec2i(i32(in.carousel.y),i32(in.drift.x)),in.carousel.x>0.);
        let high = select(low+size,vec2i(i32(in.carousel.y+in.effect.x),i32(in.drift.y)),in.carousel.x>0.)-vec2i(1);
        let ax=vec2i(1,0);
        let ay=vec2i(0,1);
        let halo=textureLoad(atlas,clamp(p+ax,low,high),0).r+textureLoad(atlas,clamp(p-ax,low,high),0).r
            +textureLoad(atlas,clamp(p+ay,low,high),0).r+textureLoad(atlas,clamp(p-ay,low,high),0).r;
        rgb+=ink*(1.-coverage)*min(0.34,halo*0.135);
    }
    if (flags & 4u) != 0u {
        let weights = vec3f(0.27,0.6,0.13);
        let tint = vec3f(display.options.xyz)/255.;
        let luma = dot(rgb,weights);
        let peak = max(max(rgb.r,rgb.g),rgb.b);
        if (flags & 8u) != 0u {
            // Preserve neutral text and lift dark accents enough to read over navy.
            let lift = max(0.,0.58-dot(tint,weights));
            let color = mix(tint,vec3f(1.),lift/(1.-dot(tint,weights)+0.001));
            let amount = smoothstep(0.17,0.36,peak-min(min(rgb.r,rgb.g),rgb.b));
            rgb = mix(rgb,color*peak,amount);
        } else {
            let level = max(luma,peak*0.82);
            let color = mix(tint,vec3f(1.),smoothstep(0.68,1.,luma));
            rgb = mix(rgb,color*level,smoothstep(0.05,0.21,level));
        }
    }
    if (flags & 2u) != 0u && u32(in.pos.y)%3u==0u { rgb*=0.82; }

    return vec4f(select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045)), 1.);
}
