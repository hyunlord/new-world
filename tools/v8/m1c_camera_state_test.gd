# M1c perspective state regression: endpoints, mappings, smoothing, ownership and flat-ground anchoring.
# Bridge methods: get_time_snapshot through SimReads; pause through the existing camera facade.
extends SceneTree

var _failures: int = 0
var _rig: Node3D
var _follow_body: Dictionary = {}


func _initialize() -> void:
	_run.call_deferred()


func _check(label: String, condition: bool) -> void:
	if not condition:
		_failures += 1
		push_error("M1C_CAMERA_FAIL " + label)


func _flat_hit(screen: Vector2) -> Vector3:
	var camera: Camera3D = _rig.get("camera")
	var origin: Vector3 = camera.project_ray_origin(screen)
	var ray: Vector3 = camera.project_ray_normal(screen)
	return origin + ray * (-origin.y / ray.y)


func _selected_body() -> Dictionary:
	return _follow_body


## Exercise the installed picker and real height field before isolating flat-plane geometry.
## Surface/reprojection checks do not prove first-hit correctness at cliffs or roof occlusion.
func _test_terrain_picker() -> void:
	var view: Node = _rig.get_parent()
	var terrain: Node = view.get("terrain")
	var picker: Callable = _rig.get("ground_picker")
	var camera: Camera3D = _rig.get("camera")
	_check("real terrain provider installed", terrain != null and picker.is_valid())
	if terrain == null or not picker.is_valid():
		return
	var width: int = int(terrain.get("width"))
	var height: int = int(terrain.get("height"))
	_check("terrain dimensions ready", width > 0 and height > 0)
	if width <= 0 or height <= 0:
		return
	var original_focus: Vector3 = _rig.call("target")
	var original_yaw: float = float(_rig.get("_yaw"))
	var original_distance: float = float(_rig.call("distance_m"))
	var original_bounds: Rect2 = _rig.get("_focus_bounds")
	_rig.call("set_focus_bounds", Rect2())
	var low: Vector3 = Vector3(0, INF, 0)
	var high: Vector3 = Vector3(0, -INF, 0)
	for x: int in range(0, width, 8):
		for z: int in range(0, height, 8):
			var point: Vector3 = Vector3(x + 0.5, float(terrain.call("height_at", x + 0.5, z + 0.5)), z + 0.5)
			if point.y < low.y:
				low = point
			if point.y > high.y:
				high = point
	_check("terrain coverage is not flat", high.y - low.y > 0.01)
	var surface_error: float = 0.0
	var projection_error: float = 0.0
	var anchor_error: float = 0.0
	var cases: int = 0
	var screen: Vector2 = root.get_visible_rect().size * 0.5
	for point: Vector3 in [low, high]:
		for yaw: float in [0.0, PI * 0.5, PI, PI * 1.5]:
			_rig.set("_yaw", yaw)
			for distance: float in [15.0, 60.0, 250.0, 950.0]:
				_rig.call("set_focus", Vector2(point.x, point.z))
				_rig.call("set_distance", distance)
				var hit: Vector3 = picker.call(screen)
				_check("terrain hit finite", hit.is_finite())
				surface_error = maxf(surface_error, absf(hit.y - float(terrain.call("height_at", hit.x, hit.z, true))))
				projection_error = maxf(projection_error, camera.unproject_position(hit).distance_to(screen))
				_check("terrain hit in front", not camera.is_position_behind(hit))
				# Move inward at the far cap and outward elsewhere so every case actually zooms.
				_rig.call("wheel_zoom", 1 if distance == 950.0 else -1, screen)
				for _frame: int in 90:
					_rig.call("_process", 1.0 / 60.0)
					var moved: Vector3 = picker.call(screen)
					anchor_error = maxf(anchor_error, Vector2(moved.x - hit.x, moved.z - hit.z).length())
				_check("terrain zoom changed distance", absf(float(_rig.call("distance_m")) - distance) > 1.0)
				cases += 1
	_check("terrain surface residual under 2 mm", surface_error < 0.002)
	_check("terrain ray reprojection under 0.02 px", projection_error < 0.02)
	_check("terrain anchor residual under 2 mm", anchor_error < 0.002)
	print("M1C_TERRAIN_CASES cases=%d height_span_m=%.6f surface_m=%.8f projection_px=%.8f anchor_m=%.8f" % [cases, high.y - low.y, surface_error, projection_error, anchor_error])
	_rig.set("_yaw", original_yaw)
	_rig.call("set_focus_bounds", original_bounds)
	_rig.call("set_focus", Vector2(original_focus.x, original_focus.z))
	_rig.call("set_distance", original_distance)


class CountedTerrain extends Node3D:
	var samples: int = 0

	func height_bounds() -> Vector2:
		return Vector2(-1.0, 3.0)

	func height_at(_x: float, _z: float, _rendered_surface: bool = false) -> float:
		samples += 1
		return 1.0


