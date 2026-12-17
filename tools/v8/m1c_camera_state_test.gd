# M1c perspective state regression: endpoints, mappings, smoothing, ownership and flat-ground anchoring.
# Bridge methods: get_time_snapshot through SimReads; pause through the existing camera facade.
extends SceneTree

var _failures: int = 0
var _rig: Node3D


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
	var world: Node = main.get_node("WorldSim")
	var before: Dictionary = SimReads.read(world, "get_time_snapshot").duplicate(true)
	# Isolate geometry from terrain: raised-terrain first-hit behavior has its own pending coverage.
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
	_check("clock unchanged", before == SimReads.read(world, "get_time_snapshot"))
	print("M1C_CAMERA_STATE_DONE failures=%d max_flat_anchor_m=%.8f" % [_failures, worst])
	quit(1 if _failures else 0)
