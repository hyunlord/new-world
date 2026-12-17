# camera_rig.gd — owns the continuous perspective view: ground focus, log distance and yaw.
# Camera2D mirrors focus/effective scale; input and legacy ladder requests enter through explicit methods.
# Bridge methods called: none (terrain and the existing ground picker supply render-only geometry).
extends Node3D

const Data3D = preload("res://scripts/world3d/data3d.gd")

var camera: Camera3D
var _camera2d: Camera2D = null
var _terrain: Node = null
var _yaw: float = 0.0
var _yaw_from: float = 0.0
var _yaw_to: float = 0.0
var _yaw_t: float = 1.0
var _focus: Vector3 = Vector3.ZERO
var _log_distance: float = 0.0
var _log_target: float = 0.0
var _anchor_screen: Vector2 = Vector2.ZERO
var _anchor_ground: Vector3 = Vector3.ZERO
var _anchor_active: bool = false
var _focus_bounds: Rect2 = Rect2()
var ground_picker: Callable = Callable()
## Rendered selected-person body, supplied by World3D; no simulation reads in the rig.
var selected_body: Callable = Callable()
var _following: bool = false
var _px_per_tile: float = 64.0
var _map_size: Vector2 = Vector2.ZERO
var _effective_max: float = 950.0


func setup(camera2d: Camera2D, terrain: Node) -> void:
	_camera2d = camera2d
	_terrain = terrain
	_px_per_tile = float(Data3D.param("camera.px_per_tile_at_1x", 64.0))
	var steps: Array[float] = []
	for z: Variant in Data3D.param("camera.zooms", [0.25, 0.5, 1.0, 2.0, 4.0]):
		steps.append(float(z))
	steps.sort()
	if _camera2d != null:
		_camera2d.set("zoom_steps_override", steps)
		_camera2d.set("ground_extents_provider", screen_ground_extents)
		_camera2d.set("perspective_rig", self)
		_focus = Vector3(_camera2d.position.x / _px_per_tile, 0.0, _camera2d.position.y / _px_per_tile)
	set_distance(distance_for_zoom(float(Data3D.param("camera.default_zoom", 1.0))))


func _ready() -> void:
	camera = Camera3D.new()
	camera.name = "Camera3D"
	camera.keep_aspect = Camera3D.KEEP_HEIGHT
	camera.fov = float(Data3D.param("camera.fov_deg", 45.0))
	camera.near = float(Data3D.param("camera.near", 0.5))
	camera.far = float(Data3D.param("camera.far", 3000.0))
	add_child(camera)
	camera.make_current()


## The yaw (radians) the view is turned to (0 = looking north).
func yaw() -> float:
	return _yaw


func distance_m() -> float:
	return exp(_log_distance)


func distance_fraction() -> float:
	var low: float = log(float(Data3D.param("camera.min_distance_m", 15.0)))
	var high: float = log(float(Data3D.param("camera.max_distance_m", 950.0)))
	return clampf((_log_distance - low) / (high - low), 0.0, 1.0)


## Legacy ladder requests map to authored distances, independent of viewport size.
func distance_for_zoom(z: float) -> float:
	var rows: Array = Data3D.param("camera.distance_by_zoom", [])
	var previous: Array = rows[0]
	if z <= float(previous[0]):
		return float(previous[1])
	for row: Array in rows:
		if z <= float(row[0]):
			var weight: float = log(z / float(previous[0])) / log(float(row[0]) / float(previous[0]))
			return exp(lerpf(log(float(previous[1])), log(float(row[1])), weight))
		previous = row
	return float(previous[1])


func pitch_degrees() -> float:
	var fraction: float = distance_fraction()
	return lerpf(float(Data3D.param("camera.pitch_near_deg", 35.0)),
		float(Data3D.param("camera.pitch_far_deg", 46.0)), fraction * fraction * (3.0 - 2.0 * fraction))


func set_distance(metres: float, immediate: bool = true) -> void:
	_log_target = log(clampf(metres, float(Data3D.param("camera.min_distance_m", 15.0)),
		max_distance_m()))
	_anchor_active = false
	if immediate:
		_log_distance = _log_target
		update_camera()


func set_legacy_zoom(z: float) -> void:
	set_distance(distance_for_zoom(z))