## Count actual production picker samples, independently of timing noise or camera distance.
func _test_picker_air_bound() -> void:
	var view: Node = _rig.get_parent()
	var real_terrain: Node = view.get("terrain")
	var bounds: Vector2 = real_terrain.call("height_bounds")
	var width: int = int(real_terrain.get("width"))
	var height: int = int(real_terrain.get("height"))
	for x: int in range(-1, width + 1, 8):
		for z: int in range(-1, height + 1, 8):
			var value: float = float(real_terrain.call("height_at", x + 0.5, z + 0.5))
			_check("terrain bound contains height", value >= bounds.x and value <= bounds.y)
	var fixture: Node3D = load("res://scripts/world3d/terrain3d.gd").new()
	fixture.set("width", 1)
	fixture.set("height", 1)
	fixture.set("_corner", PackedFloat32Array([1, 2, 3, 4]))
	fixture.set("_dip", PackedFloat32Array([-1, -1, -1, -1]))
	fixture.set("_raise", PackedFloat32Array([-2]))
	fixture.set("_craise", PackedFloat32Array([2, 2, 2, 2]))
	_check("bound includes dip and both raise sources", fixture.call("height_bounds") == Vector2(-2, 5))
	fixture.set("_raise", PackedFloat32Array([-4]))
	fixture.call("_clear_heights")
	_check("height invalidation refreshes bounds", fixture.call("height_bounds") == Vector2(-4, 5))
	fixture.free()
	var counted: CountedTerrain = CountedTerrain.new()
	view.set("terrain", counted)
	var minimum_samples: int = 100000
	var maximum_samples: int = 0
	var cases: int = 0
	for direction: Vector3 in [Vector3(0.8, -0.6, 0), Vector3(0, -0.6, -0.8), Vector3(0, -1, 0)]:
		for distance: float in [15.0, 60.0, 250.0, 950.0]:
			counted.samples = 0
			var expected: Vector3 = Vector3(10, 1, 10)
			var origin: Vector3 = expected - direction * distance
			var hit: Vector3 = view.call("_ground_ray_hit", origin, direction, 3000.0)
			_check("bounded picker hits surface", hit.distance_to(expected) < 0.002)
			_check("bounded picker avoids empty air", counted.samples <= 64)
			minimum_samples = mini(minimum_samples, counted.samples)
			maximum_samples = maxi(maximum_samples, counted.samples)
			cases += 1
	view.set("terrain", real_terrain)
	counted.free()
	print("M1C_PICKER_AIR_CASES cases=%d min_samples=%d max_samples=%d height_min=%.6f height_max=%.6f" % [cases, minimum_samples, maximum_samples, bounds.x, bounds.y])


## A raised one-tile plateau has vertical walls and a later flat-ground intersection.
## Expected entry points come from its [1, 2] x [1, 2] footprint, not the picker.
func _test_picker_first_wall() -> void:
	var view: Node = _rig.get_parent()
	var real_terrain: Node = view.get("terrain")
	var fixture: Node3D = load("res://scripts/world3d/terrain3d.gd").new()
	var corners: PackedFloat32Array = PackedFloat32Array()
	corners.resize(25)
	var raises: PackedFloat32Array = PackedFloat32Array()
	raises.resize(16)
	raises[5] = 2.0
	fixture.set("width", 4)
	fixture.set("height", 4)
	fixture.set("_corner", corners)
	fixture.set("_craise", corners.duplicate())
	fixture.set("_raise", raises)
	fixture.set("_dug", {Vector2i(1, 1): true})
	_check("cliff fixture bounds", fixture.call("height_bounds") == Vector2(0, 2))
	view.set("terrain", fixture)
	var entries: Array[Vector3] = [
		Vector3(1, 1, 1.5), Vector3(2, 1, 1.5),
		Vector3(1.5, 1, 1), Vector3(1.5, 1, 2),
		Vector3(1, 1, 1.99), Vector3(2, 1, 1.01),
		Vector3(1.99, 1, 1), Vector3(1.01, 1, 2),
	]
	var directions: Array[Vector3] = [
		Vector3(1, -0.01, 0), Vector3(-1, -0.01, 0),
		Vector3(0, -0.01, 1), Vector3(0, -0.01, -1),
		Vector3(1, -0.01, 1), Vector3(-1, -0.01, -1),
		Vector3(1, -0.01, 1), Vector3(-1, -0.01, -1),
	]
	var cases: int = 0
	var missed: int = 0
	var maximum_error: float = 0.0
	for index: int in entries.size():
		var expected: Vector3 = entries[index]
		var direction: Vector3 = directions[index].normalized()
		var before: Vector3 = expected - direction * 0.005
		var after: Vector3 = expected + direction * 0.005
		_check("cliff fixture enters wall", float(fixture.call("height_at", before.x, before.z)) == 0.0 and float(fixture.call("height_at", after.x, after.z)) == 2.0)
		for distance: float in [15.0, 60.0, 250.0, 950.0]:
			var origin: Vector3 = expected - direction * distance
			var hit: Vector3 = view.call("_ground_ray_hit", origin, direction, 3000.0)
			var error: float = hit.distance_to(expected)
			maximum_error = maxf(maximum_error, error)
			if not hit.is_finite() or error >= 0.002:
				missed += 1
			_check("first cliff wall index=%d distance=%.0f error_m=%.6f" % [index, distance, error], hit.is_finite() and error < 0.002)
			cases += 1
	view.set("terrain", real_terrain)
	fixture.free()
	print("M1C_PICKER_FIRST_WALL cases=%d missed=%d max_error_m=%.8f" % [cases, missed, maximum_error])


