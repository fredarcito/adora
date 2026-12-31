struct Varying {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Varying {
    let xy = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Varying(vec4f(xy*2.0-1.0,0.0,1.0),xy);
}
@fragment fn fs(in: Varying) -> @location(0) vec4f {
    let t = in.uv.y * 0.7 + (1.-in.uv.x)*0.3;
    return vec4f(mix(vec3f(0.006,0.029,0.089),vec3f(0.100,0.070,0.181),t),1.0);
}

@group(0) @binding(0) var photo: texture_2d<f32>;
@group(0) @binding(1) var photo_sampler: sampler;
@group(0) @binding(2) var<uniform> scale: vec4f;
@fragment fn picture(in: Varying) -> @location(0) vec4f {
    let coord = (vec2f(in.uv.x,1.-in.uv.y) - 0.5) * scale.xy + 0.5;
    let c = textureSample(photo,photo_sampler,coord);
    if any(coord < vec2f(0.)) || any(coord > vec2f(1.)) {
        return vec4f(0.,0.,0.,1.);
    }
    return vec4f(c.rgb * c.a * scale.z,1.);
}

@fragment fn overlay(in: Varying) -> @location(0) vec4f {
    let coord = (vec2f(in.uv.x, 1.-in.uv.y) - 0.5) * scale.xy + 0.5;
    if any(coord < vec2f(0.)) || any(coord > vec2f(1.)) {
        return vec4f(0.);
    }
    let c = textureSampleLevel(photo,photo_sampler,coord,0.);
    return vec4f(c.rgb,c.a * scale.w);
}
