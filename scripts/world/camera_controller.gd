# camera_controller.gd (Camera2D in scenes/main.tscn): the colony camera and the simulation speed keys.
# M-ART2: zoom steps from assets/v8art/render_params.json `camera.zooms` (¼×, ½×, 1×, 2×; default `camera.default_zoom`
#   1×) with the wheel, `-` and `=` (the 3D rig owns perspective state; M1c); pan with
#   WASD / arrows (`camera.pan_px_per_second` screen pixels a second, so the same screen speed at every zoom) and a
#   middle-button drag; plain F toggles following the selected person in 3D. M-UX adds trackpad pan/pinch,
#   cursor-anchored 120 ms zoom (anchored on the 3D view's ground,
#   ViewProjection), left map drag and right drag.
#   Click actions are deferred until release so panning never selects, cancels or submits a draft order.
#   In debug builds F12 re-reads render_params.json (ArtData.reload_params) and shows the toast
#   "렌더 설정 다시 읽음" (UI_RENDER_PARAMS_RELOADED) for two seconds; at start and after a load it frames the camp, and Home
#   or H frames the founding camp in 3D. A second press within the configured interval fits all eligible settlements.
#   Before M2 ownership, founding camp means the lowest nonempty on-map settlement ID; follow never redefines it.
#   The 2D fallback retains its original camp framing. Bounds = the map plus a 4-tile margin. Keys 1–4 set
#   the speed 1×–4× (12/24/36/48 ticks per second, ADR 0004); Space (or Pause) pauses by disabling the WorldSim
#   node (M2: P opens the work-priority table, priority_panel.gd). M5: while the inspector shows a living person, D
#   drafts them (order_tool.gd), so D does not pan then (the arrow keys still do). M5.5: set_paused() lets the
#   migrant dialog pause the clock when a wave arrives (only at 1×, migrant_panel.gd).
# Bridge methods: set_sim_speed (direct); via SimReads get_world_info, get_building_snapshot, get_house_snapshot,
#   get_agent_snapshot, get_settlement_snapshot, get_society_snapshot; signal world_reset.
extends Camera2D

const Data3D = preload("res://scripts/world3d/data3d.gd")
const View = preload("res://scripts/world/colony/view.gd")
const ViewProjection = preload("res://scripts/world/view_projection.gd")
const ArtData = preload("res://scripts/world/art/art_data.gd")
const MarkerLayout = preload("res://scripts/world/colony/marker_layout.gd")
const TOAST_SECONDS: float = 2.0
const MARGIN_TILES: int = 4
const SPEED_KEYS: Dictionary = {KEY_1: 1.0, KEY_2: 2.0, KEY_3: 3.0, KEY_4: 4.0}
# Centre on the camp: Home, or H for keyboards without a Home key (C opens the chronicle).
const HOME_KEYS: Array[Key] = [KEY_HOME, KEY_H]
## M2: Space pauses (P became the priority table).
const PAUSE_KEYS: Array[Key] = [KEY_SPACE, KEY_PAUSE]
const ZOOM_SECONDS: float = 0.12
const DRAG_THRESHOLD: float = 6.0
const PAN_GESTURE_PIXELS: float = 32.0
const PINCH_THRESHOLD: float = 1.41421356
const GESTURE_SOURCE_META: StringName = &"_worldsim_gesture_source_id"
const WINDOW_ASPECT_X: int = 16
const WINDOW_ASPECT_Y: int = 9
const EDGE_PAN_MARGIN: int = 16
## PLAY0c camp framing: margin on each side of the camp box (share of its size) and the least share of people kept.
const FRAME_MARGIN: float = 0.15
const FRAME_PEOPLE_SHARE: float = 0.8

signal camera_activity(action: String)

var _world_sim: Node = null
var _paused: bool = false
var _speed: float = 1.0
var _pointer_button: MouseButton = MOUSE_BUTTON_NONE
var _pointer_origin: Vector2 = Vector2.ZERO
var _pointer_last: Vector2 = Vector2.ZERO
var _pointer_dragged: bool = false
var _pointer_alt: bool = false
var _zoom_from: float = 1.0
var _zoom_target: float = 1.0
var _zoom_elapsed: float = ZOOM_SECONDS
var _zoom_anchor_screen: Vector2 = Vector2.ZERO
var _zoom_anchor_world: Vector2 = Vector2.ZERO
var _pinch_scale: float = 1.0
var _gesture_frame: int = -1
var _gesture_ids: Dictionary[int, bool] = {}
var _edge_pan: bool = false
var _invert_pan: bool = false
var _center_pending: bool = true
var _frame_camp_pending: bool = false
## STEP39FIX: a caller-set zoom for camp framing (0 = Home: default zoom, stepped out to fit).
var _explicit_zoom: float = 0.0
var _frame_obstacles: Array[Rect2] = []
var _frame_stable: int = 0
var _camp_report: Dictionary = {"status": "idle"}
var _toast: Label = null
var _toast_left: float = 0.0
## M3D-1: the 3D view's screen rotation (radians; 0 in 2D) — screen-space pans turn by it so W stays "up on screen".
var screen_rotation: float = 0.0
## M3D-1: the 3D view's zoom ladder (empty in 2D: render_params.json `camera.zooms`).
var zoom_steps_override: Array[float] = []
## INTEG1: the 3D rig's tilted ground reach (half width, ahead, behind in world pixels); unset = the flat 2D view.
var ground_extents_provider: Callable = Callable()
## The perspective rig owns view state; null retains the original 2D controls.
var perspective_rig: Node3D = null
var _last_home_seconds: float = -INF