## Both cell endpoints are above a rendered triangular ridge; the first hit is inside.
## Along (u, 1-u), h=4*min(u, 1-u); y=0.75 first hits u=0.1875 (0.8125 in reverse).
## This replaces the bilinear-only saddle oracle, which does not describe the mesh.
func _test_picker_cell_roots() -> void:
	var view: Node = _rig.get_parent()
	var real_terrain: Node = view.get("terrain")
	var fixture: Node3D = load("res://scripts/world3d/terrain3d.gd").new()
	fixture.set("width", 1)
	fixture.set("height", 1)
	fixture.set("_corner", PackedFloat32Array([2, 0, 0, 2]))
	fixture.set("_craise", PackedFloat32Array([0, 0, 0, 0]))
	fixture.set("_raise", PackedFloat32Array([0]))
	view.set("terrain", fixture)
	var maximum_error: float = 0.0
	var cases: int = 0
	for sign_value: float in [1.0, -1.0]:
		var direction: Vector3 = Vector3(sign_value, 0, -sign_value).normalized()
		var coordinate: float = 0.1875 if sign_value > 0.0 else 0.8125
		for distance: float in [15.0, 60.0, 250.0, 950.0]:
			var expected: Vector3 = Vector3(coordinate, 0.75, 1.0 - coordinate)
			var origin: Vector3 = expected - direction * distance
			var hit: Vector3 = view.call("_ground_ray_hit", origin, direction, 3000.0)
			var error: float = hit.distance_to(expected)
			maximum_error = maxf(maximum_error, error)
			_check("first triangle ridge hit sign=%.0f distance=%.0f error_m=%.6f" % [sign_value, distance, error], hit.is_finite() and error < 0.002)
			cases += 1
	view.set("terrain", real_terrain)
	fixture.free()
	print("M1C_PICKER_CELL_ROOTS cases=%d max_error_m=%.8f" % [cases, maximum_error])


## Compare against triangles emitted by the real chunk builder, not height_at.
## Both diagonal choices and triangle interiors must retain the existing 2 mm bar.
func _test_picker_rendered_surface() -> void:
	var view: Node = _rig.get_parent()
	var real_terrain: Node = view.get("terrain")
	var cases: int = 0
	var missed: int = 0
	var maximum_error: float = 0.0
	var shapes: Array[PackedFloat32Array] = [
		PackedFloat32Array([0, 2, 2, 0]),
		PackedFloat32Array([2, 0, 0, 1]),
	]
	for shape_index: int in shapes.size():
		var fixture: Node3D = load("res://scripts/world3d/terrain3d.gd").new()
		fixture.set("width", 1)
		fixture.set("height", 1)
		fixture.set("_corner", shapes[shape_index])
		fixture.set("_craise", PackedFloat32Array([0, 0, 0, 0]))
		fixture.set("_raise", PackedFloat32Array([0]))
		fixture.set("_terrain", PackedByteArray([0]))
		fixture.set("_colour", PackedColorArray([Color.WHITE]))
		var bilinear_center: float = (shapes[shape_index][0] + shapes[shape_index][1] + shapes[shape_index][2] + shapes[shape_index][3]) * 0.25
		_check("legacy bilinear placement retained", absf(float(fixture.call("height_at", 0.5, 0.5)) - bilinear_center) < 0.000001)
		fixture.call("_build_chunk", Vector2i.ZERO)
		var meshes: Dictionary = fixture.get("_meshes")
		var mesh_instance: MeshInstance3D = meshes.get(Vector2i.ZERO)
		_check("rendered terrain fixture mesh exists", mesh_instance != null and mesh_instance.mesh != null)
		if mesh_instance == null or mesh_instance.mesh == null:
			fixture.free()
			continue
		var faces: PackedVector3Array = mesh_instance.mesh.get_faces()
		_check("rendered terrain fixture has triangles", faces.size() >= 6 and faces.size() % 3 == 0)
		view.set("terrain", fixture)
		for point: Vector2 in [Vector2(0.25, 0.25), Vector2(0.75, 0.25), Vector2(0.25, 0.75), Vector2(0.75, 0.75), Vector2(0.5, 0.5)]:
			var target: Vector3 = Vector3(INF, INF, INF)
			for index: int in range(0, faces.size(), 3):
				var vertical_hit: Variant = Geometry3D.ray_intersects_triangle(Vector3(point.x, 4, point.y), Vector3.DOWN, faces[index], faces[index + 1], faces[index + 2])
				if vertical_hit is Vector3 and (not target.is_finite() or vertical_hit.y > target.y):
					target = vertical_hit
			_check("mesh target exists", target.is_finite())
			for direction: Vector3 in [Vector3.DOWN, Vector3(0.15, -1, 0.1).normalized(), Vector3(-0.1, -1, -0.15).normalized()]:
				for distance: float in [15.0, 60.0, 250.0, 950.0]:
					var origin: Vector3 = Vector3(point.x, distance, point.y) if direction == Vector3.DOWN else target - direction * distance
					var expected: Vector3 = Vector3(INF, INF, INF)
					var nearest: float = INF
					for index: int in range(0, faces.size(), 3):
						var candidate: Variant = Geometry3D.ray_intersects_triangle(origin, direction, faces[index], faces[index + 1], faces[index + 2])
						if candidate is Vector3:
							var ray_distance: float = origin.distance_to(candidate)
							if ray_distance < nearest:
								nearest = ray_distance
								expected = candidate
					_check("mesh oracle intersects fixture", expected.is_finite())
					var hit: Vector3 = view.call("_ground_ray_hit", origin, direction, 3000.0)
					var error: float = hit.distance_to(expected)
					maximum_error = maxf(maximum_error, error)
					if not hit.is_finite() or error >= 0.002:
						missed += 1
					_check("rendered surface shape=%d point=%s direction=%s distance=%.0f error_m=%.6f" % [shape_index, point, direction, distance, error], hit.is_finite() and error < 0.002)
					cases += 1
		view.set("terrain", real_terrain)
		fixture.free()
	_check("rendered surface coverage", cases == 120)
	print("M1C_PICKER_RENDERED_SURFACE cases=%d missed=%d max_error_m=%.8f" % [cases, missed, maximum_error])


