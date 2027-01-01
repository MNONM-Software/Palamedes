struct View {
    view_projection: mat4x4f,
    // From the world to what the sun sees.
    shadow: mat4x4f,
    // And how far it sees.
    eye: vec4f,
    // Towards the sun, and the meters of a pixel of the shadow, or 0 without shadows.
    sun: vec4f,
    sun_light: vec4f,
    // From the sky, and from the floor.
    ambient: vec4f,
    ground: vec4f,
    // What is far fades into this.
    background: vec4f,
    // Of the eye. The last two reach the right and the upper side of the screen, at one meter. Their
    // last numbers are the pixels of the window.
    forward: vec4f,
    right: vec4f,
    up: vec4f,
    // Exposure, contrast, saturation and vignette.
    look: vec4f,
    // Of the corners: strength, reach in meters, and pixels of a meter at one meter.
    corners: vec4f,
    // Of the haze: its color, and the part of it that a meter has.
    haze: vec4f,
    // Its height, how much what shines spills, how far there are lamps, and the height of the target.
    air: vec4f,
    // Of the clouds: cover, shade, and how many are in a meter.
    clouds: vec4f,
    // Where the wind took them, and the middle of the lamps.
    places: vec4f,
    // Of the water: its color, and how many meters of it hide the floor.
    water: vec4f,
    // The size of its waves, how high they are, and the time.
    waves: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var images: texture_2d_array<f32>;
@group(1) @binding(1) var image_sampler: sampler;
@group(1) @binding(2) var shadows: texture_depth_2d;
@group(1) @binding(3) var shadow_sampler: sampler_comparison;
// The light of the lamps, seen from above.
@group(1) @binding(4) var lamps: texture_2d<f32>;
// What the previous pass left.
@group(2) @binding(0) var before: texture_2d<f32>;
@group(3) @binding(0) var spilled: texture_2d<f32>;

struct Corner {
    @location(0) position: vec3f,
    // Its last number is how much is seen of what is painted.
    @location(1) normal: vec4f,
    @location(2) place: vec2f,
    // sRGB, and whether it takes the tint of the copy.
    @location(3) color: vec4f,
    // Layer, gloss, metal and the layer of the relief.
    @location(4) surface: vec4u,
    // Of the copy: where it is and how much it is turned.
    @location(5) copy_place: vec4f,
    // Its scale, and how much it is turned around its front.
    @location(6) copy_size: vec2f,
    // With how much it shines.
    @location(7) copy_tint: vec4f,
    // Its last number is the layer of what shines.
    @location(8) emission: vec4f,
}

// The same, for what only needs to know where things are.
struct Bare {
    @location(0) position: vec3f,
    @location(5) copy_place: vec4f,
    // Its scale, and how much it is turned around its front.
    @location(6) copy_size: vec2f,
}

struct Surface {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) place: vec2f,
    @location(3) color: vec3f,
    // Gloss and metal.
    @location(4) shine: vec2f,
    // Of the color, of the relief and of what shines. The layer 0 is white.
    @location(5) @interpolate(flat, either) layers: vec3u,
    @location(6) emission: vec3f,
    @location(7) opacity: f32,
}

// Around the vertical.
fn turned(vector: vec3f, angle: f32) -> vec3f {
    let c = cos(angle);
    let s = sin(angle);
    return vec3f(c * vector.x + s * vector.z, vector.y, c * vector.z - s * vector.x);
}

// Around its front, as a wheel.
fn spun(vector: vec3f, angle: f32) -> vec3f {
    let c = cos(angle);
    let s = sin(angle);
    return vec3f(c * vector.x - s * vector.y, s * vector.x + c * vector.y, vector.z);
}

