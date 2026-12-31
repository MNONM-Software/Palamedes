struct View {
    view_projection: mat4x4f,
    viewport: vec4f,
}

struct Finish {
    // The world position of the bottom left corner of the screen.
    corner: vec2f,
    // Screen pixels per art pixel.
    zoom: f32,
    bloom: f32,
    vignette: f32,
    // These only fill the 16 bytes that WebGL2 asks for.
    filler_a: f32,
    filler_b: f32,
    filler_c: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> finish: Finish;
// Adding up the lights reads the relief. Joining reads the colors, and then the light.
@group(1) @binding(0) var first: texture_2d<f32>;
@group(1) @binding(1) var second: texture_2d<f32>;
// Only joining reads it: what spills from the bright places.
@group(1) @binding(2) var third: texture_2d<f32>;

struct Glow {
    @builtin(position) position: vec4f,
    @location(0) world: vec2f,
    @location(1) @interpolate(flat, either) center: vec2f,
    @location(2) @interpolate(flat, either) radius_height: vec2f,
    @location(3) @interpolate(flat, either) color: vec3f,
}

// The square around a light.
@vertex
fn glow_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2f,
    @location(1) radius_height: vec2f,
    @location(2) color: vec4f,
) -> Glow {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    var out: Glow;
    out.world = center + corner * radius_height.x;
    out.position = view.view_projection * vec4f(out.world, 0.0, 1.0);
    out.center = center;
    out.radius_height = radius_height;
    out.color = color.rgb;
    return out;
}

// How much light arrives. It is kept at half, because the texture ends at 1.
@fragment
fn glow_fragment(in: Glow) -> @location(0) vec4f {
    // From the center of the art pixel, so that the light has pixels as large as the art.
    let away = in.center - (floor(in.world) + 0.5);
    let part = length(away) / in.radius_height.x;
    if part >= 1.0 {
        return vec4f(0.0);
    }
    let fade = (1.0 - part * part) * (1.0 - part * part);
    let facing = (textureLoad(first, vec2i(in.position.xy), 0).xyz * 255.0 - 128.0) / 127.0;
    // What is flat receives all of it at any distance. What is tilted gains or loses.
    let direction = normalize(vec3f(away, max(in.radius_height.y, 0.01)));
    let shade = max(facing.z + dot(facing.xy, direction.xy), 0.0);
    return vec4f(in.color * fade * shade * 0.5, 0.0);
}

// One triangle that covers the whole screen.
@vertex
fn join_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn join_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(position.xy);
    let lit = textureLoad(first, pixel, 0).rgb * textureLoad(second, pixel, 0).rgb * 2.0;
    // The center of the art pixel, so that both have pixels as large as the art.
    let size = vec2f(textureDimensions(first));
    let above = vec2f(position.x, size.y - position.y);
    let world = floor(finish.corner + above / finish.zoom) + 0.5;
    let from_corner = (world - finish.corner) * finish.zoom;
    let center = vec2f(from_corner.x, size.y - from_corner.y);
    // 0 in the middle of the screen and 1 in the corners.
    let away = length(center / size * 2.0 - 1.0) / sqrt(2.0);
    let shade = 1.0 - finish.vignette * smoothstep(0.4, 1.0, away);
    return vec4f((lit + spilled(center) * finish.bloom) * shade, 1.0);
}

// World units per pixel of the texture of the bloom. The same as in `lights.rs`.
const BLOOM_PIXEL: f32 = 2.0;

// Mixes the four closest pixels.
fn spilled(point: vec2f) -> vec3f {
    let place = point / (BLOOM_PIXEL * finish.zoom) - 0.5;
    let corner = vec2i(floor(place));
    let part = fract(place);
    let above = mix(spilled_at(corner), spilled_at(corner + vec2i(1, 0)), part.x);
    let below = mix(spilled_at(corner + vec2i(0, 1)), spilled_at(corner + vec2i(1, 1)), part.x);
    return mix(above, below, part.y);
}

fn spilled_at(place: vec2i) -> vec3f {
    let last = vec2i(textureDimensions(third)) - 1;
    return textureLoad(third, clamp(place, vec2i(0), last), 0).rgb;
}

// Keeps only what is very bright. Each pixel covers two by two of the art.
@fragment
fn bright_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let start = floor(position.xy) * BLOOM_PIXEL;
    let last = vec2i(textureDimensions(first)) - 1;
    var sum = vec3f(0.0);
    for (var index = 0u; index < 4u; index++) {
        let art = start + vec2f(f32(index & 1u), f32(index >> 1u)) + 0.5;
        let pixel = min(vec2i(art * finish.zoom), last);
        let lit = textureLoad(first, pixel, 0).rgb * textureLoad(second, pixel, 0).rgb * 2.0;
        sum += lit * smoothstep(0.7, 1.2, max(lit.r, max(lit.g, lit.b)));
    }
    return vec4f(sum / 4.0, 1.0);
}

@fragment
fn blur_across_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return blurred(vec2i(position.xy), vec2i(1, 0));
}

@fragment
fn blur_along_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return blurred(vec2i(position.xy), vec2i(0, 1));
}

fn blurred(place: vec2i, step: vec2i) -> vec4f {
    let last = vec2i(textureDimensions(first)) - 1;
    var sum = vec3f(0.0);
    var total = 0.0;
    for (var index = -6; index <= 6; index++) {
        let weight = exp(-f32(index * index) / 8.0);
        let near = clamp(place + step * index, vec2i(0), last);
        sum += textureLoad(first, near, 0).rgb * weight;
        total += weight;
    }
    return vec4f(sum / total, 1.0);
}