## The zoom ladder (camera zoom factors, ascending) from render_params.json.
func zoom_steps() -> Array[float]:
	if not zoom_steps_override.is_empty():
		return zoom_steps_override.duplicate()
	var out: Array[float] = []
	var raw: Variant = ArtData.param("camera.zooms", [0.25, 0.5, 1.0, 2.0])
	if raw is Array:
		for z: Variant in raw:
			out.append(clampf(float(z), 0.05, 8.0))
	if out.is_empty():
		out.append(1.0)
	out.sort()
	return out


func _ready() -> void:
	zoom = Vector2.ONE * float(ArtData.param("camera.default_zoom", 1.0))
	_zoom_target = zoom.x
	position_smoothing_enabled = false
	fit_window()
	_world_sim = get_node_or_null("/root/Main/WorldSim")
	get_window().focus_exited.connect(_release_pointer)
	get_window().window_input.connect(_stamp_gesture_source)
	if _world_sim != null:
		_world_sim.connect("world_reset", _on_world_reset)
		_world_sim.call("set_sim_speed", _speed)
	_on_world_reset()


## Current speed multiplier (1–4).
func get_speed() -> float:
	return _speed


## Whether the simulation is paused.
func is_paused() -> bool:
	return _paused


## Ticks fed per real second at the current speed (0 when paused).
func ticks_per_second() -> int:
	if _paused or _world_sim == null:
		return 0
	return int(_speed) * int(SimReads.read(_world_sim, "get_world_info").get("ticks_per_second_at_1x", 0))


## Godot 4.6 dispatches a gesture twice; viewport transforms create new objects
## but preserve metadata. Record the original identity before that transform.
func _stamp_gesture_source(event: InputEvent) -> void:
	if event is InputEventGesture:
		event.set_meta(GESTURE_SOURCE_META, event.get_instance_id())


## M-LOOP §1.1: true when the pointer hovers any UI control — wheel and pinch must not zoom then.
func _pointer_over_ui() -> bool:
	return get_viewport().gui_get_hovered_control() != null


func _unhandled_input(event: InputEvent) -> void:
	# M-LOOP §1.1: scrolling over any panel never zooms — the camera zooms only over the world.
	if event is InputEventMouseButton and event.pressed:
		if event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN] and _pointer_over_ui():
			return
	if event is InputEventMagnifyGesture and _pointer_over_ui():
		return
	if event is InputEventGesture:
		var frame: int = Engine.get_process_frames()
		if frame != _gesture_frame:
			_gesture_frame = frame
			_gesture_ids.clear()
		var source_id: int = int(event.get_meta(GESTURE_SOURCE_META, event.get_instance_id()))
		if _gesture_ids.has(source_id):
			get_viewport().set_input_as_handled()
			return
		_gesture_ids[source_id] = true
	if event is InputEventPanGesture:
		pan_screen((event as InputEventPanGesture).delta * PAN_GESTURE_PIXELS)
		get_viewport().set_input_as_handled()
	elif event is InputEventMagnifyGesture:
		var gesture: InputEventMagnifyGesture = event
		if gesture.factor > 0.0 and is_finite(gesture.factor):
			_pinch_scale *= gesture.factor
			if _pinch_scale >= PINCH_THRESHOLD or _pinch_scale <= 1.0 / PINCH_THRESHOLD:
				step_zoom(1 if _pinch_scale > 1.0 else -1, gesture.position)
				_pinch_scale = 1.0
		get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton:
		var button: InputEventMouseButton = event
		if button.button_index == MOUSE_BUTTON_WHEEL_UP and button.pressed:
			step_zoom(1, button.position)
			get_viewport().set_input_as_handled()
		elif button.button_index == MOUSE_BUTTON_WHEEL_DOWN and button.pressed:
			step_zoom(-1, button.position)
			get_viewport().set_input_as_handled()
		elif button.pressed and (_can_pan_with(button.button_index) or (button.button_index == MOUSE_BUTTON_LEFT and button.alt_pressed)):
			_pointer_button = button.button_index
			_pointer_alt = button.alt_pressed
			_pointer_origin = button.position
			_pointer_last = button.position
			_pointer_dragged = false
			get_viewport().set_input_as_handled()
	elif event is InputEventKey and event.pressed and not event.echo:
		var key: InputEventKey = event
		if key.keycode == KEY_F and key.ctrl_pressed and key.meta_pressed:
			toggle_fullscreen()
			get_viewport().set_input_as_handled()
		elif key.keycode == KEY_F and not (key.ctrl_pressed or key.meta_pressed or key.alt_pressed or key.shift_pressed) and perspective_rig != null:
			_cancel_camp_framing()
			perspective_rig.call("toggle_follow")
			camera_activity.emit("follow")
			get_viewport().set_input_as_handled()
		elif key.keycode in PAUSE_KEYS:
			_toggle_pause()
			get_viewport().set_input_as_handled()
		elif key.keycode in [KEY_MINUS, KEY_KP_SUBTRACT]:
			step_zoom(-1)
			get_viewport().set_input_as_handled()
		elif key.keycode in [KEY_EQUAL, KEY_KP_ADD]:
			step_zoom(1)
			get_viewport().set_input_as_handled()
		elif key.keycode in HOME_KEYS:
			home_pressed()
			get_viewport().set_input_as_handled()
		elif SPEED_KEYS.has(key.keycode):
			set_speed(float(SPEED_KEYS[key.keycode]))
			get_viewport().set_input_as_handled()
		elif key.keycode == KEY_F12 and OS.is_debug_build():
			reload_render_params()
			get_viewport().set_input_as_handled()


