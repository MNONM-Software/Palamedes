struct View {
    view_projection: mat4x4f,
    // From the world to what the sun sees.
    shadow: mat4x4f,
    // And how far it sees.
    eye: vec4f,
    // Towards the sun, and the meters of a pixel of the shadow.
    sun: vec4f,
    sun_light: vec4f,
    // From the sky, and from the floor.
    ambient: vec4f,
    ground: vec4f,
    // What is far fades into this.
    background: vec4f,
    // Of the eye. The last two reach the right and the upper side of the screen, at one meter.
    forward: vec4f,
    right: vec4f,
    up: vec4f,
    // Exposure, contrast, saturation and vignette.
    look: vec4f,
    // Of the corners: strength, reach in meters, and pixels of a meter at one meter.
    corners: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var images: texture_2d_array<f32>;
@group(1) @binding(1) var image_sampler: sampler;
@group(1) @binding(2) var shadows: texture_depth_2d;
@group(1) @binding(3) var shadow_sampler: sampler_comparison;
// What the previous pass left.
@group(2) @binding(0) var before: texture_2d<f32>;

struct Corner {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) place: vec2f,
    // sRGB, and whether it takes the tint of the copy.
    @location(3) color: vec4f,
    // Layer, gloss and metal.
    @location(4) surface: vec4u,
    // Of the copy: where it is and how much it is turned.
    @location(5) copy_place: vec4f,
    @location(6) copy_scale: f32,
    @location(7) copy_tint: vec4f,
}

struct Surface {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) place: vec2f,
    @location(3) color: vec3f,
    // Gloss and metal.
    @location(4) shine: vec2f,
    @location(5) @interpolate(flat, either) layer: u32,
}

// Around the vertical.
fn turned(vector: vec3f, angle: f32) -> vec3f {
    let c = cos(angle);
    let s = sin(angle);
    return vec3f(c * vector.x + s * vector.z, vector.y, c * vector.z - s * vector.x);
}

fn world_place(in: Corner) -> vec3f {
    return in.copy_place.xyz + turned(in.position * in.copy_scale, in.copy_place.w);
}

fn to_linear(color: vec3f) -> vec3f {
    let low = color / 12.92;
    let high = pow((color + 0.055) / 1.055, vec3f(2.4));
    return select(high, low, color <= vec3f(0.04045));
}