fn world_place(position: vec3f, copy_place: vec4f, copy_size: vec2f) -> vec3f {
    return copy_place.xyz + turned(spun(position, copy_size.y) * copy_size.x, copy_place.w);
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
fn shadow_vertex(in: Bare) -> @builtin(position) vec4f {
    return view.shadow * vec4f(world_place(in.position, in.copy_place, in.copy_size), 1.0);
}

struct Near {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
}

@vertex
fn near_vertex(in: Bare) -> Near {
    let world = world_place(in.position, in.copy_place, in.copy_size);
    return Near(view.view_projection * vec4f(world, 1.0), world);
}

@vertex
fn vertex(in: Corner) -> Surface {
    var out: Surface;
    out.world = world_place(in.position, in.copy_place, in.copy_size);
    out.position = view.view_projection * vec4f(out.world, 1.0);
    out.normal = turned(spun(in.normal.xyz, in.copy_size.y), in.copy_place.w);
    out.place = in.place;
    let tint = mix(vec3f(1.0), to_linear(in.copy_tint.rgb), in.color.a);
    out.color = to_linear(in.color.rgb) * tint;
    out.shine = vec2f(in.surface.yz) / 255.0;
    out.layers = vec3u(in.surface.xw, u32(round(in.emission.a * 255.0)));
    out.emission = to_linear(in.emission.rgb) * in.copy_tint.a;
    out.opacity = in.normal.w;
    return out;
}

// The part of the sun that arrives, from 0 to 1. Mixes nine places, for a soft edge: with a sun
// that moves, the pixels of a hard one would be seen jumping.
fn sunlit(world: vec3f, normal: vec3f) -> f32 {
    // What looks to the other side has no sun to lose.
    if view.sun.w <= 0.0 || dot(normal, view.sun.xyz) <= 0.0 {
        return 1.0;
    }
    // A bit out of the surface, so that it does not give shadow to itself.
    let place = view.shadow * vec4f(world + normal * view.sun.w * 1.5, 1.0);
    let point = vec2f(place.x + 1.0, 1.0 - place.y) / 2.0;
    let pixel = 1.0 / vec2f(textureDimensions(shadows));
    var sum = 0.0;
    for (var index = 0; index < 9; index++) {
        let step = vec2f(f32(index % 3), f32(index / 3)) - 1.0;
        let weight = (2.0 - abs(step.x)) * (2.0 - abs(step.y));
        let at = point + step * 1.4 * pixel;
        sum += weight * textureSampleCompareLevel(shadows, shadow_sampler, at, place.z);
    }
    // There are no shadows far from the target. They end little by little.
    let out = max(abs(place.x), abs(place.y));
    return mix(sum / 16.0, 1.0, smoothstep(0.85, 0.98, out));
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

fn random(cell: vec2f) -> f32 {
    let mixed = fract(cell.xyx * vec3f(0.1031, 0.103, 0.0973));
    let more = mixed + dot(mixed, mixed.yzx + 33.33);
    return fract((more.x + more.y) * more.z);
}

fn noise(place: vec2f) -> f32 {
    let cell = floor(place);
    let part = place - cell;
    let soft = part * part * (3.0 - 2.0 * part);
    let low = mix(random(cell), random(cell + vec2f(1.0, 0.0)), soft.x);
    let high = mix(random(cell + vec2f(0.0, 1.0)), random(cell + 1.0), soft.x);
    return mix(low, high, soft.y);
}

// The part of the sun that the clouds let through.
fn below_clouds(world: vec3f) -> f32 {
    if view.clouds.y <= 0.0 {
        return 1.0;
    }
    // They are high, so a low sun takes their shade away.
    let place = world.xz - view.sun.xz / max(view.sun.y, 0.2) * world.y;
    let at = (place - view.places.xy) * view.clouds.z;
    let thick = noise(at) * 0.6 + noise(at * 2.3 + 17.0) * 0.27 + noise(at * 5.1 + 41.0) * 0.13;
    let edge = 0.78 - view.clouds.x * 0.56;
    return 1.0 - view.clouds.y * smoothstep(edge - 0.1, edge + 0.12, thick);
}

// Meters of each step of the height of a lamp.
const LAMP_STEP: f32 = 0.5;

// The light of the lamps around. They are low: a roof does not get it.
fn lamplight(world: vec3f, normal: vec3f) -> vec3f {
    let reach = view.air.z;
    let side = (world.xz - view.places.zw) / max(reach, 0.01);
    if reach <= 0.0 || max(abs(side.x), abs(side.y)) >= 0.99 {
        return vec3f(0.0);
    }
    let found = textureSampleLevel(lamps, image_sampler, side * 0.5 + 0.5, 0.0);
    let light = found.rgb;
    // Over the floor of the lamp, as `lamp_fragment` left it.
    let high = world.y - view.air.w - (found.a * 255.0 - 128.0) * LAMP_STEP;
    let roof = smoothstep(1.5, 3.0, high) * smoothstep(0.3, 0.7, normal.y);
    let low = (1.0 - smoothstep(2.0, 7.5, high)) * (1.0 - roof);
    return light * light * low * (0.45 + 0.55 * max(normal.y, 0.0)) * 2.0;
}

// How much of the haze is between the eye and a place, if it gets thinner with the height.
fn hidden(world: vec3f, away: f32) -> f32 {
    let high = view.air.x;
    let drop = (view.eye.y - world.y) / high;
    let own = exp(-max(world.y, 0.0) / high);
    // Looking to the side, all the way is as thick.
    let way = select((1.0 - exp(-drop)) / drop, 1.0, abs(drop) < 0.001);
    // It gathers in banks, that the wind also takes.
    let place = (world.xz - view.places.xy * 0.4) / high;
    let bank = noise(place * 0.11) * 0.65 + noise(place * 0.31 + 7.0) * 0.35;
    return 1.0 - exp(-view.haze.a * away * own * way * (0.3 + 3.2 * bank * bank));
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
fn near_fragment(in: Near) -> @location(0) vec4f {
    let away = in.world - view.eye.xyz;
    // Of the triangle: its vertices have no normal.
    var normal = normalize(cross(dpdx(in.world), dpdy(in.world)));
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

// Where a pixel looks, with the relief of its image. The mesh does not say how its image is turned:
// it comes from how the place in it changes from one pixel to the next.
fn with_relief(in: Surface, normal: vec3f, wide: vec2f, high: vec2f) -> vec3f {
    let found = textureSampleGrad(images, image_sampler, in.place, in.layers.y, wide, high).xyz;
    let relief = found * 2.0 - 1.0;
    let first = cross(dpdy(in.world), normal);
    let second = cross(normal, dpdx(in.world));
    let way = sign(dot(dpdx(in.world), first));
    // The image goes down, and the relief up.
    let right = (first * wide.x + second * high.x) * way;
    let up = (first * wide.y + second * high.y) * -way;
    let size = vec2f(length(right), length(up));
    if min(size.x, size.y) <= 0.0 {
        return normal;
    }
    return normalize(right / size.x * relief.x + up / size.y * relief.y + normal * max(relief.z, 0.05));
}

@fragment
fn fragment(in: Surface, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let image = textureSample(images, image_sampler, in.place, in.layers.x).rgb;
    return lit(in, image, front);
}

// Over what is there. Its alpha says how much is seen of it, and not what shines.
@fragment
fn paint_fragment(in: Surface, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let image = textureSample(images, image_sampler, in.place, in.layers.x);
    let seen = image.a * in.opacity;
    // Most of a stain is nothing, and its light would be as much work as the rest.
    if seen < 0.004 {
        return vec4f(0.0);
    }
    return vec4f(lit(in, image.rgb, front).rgb, seen);
}

// The color of a surface with all its light, and how much it shines by itself.
fn lit(in: Surface, image: vec3f, front: bool) -> vec4f {
    let wide = dpdx(in.place);
    let high = dpdy(in.place);
    let own = image * in.color;
    let to_eye = view.eye.xyz - in.world;
    let away = length(to_eye);
    let looking = to_eye / away;
    // Thin things are seen from both sides.
    var normal = normalize(in.normal);
    if dot(normal, looking) < 0.0 && !front {
        normal = -normal;
    }
    let flat_sun = dot(normal, view.sun.xyz);
    var sunny = sunlit(in.world, normal);
    if in.layers.y != 0u {
        normal = with_relief(in, normal, wide, high);
        // What is behind a wall has no sun, although its relief looks at it.
        sunny *= smoothstep(0.0, 0.1, flat_sun);
    }
    let gloss = in.shine.x * in.shine.x;
    let metal = in.shine.y;

    let open = open_at(in.position.xy, -dot(to_eye, view.forward.xyz));
    // A corner loses the sky, and also a bit of the sun that comes from the walls around.
    let sun = view.sun_light.rgb * sunny * below_clouds(in.world)
        * mix(1.0, open, 0.35);
    let facing = max(dot(normal, view.sun.xyz), 0.0);
    var light = own * (1.0 - metal * gloss) * (sun * facing + around(normal) * open
        + lamplight(in.world, normal) * open);

    // What shines returns what is around, more when it is seen from the side.
    let side = pow(1.0 - max(dot(normal, looking), 0.0), 5.0);
    let mirror = mix(vec3f(0.04), own, metal);
    let returned = (mirror + (1.0 - mirror) * side) * gloss;
    let middle = normalize(looking + view.sun.xyz);
    let spark = pow(max(dot(normal, middle), 0.0), mix(8.0, 400.0, gloss)) * facing;
    light += returned * (mirrored(reflect(-looking, normal)) * open + sun * spark * 8.0);

    var color = finished(light);
    var emission = in.emission;
    if in.layers.z != 0u {
        emission *= textureSampleGrad(images, image_sampler, in.place, in.layers.z, wide, high).rgb;
    }
    let shines = max(emission.r, max(emission.g, emission.b));
    color = mix(color, emission, shines);
    let far = smoothstep(0.5, 1.0, away / view.eye.w);
    // The last number says what shines by itself, for the glow.
    return vec4f(through_air(color, in.world, looking, away, shines), shines * (1.0 - far));
}

// What is left of a color after the haze and the distance.
fn through_air(own: vec3f, world: vec3f, looking: vec3f, away: f32, shines: f32) -> vec3f {
    var color = own;
    if view.haze.a > 0.0 {
        // Towards the sun, the air shines.
        let glare = pow(max(-dot(looking, view.sun.xyz), 0.0), 6.0) * 0.5;
        let air = view.haze.rgb + view.sun_light.rgb * glare;
        color = mix(color, min(air, vec3f(1.0)), hidden(world, away) * (1.0 - shines * 0.7));
    }
    return mix(color, view.background.rgb, smoothstep(0.5, 1.0, away / view.eye.w));
}

// A corner of a ground of several materials. It has the same bytes as `Corner`.
struct GroundPoint {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    // Of each material: the layer of its relief, and the eighths of a meter of its image.
    @location(2) reliefs: vec4u,
    @location(9) sizes: vec4u,
    // With its gloss.
    @location(3) color: vec4f,
    // Of each material: the layer of its color, and how much there is of it.
    @location(4) layers: vec4u,
    @location(8) parts: vec4f,
}

struct Ground {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
    @location(3) parts: vec4f,
    @location(4) @interpolate(flat, either) layers: vec4u,
    @location(5) @interpolate(flat, either) reliefs: vec4u,
    @location(6) @interpolate(flat, either) sizes: vec4f,
}

@vertex
fn ground_vertex(in: GroundPoint) -> Ground {
    var out: Ground;
    out.world = in.position;
    out.position = view.view_projection * vec4f(in.position, 1.0);
    out.normal = in.normal.xyz;
    out.color = vec4f(to_linear(in.color.rgb), in.color.a);
    out.parts = in.parts;
    out.layers = in.layers;
    out.reliefs = in.reliefs;
    out.sizes = vec4f(in.sizes) / 8.0;
    return out;
}

// From here on the same image is also laid much larger, so that it is not seen to repeat.
const REPEATS: vec2f = vec2f(70.0, 350.0);
// And from here on its relief is not seen.
const RELIEF_ENDS: f32 = 260.0;

@fragment
fn ground_fragment(in: Ground, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let place = vec2f(in.world.x, -in.world.z);
    let wide = dpdx(place);
    let high = dpdy(place);
    let away = distance(view.eye.xyz, in.world);
    let large = smoothstep(REPEATS.x, REPEATS.y, away) * 0.6;
    var colors = array<vec3f, 4>();
    var scores = vec4f(0.0);
    for (var index = 0; index < 4; index++) {
        let part = in.parts[index];
        if part < 0.01 {
            continue;
        }
        let size = in.sizes[index];
        let layer = in.layers[index];
        var color = textureSampleGrad(images, image_sampler, place / size, layer, wide / size, high / size).rgb;
        if large > 0.0 {
            // Turned, so that the two of them do not go together.
            let turned = mat2x2f(0.8, 0.6, -0.6, 0.8);
            let scale = 1.0 / (size * 7.3);
            let more = textureSampleGrad(
                images, image_sampler, turned * place * scale, layer, turned * wide * scale,
                turned * high * scale
            ).rgb;
            color = mix(color, more, large);
        }
        colors[index] = color;
        // What is bright stands out, and gets first into the others.
        scores[index] = part + dot(color, vec3f(0.3)) * min(part * 4.0, 1.0);
    }
    let most = max(max(scores.x, scores.y), max(scores.z, scores.w)) - 0.18;
    let left = max(scores - most, vec4f(0.0)) * ceil(in.parts - 0.01);
    let parts = left / (left.x + left.y + left.z + left.w);
    var image = vec3f(0.0);
    var relief = vec2f(0.0);
    for (var index = 0; index < 4; index++) {
        let part = parts[index];
        if part <= 0.0 {
            continue;
        }
        image += colors[index] * part;
        let layer = in.reliefs[index];
        if layer != 0u && away < RELIEF_ENDS {
            let size = in.sizes[index];
            let found = textureSampleGrad(images, image_sampler, place / size, layer, wide / size, high / size).xy;
            relief += (found * 2.0 - 1.0) * part;
        }
    }
    relief *= 1.0 - smoothstep(RELIEF_ENDS * 0.6, RELIEF_ENDS, away);
    var own: Surface;
    own.position = in.position;
    own.world = in.world;
    own.normal = normalize(normalize(in.normal) + vec3f(relief.x, 0.0, relief.y));
    own.color = in.color.rgb;
    own.shine = vec2f(in.color.a, 0.0);
    return lit(own, image, front);
}

// How high the water is, in parts of the size of a wave. Some waves go with the wind, and others do not.
fn wave(place: vec2f, time: f32) -> f32 {
    let first = noise(place + vec2f(0.35, 0.2) * time);
    let second = noise(place * 2.1 + vec2f(-0.3, 0.45) * time + 19.0) * 0.5;
    let third = noise(place * 4.7 + vec2f(0.7, -0.4) * time + 53.0) * 0.22;
    return first + second + third;
}

// The place of its image is how deep it is.
@fragment
fn water_fragment(in: Surface) -> @location(0) vec4f {
    let depth = in.place.x;
    if depth <= 0.0 {
        return vec4f(0.0);
    }
    let to_eye = view.eye.xyz - in.world;
    let away = length(to_eye);
    let looking = to_eye / away;
    let place = in.world.xz / view.waves.x;
    let time = view.waves.z;
    let step = 0.08;
    let here = wave(place, time);
    let slope = vec2f(wave(place + vec2f(step, 0.0), time), wave(place + vec2f(0.0, step), time)) - here;
    // From far away they are smaller than a pixel, and only what they do on average is left.
    let seen = view.waves.y / (1.0 + away / (view.waves.x * 45.0));
    let normal = normalize(vec3f(-slope.x / step * seen * 0.4, 1.0, -slope.y / step * seen * 0.4));

    let sun = view.sun_light.rgb * sunlit(in.world, vec3f(0.0, 1.0, 0.0)) * below_clouds(in.world);
    let body = view.water.rgb * (sun * max(view.sun.y, 0.0) + view.ambient.rgb);
    var sky = reflect(-looking, normal);
    sky.y = abs(sky.y);
    let side = 0.02 + 0.98 * pow(1.0 - max(dot(normal, looking), 0.0), 5.0);
    let middle = normalize(looking + view.sun.xyz);
    let spark = sun * pow(max(dot(normal, middle), 0.0), 420.0) * 5.0;

    let full = 1.0 - exp(-depth / view.water.w);
    // The last centimeters are foam, that comes and goes.
    let foam = smoothstep(0.3, 0.05, depth) * smoothstep(0.75, 1.25, here) * 0.35;
    let light = body * full * (1.0 - side) + mirrored(sky) * side + spark
        + (sun * max(view.sun.y, 0.0) + view.ambient.rgb) * foam;
    let cover = min(1.0 - (1.0 - full) * (1.0 - side) + foam, 1.0);
    let color = finished(light / max(cover, 0.01));
    return vec4f(through_air(color, in.world, looking, away, 0.0), cover * smoothstep(0.0, 0.08, depth));
}

// A soft ball that looks at the eye.
struct Puff {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // From -1 to 1, to the right and up.
    @location(1) side: vec2f,
    @location(2) @interpolate(flat, either) color: vec4f,
    // How much it shines, and which form it has.
    @location(3) @interpolate(flat, either) own: vec2f,
}

@vertex
fn puff_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4f,
    @location(1) color: vec4f,
    @location(2) own: vec2f,
) -> Puff {
    var out: Puff;
    let half = place.w / 2.0;
    out.side = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    let right = normalize(view.right.xyz);
    let up = normalize(view.up.xyz);
    out.world = place.xyz + (right * out.side.x + up * out.side.y) * half;
    out.position = view.view_projection * vec4f(out.world, 1.0);
    // It is as far as its front, and not as its middle: otherwise a roof cuts it with a line.
    let depth = dot(place.xyz - view.eye.xyz, view.forward.xyz);
    let front = place.xyz - view.forward.xyz * min(half * 0.7, depth * 0.5);
    let near = view.view_projection * vec4f(front, 1.0);
    out.position.z = near.z / max(near.w, 0.0001) * out.position.w;
    // The ones that the eye goes through do not cover the whole screen at once.
    let seen = color.a * smoothstep(0.5, 1.5, depth / place.w);
    out.color = vec4f(to_linear(color.rgb), seen);
    out.own = own;
    return out;
}

// Its color is already multiplied by how much of it is seen.
@fragment
fn puff_fragment(in: Puff) -> @location(0) vec4f {
    let square = dot(in.side, in.side);
    if square >= 1.0 {
        return vec4f(0.0);
    }
    let form = in.own.y;
    let large = noise(in.side * 1.5 + vec2f(form * 0.37 + 11.0, 40.0 - form));
    let small = noise(in.side * 3.6 + vec2f(23.0 - form * 0.61, 70.0 - form * 1.7));
    let lump = large * 0.62 + small * 0.38;
    // The border is where it is thin, and the lumps eat it.
    let seen = in.color.a * smoothstep(0.0, 0.65, 1.0 - square - lump * 0.6);
    if seen < 0.004 {
        return vec4f(0.0);
    }
    let to_eye = view.eye.xyz - in.world;
    let away = length(to_eye);
    let looking = to_eye / away;
    // As a ball with lumps.
    let out = in.side * (0.7 + 0.6 * lump);
    let normal = normalize(normalize(view.right.xyz) * out.x + normalize(view.up.xyz) * out.y
        - view.forward.xyz * sqrt(1.0 - square * 0.9));
    // The light also goes through it: what looks to the other side is not black.
    let facing = 0.5 + 0.5 * dot(normal, view.sun.xyz);
    let sun = view.sun_light.rgb * facing * open_to_sun(in.world) * below_clouds(in.world);
    let shade = 0.75 + 0.25 * lump;
    let lit = finished(in.color.rgb * (sun + around(normal)) * shade);
    let color = through_air(mix(lit, in.color.rgb, in.own.x), in.world, looking, away, in.own.x);
    // Fire adds its light to what is behind, more than it hides it.
    return vec4f(color * seen, seen * (1.0 - in.own.x * 0.5));
}

// The same as `sunlit`, with only one place: for what has no edges.
fn open_to_sun(world: vec3f) -> f32 {
    if view.sun.w <= 0.0 {
        return 1.0;
    }
    let place = view.shadow * vec4f(world, 1.0);
    if max(abs(place.x), abs(place.y)) >= 0.98 {
        return 1.0;
    }
    let point = vec2f(place.x + 1.0, 1.0 - place.y) / 2.0;
    return textureSampleCompareLevel(shadows, shadow_sampler, point, place.z);
}

// One triangle that covers the whole screen.
@vertex
fn finish_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// What shines, in a small image of a fixed height.
@fragment
fn shine_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(before));
    let step = size.y / GLOW_HEIGHT;
    var sum = vec3f(0.0);
    for (var index = 0; index < 16; index++) {
        let inside = (vec2f(f32(index & 3), f32(index >> 2u)) + 0.5) / 4.0;
        let pixel = vec2i(min((floor(position.xy) + inside) * step, size - 1.0));
        let found = textureLoad(before, pixel, 0);
        sum += found.rgb * found.a;
    }
    return vec4f(sum / 16.0, 1.0);
}

const GLOW_HEIGHT: f32 = 270.0;

fn spread(position: vec4f, way: vec2i) -> vec4f {
    let last = vec2i(textureDimensions(before)) - 1;
    var sum = vec3f(0.0);
    var weight = 0.0;
    for (var index = -9; index <= 9; index++) {
        let part = f32(index) / 4.0;
        let own = exp(-part * part) + 0.12 * exp(-part * part * 0.2);
        let pixel = clamp(vec2i(position.xy) + way * index, vec2i(0), last);
        sum += textureLoad(before, pixel, 0).rgb * own;
        weight += own;
    }
    return vec4f(sum / weight, 1.0);
}

@fragment
fn aside_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return spread(position, vec2i(1, 0));
}

