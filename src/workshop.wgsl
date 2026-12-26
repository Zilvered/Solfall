#import bevy_pbr::{forward_io::VertexOutput, mesh_view_bindings::view}

// The bake stores the tallest surface along each incoming sun ray.
@group(2) @binding(0) var<uniform> sun: vec4<f32>;
@group(2) @binding(1) var heights: texture_2d<f32>;
@group(2) @binding(2) var shadow_sampler: sampler;
@group(2) @binding(3) var grain: texture_2d<f32>;
@group(2) @binding(4) var grain_sampler: sampler;
@group(2) @binding(5) var<uniform> field_grid: vec4<f32>;
@group(2) @binding(6) var field: texture_3d<f32>;
@group(2) @binding(7) var field_sampler: sampler;

// A clear plane returns the whole step. A nearby wall shortens it.
// The field encodes four cells of clearance in the range 0..1.
fn ambient_visibility(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let size = vec3<f32>(textureDimensions(field));
    let q = (p - field_grid.xyz) * field_grid.w;
    if any(q < vec3(0.)) || any(q > size) {
        return 1.;
    }
    let tight = textureSampleLevel(field, field_sampler, (q + 1.4*n) / size, 0.).r;
    let broad = textureSampleLevel(field, field_sampler, (q + 3.25*n) / size, 0.).r;
    return 0.45 + 0.31*smoothstep(0.03,0.34,tight) + 0.24*smoothstep(0.03,0.77,broad);
}

fn shadow_at(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let q = p + 0.022*n;
    let uv = (q.xz - sun.xz*q.y) / vec2(24.,16.) + 0.5;
    let taps = textureGather(0, heights, shadow_sampler, uv) * (255./sun.w);
    let t = fract(uv * vec2<f32>(textureDimensions(heights)) - 0.5);
    let depth = taps - q.y;
    let s = smoothstep(vec4(0.006), vec4(0.035), depth);
    let weight = vec4((1.-t.x)*t.y, t.x*t.y, t.x*(1.-t.y), (1.-t.x)*(1.-t.y));
    return select(0.,dot(s,weight), all(uv > vec2(0.)) && all(uv < vec2(1.)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let n = normalize(select(-in.world_normal,in.world_normal,front));
    let l = normalize(sun.xyz);
    let v = normalize(view.world_position - p);
    let light = max(0.,dot(l,n)) * (1. - shadow_at(p,n));
    // Project in each facet's tangent plane. End-on pipes and curved sides
    // retain the same grain scale as the fronts of cabinets.
    let axis = select(vec3(0.,1.,0.),vec3(0.,0.,1.),abs(n.y)>0.9);
    let u = normalize(cross(axis,n));
    let uv = vec2(dot(p,u), dot(p,cross(n,u)));
    let fine = textureSample(grain,grain_sampler,uv*1.83).b - 0.5;
    let broad = textureSample(grain,grain_sampler,uv*0.19).b - 0.5;
    let base = in.color.rgb;
    // UV0 is constant across a face. Low-frequency wear subtly changes the
    // lobe width without turning the grain into a field of bright specks.
    let roughness = clamp(in.uv.x + broad*0.08, 0.2, 1.);
    let strength = in.uv.y;
    let grain_amount = 1. + fine*0.22 + broad*0.072;
    let bounce = 0.58 + 0.42*smoothstep(0.,0.42,p.y);
    let sky = vec3(0.38,0.44,0.54)*(1. + 0.42*n.y);
    let warm = vec3(1.22,0.98,0.73);
    let ambient = ambient_visibility(p,n);
    let diffuse = base*(sky*ambient + light*warm)*bounce;
    let h = normalize(l+v);
    let smoothness = 1. - roughness;
    let lobe = pow(saturate(dot(n,h)), exp2(1. + 6.*smoothness));
    let tint = mix(vec3(0.55),sqrt(base),strength);
    let reflection = tint*warm*lobe*light*strength*(0.11 + 0.40*smoothness);
    // A broad sky reflection breaks up the flat faces of turned metal.
    // Let rough surfaces blur the horizon and keep painted surfaces quiet.
    let sky_share = smoothstep(-roughness, roughness, reflect(-v,n).y);
    let sky_tint = mix(vec3(0.06,0.04,0.03), vec3(0.20,0.24,0.30), sky_share);
    let fill = tint*sky_tint*smoothness*strength*strength*ambient*bounce;
    return vec4(diffuse*grain_amount + reflection + fill,1.);
}
