struct View {
    view_projection: mat4x4f,
    // Screen size in pixels. The other half only fills the 16 bytes that WebGL2 asks for.
    viewport: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;
// `color_at` and `relief_at` read the atlas. They are in `sprites.rs`, because they depend on its layers.

struct Corner {
    @builtin(position) position: vec4f,
    // Pixel inside the box, from its top left corner.
    @location(0) local: vec2f,
    @location(1) @interpolate(flat, either) origin: vec2f,
    @location(2) @interpolate(flat, either) size: vec2f,
    @location(3) @interpolate(flat, either) box: vec2f,
    // Cosine and sine of the rotation.
    @location(4) @interpolate(flat, either) turn: vec2f,
    // Pixels of the image, and its layer. `size` is what it takes in the world: the same, unless it is
    // stretched.
    @location(5) @interpolate(flat, either) image: vec3f,
    @location(6) @interpolate(flat, either) color: vec4f,
}

// Moves a clip space position to the nearest whole screen pixel. The extra hundredth makes exact
// halves always go to the same side, despite the rounding errors of each GPU.
fn snap(clip: vec2f) -> vec2f {
    let pixel = (clip * 0.5 + 0.5) * view.viewport.xy;
    return floor(pixel + 0.51) / view.viewport.xy * 2.0 - 1.0;
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2f,
    @location(1) atlas_origin: vec2f,
    @location(2) size: vec2f,
    @location(3) turn: vec2f,
    @location(4) image: vec3f,
    @location(5) color: vec4f,
) -> Corner {
    // 0..3 are the corners of the square: (0,0), (1,0), (0,1) and (1,1).
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    // What the turned sprite covers. It grows by whole pixels on each side, so the pixels of a turned
    // sprite fall in the same places as those of one that is not.
    let covered = vec2f(dot(size, abs(turn)), dot(size, abs(turn.yx)));
    let box = size + 2.0 * ceil((covered - size) * 0.5);
    let origin = view.view_projection * vec4f(center - box * 0.5, 0.0, 1.0);
    let offset = view.view_projection * vec4f(corner * box, 0.0, 0.0);

    var out: Corner;
    out.position = vec4f(snap(origin.xy) + offset.xy, 0.0, 1.0);
    // The world goes up and image rows go down.
    out.local = vec2f(corner.x, 1.0 - corner.y) * box;
    out.origin = atlas_origin;
    out.size = size;
    out.box = box;
    out.turn = turn;
    out.image = image;
    out.color = color;
    return out;
}

// The pixel of the atlas to show, or a negative one outside of the image. It is one exact pixel,
// without mixing neighbors. The rotation is undone for the center of each
// pixel of the art, not of the screen, so a turned sprite has pixels as large and straight as the
// others.
fn texel(in: Corner) -> vec3i {
    // The clamp keeps rounding errors on the edges from leaving the box.
    let pixel = clamp(floor(in.local), vec2f(0.0), in.box - 1.0) + 0.5 - in.box * 0.5;
    // Rows go down, so turning to the right here undoes a turn to the left in the world.
    let unturned = vec2f(
        in.turn.x * pixel.x - in.turn.y * pixel.y,
        in.turn.y * pixel.x + in.turn.x * pixel.y,
    );
    // The extra hundredth makes exact halves always go to the same side, as in `snap`.
    let local = floor(unturned + in.size * 0.5 + 0.01);
    // Outside of the image there may be another one of the atlas.
    if any(local < vec2f(0.0)) || any(local >= in.size) {
        return vec3i(-1);
    }
    let image = in.image.xy;
    if all(in.size == image) {
        return vec3i(vec3f(in.origin + local, in.image.z));
    }
    let stretched = floor((local + 0.5) * image / in.size);
    return vec3i(vec3f(in.origin + min(stretched, image - 1.0), in.image.z));
}

@fragment
fn fragment(in: Corner) -> @location(0) vec4f {
    let place = texel(in);
    if place.x < 0 {
        return vec4f(0.0);
    }
    return color_at(place) * in.color;
}

struct Surface {
    @location(0) color: vec4f,
    @location(1) relief: vec4f,
}

// For the lights: the color and where the pixel faces, once turned like the sprite.
@fragment
fn surface(in: Corner) -> Surface {
    let place = texel(in);
    if place.x < 0 {
        return Surface(vec4f(0.0), vec4f(0.0));
    }
    let color = color_at(place) * in.color;
    // 128 is exactly 0.
    let facing = (relief_at(place).xyz * 255.0 - 128.0) / 127.0;
    let turned = vec3f(
        in.turn.x * facing.x - in.turn.y * facing.y,
        in.turn.y * facing.x + in.turn.x * facing.y,
        facing.z,
    );
    // Where the image is transparent, what is below keeps its relief.
    return Surface(color, vec4f((turned * 127.0 + 128.0) / 255.0, color.a));
}