## Legacy presentation level; Camera2D.zoom itself is the effective perspective scale.
func legacy_zoom() -> float:
	var rows: Array = Data3D.param("camera.distance_by_zoom", [])
	var previous: Array = rows[0]
	var d: float = exp(_log_target)
	if d >= float(previous[1]):
		return float(previous[0])
	for row: Array in rows:
		if d >= float(row[1]):
			var weight: float = log(d / float(previous[1])) / log(float(row[1]) / float(previous[1]))
			return exp(lerpf(log(float(previous[0])), log(float(row[0])), weight))
		previous = row
	return float(previous[0])


func wheel_zoom(direction: int, screen: Vector2) -> void:
	stop_follow()
	var requested: float = exp(_log_target) / pow(float(Data3D.param("camera.wheel_step_factor", 1.12)), direction)
	set_distance(requested, false)
	_anchor_screen = screen
	if ground_picker.is_valid():
		_anchor_ground = ground_picker.call(screen)
		_anchor_active = _anchor_ground.is_finite()


## Stable map-sized ceiling at north-facing pitch; larger maps retain the configured 950 m ceiling.
func set_map_size(size: Vector2) -> void:
	if size == _map_size:
		return
	_map_size = size
	var low: float = float(Data3D.param("camera.min_distance_m", 15.0))
	var high: float = float(Data3D.param("camera.max_distance_m", 950.0))
	_effective_max = high
	if size.x > 0.0 and size.y > 0.0:
		var span: float = maxf(size.x, size.y)
		var fraction: float = float(Data3D.param("camera.map_view_height_fraction", 0.8))
		for _iteration: int in int(Data3D.param("camera.fit_iterations", 24)):
			var middle: float = (low + high) * 0.5
			var t: float = clampf(log(middle / float(Data3D.param("camera.min_distance_m", 15.0))) / log(float(Data3D.param("camera.max_distance_m", 950.0)) / float(Data3D.param("camera.min_distance_m", 15.0))), 0.0, 1.0)
			var pitch: float = deg_to_rad(lerpf(float(Data3D.param("camera.pitch_near_deg", 35.0)), float(Data3D.param("camera.pitch_far_deg", 46.0)), smoothstep(0.0, 1.0, t)))
			var half_depth: float = span * cos(pitch) * 0.5
			var projected: float = INF if middle <= half_depth else span * sin(pitch) * middle / ((middle * middle - half_depth * half_depth) * 2.0 * tan(deg_to_rad(camera.fov) * 0.5))
			if projected > fraction:
				low = middle
			else:
				high = middle
		_effective_max = high
	set_distance(minf(exp(_log_target), _effective_max))


func max_distance_m() -> float:
	return minf(_effective_max, float(Data3D.param("camera.max_distance_m", 950.0)))


func set_focus_bounds(bounds: Rect2) -> void:
	_focus_bounds = bounds


func set_focus(point: Vector2) -> void:
	stop_follow()
	_anchor_active = false
	_move_focus(point)
	update_camera()


## Toggle tracking of the selected person's drawn feet; absent/dead selections cannot start follow.
func toggle_follow() -> bool:
	if _following:
		stop_follow()
	else:
		_following = selected_body.is_valid()
		_anchor_active = false
		_update_follow()
		update_camera()
	return _following


func stop_follow() -> void:
	_following = false


func is_following() -> bool:
	return _following


func _update_follow() -> void:
	if not _following:
		return
	var body: Dictionary = selected_body.call() if selected_body.is_valid() else {}
	var feet: Vector3 = body.get("feet", Vector3(INF, INF, INF))
	if not feet.is_finite():
		stop_follow()
		return
	_move_focus(Vector2(feet.x, feet.z))


func _move_focus(point: Vector2) -> void:
	if _focus_bounds.has_area():
		point = point.clamp(_focus_bounds.position, _focus_bounds.end)
	_focus.x = point.x
	_focus.z = point.y


## Frame tile centres with their ground footprint; heights come from the existing terrain surface.
func fit_ground_points(points: Array[Vector2]) -> bool:
	var corners: Array[Vector3] = []
	var radius: float = float(Data3D.param("camera.fit_tile_radius_m", 0.5))
	for point: Vector2 in points:
		for offset: Vector2 in [Vector2(-radius, -radius), Vector2(radius, -radius), Vector2(-radius, radius), Vector2(radius, radius)]:
			var corner: Vector2 = point + offset
			var height: float = float(_terrain.call("height_at", corner.x, corner.y)) if _terrain != null else 0.0
			corners.append(Vector3(corner.x, height, corner.y))
	return fit_points(corners)


