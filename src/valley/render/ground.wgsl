#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    shadows::fetch_directional_shadow,
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    let pbr = pbr_input_from_standard_material(in, front);
    var color = pbr.material.base_color;
    if lights.n_directional_lights > 0u &&
        (lights.directional_lights[0u].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        let normal = normalize(select(-in.world_normal, in.world_normal, front));
        let view_z = (view.view_from_world * in.world_position).z;
        let visibility = fetch_directional_shadow(0u, in.world_position, normal, view_z);
        if visibility < 1.0 {
            // Match land::turf. Remove only the occluded fraction of direct
            // light, leaving the baked sky fill and surface variation intact.
            let sky = vec3(0.40, 0.49, 0.61);
            let sun = vec3(0.93, 0.77, 0.51) * max(dot(normal, lights.directional_lights[0u].direction_to_light), 0.0);
            color = vec4(color.rgb * ((sky + sun * visibility) / (sky + sun)), color.a);
        }
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, color);
    return out;
}