func _test_follow(facade: Camera2D) -> void:
	var provider: Callable = _rig.get("selected_body")
	_check("selected body provider installed", provider.is_valid())
	var inspector: Control = current_scene.get_node("UI/AgentInspectorPanel")
	var people: Node = _rig.get_parent().get("people")
	var bodies: Array = people.call("bodies", 0)
	_check("real people available for follow", not bodies.is_empty())
	if not bodies.is_empty():
		var bits: int = int(inspector.get("_selected_entity_bits"))
		var was_visible: bool = inspector.visible
		inspector.set("_selected_entity_bits", int(bodies[0]["id"]))
		inspector.visible = true
		var selected: Dictionary = provider.call()
		_check("provider resolves entity bits to drawn body", selected.get("feet") == bodies[0]["feet"])
		inspector.visible = false
		_check("hidden inspector has no follow target", (provider.call() as Dictionary).is_empty())
		inspector.set("_selected_entity_bits", bits)
		inspector.visible = was_visible
	_rig.set("selected_body", _selected_body)
	_check("no selection cannot follow", not bool(_rig.call("toggle_follow")))
	_follow_body = {"feet": Vector3(30, 2, 40)}
	var key: InputEventKey = InputEventKey.new()
	key.keycode = KEY_F
	key.pressed = true
	facade.call("_unhandled_input", key)
	_check("F enables follow", bool(_rig.call("is_following")))
	var focus: Vector3 = _rig.call("target")
	_check("follow uses drawn feet", Vector2(focus.x, focus.z).is_equal_approx(Vector2(30, 40)))
	_follow_body = {"feet": Vector3(31.25, 2, 42.75)}
	_rig.call("_process", 1.0 / 60.0)
	focus = _rig.call("target")
	_check("follow tracks movement", Vector2(focus.x, focus.z).is_equal_approx(Vector2(31.25, 42.75)))
	_check("follow mirrors facade", facade.position.is_equal_approx(Vector2(31.25, 42.75) * 64.0))
	key.ctrl_pressed = true
	facade.call("_unhandled_input", key)
	_check("modified F leaves follow alone", bool(_rig.call("is_following")))
	key.ctrl_pressed = false
	facade.call("_unhandled_input", key)
	_check("F disables follow", not bool(_rig.call("is_following")))
	for action: String in ["pan_screen", "pan_direction", "set_focus", "wheel_zoom", "home", "reset", "selection_lost"]:
		_follow_body = {"feet": Vector3(30, 2, 40)}
		_rig.call("toggle_follow")
		match action:
			"pan_screen": facade.call("pan_screen", Vector2(10, 0))
			"pan_direction": _rig.call("pan_direction", Vector2.RIGHT, 0.1)
			"set_focus": _rig.call("set_focus", Vector2(50, 50))
			"wheel_zoom": _rig.call("wheel_zoom", 1, root.get_visible_rect().size * 0.5)
			"home": facade.call("center_on_camp")
			"reset": facade.call("_on_world_reset")
			"selection_lost":
				_follow_body = {}
				_rig.call("_process", 1.0 / 60.0)
		_check(action + " releases follow", not bool(_rig.call("is_following")))
	facade.call("_cancel_camp_framing")
	_rig.set("selected_body", provider)


