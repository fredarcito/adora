struct Varying {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Varying {
    let xy = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Varying(vec4f(xy*2.0-1.0,0.0,1.0),vec2f(xy.x,1.-xy.y));
}
@group(0) @binding(0) var before: texture_2d<f32>;
@group(0) @binding(1) var after: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;
@group(0) @binding(3) var<uniform> amount: vec4f;
// Mixing first keeps a line that does not change completely still.
@fragment fn mixed(in: Varying) -> @location(0) vec4f {
    return mix(textureSample(before,smooth_sampler,in.uv),textureSample(after,smooth_sampler,in.uv),amount.x);
}
// The picture that leaves, over the one that arrives and may already be moving.
@fragment fn leaving(in: Varying) -> @location(0) vec4f {
    return vec4f(textureSample(before,smooth_sampler,in.uv).rgb*amount.x,amount.x);
}
