#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::fetch_directional_shadow,
}

@group(2) @binding(0) var paint: texture_2d<f32>;
@group(2) @binding(1) var paint_sampler: sampler;
@group(2) @binding(2) var grain: texture_2d<f32>;
@group(2) @binding(3) var grain_sampler: sampler;
@group(2) @binding(4) var<uniform> field_grid: vec4<f32>;
@group(2) @binding(5) var field: texture_3d<f32>;
@group(2) @binding(6) var field_sampler: sampler;

// The yard has one directional light. Bevy picks and blends the cascades
// using signed view-space depth and returns 1 for fully lit fragments.
fn sun_visibility(position: vec4<f32>, normal: vec3<f32>) -> f32 {
    if lights.n_directional_lights == 0u ||
        (lights.directional_lights[0u].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
        return 1.;
    }
    let view_z = (view.view_from_world * position).z;
    return fetch_directional_shadow(0u, position, normal, view_z);
}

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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n = normalize(select(-in.world_normal,in.world_normal,front));
    let visibility = sun_visibility(in.world_position,n);
#ifdef VERTEX_COLORS
    let p = in.world_position.xyz;
    let l = lights.directional_lights[0u].direction_to_light;
    let v = normalize(view.world_position - p);
    // Project in each facet's tangent plane. End-on pipes and curved sides
    // retain the same grain scale as the fronts of cabinets.
    let axis = select(vec3(0.,1.,0.),vec3(0.,0.,1.),abs(n.y)>0.9);
    let u = normalize(cross(axis,n));
    let bitangent = cross(n,u);
    let uv = vec2(dot(p,u), dot(p,bitangent));
    let detail = textureSample(grain,grain_sampler,uv*1.83);
    let fine = detail.b - 0.5;
    let broad = textureSample(grain,grain_sampler,uv*0.19).b - 0.5;
    let base = in.color.rgb;
    // UV0 is constant across a face. Low-frequency wear subtly changes the
    // lobe width without turning the grain into a field of bright specks.
    let roughness = clamp(in.uv.x + broad*0.08, 0.2, 1.);
    let strength = in.uv.y;
    // RG holds signed slopes centered on byte 128. Leave uncoated faces
    // and the normals used for shadow bias and ambient occlusion unchanged.
    let slope = (detail.rg*255. - vec2(128.)) / 127.;
    let relief = mix(0.05,0.17,roughness)*smoothstep(0.,0.19,strength);
    let mapped = normalize(n + relief*(slope.x*u + slope.y*bitangent));
    let shading = select(n, mapped, strength > 0.);
    let light = clamp(dot(l,shading), 0., 2.*max(0.,dot(l,n))) * visibility;
    let grain_amount = 1. + fine*0.22 + broad*0.072;
    let bounce = 0.58 + 0.42*smoothstep(0.,0.42,p.y);
    let sky = vec3(0.38,0.44,0.54)*(1. + 0.42*n.y);
    let warm = vec3(1.22,0.98,0.73);
    let ambient = ambient_visibility(p,n);
    let diffuse = base*(sky*ambient + light*warm)*bounce;
    let h = normalize(l+v);
    let smoothness = 1. - roughness;
    let lobe = pow(saturate(dot(shading,h)), exp2(1. + 6.*smoothness));
    let tint = mix(vec3(0.55),sqrt(base),strength);
    let reflection = tint*warm*lobe*light*strength*(0.11 + 0.40*smoothness);
    // A broad sky reflection breaks up the flat faces of turned metal.
    // Let rough surfaces blur the horizon and keep painted surfaces quiet.
    let sky_share = smoothstep(-roughness, roughness, reflect(-v,shading).y);
    let sky_tint = mix(vec3(0.06,0.04,0.03), vec3(0.20,0.24,0.30), sky_share);
    let fill = tint*sky_tint*smoothness*strength*strength*ambient*bounce;
    return vec4(diffuse*grain_amount + reflection + fill,1.);
#else
    // Only the deck has UVs without vertex colors. The cool shaded tint
    // preserves the existing paint and contact shading in linear light.
    let albedo = textureSample(paint,paint_sampler,in.uv).rgb;
    let shade = mix(vec3(0.20,0.31,0.47),vec3(1.),visibility);
    return vec4(albedo*shade,1.);
#endif
}
