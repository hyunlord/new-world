// vat_xray_s2.gdshader — Style 2 see-through pass (scripts/world3d/vat3d.gd; the legacy style keeps vat_xray.gdshader).
// Draw hidden fragments after the visible-body stencil pass, with one blend per pixel.
// Visible body pixels and any silhouette pixel already drawn have stencil value 27.
shader_type spatial;
render_mode unshaded, depth_test_inverted, depth_draw_never, blend_mix, cull_back, shadows_disabled, fog_disabled;
stencil_mode read, write, compare_not_equal, 27;

#include "res://shaders/world3d/vat_anim.gdshaderinc"
global uniform float w3d_night;
uniform vec4 day_colour : source_color = vec4(0.06, 0.055, 0.05, 0.9);
uniform vec4 night_colour : source_color = vec4(0.57, 0.65, 0.66, 0.54);
// This already-transparent pass sees the opaque occluder; keep the body pass opaque.
uniform sampler2D background : hint_screen_texture, repeat_disable, filter_nearest;
uniform vec3 contrast_dark : source_color = vec3(0.03, 0.025, 0.02);
uniform float contrast_pivot = 0.12;

uniform bool distant_only = false;
// STEP39FIX: occluded people keep this share of the silhouette at close range (1.0 = no close fade; 0.6 left 2/12 zoom-1.0 scenes under 140 px).
uniform float close_min_weight : hint_range(0.0, 1.0) = 1.0;
// FRAME1 look fix (D-PLAY0-51): at close range a hidden person reads as a soft, dim edge (not a white body on the roof).
// F5 video (12-05): 0.85 + wide edge band still read as white bodies over roofs at night -> dimmer, thin band.
uniform float close_value : hint_range(0.0, 1.0) = 0.5;
uniform float close_alpha : hint_range(0.0, 1.0) = 0.8;
// D-PLAY0-60: far hidden figures: rim band (edge smoothstep from/to) and brightness factor (was the 1.8x night lift).
// s39 run 1 (0.05-0.45): day20_night_one sleeper 36/140 px -> wider band.
// s39 run 2 (0.0-0.25): 42/140 px -> narrower start, brighter rim (still no filled body).
uniform vec2 far_rim = vec2(0.0, 0.12);
uniform float far_value : hint_range(0.0, 2.0) = 1.5;
varying float outline_weight;
varying float wardrobe_value;

void vertex() {
	float dist = length((MODEL_MATRIX * vec4(0.0, 0.0, 0.0, 1.0)).xyz - CAMERA_POSITION_WORLD);
	outline_weight = smoothstep(34.0, 44.0, dist);
	wardrobe_value = mix(1.0, mix(0.64, 1.26, COLOR.a), smoothstep(78.0, 102.0, dist));
	VERTEX = vat_position(UV2, INSTANCE_CUSTOM, dist) * far_scale_at(dist);
}

void fragment() {
	// VAT poses move the surface away from the rest mesh, including reclining sleepers.
	vec3 n = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
	NORMAL = dot(n, -VERTEX) < 0.0 ? -n : n;
	vec4 c = mix(day_colour, night_colour, clamp(w3d_night, 0.0, 1.0));
	// Lift the Style 2 night silhouette above pale thatch.
	float night_value = 1.8 * max(wardrobe_value, 0.85);
	float lift = distant_only ? mix(1.0, night_value, w3d_night) : 1.0;
	// Close: only the figure's rim (normal at a grazing angle to the view), dimmed, at lower alpha.
	// FRAME1 D-PLAY0-60: far too, only a thin dim rim (no filled pale body: read as white ghosts at dusk at zoom 0.5).
	float edge = smoothstep(0.1, 0.55, 1.0 - abs(dot(normalize(NORMAL), normalize(VIEW))));
	float near = distant_only ? 1.0 - outline_weight : 0.0;
	float far_edge = smoothstep(far_rim.x, far_rim.y, 1.0 - abs(dot(normalize(NORMAL), normalize(VIEW))));
	ALBEDO = c.rgb * mix(mix(lift, far_value, float(distant_only)), close_value, near);
	float background_luma = dot(textureLod(background, SCREEN_UV, 0.0).rgb, vec3(0.2126, 0.7152, 0.0722));
	ALBEDO = mix(ALBEDO, contrast_dark, step(contrast_pivot, background_luma));
	ALPHA = c.a * (distant_only ? max(outline_weight, close_min_weight) : 1.0) * mix(distant_only ? far_edge : 1.0, close_alpha * far_edge, near);
}