## Bounded perspective fit, including pitch easing, yaw, terrain elevation and clipping.
## False means no input or no fit within the authored distance range; an oversized set stays at max distance.
func fit_points(points: Array[Vector3]) -> bool:
	if points.is_empty():
		return false
	var low_point: Vector3 = points[0]
	var high_point: Vector3 = points[0]
	for point: Vector3 in points:
		if not point.is_finite():
			return false
		low_point = low_point.min(point)
		high_point = high_point.max(point)
	var centre: Vector3 = (low_point + high_point) * 0.5
	set_focus(Vector2(centre.x, centre.z))
	var low: float = float(Data3D.param("camera.min_distance_m", 15.0))
	var high: float = max_distance_m()
	set_distance(low)
	if _points_fit(points):
		return true
	set_distance(high)
	if not _points_fit(points):
		return false
	# Keep the passing upper bound even when floating point resolution prevents further progress.
	for _iteration: int in int(Data3D.param("camera.fit_iterations", 24)):
		var middle: float = (low + high) * 0.5
		set_distance(middle)
		if _points_fit(points):
			high = middle
		else:
			low = middle
	set_distance(high)
	return _points_fit(points)


func _points_fit(points: Array[Vector3]) -> bool:
	var size: Vector2 = get_viewport().get_visible_rect().size
	var margin: float = float(Data3D.param("camera.fit_margin_fraction", 0.1))
	var vertical: float = tan(deg_to_rad(camera.fov) * 0.5) * (1.0 - 2.0 * margin)
	var horizontal: float = vertical * size.x / size.y
	var pitch: float = deg_to_rad(pitch_degrees())
	for point: Vector3 in points:
		var relative: Vector3 = point - _focus
		var side: float = cos(_yaw) * relative.x - sin(_yaw) * relative.z
		var back: float = sin(_yaw) * relative.x + cos(_yaw) * relative.z
		var up: float = cos(pitch) * relative.y - sin(pitch) * back
		var depth: float = distance_m() - cos(pitch) * back - sin(pitch) * relative.y
		if depth < camera.near or depth > camera.far or absf(side) > depth * horizontal or absf(up) > depth * vertical:
			return false
	return true


## Move the focus-plane point at screen centre by a requested HUD translation.
## Callers must reproject their geometry: perspective bodies do not share one screen-space shift.
func shift_focus_on_screen(pixels: Vector2) -> bool:
	if not pixels.is_finite():
		return false
	var screen: Vector2 = get_viewport().get_visible_rect().size * 0.5 + pixels
	var origin: Vector3 = camera.project_ray_origin(screen)
	var ray: Vector3 = camera.project_ray_normal(screen)
	if ray.y >= 0.0:
		return false
	var hit: Vector3 = origin + ray * ((_focus.y - origin.y) / ray.y)
	set_focus(Vector2(2.0 * _focus.x - hit.x, 2.0 * _focus.z - hit.z))
	return true


func pan_screen(pixels: Vector2) -> void:
	set_focus(Vector2(_focus.x, _focus.z) - (pixels / (zoom() * _px_per_tile)).rotated(-_yaw))


func pan_direction(direction: Vector2, delta: float) -> void:
	var movement: Vector2 = direction.normalized().rotated(-_yaw) * distance_m() * float(Data3D.param("camera.pan_distance_per_second", 0.7)) * delta
	set_focus(Vector2(_focus.x, _focus.z) + movement)


## Minimap footprint on the focus-height plane, in colony world pixels.
## This is a bounded four-ray approximation, not a terrain visibility/occlusion query.
func minimap_footprint() -> PackedVector2Array:
	var points: PackedVector2Array = PackedVector2Array()
	if camera == null:
		return points
	var size: Vector2 = get_viewport().get_visible_rect().size
	for screen: Vector2 in [Vector2.ZERO, Vector2(size.x, 0), size, Vector2(0, size.y)]:
		var origin: Vector3 = camera.project_ray_origin(screen)
		var ray: Vector3 = camera.project_ray_normal(screen)
		if is_zero_approx(ray.y):
			return PackedVector2Array()
		var travel: float = (_focus.y - origin.y) / ray.y
		if travel <= 0.0:
			return PackedVector2Array()
		var hit: Vector3 = origin + ray * travel
		if not hit.is_finite():
			return PackedVector2Array()
		points.append(Vector2(hit.x, hit.z) * _px_per_tile)
	return points


