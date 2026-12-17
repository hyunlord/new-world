# Continuous close-region-close capture, called by capture.gd --camera-path timing|live|tiles|movie.
# Bridge: reset_world, advance_ticks, get_time_snapshot, get_agent_snapshot, get_settlement_snapshot.
# Timing uses uncapped post-draw intervals; offline movie frames are never performance evidence.
extends RefCounted

const DISTANCES: Array[float] = [15.0, 60.0, 250.0, 950.0]
const TIMING_SECONDS: float = 60.0
const WARMUP_SECONDS: float = 15.0
const MOVIE_SECONDS: float = 36.0
const MOVIE_FPS: int = 30

var tree: SceneTree
var world: Node
var rig: Node
var out: String
var live: bool = false
var maximum: float


func run(p_tree: SceneTree, main: Node, p_out: String, mode: String) -> bool:
	tree = p_tree
	world = main.get_node("WorldSim")
	rig = main.get_node("World3D/CameraRig")
	out = p_out
	live = mode == "live"
	if mode not in ["timing", "live", "tiles", "movie"] or tree.root.size != Vector2i(1920, 1080):
		push_error("M1C path requires timing|live|tiles|movie and actual 1920x1080 viewport")
		return false
	var movie: bool = not Engine.get_write_movie_path().is_empty()
	if movie != (mode == "movie"):
		push_error("M1C movie mode requires --write-movie; timing/tiles must not record")
		return false
	if movie and not is_equal_approx(rig.get_process_delta_time(), 1.0 / MOVIE_FPS):
		push_error("M1C movie requires actual fixed process delta of 1/30 second")
		return false
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	world.process_mode = Node.PROCESS_MODE_DISABLED
	var camera: Camera2D = main.get_node("Camera2D")
	camera.set_process(false)
	var labels: Node = main.get_node("World3D/LabelLayer/Labels")
	labels.set("follow_mouse", false)
	labels.set("hover_tile", Vector2i(-1, -1))
	labels.set("hover_screen", Vector2(-1, -1))
	SimReads.mutate(world, "reset_world", [0])
	await _frames(5)
	for fixture: Array in [["noon", 240, 12.0], ["night", 900, 23.0]]:
		world.process_mode = Node.PROCESS_MODE_DISABLED
		SimReads.mutate(world, "reset_world", [0])
		await _frames(5)
		var now: int = int((world.call("get_time_snapshot") as Dictionary)["tick"])
		world.call("advance_ticks", int(fixture[1]) - now)
		await _frames(30)
		var clock: Dictionary = world.call("get_time_snapshot")
		if absf(float(clock["time_of_day"]) - float(fixture[2])) > 0.001:
			push_error("M1C path clock mismatch: " + str(clock))
			return false
		camera.call("center_on_camp")
		maximum = float(rig.call("max_distance_m"))
		rig.call("set_distance", DISTANCES[0])
		var passed: bool
		if mode == "tiles":
			passed = await _tiles(str(fixture[0]), clock)
		else:
			passed = await _path(str(fixture[0]), clock, movie)
		if not passed:
			return false
	print("M1C_CAMERA_PATH_DONE mode=%s phases=2 paused=%s" % [mode, not live])
	return true


func _frames(count: int) -> void:
	for _i: int in count:
		await tree.process_frame


func _distance(fraction: float) -> float:
	# Equal log-speed on each leg, with smooth turnarounds and exact endpoints.
	var leg: float = 1.0 - absf(2.0 * fraction - 1.0)
	var eased: float = leg * leg * (3.0 - 2.0 * leg)
	return exp(lerpf(log(DISTANCES[0]), log(maximum), eased))


func _path(label: String, clock: Dictionary, movie: bool) -> bool:
	if not movie:
		var warm_start: int = Time.get_ticks_usec()
		while Time.get_ticks_usec() - warm_start < int(WARMUP_SECONDS * 1e6):
			await RenderingServer.frame_post_draw
	if live:
		world.process_mode = Node.PROCESS_MODE_INHERIT
	var rows: Array[Array] = []
	var start: int = Time.get_ticks_usec()
	var previous: int = start
	var elapsed: float = 0.0
	var frames: int = 0
	var seconds: float = MOVIE_SECONDS if movie else TIMING_SECONDS
	while elapsed < seconds:
		rig.call("set_distance", _distance(clampf(elapsed / seconds, 0.0, 1.0)))
		await RenderingServer.frame_post_draw
		var now: int = Time.get_ticks_usec()
		rows.append([now - start, now - previous, float(rig.call("distance_m")),
			Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)])
		frames += 1
		elapsed = float(frames) / MOVIE_FPS if movie else float(now - start) / 1e6
		previous = now
	rig.call("set_distance", DISTANCES[0])
	await RenderingServer.frame_post_draw
	var end_clock: Dictionary = world.call("get_time_snapshot")
	world.process_mode = Node.PROCESS_MODE_DISABLED
	if (not live and clock != end_clock) or (live and int(end_clock["tick"]) <= int(clock["tick"])) or rows.is_empty():
		push_error("M1C path changed simulation clock or recorded no frames")
		return false
	var metadata: Dictionary = _metadata(clock)
	metadata.merge({"mode": "movie" if movie else ("live" if live else "timing"), "seconds": seconds, "time_snapshot_end": end_clock,
		"warmup_seconds": 0.0 if movie else WARMUP_SECONDS, "recording": movie,
		"metric": "offline frames, not performance" if movie else "post-draw callback interval, not GPU/presentation time",
		"columns": ["elapsed_us", "interval_us", "distance_m", "draw_calls"], "rows": rows})
	print("M1C_CAMERA_PATH_PHASE phase=%s frames=%d recording=%s" % [label, frames, movie])
	return _write(label + "-frames.json", metadata)


func _tiles(label: String, clock: Dictionary) -> bool:
	var shots: Array[Dictionary] = []
	for distance: float in DISTANCES:
		rig.call("set_distance", distance)
		await _frames(30)
		await RenderingServer.frame_post_draw
		var image: Image = tree.root.get_texture().get_image()
		var filename: String = "%s-%dm.png" % [label, int(distance)]
		if image == null or image.save_png(out.path_join(filename)) != OK:
			push_error("M1C tile save failed: " + filename)
			return false
		shots.append({"file": filename, "requested_distance_m": distance, "distance_m": float(rig.call("distance_m")),
			"draw_calls": Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
			"labels": rig.get_parent().get_node("LabelLayer/Labels").call("drawn").duplicate(true)})
	if clock != world.call("get_time_snapshot"):
		push_error("M1C tiles changed simulation clock")
		return false
	var metadata: Dictionary = _metadata(clock)
	metadata["shots"] = shots
	return _write(label + "-tiles.json", metadata)


func _metadata(clock: Dictionary) -> Dictionary:
	return {"seed": 0, "paused": not live, "time_snapshot": clock, "viewport": [1920, 1080],
		"people": (SimReads.read(world, "get_agent_snapshot").get("ids", PackedInt64Array()) as PackedInt64Array).size(),
		"settlements": SimReads.read(world, "get_settlement_snapshot"),
		"effective_max_distance_m": maximum, "vsync": "disabled", "max_fps": 0, "focus": str(rig.call("target"))}


func _write(filename: String, data: Dictionary) -> bool:
	var file: FileAccess = FileAccess.open(out.path_join(filename), FileAccess.WRITE)
	if file == null:
		push_error("M1C metadata write failed: " + filename)
		return false
	file.store_string(JSON.stringify(data))
	file.close()
	return true