fn to_srgb(color: vec3f) -> vec3f {
    let low = color * 12.92;
    let high = 1.055 * pow(max(color, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, color <= vec3f(0.0031308));
}

@vertex
fn shadow_vertex(in: Corner) -> @builtin(position) vec4f {
    return view.shadow * vec4f(world_place(in), 1.0);
}

@vertex
fn vertex(in: Corner) -> Surface {
    var out: Surface;
    out.world = world_place(in);
    out.position = view.view_projection * vec4f(out.world, 1.0);
    out.normal = turned(in.normal.xyz, in.copy_place.w);
    out.place = in.place;
    let tint = mix(vec3f(1.0), to_linear(in.copy_tint.rgb), in.color.a);
    out.color = to_linear(in.color.rgb) * tint;
    out.shine = vec2f(in.surface.yz) / 255.0;
    out.layer = in.surface.x;
    return out;
}

// The part of the sun that arrives, from 0 to 1. Mixes four places, for a soft edge.
fn sunlit(world: vec3f, normal: vec3f) -> f32 {
    // A bit out of the surface, so that it does not give shadow to itself.
    let place = view.shadow * vec4f(world + normal * view.sun.w * 1.5, 1.0);
    let point = vec2f(place.x + 1.0, 1.0 - place.y) / 2.0;
    let pixel = 1.0 / vec2f(textureDimensions(shadows));
    var sum = 0.0;
    for (var index = 0u; index < 4u; index++) {
        let step = (vec2f(f32(index & 1u), f32(index >> 1u)) - 0.5) * 1.5;
        sum += textureSampleCompareLevel(shadows, shadow_sampler, point + step * pixel, place.z);
    }
    // There are no shadows far from the target. They end little by little.
    let out = max(abs(place.x), abs(place.y));
    return mix(sum / 4.0, 1.0, smoothstep(0.85, 0.98, out));
}

// What comes from around: the sky above, and the light that the floor returns below.
fn around(direction: vec3f) -> vec3f {
    return mix(view.ground.rgb, view.ambient.rgb, direction.y * 0.5 + 0.5);
}

// What a mirror sees: the floor, the horizon and the sky.
fn mirrored(direction: vec3f) -> vec3f {
    let above = mix(view.background.rgb, view.ambient.rgb, clamp(direction.y, 0.0, 1.0));
    return mix(view.ground.rgb, above, smoothstep(-0.1, 0.1, direction.y));
}

// The corners are calculated with half of the pixels. What they leave is an image of 8 bits, that
// every browser can draw to: first where the surface looks, or how open it is, and then how far it
// is, in two parts. The square root gives more detail to what is near.
fn pack_depth(depth: f32) -> vec2f {
    let whole = floor(sqrt(clamp(depth / view.eye.w, 0.0, 1.0)) * 65535.0 + 0.5);
    let high = floor(whole / 256.0);
    return vec2f(high, whole - high * 256.0) / 255.0;
}

fn unpack_depth(packed: vec2f) -> f32 {
    let part = (packed.x * 65280.0 + packed.y * 255.0) / 65535.0;
    return part * part * view.eye.w;
}

// A direction in two numbers: it is folded over a square.
fn pack_normal(normal: vec3f) -> vec2f {
    let flat = normal.xz / (abs(normal.x) + abs(normal.y) + abs(normal.z));
    let folded = (1.0 - abs(flat.yx)) * select(vec2f(-1.0), vec2f(1.0), flat >= vec2f(0.0));
    return select(folded, flat, normal.y >= 0.0) * 0.5 + 0.5;
}

fn unpack_normal(packed: vec2f) -> vec3f {
    let flat = packed * 2.0 - 1.0;
    let y = 1.0 - abs(flat.x) - abs(flat.y);
    let folded = (1.0 - abs(flat.yx)) * select(vec2f(-1.0), vec2f(1.0), flat >= vec2f(0.0));
    let side = select(folded, flat, y >= 0.0);
    return normalize(vec3f(side.x, y, side.y));
}

@fragment
fn near_fragment(in: Surface) -> @location(0) vec4f {
    let away = in.world - view.eye.xyz;
    var normal = normalize(in.normal);
    if dot(normal, away) > 0.0 {
        normal = -normal;
    }
    return vec4f(pack_normal(normal), pack_depth(dot(away, view.forward.xyz)));
}

fn place_of(pixel: vec2i, size: vec2f, depth: f32) -> vec3f {
    let side = (vec2f(pixel) + 0.5) / size * 2.0 - 1.0;
    let way = view.forward.xyz + view.right.xyz * side.x - view.up.xyz * side.y;
    return view.eye.xyz + way * depth;
}

const TRIES: i32 = 12;

// How open to the sky each place is: looks for what rises around it. It is the "scalable ambient
// obscurance" of McGuire, Mara and Luebke.
@fragment
fn corners_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(position.xy);
    let own = textureLoad(before, pixel, 0);
    let depth = unpack_depth(own.zw);
    let last = vec2i(textureDimensions(before)) - 1;
    let size = vec2f(last + 1);
    let reach = view.corners.y;
    let pixels = min(reach * view.corners.z / max(depth, 0.01), 90.0);
    if depth >= view.eye.w * 0.999 || pixels < 1.0 {
        return vec4f(1.0, 0.0, own.zw);
    }
    let place = place_of(pixel, size, depth);
    let normal = unpack_normal(own.xy);
    // Each pixel turns its tries, and the next pass mixes the neighbors.
    let spin = fract(52.9829189 * fract(dot(position.xy, vec2f(0.06711056, 0.00583715)))) * 6.2832;
    let margin = 0.03 + depth * 0.0006;
    var sum = 0.0;
    for (var index = 0; index < TRIES; index++) {
        let part = (f32(index) + 0.5) / f32(TRIES);
        let angle = f32(index) * 2.39996 + spin;
        let step = vec2f(cos(angle), sin(angle)) * max(part * pixels, 1.0);
        let other = clamp(vec2i(position.xy + step), vec2i(0), last);
        let found = place_of(other, size, unpack_depth(textureLoad(before, other, 0).zw)) - place;
        let square = dot(found, found);
        let close = max(1.0 - square / (reach * reach), 0.0);
        sum += close * max(dot(found, normal) - margin, 0.0) / (sqrt(square) + 0.01);
    }
    let open = max(1.0 - view.corners.x * 5.0 * sum / f32(TRIES), 0.0);
    return vec4f(open, 0.0, own.zw);
}