## How far the view reaches on flat ground from the look target, in 2D world pixels at the current zoom and pitch:
## (half width at the target, ahead to the top screen edge, back to the bottom screen edge).
func screen_ground_extents() -> Vector3:
	var size: Vector2 = get_viewport().get_visible_rect().size
	var z: float = zoom()
	var d: float = distance_m()
	var pitch: float = deg_to_rad(pitch_degrees())
	var half_fov: float = deg_to_rad(camera.fov) * 0.5 if camera != null else deg_to_rad(15.0)
	var height: float = d * sin(pitch)
	var back: float = d * cos(pitch)
	# A ray `a` radians below the horizon meets the ground height·cot(a) ahead of the camera.
	var top: float = maxf(deg_to_rad(2.0), pitch - half_fov)
	var bottom: float = pitch + half_fov
	var ahead: float = height * cos(top) / sin(top) - back
	var behind: float = back - height * cos(bottom) / sin(bottom)
	return Vector3(size.x / (2.0 * z), ahead * _px_per_tile, behind * _px_per_tile)


func zoom() -> float:
	return get_viewport().get_visible_rect().size.y / (2.0 * _px_per_tile * distance_m() * tan(deg_to_rad(camera.fov) * 0.5))


## The ground point the camera looks at (world units).
func target() -> Vector3:
	return _focus


func rotate_view(steps: int) -> void:
	_anchor_active = false
	_yaw_from = _yaw
	_yaw_to = _yaw_to + steps * PI * 0.5
	_yaw_t = 0.0


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		var key: InputEventKey = event
		if key.ctrl_pressed or key.meta_pressed or key.alt_pressed:
			return
		if key.keycode == KEY_Q:
			rotate_view(-1)
			get_viewport().set_input_as_handled()
		elif key.keycode == KEY_E:
			rotate_view(1)
			get_viewport().set_input_as_handled()


func _process(delta: float) -> void:
	_update_follow()
	var epsilon: float = float(Data3D.param("camera.zoom_log_epsilon", 0.00001))
	_log_distance = _log_target + (_log_distance - _log_target) * exp(-delta / float(Data3D.param("camera.zoom_smoothing_seconds", 0.12)))
	if absf(_log_target - _log_distance) <= epsilon:
		_log_distance = _log_target
	if _yaw_t < 1.0:
		_yaw_t = minf(1.0, _yaw_t + delta / maxf(0.01, float(Data3D.param("camera.rotate_seconds", 0.35))))
		var e: float = _yaw_t * _yaw_t * (3.0 - 2.0 * _yaw_t)
		_yaw = lerpf(_yaw_from, _yaw_to, e)
	if _camera2d != null:
		_camera2d.set("screen_rotation", -_yaw)
	update_camera()
	if _anchor_active and ground_picker.is_valid():
		for _iteration: int in int(Data3D.param("camera.anchor_iterations", 4)):
			var hit: Vector3 = ground_picker.call(_anchor_screen)
			if not hit.is_finite():
				break
			var correction: Vector2 = Vector2(_anchor_ground.x - hit.x, _anchor_ground.z - hit.z)
			if correction.length() <= float(Data3D.param("camera.anchor_tolerance_m", 0.0001)):
				break
			_move_focus(Vector2(_focus.x, _focus.z) + correction)
			update_camera()
	if _log_distance == _log_target:
		_anchor_active = false


## Refresh only from rig state. Camera2D writes never become a second authoritative camera.
func update_camera(_delta: float = 0.0) -> void:
	if camera == null:
		return
	if _terrain != null:
		_focus.y = float(_terrain.call("height_at", _focus.x, _focus.z))
	var t: Vector3 = target()
	var pitch: float = deg_to_rad(pitch_degrees())
	var d: float = distance_m()
	if _camera2d != null:
		_camera2d.position = Vector2(t.x, t.z) * _px_per_tile
		_camera2d.zoom = Vector2.ONE * zoom()
	var back: Vector3 = Vector3(sin(_yaw), 0.0, cos(_yaw))
	camera.global_position = t + back * cos(pitch) * d + Vector3.UP * sin(pitch) * d
	camera.look_at(t, Vector3.UP)
	# Flora x-ray (shaders/world3d/flora.gdshader): wider when the camera is close, off when far.
	RenderingServer.global_shader_parameter_set("w3d_camera", camera.global_position)
	RenderingServer.global_shader_parameter_set("w3d_focus", t)
	RenderingServer.global_shader_parameter_set("w3d_xray", clampf(float(Data3D.param("camera.xray_radius", 4.5)) * (1.6 - d / 40.0), 0.0, 6.0) if d < 40.0 else 0.0)