@fragment
fn upward_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return spread(position, vec2i(0, 1));
}

// A lamp, seen from above.
struct Pool {
    @builtin(position) position: vec4f,
    @location(0) side: vec2f,
    @location(1) color: vec3f,
    // In meters from the lamp, and where the walls are. Both as if it was not turned.
    @location(2) away: vec2f,
    @location(3) @interpolate(flat, either) walls: vec4f,
    // Its floor over the target, from 0 to 1.
    @location(4) @interpolate(flat, either) high: f32,
}

@vertex
fn lamp_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4f,
    @location(1) color: vec4f,
    @location(2) walls: vec4f,
    @location(3) turn: f32,
) -> Pool {
    var out: Pool;
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    // Turned with its walls.
    let side = turned(vec3f(corner.x, 0.0, corner.y), turn).xz;
    let at = (place.xz + side * place.w - view.places.zw) / view.air.z;
    out.position = vec4f(at.x, -at.y, 0.0, 1.0);
    out.side = corner;
    out.color = color.rgb;
    out.away = corner * place.w;
    out.walls = walls;
    let steps = round((place.y - view.air.w) / LAMP_STEP);
    out.high = clamp(steps + 128.0, 1.0, 255.0) / 255.0;
    return out;
}

@fragment
fn lamp_fragment(in: Pool) -> @location(0) vec4f {
    let near = max(1.0 - length(in.side), 0.0);
    // It gets into the wall a bit, so that its face has light.
    let left = vec4f(in.walls.xy + in.away, in.walls.zw - in.away);
    let free = smoothstep(-0.7, 0.1, min(min(left.x, left.y), min(left.z, left.w)));
    return vec4f(in.color * near * free, select(0.0, in.high, near > 0.0));
}