## Continue a map gesture even when its pointer crosses a GUI control.
func _input(event: InputEvent) -> void:
	if _pointer_button == MOUSE_BUTTON_NONE:
		return
	if event is InputEventMouseMotion:
		var point: Vector2 = (event as InputEventMouseMotion).position
		if not _pointer_dragged and point.distance_to(_pointer_origin) >= DRAG_THRESHOLD:
			_pointer_dragged = true
			pan_screen(point - _pointer_origin)
		elif _pointer_dragged:
			pan_screen(point - _pointer_last)
		_pointer_last = point
		get_viewport().set_input_as_handled()
	elif event is InputEventMouseButton:
		var button: InputEventMouseButton = event
		if button.button_index == _pointer_button and not button.pressed:
			var clicked: bool = not _pointer_dragged and button.position.distance_to(_pointer_origin) < DRAG_THRESHOLD
			_pointer_button = MOUSE_BUTTON_NONE
			if clicked and get_viewport().gui_get_hovered_control() == null:
				var tool: Node = get_node_or_null("/root/Main/ColonyView/OrderTool")
				if tool != null:
					tool.call("map_click", button.button_index, button.position, _pointer_alt)
			get_viewport().set_input_as_handled()


func _can_pan_with(button: MouseButton) -> bool:
	if button in [MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE]:
		return true
	var tool: Node = get_node_or_null("/root/Main/ColonyView/OrderTool")
	return button == MOUSE_BUTTON_LEFT and (tool == null or int(tool.get("mode")) == 0)


func _release_pointer() -> void:
	_pointer_button = MOUSE_BUTTON_NONE
	_pointer_dragged = false
	_pinch_scale = 1.0


## A screen-space drag; settings affect gestures, not keyboard direction.
func pan_screen(distance: Vector2) -> void:
	_cancel_camp_framing()
	if perspective_rig != null:
		perspective_rig.call("pan_screen", distance * (-1.0 if _invert_pan else 1.0))
		camera_activity.emit("pan")
		return
	var world_distance: Vector2 = (distance * (-1.0 if _invert_pan else 1.0) / zoom.x).rotated(screen_rotation)
	position -= world_distance
	_zoom_anchor_world -= world_distance
	_clamp_position()
	camera_activity.emit("pan")


func set_edge_pan(on: bool) -> void:
	_edge_pan = on


func set_invert_pan(on: bool) -> void:
	_invert_pan = on


## Fit the outer window inside the current screen while preserving the design viewport.
func fit_window() -> void:
	if DisplayServer.get_name() == "headless" or get_window().mode != Window.MODE_WINDOWED:
		return
	var usable: Rect2i = DisplayServer.screen_get_usable_rect(get_window().current_screen)
	var decorations: Vector2i = DisplayServer.window_get_size_with_decorations() - DisplayServer.window_get_size()
	var available: Vector2i = usable.size - Vector2i(maxi(0, decorations.x), maxi(0, decorations.y))
	var unit: int = maxi(1, mini(120, int(minf(float(available.x) / WINDOW_ASPECT_X, float(available.y) / WINDOW_ASPECT_Y))))
	get_window().size = Vector2i(WINDOW_ASPECT_X, WINDOW_ASPECT_Y) * unit
	get_window().position = usable.position + Vector2i(Vector2(usable.size - get_window().size) * 0.5)


func toggle_fullscreen() -> void:
	get_window().mode = Window.MODE_WINDOWED if get_window().mode == Window.MODE_FULLSCREEN else Window.MODE_FULLSCREEN
	if get_window().mode == Window.MODE_WINDOWED:
		fit_window()
	camera_activity.emit("fullscreen")


