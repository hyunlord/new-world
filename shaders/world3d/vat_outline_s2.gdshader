// Style B contour: sample just outside the silhouette, never repaint a visible body.
// The existing visible-body stencil runs first (priority -1); this replaces the outline pass.
shader_type spatial;
render_mode unshaded, depth_draw_never, cull_front, shadows_disabled, specular_disabled, fog_disabled;
stencil_mode read, compare_not_equal, 27;

#include "res://shaders/world3d/vat_anim.gdshaderinc"
uniform sampler2D background : hint_screen_texture, repeat_disable, filter_nearest;
uniform float outline_px = 1.0;
uniform float outline_far_px = 1.5;
uniform float body_height = 1.7;
uniform float background_pivot = 0.45;
uniform float light_alpha = 0.7;
uniform vec3 day_colour : source_color = vec3(0.13, 0.09, 0.065);
uniform vec3 night_colour : source_color = vec3(0.91, 0.89, 0.81);
varying vec2 outside_direction;

void vertex() {
	float dist = length((MODEL_MATRIX * vec4(0.0, 0.0, 0.0, 1.0)).xyz - CAMERA_POSITION_WORLD);
	float s = far_scale_at(dist);
	vec3 p = vat_position(UV2, INSTANCE_CUSTOM, dist) * s;
	vec3 axis = vec3(0.0, clamp(p.y, 0.25 * s, (body_height - 0.25) * s), 0.0);
	vec4 clip = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(p, 1.0);
	vec4 centre = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(axis, 1.0);
	vec2 delta = (clip.xy / clip.w - centre.xy / centre.w) * VIEWPORT_SIZE;
	vec2 direction = length(delta) > 1.0e-4 ? normalize(delta) : vec2(0.0, 1.0);
	float rim = mix(outline_px, outline_far_px, smoothstep(far_scale.x, far_scale.x * 2.0, dist));
	// Params are pixels at 1080p. Expansion is in screen space, bounded at 1.5 px.
	rim = clamp(rim, 0.0, 1.5) * VIEWPORT_SIZE.y / 1080.0;
	clip.xy += direction * rim * 2.0 / VIEWPORT_SIZE * clip.w;
	outside_direction = direction * vec2(1.0, -1.0);
	VERTEX = p;
	POSITION = clip;
	if (PROJECTION_MATRIX[3][3] > 0.5) {
		POSITION = vec4(0.0);
	}
}

void fragment() {
	vec2 offset = normalize(outside_direction) * 1.5 / VIEWPORT_SIZE;
	float luma = dot(textureLod(background, SCREEN_UV + offset, 0.0).rgb, vec3(0.2126, 0.7152, 0.0722));
	float dark = step(background_pivot, luma);
	ALBEDO = mix(night_colour, day_colour, dark);
	ALPHA = mix(clamp(light_alpha, 0.0, 0.7), 1.0, dark);
}