func _test_minimap(facade: Camera2D) -> void:
	var map: PanelContainer = load("res://scripts/ui/mux/minimap.gd").new()
	map.set("_camera", facade)
	map.set("_size", Vector2i(192, 192))
	var rect: Rect2 = Rect2(10, 20, 200, 200)
	var camera: Camera3D = _rig.get("camera")
	var size: Vector2 = root.get_visible_rect().size
	var corners: Array[Vector2] = [Vector2.ZERO, Vector2(size.x, 0), size, Vector2(0, size.y)]
	_rig.call("set_focus_bounds", Rect2())
	for yaw: float in [0.0, PI * 0.25, PI * 0.5, PI]:
		_rig.set("_yaw", yaw)
		for distance: float in [15.0, 60.0, 250.0, 950.0]:
			_rig.call("set_focus", Vector2(96, 96))
			_rig.call("set_distance", distance)
			var footprint: PackedVector2Array = _rig.call("minimap_footprint")
			_check("minimap four corners", footprint.size() == 4)
			for index: int in footprint.size():
				var point: Vector2 = footprint[index] / 64.0
				var projected: Vector2 = camera.unproject_position(Vector3(point.x, 0, point.y))
				_check("minimap corner reprojection", projected.distance_to(corners[index]) < 0.02)
			var clipped: Array = map.call("camera_footprint", rect)
			_check("minimap footprint overlaps map", not clipped.is_empty())
			for polygon: PackedVector2Array in clipped:
				for point: Vector2 in polygon:
					_check("minimap clipped to letterbox", rect.grow(0.001).has_point(point))
	_rig.call("set_focus", Vector2(-10000, -10000))
	_rig.call("set_distance", 15.0)
	_check("off-map footprint empty", (map.call("camera_footprint", rect) as Array).is_empty())
	_rig.call("set_focus_bounds", Rect2(Vector2.ZERO, Vector2(192, 192)))
	map.call("jump_to_fraction", Vector2(0.25, 0.75))
	var target: Vector3 = _rig.call("target")
	_check("minimap jump reaches rig", Vector2(target.x, target.z).is_equal_approx(Vector2(48.5, 144.5)))
	_check("minimap jump mirrors facade", facade.position.is_equal_approx(Vector2(target.x, target.z) * 64.0))
	facade.set("perspective_rig", null)
	_check("legacy minimap footprint available", not (map.call("camera_footprint", rect) as Array).is_empty())
	facade.set("perspective_rig", _rig)
	map.free()
	_rig.call("set_focus_bounds", Rect2())
	print("M1C_MINIMAP_CASES projections=16 clipping=16 off_map=1 jump=1 legacy=1")


func _test_fit(facade: Camera2D) -> void:
	# Minimap integration sets the real map cap; these independent geometry fixtures span up to 500 m.
	_rig.call("set_map_size", Vector2.ZERO)
	var camera: Camera3D = _rig.get("camera")
	var size: Vector2 = root.get_visible_rect().size
	var safe: Rect2 = Rect2(size * 0.1 - Vector2.ONE * 0.02, size * 0.8 + Vector2.ONE * 0.04)
	_rig.call("set_focus_bounds", Rect2())
	for yaw: float in [0.0, PI * 0.25, PI * 0.5, PI, PI * 1.5]:
		_rig.set("_yaw", yaw)
		for span: float in [1.0, 30.0, 100.0, 200.0, 250.0]:
			var points: Array[Vector3] = [Vector3(96 - span, 0, 96 - span), Vector3(96 + span, 7, 96 - span), Vector3(96 - span, -3, 96 + span), Vector3(96 + span, 0, 96 + span)]
			var label: String = "yaw_rad=%.3f span=%.0f" % [yaw, span]
			var fitted: bool = bool(_rig.call("fit_points", points))
			# At 45 degrees the 500 m square's near corner projects below the 10% margin
			# even at 950 m (y=1010.69 at 1080p). Preserve this case as a capped failure.
			if is_equal_approx(yaw, PI * 0.25) and is_equal_approx(span, 250.0):
				_check(label + " reports capped fit failure", not fitted)
				_check(label + " stays at distance cap", is_equal_approx(float(_rig.call("distance_m")), 950.0))
				_check(label + " corner exceeds bottom margin", camera.unproject_position(points[3]).y > safe.end.y)
			else:
				_check(label + " perspective fit succeeds", fitted)
				for point: Vector3 in points:
					_check(label + " fitted point projects within margin", safe.has_point(camera.unproject_position(point)))
			_check("fit mirrors facade", facade.position.is_equal_approx(Vector2(96, 96) * 64.0))
	var target: Vector3 = _rig.call("target")
	var distance: float = _rig.call("distance_m")
	var empty: Array[Vector3] = []
	_check("empty fit rejected", not bool(_rig.call("fit_points", empty)))
	var invalid: Array[Vector3] = [Vector3(INF, 0, 0)]
	_check("invalid fit rejected", not bool(_rig.call("fit_points", invalid)))
	_check("invalid fit leaves state intact", target == _rig.call("target") and is_equal_approx(distance, float(_rig.call("distance_m"))))
	var huge: Array[Vector3] = [Vector3(-10000, 0, -10000), Vector3(10000, 0, 10000)]
	_check("oversized fit reports failure", not bool(_rig.call("fit_points", huge)))
	_check("oversized fit respects distance cap", is_equal_approx(float(_rig.call("distance_m")), 950.0))
	var tiny: Array[Vector3] = [Vector3(96, 0, 96)]
	_check("single point fits", bool(_rig.call("fit_points", tiny)))
	_check("small fit respects minimum", is_equal_approx(float(_rig.call("distance_m")), 15.0))
	_rig.set("_yaw", 0.0)
	facade.call("center_on_camp")
	var camp: Dictionary = facade.call("camp_points")
	for point: Vector2 in camp["houses"] + camp["people"]:
		_check("Home routes through perspective fit", safe.has_point(camera.unproject_position(Vector3(point.x / 64.0, 0, point.y / 64.0))))
	facade.call("center_on_camp_at", 2.0)
	_check("explicit capture zoom preserved", is_equal_approx(float(_rig.call("distance_m")), 30.0))
	facade.call("_cancel_camp_framing")
	print("M1C_FIT_CASES projection_sets=25 expected_fit=24 expected_capped=1 invalid=2 oversized=1 home=1 explicit_zoom=1")