## Re-read render_params.json and show the toast (F12 in debug builds). Returns whether the file parsed.
func reload_render_params() -> bool:
	var ok: bool = ArtData.reload_params()
	var locale: Node = get_node_or_null("/root/Locale")
	var text: String = str(locale.call("ltr", "UI_RENDER_PARAMS_RELOADED" if ok else "UI_RENDER_PARAMS_BROKEN")) if locale != null else ""
	var ui: Node = get_node_or_null("/root/Main/UI")
	if ui != null:
		if _toast == null:
			_toast = Label.new()
			_toast.name = "RenderToast"
			_toast.add_theme_font_size_override("font_size", 24)
			_toast.position = Vector2(24, 140)
			_toast.mouse_filter = Control.MOUSE_FILTER_IGNORE
			var back: StyleBoxFlat = StyleBoxFlat.new()
			back.bg_color = Color(0.094, 0.082, 0.075, 0.92)
			back.set_content_margin_all(8)
			_toast.add_theme_stylebox_override("normal", back)
			ui.add_child(_toast)
		_toast.text = text
		_toast.visible = true
		_toast_left = TOAST_SECONDS
	step_zoom(0)
	return ok


## The toast's text while it shows ("" when hidden; for tests).
func toast_text() -> String:
	return _toast.text if _toast != null and _toast.visible else ""


## Set the speed multiplier (1–4) on the bridge.
func set_speed(speed: float) -> void:
	_speed = clampf(speed, 1.0, 4.0)
	if _world_sim != null:
		_world_sim.call("set_sim_speed", _speed)
	camera_activity.emit("speed")


## Step the zoom ladder by `direction` (+1 in, -1 out; 0 snaps to the nearest step).
func step_zoom(direction: int, screen_anchor: Vector2 = Vector2(-1, -1)) -> void:
	_cancel_camp_framing()
	if perspective_rig != null:
		var anchor: Vector2 = get_viewport().get_mouse_position() if screen_anchor.x < 0 else screen_anchor
		perspective_rig.call("wheel_zoom", direction, anchor)
		camera_activity.emit("zoom")
		return
	var steps: Array[float] = zoom_steps()
	var reference: float = _zoom_target if _zoom_elapsed < ZOOM_SECONDS else zoom.x
	var index: int = 0
	for k: int in steps.size():
		if absf(steps[k] - reference) < absf(steps[index] - reference):
			index = k
	index = clampi(index + direction, 0, steps.size() - 1)
	_zoom_from = zoom.x
	_zoom_target = steps[index]
	_zoom_elapsed = 0.0
	_zoom_anchor_screen = get_viewport().get_mouse_position() if screen_anchor.x < 0 else screen_anchor
	_zoom_anchor_world = ViewProjection.screen_to_world(_zoom_anchor_screen)
	camera_activity.emit("zoom")


## The selected ladder level, including while the camera animates toward it.
func get_zoom_level() -> float:
	if perspective_rig != null:
		return float(perspective_rig.call("legacy_zoom"))
	return _zoom_target if _zoom_elapsed < ZOOM_SECONDS else zoom.x


func _animate_zoom(delta: float) -> void:
	if perspective_rig != null:
		return
	if _zoom_elapsed >= ZOOM_SECONDS:
		return
	_zoom_elapsed = minf(ZOOM_SECONDS, _zoom_elapsed + delta)
	zoom = Vector2.ONE * lerpf(_zoom_from, _zoom_target, _zoom_elapsed / ZOOM_SECONDS)
	position = _zoom_anchor_world - ((_zoom_anchor_screen - get_viewport_rect().size * 0.5) / zoom.x).rotated(screen_rotation)
	_clamp_position()
	# The 3D view is a tilted perspective, not the top-down map this formula assumes: place its camera for the new
	# zoom and shift by what still drifts, so the ground point under the cursor stays put.
	var rig: Object = ViewProjection.provider.get("rig") if ViewProjection.active() else null
	if rig != null:
		rig.call("update_camera")
		position += _zoom_anchor_world - ViewProjection.screen_to_world(_zoom_anchor_screen)
		_clamp_position()
		rig.call("update_camera")


## Pause (`on`) or resume the simulation (as Space does).
func set_paused(on: bool) -> void:
	if on != _paused:
		_toggle_pause()


func _toggle_pause() -> void:
	_paused = not _paused
	if _world_sim != null:
		_world_sim.process_mode = Node.PROCESS_MODE_DISABLED if _paused else Node.PROCESS_MODE_INHERIT
	camera_activity.emit("speed")