// Mixes each pixel with its neighbors, but not with what is behind or in front of it.
@fragment
fn soften_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(position.xy);
    let own = textureLoad(before, pixel, 0);
    let depth = unpack_depth(own.zw);
    let last = vec2i(textureDimensions(before)) - 1;
    var sum = own.x;
    var weight = 1.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let other = textureLoad(before, clamp(pixel + vec2i(x, y), vec2i(0), last), 0);
            let part = max(1.0 - abs(unpack_depth(other.zw) - depth) / (0.3 + depth * 0.01), 0.0);
            sum += other.x * part;
            weight += part;
        }
    }
    return vec4f(sum / weight, 0.0, own.zw);
}

// How open a pixel of the scene is: the four nearest answers, more the ones at its same distance.
fn open_at(position: vec2f, depth: f32) -> f32 {
    if view.corners.x <= 0.0 {
        return 1.0;
    }
    let last = vec2i(textureDimensions(before)) - 1;
    let point = position / 2.0 - 0.5;
    let first = floor(point);
    let part = point - first;
    var sum = 0.0;
    var weight = 0.0;
    for (var index = 0; index < 4; index++) {
        let step = vec2f(f32(index & 1), f32(index >> 1u));
        let near = mix(1.0 - part, part, step);
        let found = textureLoad(before, clamp(vec2i(first + step), vec2i(0), last), 0);
        let same = 1.0 / (0.05 + abs(unpack_depth(found.zw) - depth));
        let own = (near.x * near.y + 0.001) * same;
        sum += found.x * own;
        weight += own;
    }
    return sum / weight;
}

fn finished(light: vec3f) -> vec3f {
    // The contrast turns around the middle gray.
    let exposed = pow(max(light * view.look.x, vec3f(0.0)) / 0.18, vec3f(view.look.y)) * 0.18;
    let gray = vec3f(dot(exposed, vec3f(0.2126, 0.7152, 0.0722)));
    let color = max(mix(gray, exposed, view.look.z), vec3f(0.0));
    // What is too bright is squeezed, to not lose its color at once.
    let squeezed = 0.7 + 0.3 * tanh((color - 0.7) / 0.3);
    return select(color, squeezed, color > vec3f(0.7));
}

@fragment
fn fragment(in: Surface, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let image = textureSample(images, image_sampler, in.place, in.layer).rgb;
    let own = image * in.color;
    let to_eye = view.eye.xyz - in.world;
    let away = length(to_eye);
    let looking = to_eye / away;
    // Thin things are seen from both sides.
    var normal = normalize(in.normal);
    if dot(normal, looking) < 0.0 && !front {
        normal = -normal;
    }
    let gloss = in.shine.x * in.shine.x;
    let metal = in.shine.y;

    let open = open_at(in.position.xy, -dot(to_eye, view.forward.xyz));
    // A corner loses the sky, and also a bit of the sun that comes from the walls around.
    let sun = view.sun_light.rgb * sunlit(in.world, normal) * mix(1.0, open, 0.35);
    let facing = max(dot(normal, view.sun.xyz), 0.0);
    var light = own * (1.0 - metal * gloss) * (sun * facing + around(normal) * open);

    // What shines returns what is around, more when it is seen from the side.
    let side = pow(1.0 - max(dot(normal, looking), 0.0), 5.0);
    let mirror = mix(vec3f(0.04), own, metal);
    let returned = (mirror + (1.0 - mirror) * side) * gloss;
    let middle = normalize(looking + view.sun.xyz);
    let spark = pow(max(dot(normal, middle), 0.0), mix(8.0, 400.0, gloss)) * facing;
    light += returned * (mirrored(reflect(-looking, normal)) * open + sun * spark * 8.0);

    let far = smoothstep(0.5, 1.0, away / view.eye.w);
    return vec4f(mix(finished(light), view.background.rgb, far), 1.0);
}

// One triangle that covers the whole screen.
@vertex
fn finish_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// The screen expects the sRGB numbers.
@fragment
fn finish_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let color = textureLoad(before, vec2i(position.xy), 0).rgb;
    let side = position.xy / vec2f(textureDimensions(before)) * 2.0 - 1.0;
    let dark = view.look.w * smoothstep(0.3, 2.0, dot(side, side));
    return vec4f(to_srgb(color * (1.0 - dark)), 1.0);
}