func _test_hud_fit(facade: Camera2D) -> void:
	_rig.call("set_map_size", Vector2.ZERO)
	var camera: Camera3D = _rig.get("camera")
	var viewport: Rect2 = root.get_visible_rect()
	_rig.call("set_focus_bounds", Rect2())
	for yaw: float in [0.0, PI * 0.25, PI * 0.5, PI]:
		_rig.set("_yaw", yaw)
		for distance: float in [15.0, 60.0, 250.0, 950.0]:
			_rig.call("set_focus", Vector2(96, 96))
			_rig.call("set_distance", distance)
			var focus: Vector3 = _rig.call("target")
			var shift: Vector2 = Vector2(70, -40)
			_check("HUD focus shift accepted", bool(_rig.call("shift_focus_on_screen", shift)))
			_check("HUD focus projects to requested screen point", camera.unproject_position(focus).distance_to(viewport.size * 0.5 + shift) < 0.02)
	_rig.set("_yaw", 0.0)
	facade.call("center_on_camp")
	facade.call("_cancel_camp_framing")
	var bodies: Array = _rig.get_parent().get("people").call("bodies", 0)
	var ids: Array[int] = []
	for body: Dictionary in bodies:
		ids.append(int(body["id"]))
	var houses: Array[Vector2] = []
	var clear: Array[Rect2] = []
	_check("HUD real bodies available", not ids.is_empty())
	_check("HUD accepts actual clear bounds", bool(facade.call("_place_perspective_camp", Vector2(20, 10), ids, houses, clear, viewport)))
	var original: Vector3 = _rig.call("target")
	var blocked: Array[Rect2] = [viewport]
	_check("HUD rejects obstructed reprojection", not bool(facade.call("_place_perspective_camp", Vector2(20, 10), ids, houses, blocked, viewport)))
	_check("HUD rejection restores focus", original.is_equal_approx(_rig.call("target")))
	_check("HUD rejection restores mirror", facade.position.is_equal_approx(Vector2(original.x, original.z) * 64.0))
	var missing: Array[int] = [-1]
	_check("HUD rejects missing body", not bool(facade.call("_place_perspective_camp", Vector2.ZERO, missing, houses, clear, viewport)))
	_rig.call("set_focus_bounds", Rect2(Vector2(original.x, original.z), Vector2.ONE))
	_check("HUD clamp cannot fake success", not bool(facade.call("_place_perspective_camp", Vector2(200, 100), ids, houses, blocked, viewport)))
	_rig.call("set_focus_bounds", Rect2())
	_check("HUD rejects nonfinite shift", not bool(_rig.call("shift_focus_on_screen", Vector2(INF, 0))))
	print("M1C_HUD_CASES focus_projections=16 actual_bodies=%d rejection_restore=1 missing_body=1 clamped=1" % ids.size())


