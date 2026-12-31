struct View {
    view_projection: mat4x4f,
    // From the world to what the sun sees.
    shadow: mat4x4f,
    // And how far it sees.
    eye: vec4f,
    // Towards the sun, and the meters of a pixel of the shadow.
    sun: vec4f,
    sun_light: vec4f,
    ambient: vec4f,
    // What is far fades into this.
    background: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var images: texture_2d_array<f32>;
@group(1) @binding(1) var image_sampler: sampler;
@group(1) @binding(2) var shadows: texture_depth_2d;
@group(1) @binding(3) var shadow_sampler: sampler_comparison;
@group(2) @binding(0) var scene: texture_2d<f32>;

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
    return view.ambient.rgb * mix(0.55, 1.0, direction.y * 0.5 + 0.5);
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

    let sun = view.sun_light.rgb * sunlit(in.world, normal);
    let facing = max(dot(normal, view.sun.xyz), 0.0);
    var light = own * (1.0 - metal * gloss) * (sun * facing + around(normal));

    // What shines returns what is around, more when it is seen from the side.
    let side = pow(1.0 - max(dot(normal, looking), 0.0), 5.0);
    let mirror = mix(vec3f(0.04), own, metal);
    let returned = (mirror + (1.0 - mirror) * side) * gloss;
    let middle = normalize(looking + view.sun.xyz);
    let spark = pow(max(dot(normal, middle), 0.0), mix(8.0, 400.0, gloss)) * facing;
    light += returned * (around(reflect(-looking, normal)) * 2.0 + sun * spark * 8.0);

    // What is too bright is squeezed, to not lose its color at once.
    let squeezed = 0.8 + 0.2 * tanh((light - 0.8) / 0.2);
    light = select(light, squeezed, light > vec3f(0.8));
    let far = smoothstep(0.5, 1.0, away / view.eye.w);
    return vec4f(mix(light, view.background.rgb, far), 1.0);
}

// One triangle that covers the whole screen.
@vertex
fn finish_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// The screen expects the sRGB numbers.
@fragment
fn finish_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return vec4f(to_srgb(textureLoad(scene, vec2i(position.xy), 0).rgb), 1.0);
}