func _process(delta: float) -> void:
	_animate_zoom(delta)
	if _toast != null and _toast.visible:
		_toast_left -= delta
		_toast.visible = _toast_left > 0.0
	if _center_pending:
		_center_on_camp()
	var direction: Vector2 = Vector2.ZERO
	if Input.is_key_pressed(KEY_A) or Input.is_key_pressed(KEY_LEFT):
		direction.x -= 1.0
	if (Input.is_key_pressed(KEY_D) and not _person_selected()) or Input.is_key_pressed(KEY_RIGHT):
		direction.x += 1.0
	if Input.is_key_pressed(KEY_W) or Input.is_key_pressed(KEY_UP):
		direction.y -= 1.0
	if Input.is_key_pressed(KEY_S) or Input.is_key_pressed(KEY_DOWN):
		direction.y += 1.0
	if _edge_pan and get_viewport().gui_get_hovered_control() == null:
		var cursor: Vector2 = get_viewport().get_mouse_position()
		var viewport_size: Vector2 = get_viewport_rect().size
		if Rect2(Vector2.ZERO, viewport_size).has_point(cursor):
			direction += Vector2(float(cursor.x > viewport_size.x - EDGE_PAN_MARGIN) - float(cursor.x < EDGE_PAN_MARGIN), float(cursor.y > viewport_size.y - EDGE_PAN_MARGIN) - float(cursor.y < EDGE_PAN_MARGIN))
	if direction != Vector2.ZERO:
		_cancel_camp_framing()
		if perspective_rig != null:
			perspective_rig.call("pan_direction", direction, delta)
		else:
			var movement: Vector2 = (direction * float(ArtData.param("camera.pan_px_per_second", 900.0)) * delta / zoom.x).rotated(screen_rotation)
			position += movement
			_zoom_anchor_world += movement
			_clamp_position()
		camera_activity.emit("pan")
	if _frame_camp_pending:
		_frame_camp()


## Keep the view inside the map plus the margin, and on whole screen pixels.
func _clamp_position() -> void:
	var world_info: Dictionary = SimReads.read(_world_sim, "get_world_info") if _world_sim != null else {}
	var w: float = float(int(world_info.get("width", 192)) * View.TILE)
	var h: float = float(int(world_info.get("height", 192)) * View.TILE)
	var margin: float = float(MARGIN_TILES * View.TILE)
	if perspective_rig != null:
		# Constrain the focus, not the whole perspective footprint (which may exceed the map).
		# Updating the cap mirrors the old rig focus into Camera2D; preserve this requested jump first.
		var requested_focus: Vector2 = position / View.TILE
		perspective_rig.call("set_map_size", Vector2(w, h) / View.TILE)
		perspective_rig.call("set_focus_bounds", Rect2(Vector2.ZERO, Vector2(w, h) / View.TILE))
		perspective_rig.call("set_focus", requested_focus)
		return
	limit_left = int(-margin)
	limit_top = int(-margin)
	limit_right = int(w + margin)
	limit_bottom = int(h + margin)
	var reach: Vector3 = _reach()
	# Clamp in the screen-aligned frame; the 3D view turns in 90° steps, so the map stays an axis-aligned box there.
	var corners: Array[Vector2] = [Vector2(-margin, -margin), Vector2(w + margin, -margin), Vector2(-margin, h + margin), Vector2(w + margin, h + margin)]
	var bounds: Rect2 = Rect2(corners[0].rotated(-screen_rotation), Vector2.ZERO)
	for corner: Vector2 in corners:
		bounds = bounds.expand(corner.rotated(-screen_rotation))
	var p: Vector2 = position.rotated(-screen_rotation)
	p.x = clampf(p.x, bounds.position.x + reach.x, maxf(bounds.position.x + reach.x, bounds.end.x - reach.x))
	p.y = clampf(p.y, bounds.position.y + reach.y, maxf(bounds.position.y + reach.y, bounds.end.y - reach.z))
	position = p.rotated(screen_rotation)
	position = (position * zoom.x).round() / zoom.x


## Reach on screen in world pixels: x half width, y ahead (screen up), z behind (screen down).
func _reach() -> Vector3:
	if ground_extents_provider.is_valid():
		return ground_extents_provider.call()
	var half: Vector2 = get_viewport_rect().size / (2.0 * zoom.x)
	return Vector3(half.x, half.y, half.y)


## Eligible presentation anchors; excludes dissolved, empty and off-map settlements.
static func on_map_settlements(snapshot: Dictionary, size: Vector2) -> Dictionary:
	var out: Dictionary = {}
	var ids: PackedInt32Array = snapshot.get("settlement_ids", PackedInt32Array())
	var xs: PackedInt32Array = snapshot.get("formation_xs", PackedInt32Array())
	var ys: PackedInt32Array = snapshot.get("formation_ys", PackedInt32Array())
	var counts: PackedInt32Array = snapshot.get("member_counts", PackedInt32Array())
	for i: int in mini(ids.size(), mini(counts.size(), mini(xs.size(), ys.size()))):
		var point: Vector2 = Vector2(xs[i], ys[i])
		if ids[i] >= 0 and counts[i] > 0 and Rect2(Vector2.ZERO, size).has_point(point):
			out[ids[i]] = point + Vector2.ONE * 0.5
	return out


## Founding-camp placeholder, independent of follow and presentation selection.
func home_settlement_id() -> int:
	# TODO(M2): player_tribe_id replaces the lowest eligible settlement ID.
	var ids: Array = _settlement_anchors().keys()
	ids.sort()
	return int(ids[0]) if not ids.is_empty() else -1


func _settlement_anchors() -> Dictionary:
	if _world_sim == null:
		return {}
	var info: Dictionary = SimReads.read(_world_sim, "get_world_info")
	return on_map_settlements(SimReads.read(_world_sim, "get_settlement_snapshot"), Vector2(float(info.get("width", 192)), float(info.get("height", 192))))