func _run() -> void:
	var main: Node = load("res://scenes/main.tscn").instantiate()
	root.add_child(main)
	current_scene = main
	await process_frame
	var facade: Camera2D = main.get_node("Camera2D")
	facade.call("set_paused", true)
	facade.set_process(false)
	_rig = facade.get("perspective_rig")
	_check("perspective rig installed", _rig != null)
	if _rig == null:
		quit(1)
		return
	_rig.set_process(false)
	# Full configured-range geometry remains covered independently of the small-map cap.
	_rig.call("set_map_size", Vector2.ZERO)
	var world: Node = main.get_node("WorldSim")
	var before: Dictionary = SimReads.read(world, "get_time_snapshot").duplicate(true)
	# process_frame resumes before node processing; terrain and people need their initial updates.
	# Wait for real picker bodies while paused, with a bound so missing render data still fails.
	var people: Node = _rig.get_parent().get("people")
	var ready_frames: int = 0
	while (people.call("bodies", 0) as Array).is_empty() and ready_frames < 120:
		await process_frame
		ready_frames += 1
	print("M1C_FOLLOW_READY frames=%d bodies=%d" % [ready_frames, (people.call("bodies", 0) as Array).size()])
	_test_picker_air_bound()
	_test_picker_first_wall()
	_test_picker_cell_roots()
	_test_picker_rendered_surface()
	_test_terrain_picker()
	# Isolate the remaining geometry tests from the real terrain and cliff fixture.
	_rig.set("_terrain", null)
	_rig.set("_focus", Vector3.ZERO)
	_rig.set("ground_picker", _flat_hit)
	_rig.call("set_focus_bounds", Rect2())
	var rows: Array = [[0.25, 950.0], [0.5, 250.0], [1.0, 60.0], [2.0, 30.0], [4.0, 15.0]]
	for row: Array in rows:
		facade.call("set_legacy_zoom", row[0])
		_check("legacy distance " + str(row[0]), is_equal_approx(float(_rig.call("distance_m")), row[1]))
		_check("legacy roundtrip " + str(row[0]), is_equal_approx(float(facade.call("get_zoom_level")), row[0]))
	_rig.call("set_distance", 1.0)
	_check("near clamp", is_equal_approx(float(_rig.call("distance_m")), 15.0))
	_check("near pitch", is_equal_approx(float(_rig.call("pitch_degrees")), 35.0))
	_rig.call("set_distance", 10000.0)
	_check("far clamp", is_equal_approx(float(_rig.call("distance_m")), 950.0))
	_check("far pitch", is_equal_approx(float(_rig.call("pitch_degrees")), 46.0))
	var camera: Camera3D = _rig.get("camera")
	_check("perspective clipping", camera.projection == Camera3D.PROJECTION_PERSPECTIVE and is_equal_approx(camera.fov, 45.0) and is_equal_approx(camera.near, 0.5) and is_equal_approx(camera.far, 3000.0))
	var previous_pitch: float = 0.0
	for distance: float in [15.0, 30.0, 60.0, 250.0, 950.0]:
		_rig.call("set_distance", distance)
		var pitch: float = _rig.call("pitch_degrees")
		_check("monotonic pitch", pitch >= previous_pitch)
		previous_pitch = pitch
	var smoothed: Array[float] = []
	for partitions: int in [1, 6, 12, 60]:
		_rig.call("set_distance", 15.0)
		_rig.call("set_distance", 950.0, false)
		for _step: int in partitions:
			_rig.call("_process", 0.12 / partitions)
		smoothed.append(float(_rig.call("distance_m")))
	for value: float in smoothed:
		_check("frame partition smoothing", absf(value - smoothed[0]) < 0.001)
	_rig.call("set_focus", Vector2(20, 30))
	facade.position = Vector2(999, 999)
	facade.zoom = Vector2.ONE * 7.0
	_rig.call("update_camera")
	_check("rig owns focus", facade.position.is_equal_approx(Vector2(20, 30) * 64.0))
	_check("rig owns zoom", is_equal_approx(facade.zoom.x, float(_rig.call("zoom"))))
	_rig.call("set_focus_bounds", Rect2(Vector2.ZERO, Vector2(192, 192)))
	_rig.call("set_focus", Vector2(-10, 999))
	var bounded: Vector3 = _rig.call("target")
	_check("focus bounds", is_zero_approx(bounded.x) and is_equal_approx(bounded.z, 192.0))
	_rig.call("set_focus_bounds", Rect2())
	var worst: float = 0.0
	for yaw: float in [0.0, PI * 0.5, PI, PI * 1.5]:
		_rig.set("_yaw", yaw)
		for fraction: Vector2 in [Vector2(0.1, 0.1), Vector2(0.5, 0.5), Vector2(0.9, 0.9)]:
			_rig.call("set_distance", 60.0)
			_rig.call("set_focus", Vector2(96, 96))
			var screen: Vector2 = root.get_visible_rect().size * fraction
			var anchor: Vector3 = _flat_hit(screen)
			_rig.call("wheel_zoom", -1, screen)
			for _step: int in 90:
				_rig.call("_process", 1.0 / 60.0)
				worst = maxf(worst, _flat_hit(screen).distance_to(anchor))
	_check("cursor anchor residual", worst < 0.002)
	_check("wheel factor", absf(float(_rig.call("distance_m")) - 67.2) < 0.001)
	var sky: Node = _rig.get_parent().get("sky")
	sky.set_process(false)
	var environment: Environment = sky.get("environment")
	for hour: float in [12.0, 23.0]:
		_rig.call("set_distance", 15.0)
		sky.call("_apply_hour", hour, 0.0, 1.0)
		var near_density: float = environment.fog_density
		var near_height: float = environment.fog_height_density
		var near_aerial: float = environment.fog_aerial_perspective
		var previous_density: float = near_density
		for distance: float in [15.0, 60.0, 250.0, 950.0]:
			_rig.call("set_distance", distance)
			sky.call("_apply_camera_fog")
			_check("fog decreases with distance", environment.fog_density <= previous_density + 0.0000001)
			previous_density = environment.fog_density
		_check("region density", is_equal_approx(environment.fog_density, near_density * 0.02))
		_check("region height haze", is_equal_approx(environment.fog_height_density, near_height * 0.02))
		_check("region aerial haze", is_equal_approx(environment.fog_aerial_perspective, near_aerial * 0.1))
		for _frame: int in 10:
			sky.call("_apply_camera_fog")
		_check("fog does not compound", is_equal_approx(environment.fog_density, previous_density))
		_rig.call("set_distance", 15.0)
		sky.call("_apply_camera_fog")
		_check("close fog restored", is_equal_approx(environment.fog_density, near_density))
	_test_minimap(facade)
	_test_fit(facade)
	_test_hud_fit(facade)
	_test_follow(facade)
	_test_region_policy(facade)
	_check("clock unchanged", before == SimReads.read(world, "get_time_snapshot"))
	print("M1C_CAMERA_STATE_DONE failures=%d max_flat_anchor_m=%.8f" % [_failures, worst])
	quit(1 if _failures else 0)


