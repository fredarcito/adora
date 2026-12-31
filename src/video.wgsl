// Turns the two planes FFmpeg sends into the picture the rest of the renderer uses.
@group(0) @binding(0) var luma: texture_2d<f32>;
@group(0) @binding(1) var chroma: texture_2d<f32>;
@group(0) @binding(2) var smooth_: sampler;
@group(0) @binding(3) var<uniform> hd: vec4f;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let xy = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return vec4f(xy*2.0-1.0,0.0,1.0);
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let y = (textureLoad(luma, vec2u(pos.xy), 0).r * 255. - 16.) / 219.;
    // Colour is sampled at half size, over the left pixel of each pair.
    let at = vec2f(pos.x + 0.5, pos.y) / vec2f(textureDimensions(luma));
    let c = (textureSampleLevel(chroma, smooth_, at, 0.).rg * 255. - 128.) / 224.;
    let k = mix(vec4f(1.402, 0.344136, 0.714136, 1.772), vec4f(1.5748, 0.187324, 0.468124, 1.8556), hd.x);
    let rgb = clamp(vec3f(y + k.x*c.y, y - k.y*c.x - k.z*c.y, y + k.w*c.x), vec3f(0.), vec3f(1.));
    // The target stores sRGB, so it expects linear light.
    let linear_ = select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045));
    return vec4f(linear_, 1.);
}