func home_pressed() -> void:
	var now: float = Time.get_ticks_msec() / 1000.0
	var region: bool = now - _last_home_seconds <= float(Data3D.param("camera.home_repeat_seconds", 1.5))
	_last_home_seconds = -INF if region else now
	if perspective_rig == null or not region:
		center_on_camp()
	else:
		_fit_settlements(true)


## Buildings have no owner read: assign their view footprint to the nearest formation anchor.
## This is framing only; people retain their actual home membership from the society snapshot.
func _fit_settlements(region: bool) -> bool:
	var anchors: Dictionary = _settlement_anchors()
	var home: int = home_settlement_id()
	if home < 0:
		return false
	_cancel_camp_framing()
	var points: Array[Vector2] = []
	var ids: Array = anchors.keys()
	ids.sort()
	for id: int in ids:
		if region or id == home:
			points.append(anchors[id])
	for point: Vector2 in camp_points()["houses"]:
		var tile: Vector2 = point / View.TILE
		var nearest: int = int(ids[0])
		for id: int in ids:
			if tile.distance_squared_to(anchors[id]) < tile.distance_squared_to(anchors[nearest]):
				nearest = id
		if region or nearest == home:
			points.append(tile)
	var society: Dictionary = SimReads.read(_world_sim, "get_society_snapshot")
	var members: PackedInt64Array = society.get("home_agent_ids", PackedInt64Array())
	var homes: PackedInt32Array = society.get("home_settlement_ids", PackedInt32Array())
	var agents: Dictionary = SimReads.read(_world_sim, "get_agent_snapshot")
	var agent_ids: PackedInt64Array = agents.get("agent_ids", PackedInt64Array())
	var xs: PackedInt32Array = agents.get("xs", PackedInt32Array())
	var ys: PackedInt32Array = agents.get("ys", PackedInt32Array())
	for i: int in mini(agent_ids.size(), mini(xs.size(), ys.size())):
		var member: int = members.find(agent_ids[i])
		if member >= 0 and member < homes.size() and anchors.has(homes[member]) and (region or homes[member] == home):
			points.append(Vector2(xs[i], ys[i]) + Vector2.ONE * 0.5)
	var info: Dictionary = SimReads.read(_world_sim, "get_world_info")
	perspective_rig.call("set_map_size", Vector2(float(info.get("width", 192)), float(info.get("height", 192))))
	var fitted: bool = bool(perspective_rig.call("fit_ground_points", points))
	_camp_report = {"status": "placed" if fitted else "capped", "scope": "region" if region else "home", "settlement_id": home, "points": points}
	return true


## Frame the camp now (the Home/H key; also used by tools).
func center_on_camp() -> void:
	center_on_camp_at(0.0)


## STEP39FIX: frame the camp at zoom `z` exactly (no step-out); `z` <= 0 is Home (see center_on_camp).
func center_on_camp_at(z: float) -> void:
	if perspective_rig != null:
		perspective_rig.call("stop_follow")
	_cancel_camp_framing()
	_explicit_zoom = z
	_center_pending = true
	_center_on_camp()


## Frame the camp around its hearth (the building whose binding gives light); stays pending until it exists.
func _center_on_camp() -> void:
	if _world_sim == null:
		return
	if perspective_rig != null and _explicit_zoom <= 0.0 and _fit_settlements(false):
		return
	var buildings: Dictionary = SimReads.read(_world_sim, "get_building_snapshot")
	var kinds: PackedByteArray = buildings.get("kinds", PackedByteArray())
	var xs: PackedInt32Array = buildings.get("xs", PackedInt32Array())
	var ys: PackedInt32Array = buildings.get("ys", PackedInt32Array())
	for i: int in mini(kinds.size(), mini(xs.size(), ys.size())):
		if bool(ArtData.binding("buildings", kinds[i]).get("light", false)):
			center_on_tile(Vector2i(xs[i], ys[i]))
			_fit_camp(position)
			_center_pending = false
			_frame_camp_pending = true
			_camp_report = {"status": "pending"}
			return
	# PLAY0c2 follow-up (D-PLAY0-41): no hearth yet (day 1): frame the people around their mean with the same people bar.
	var people: Array[Vector2] = camp_points()["people"]
	if people.is_empty():
		return
	var mean: Vector2 = Vector2.ZERO
	for point: Vector2 in people:
		mean += point / people.size()
	_fit_camp(mean)
	_center_pending = false
	_frame_camp_pending = true
	_camp_report = {"status": "pending"}