class HomeWorld extends Node:
	func get_world_info() -> Dictionary:
		return {"width": 192, "height": 192}
	func get_settlement_snapshot() -> Dictionary:
		return {"settlement_ids": PackedInt32Array([9, 2, 1, 0]), "formation_xs": PackedInt32Array([150, 40, 20, -1]), "formation_ys": PackedInt32Array([150, 40, 20, 10]), "member_counts": PackedInt32Array([2, 1, 0, 3])}
	func get_building_snapshot() -> Dictionary:
		return {"xs": PackedInt32Array([41, 151]), "ys": PackedInt32Array([40, 150])}
	func get_house_snapshot() -> Dictionary:
		return {}
	func get_agent_snapshot() -> Dictionary:
		return {"agent_ids": PackedInt64Array([10, 20]), "xs": PackedInt32Array([42, 152]), "ys": PackedInt32Array([40, 150])}
	func get_society_snapshot() -> Dictionary:
		return {"home_agent_ids": PackedInt64Array([10, 20]), "home_settlement_ids": PackedInt32Array([2, 9])}


func _test_region_policy(facade: Camera2D) -> void:
	var original_world: Node = facade.get("_world_sim")
	var fixture: HomeWorld = HomeWorld.new()
	facade.set("_world_sim", fixture)
	_rig.call("set_focus_bounds", Rect2())
	_rig.set("_yaw", 0.0)
	_check("Home lowest nonempty on-map id", int(facade.call("home_settlement_id")) == 2)
	_rig.call("set_focus", Vector2(150, 150))
	_rig.set("_following", true)
	facade.set("_last_home_seconds", -INF)
	facade.call("home_pressed")
	var home: Dictionary = facade.call("camp_framing_report")
	_check("first Home frames founding camp", home.get("scope") == "home" and int(home.get("settlement_id", -1)) == 2)
	_check("Home cancels follow", not bool(_rig.call("is_following")))
	_check("Home excludes other settlement", (home.get("points", []) as Array).size() == 3 and (_rig.call("target") as Vector3).x < 50)
	facade.call("home_pressed")
	var region: Dictionary = facade.call("camp_framing_report")
	_check("second Home frames all eligible settlements", region.get("scope") == "region" and (region.get("points", []) as Array).size() == 6)
	facade.set("_last_home_seconds", Time.get_ticks_msec() / 1000.0 - 2.0)
	facade.call("home_pressed")
	_check("expired Home repeat returns founding camp", (facade.call("camp_framing_report") as Dictionary).get("scope") == "home")
	facade.set("_world_sim", original_world)
	fixture.free()
	_rig.call("set_map_size", Vector2(192, 192))
	var maximum: float = _rig.call("max_distance_m")
	_rig.call("set_focus", Vector2(96, 96))
	_rig.call("set_distance", 950.0)
	var camera: Camera3D = _rig.get("camera")
	var a: Vector2 = camera.unproject_position(Vector3(96, 0, 0))
	var b: Vector2 = camera.unproject_position(Vector3(96, 0, 192))
	var fraction: float = absf(b.y - a.y) / root.get_visible_rect().size.y
	_check("map cap fills eighty percent height", absf(fraction - 0.8) < 0.001)
	_check("small map clamps effective maximum", maximum < 950 and is_equal_approx(float(_rig.call("distance_m")), maximum))
	_rig.call("wheel_zoom", -1, root.get_visible_rect().size * 0.5)
	_rig.call("_process", 1.0)
	_check("wheel respects map ceiling", float(_rig.call("distance_m")) <= maximum + 0.001)
	_rig.call("set_map_size", Vector2(2000, 2000))
	_check("large map retains configured ceiling", is_equal_approx(float(_rig.call("max_distance_m")), 950.0))
	_rig.call("set_map_size", Vector2.ZERO)
	print("M1C_REGION_POLICY home_cases=6 map_cases=4 effective_max_m=%.6f viewport_height_fraction=%.6f" % [maximum, fraction])
