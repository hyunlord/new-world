# Old-ladder baseline: two 60-second windowed render-only paths, noon and night.
# Uses the existing capture framing pattern. Raw post-draw callback intervals are not GPU/presentation times.
# Bridge calls: reset_world, advance_ticks, get_time_snapshot, get_agent_snapshot,
# get_building_snapshot. No simulation advances during paths.
extends SceneTree

const PATH_SECONDS: float = 60.0
const WARMUP_SECONDS: float = 15.0


func _run() -> void:
	if _out.is_empty():
		quit(2)
		return
	DirAccess.make_dir_recursive_absolute(_out)
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	var main: Node = (load("res://scenes/main.tscn") as PackedScene).instantiate()
	root.add_child(main)
	await _wait(60)
	var world: Node = main.get_node("WorldSim")
	var camera: Camera2D = main.get_node("Camera2D")
	var rig: Node = main.get_node("World3D/CameraRig")
	world.process_mode = Node.PROCESS_MODE_DISABLED
	camera.set_process(false)
	if root.size != Vector2i(1920, 1080):
		push_error("M1C baseline requires actual 1920x1080 viewport")
		quit(1)
		return
	# The baseline clock starts at 08:00; elapsed tick zero is not midnight.
	for fixture: Array in [["noon", 240, 12.0], ["night", 900, 23.0]]:
		SimReads.mutate(world, "reset_world", [0])
		await _wait(5)
		var now: int = int((world.call("get_time_snapshot") as Dictionary)["tick"])
		world.call("advance_ticks", int(fixture[1]) - now)
		await _wait(30)
		var clock: Dictionary = world.call("get_time_snapshot")
		if absf(float(clock["time_of_day"]) - float(fixture[2])) > 0.001:
			push_error("M1C baseline fixture clock mismatch: " + str(clock))
			quit(1)
			return
		var steps: Array[float] = camera.call("zoom_steps")
		if steps.size() != 5:
			push_error("M1C baseline expected five ladder stages")
			quit(1)
			return
		_frame(camera, Vector2(_hearth(world)), steps[0])
		await _measure(str(fixture[0]), world, camera, rig, steps)
	print("M1C_BASELINE_DONE phases=2 seconds_each=60 paused=true")
	quit(0)


func _measure(label: String, world: Node, camera: Camera2D, rig: Node, steps: Array[float]) -> void:
	var warm_start: int = Time.get_ticks_usec()
	while Time.get_ticks_usec() - warm_start < int(WARMUP_SECONDS * 1e6):
		await RenderingServer.frame_post_draw
	var tick_before: Dictionary = world.call("get_time_snapshot")
	var rows: Array[Array] = []
	var start: int = Time.get_ticks_usec()
	var previous: int = start
	var stage: int = 0
	while previous - start < int(PATH_SECONDS * 1e6):
		await RenderingServer.frame_post_draw
		var now: int = Time.get_ticks_usec()
		rows.append([now - start, now - previous, stage + 1, camera.zoom.x,
			float(rig.call("distance_for_zoom", camera.zoom.x)),
			Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)])
		var elapsed: float = float(now - start) / 1e6
		var leg: int = mini(8, int(elapsed / (PATH_SECONDS / 9.0)))
		var next_stage: int = leg if leg <= 4 else 8 - leg
		if next_stage != stage:
			camera.call("step_zoom", 1 if next_stage > stage else -1, Vector2(960, 540))
			stage = next_stage
		camera.call("_animate_zoom", float(now - previous) / 1e6)
		previous = now
	var tick_after: Dictionary = world.call("get_time_snapshot")
	var file: FileAccess = FileAccess.open(_out.path_join(label + "-frames.json"), FileAccess.WRITE)
	if file == null or tick_before != tick_after or rows.is_empty():
		push_error("M1C baseline output/state validation failed")
		quit(1)
		return
	file.store_string(JSON.stringify({"phase": label, "paused": true, "seed": 0,
		"time_snapshot": tick_before, "people": (SimReads.read(world, "get_agent_snapshot").get("ids", PackedInt64Array()) as PackedInt64Array).size(),
		"viewport": [root.size.x, root.size.y], "vsync": "disabled", "max_fps": 0,
		"warmup_seconds": WARMUP_SECONDS, "recording": false, "ladder": steps,
		"columns": ["elapsed_us", "interval_us", "stage", "zoom", "distance_m", "draw_calls"], "rows": rows}))
	file.close()
	# Image readback is outside the measured path.
	await _save(label + "-z1.png")
	print("M1C_BASELINE_PHASE ", label, " samples=", rows.size())


var _out: String = ""


func _init() -> void:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	var index: int = args.find("--out")
	if index >= 0 and index + 1 < args.size():
		_out = args[index + 1]
	call_deferred("_run")


func _wait(frames: int) -> void:
	for _i: int in frames:
		await process_frame


func _hearth(world: Node) -> Vector2i:
	var buildings: Dictionary = world.call("get_building_snapshot")
	var kinds: PackedByteArray = buildings.get("kinds", PackedByteArray())
	for i: int in kinds.size():
		if kinds[i] == 0:
			return Vector2i(buildings["xs"][i], buildings["ys"][i])
	return Vector2i(96, 96)


func _frame(camera: Camera2D, tile: Vector2, zoom: float) -> void:
	camera.zoom = Vector2.ONE * zoom
	camera.position = tile * 64.0 + Vector2(8, 8)
	camera.reset_smoothing()
	camera.force_update_scroll()


func _save(filename: String) -> void:
	await RenderingServer.frame_post_draw
	var image: Image = root.get_texture().get_image()
	if image == null or image.save_png(_out.path_join(filename)) != OK:
		push_error("M1C baseline image save failed")
		quit(1)