## PLAY0c: the camp in world pixels (tile centres): "houses" = every building and every completed house cell,
## "people" = every person in the agent snapshot.
func camp_points() -> Dictionary:
	var houses: Array[Vector2] = []
	var people: Array[Vector2] = []
	if _world_sim != null:
		var buildings: Dictionary = SimReads.read(_world_sim, "get_building_snapshot")
		_append_tiles(houses, buildings.get("xs", PackedInt32Array()), buildings.get("ys", PackedInt32Array()))
		for row: Dictionary in SimReads.read(_world_sim, "get_house_snapshot").get("rows", []):
			var cells: PackedInt32Array = row.get("completed_cells", PackedInt32Array())
			for k: int in range(0, cells.size() - 1, 2):
				houses.append(View.tile_to_world(Vector2i(cells[k], cells[k + 1])) + Vector2(View.TILE, View.TILE) * 0.5)
		var agents: Dictionary = SimReads.read(_world_sim, "get_agent_snapshot")
		_append_tiles(people, agents.get("xs", PackedInt32Array()), agents.get("ys", PackedInt32Array()))
	return {"houses": houses, "people": people}


func _append_tiles(out: Array[Vector2], xs: PackedInt32Array, ys: PackedInt32Array) -> void:
	for i: int in mini(xs.size(), ys.size()):
		out.append(View.tile_to_world(Vector2i(xs[i], ys[i])) + Vector2(View.TILE, View.TILE) * 0.5)


## PLAY0c: put every house and the people nearest `hearth` (all, or down to FRAME_PEOPLE_SHARE when they do not fit)
## inside the view at the current zoom and tilt, the box grown by FRAME_MARGIN a side.
func _fit_camp(hearth: Vector2) -> void:
	var points: Dictionary = camp_points()
	var houses: Array[Vector2] = points["houses"]
	var people: Array[Vector2] = points["people"]
	if houses.is_empty() and people.is_empty():
		return
	if perspective_rig != null and _explicit_zoom <= 0.0:
		var ground_points: Array[Vector2] = []
		for point: Vector2 in houses + people:
			ground_points.append(point / View.TILE)
		perspective_rig.call("fit_ground_points", ground_points)
		return
	people.sort_custom(func(a: Vector2, b: Vector2) -> bool: return a.distance_squared_to(hearth) < b.distance_squared_to(hearth))
	# PLAY0c2: Home starts from the default zoom each time, so it steps back in when the village draws together again.
	_set_frame_zoom(_explicit_zoom if _explicit_zoom > 0.0 else float(ArtData.param("camera.default_zoom", 1.0)))
	var reach: Vector3 = _reach()
	var keep: int = people.size()
	var least: int = ceili(people.size() * FRAME_PEOPLE_SHARE)
	var box: Rect2 = _camp_box(houses, people.slice(0, keep))
	while true:
		keep = people.size()
		box = _camp_box(houses, people.slice(0, keep))
		while keep > least and (box.size.x > 2.0 * reach.x or box.size.y > reach.y + reach.z):
			keep -= 1
			box = _camp_box(houses, people.slice(0, keep))
		if box.size.x <= 2.0 * reach.x and box.size.y <= reach.y + reach.z:
			break
		if _explicit_zoom > 0.0:
			break
		# PLAY0c2: a grown village no longer fits at this zoom: step out the ladder until every house and the people share fit.
		var lower: float = -1.0
		for z: float in zoom_steps():
			if z < get_zoom_level() - 0.001:
				lower = z
		if lower <= 0.0:
			break
		_set_frame_zoom(lower)
		reach = _reach()
	# The view holds [target - ahead, target + behind] on screen y: centre the box in that window when it fits.
	var low: float = box.end.y - reach.z
	var high: float = box.position.y + reach.y
	var target: Vector2 = Vector2(box.get_center().x, clampf(box.get_center().y, low, high) if low <= high else (low + high) * 0.5)
	position = target.rotated(screen_rotation)
	_clamp_position()


## Explicit legacy zoom request for captures and framing, not a write to the mirrored Camera2D.
func set_legacy_zoom(z: float) -> void:
	_zoom_target = z
	_zoom_elapsed = ZOOM_SECONDS
	if perspective_rig != null:
		perspective_rig.call("set_legacy_zoom", z)
	else:
		zoom = Vector2.ONE * z


func _set_frame_zoom(z: float) -> void:
	set_legacy_zoom(z)


## The screen-aligned box of `points` (tile centres grown to whole tiles), grown by FRAME_MARGIN of its size a side.
func _camp_box(houses: Array[Vector2], people: Array) -> Rect2:
	var all: Array = houses + people
	var box: Rect2 = Rect2((all[0] as Vector2).rotated(-screen_rotation), Vector2.ZERO)
	for point: Vector2 in all:
		box = box.expand(point.rotated(-screen_rotation))
	box = box.grow(View.TILE * 0.5)
	return box.grow_individual(box.size.x * FRAME_MARGIN, box.size.y * FRAME_MARGIN, box.size.x * FRAME_MARGIN, box.size.y * FRAME_MARGIN)


## Centre the view on tile `t`.
func center_on_tile(t: Vector2i) -> void:
	_cancel_camp_framing()
	if _zoom_elapsed < ZOOM_SECONDS:
		zoom = Vector2.ONE * _zoom_target
	_zoom_elapsed = ZOOM_SECONDS
	_zoom_target = zoom.x
	position = View.tile_to_world(t) + Vector2(View.TILE, View.TILE) * 0.5
	_clamp_position()
	camera_activity.emit("center")