// Mixes the four nearest pixels of an image, at a part of its size.
fn between(image: texture_2d<f32>, part: vec2f) -> vec3f {
    let last = vec2i(textureDimensions(image)) - 1;
    let point = part * vec2f(last + 1) - 0.5;
    let first = vec2i(floor(point));
    let mixed = point - floor(point);
    var near = array<vec3f, 4>();
    for (var index = 0; index < 4; index++) {
        let pixel = clamp(first + vec2i(index & 1, index >> 1u), vec2i(0), last);
        near[index] = textureLoad(image, pixel, 0).rgb;
    }
    return mix(mix(near[0], near[1], mixed.x), mix(near[2], near[3], mixed.x), mixed.y);
}

// The screen expects the sRGB numbers.
@fragment
fn finish_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let window = vec2f(view.right.w, view.up.w);
    let part = position.xy / window;
    var color: vec3f;
    if all(vec2f(textureDimensions(before)) == window) {
        color = textureLoad(before, vec2i(position.xy), 0).rgb;
    } else {
        color = between(before, part);
    }
    if view.air.y > 0.0 {
        color += between(spilled, part) * view.air.y;
    }
    let side = part * 2.0 - 1.0;
    let dark = view.look.w * smoothstep(0.3, 2.0, dot(side, side));
    return vec4f(to_srgb(color * (1.0 - dark)), 1.0);
}