func _on_world_reset() -> void:
	_last_home_seconds = -INF
	if perspective_rig != null:
		perspective_rig.call("stop_follow")
	_cancel_camp_framing()
	_center_pending = true
	if _world_sim != null:
		_world_sim.call("set_sim_speed", _speed)


## M5: whether the inspector shows a living person (D drafts them instead of panning).
func _person_selected() -> bool:
	var inspector: Node = get_node_or_null("/root/Main/UI/AgentInspectorPanel")
	return inspector != null and (inspector as Control).visible and int(inspector.call("get_selected_entity_bits")) >= 0


## Diagnostic receipt for one-shot Home framing, never a simulation mutation.
func camp_framing_report() -> Dictionary:
	return _camp_report.duplicate(true)


func _cancel_camp_framing() -> void:
	_center_pending = false
	_frame_camp_pending = false
	_frame_obstacles.clear()
	_frame_stable = 0
	_camp_report = {"status": "cancelled"}


## Wait for populated figures and consecutive settled HUD layouts, then frame once. Bodies are the view's screen
## rects of the people (ViewProjection.person_rect: the 3D bodies).
func _frame_camp() -> void:
	var ui: Node = get_node_or_null("/root/Main/UI")
	if ui == null:
		return
	var obstacles: Array[Rect2] = []
	MarkerLayout.ui_rects(ui, obstacles)
	if obstacles.is_empty():
		return
	if obstacles != _frame_obstacles:
		_frame_obstacles = obstacles
		_frame_stable = 0
		return
	_frame_stable += 1
	if _frame_stable < 2:
		return
	var snapshot: Dictionary = SimReads.read(_world_sim, "get_agent_snapshot")
	var ids: PackedInt64Array = snapshot.get("ids", PackedInt64Array())
	if ids.is_empty():
		_frame_camp_pending = false
		_camp_report = {"status": "empty"}
		return
	var bodies: Array[Rect2] = []
	var included: Array[int] = []
	var outside: Array[int] = []
	var viewport: Rect2 = get_viewport_rect()
	for bits: int in ids:
		var rectangle: Rect2 = ViewProjection.person_rect(bits)
		if not rectangle.has_area():
			return
		if viewport.encloses(rectangle):
			bodies.append(rectangle)
			included.append(bits)
		elif rectangle.intersects(viewport):
			# Partially visible render bounds must never silently drop an original resident.
			_frame_camp_pending = false
			_camp_report = {"status": "partial_bounds", "entity_bits": bits}
			return
		else:
			outside.append(bits)
	_frame_camp_pending = false
	var included_houses: Array[Vector2] = []
	# PLAY0c: houses on screen stay on screen (and clear of panels) through the shift.
	for point: Vector2 in camp_points()["houses"]:
		var house: Rect2 = Rect2(ViewProjection.world_to_screen(point) - Vector2(4, 4), Vector2(8, 8))
		if viewport.encloses(house):
			bodies.append(house)
			included_houses.append(point)
	var result: Dictionary = MarkerLayout.frame_translation(bodies, obstacles, viewport)
	_camp_report = {"status": "no_fit", "ids": included, "outside_ids": outside, "bodies": bodies, "obstacles": obstacles, "translation": Vector2.ZERO}
	if not bool(result["found"]):
		return
	var shift: Vector2 = result["translation"]
	if perspective_rig != null:
		var placed: bool = _place_perspective_camp(shift, included, included_houses, obstacles, viewport)
		_camp_report["status"] = "placed" if placed else "no_perspective_fit"
		_camp_report["requested_translation"] = shift
		return
	var original: Vector2 = position
	position -= (shift / zoom.x).rotated(screen_rotation)
	_clamp_position()
	var achieved: Vector2 = ((original - position) * zoom.x).rotated(-screen_rotation)
	if not MarkerLayout.frame_translation_clear(bodies, obstacles, viewport, achieved):
		position = original
		_clamp_position()
		_camp_report["status"] = "clamped"
		return
	_camp_report["status"] = "placed"
	_camp_report["translation"] = achieved


## Accept only actual reprojected bounds, restoring focus when the proposed HUD shift cannot fit.
func _place_perspective_camp(shift: Vector2, ids: Array[int], houses: Array[Vector2], obstacles: Array[Rect2], viewport: Rect2) -> bool:
	var original: Vector3 = perspective_rig.call("target")
	if not bool(perspective_rig.call("shift_focus_on_screen", shift)):
		return false
	var projected: Array[Rect2] = []
	for bits: int in ids:
		var body: Rect2 = ViewProjection.person_rect(bits)
		if not body.has_area():
			perspective_rig.call("set_focus", Vector2(original.x, original.z))
			return false
		projected.append(body)
	for point: Vector2 in houses:
		projected.append(Rect2(ViewProjection.world_to_screen(point) - Vector2(4, 4), Vector2(8, 8)))
	if not MarkerLayout.frame_translation_clear(projected, obstacles, viewport, Vector2.ZERO):
		perspective_rig.call("set_focus", Vector2(original.x, original.z))
		return false
	_camp_report["bodies"] = projected
	return true
