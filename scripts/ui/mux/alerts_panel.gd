# Right-edge alert list; clicks cycle through causes and request selection from the HUD.
# Bridge methods: get_ui_facts via SimReads at most twice per second; world_reset signal.
extends PanelContainer

const KoreanText = preload("res://scripts/ui/mux/korean_text.gd")

signal jump_requested(target: Dictionary)
signal alert_activated(id: String)

const FactsAdapter = preload("res://scripts/ui/mux/ui_facts_adapter.gd")
const Evaluator = preload("res://scripts/ui/mux/alert_evaluator.gd")
const THEME = preload("res://assets/ui/worldsim_theme.tres")

var evaluator: Evaluator = Evaluator.new()
## PERF2-1 D: colonies of at least ASYNC_PEOPLE evaluate their alerts on a worker thread (_task, -1 when none).
const ASYNC_PEOPLE: int = 200
var _task: int = -1
## PERF2-1b10: a large colony re-evaluates once per ALERT_BUCKET_TICKS sim-tick bucket (0.5 s at 1x), not per 0.5 s of
## frame delta, and the worker result is always joined on the next frame (not when the pool says it is done), so the
## shown alerts and the card counts read from them depend only on the sim tick.
const ALERT_BUCKET_TICKS: int = 6
## At high speed (buckets skipped since the last evaluation) also at most one evaluation per this much real time.
const ALERT_MIN_MSEC: int = 250
var _alert_bucket: int = -1
var _alert_msec: int = -1000000
var _world: Node
var _locale: Node
var _list: VBoxContainer
var _status: Label
## The fold row (§1.2e; PLAY0c "+N"): the lower-ranked alerts beyond MAX_VISIBLE_ROWS fold into this one line —
## pressing it shows every alert, pressing again folds them.
var _fold_button: Button
var _expanded: bool = false
var _title: Label
var _scroll: ScrollContainer
var _last_rows: Array[Dictionary] = []
var _last_error: String = ""
var _available_height: float = 400.0
var _mux2_profile: bool = OS.get_environment("WORLDSIM_MUX2_PROFILE") == "1"
var _mux2_frame: int = -1
var _mux2_usec: Dictionary = {}


func set_available_height(height: float) -> void:
	_available_height = maxf(120, height)
	_fit_rows()


## M-LOOP §1.2e: at most 3 visible alert rows; the rest are hidden (fold count in status).
const MAX_VISIBLE_ROWS: int = 3


func _fit_rows() -> void:
	if not is_instance_valid(_scroll):
		return
	# Include the fold control while budgeting, so revealing it cannot overflow the allocation.
	_fold_button.text = _tr("LOOP_ALERTS_FOLD_LESS") if _expanded else _tr("PLAY0_ALERTS_MORE").format({"count": _list.get_child_count()})
	var column: VBoxContainer = _scroll.get_parent() as VBoxContainer
	var overhead: float = get_theme_stylebox("panel").get_minimum_size().y
	for child: Node in column.get_children():
		if child != _scroll and child is Control and (child.visible or (child == _fold_button and _list.get_child_count() > 0)):
			overhead += child.get_combined_minimum_size().y + column.get_theme_constant("separation")
	var available: float = maxf(40, _available_height - overhead)
	var rows_height: float = 0.0
	var visible_count: int = 0
	for child: Node in _list.get_children():
		var row_height: float = (child as Control).get_combined_minimum_size().y
		var next_height: float = rows_height + (4 if rows_height > 0 else 0) + row_height
		if not _expanded and (next_height > available or visible_count >= MAX_VISIBLE_ROWS):
			(child as Control).visible = false
			continue
		(child as Control).visible = true
		rows_height = next_height
		visible_count += 1
	var hidden: int = _list.get_child_count() - visible_count
	if is_instance_valid(_fold_button):
		_fold_button.visible = hidden > 0 or _expanded
		_fold_button.text = _tr("LOOP_ALERTS_FOLD_LESS") if _expanded else _tr("PLAY0_ALERTS_MORE").format({"count": hidden})
	_scroll.custom_minimum_size.y = maxf(40, minf(rows_height, available))
	size = Vector2.ZERO


func setup(world: Node) -> void:
	if is_instance_valid(_world) and _world.has_signal("world_reset") and _world.is_connected("world_reset", _reset):
		_world.disconnect("world_reset", _reset)
	_world = world
	if is_instance_valid(_world) and _world.has_signal("world_reset"):
		_world.connect("world_reset", _reset)
	_join()
	evaluator.reset()


func _ready() -> void:
	theme = THEME
	texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST
	custom_minimum_size.x = 360.0
	mouse_filter = Control.MOUSE_FILTER_STOP
	_locale = get_node_or_null("/root/Locale")
	if _locale != null and _locale.has_signal("language_changed"):
		_locale.connect("language_changed", _language_changed)
	var column: VBoxContainer = VBoxContainer.new()
	column.add_theme_constant_override("separation", 8)
	add_child(column)
	_title = Label.new()
	_title.theme_type_variation = &"Heading"
	column.add_child(_title)
	_status = Label.new()
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD
	column.add_child(_status)
	_fold_button = Button.new()
	_fold_button.name = "AlertsFold"
	_fold_button.flat = true
	_fold_button.focus_mode = Control.FOCUS_NONE
	_fold_button.visible = false
	_fold_button.pressed.connect(func() -> void:
		_expanded = not _expanded
		_fit_rows())
	column.add_child(_fold_button)
	_scroll = ScrollContainer.new()
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.custom_minimum_size = Vector2(360, 320)
	column.add_child(_scroll)
	_list = VBoxContainer.new()
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_list.add_theme_constant_override("separation", 4)
	_scroll.add_child(_list)
	if not evaluator.load_registry():
		push_error(evaluator.last_error)
	if _world == null:
		setup(get_node_or_null("/root/Main/WorldSim"))
	_rebuild()


func _process(delta: float) -> void:
	if not _mux2_profile:
		_process_alerts(delta)
		return
	var started: int = Time.get_ticks_usec()
	_process_alerts(delta)
	_mux2_record("process", Time.get_ticks_usec() - started)


## Read-only frame-local inclusive timings; poll includes fact adaptation and evaluation.
func mux2_frame_timings() -> Dictionary:
	if not _mux2_profile: return {"status": "DISABLED"}
	_mux2_sync_frame()
	return {"status": "MEASURED", "frame": _mux2_frame, "usec": _mux2_usec.duplicate()}


func _mux2_sync_frame() -> void:
	var frame: int = Engine.get_process_frames()
	if frame != _mux2_frame:
		_mux2_frame = frame
		_mux2_usec = {"process": 0, "poll": 0, "rebuild": 0}


func _mux2_record(metric: String, elapsed: int) -> void:
	_mux2_sync_frame()
	_mux2_usec[metric] = int(_mux2_usec.get(metric, 0)) + elapsed


func _process_alerts(delta: float) -> void:
	if not is_instance_valid(_world): return
	if _task >= 0:
		sync_evaluation()
		return
	var started: int = Time.get_ticks_usec() if _mux2_profile else 0
	var people: int = (SimReads.read(_world, "get_people_view").get("agent_ids", PackedInt64Array()) as PackedInt64Array).size()
	if people >= ASYNC_PEOPLE:
		var tick: int = int(SimReads.read(_world, "get_time_snapshot").get("tick", -1))
		@warning_ignore("integer_division")
		var bucket: int = tick / ALERT_BUCKET_TICKS if tick >= 0 else -1
		if bucket == _alert_bucket and bucket >= 0:
			return
		# 1x visits every bucket (step 1) and never reads the wall clock; only skipped buckets are rate-limited.
		if bucket - _alert_bucket > 1 and _alert_bucket >= 0 and Time.get_ticks_msec() - _alert_msec < ALERT_MIN_MSEC:
			return
		_alert_bucket = bucket
		_alert_msec = Time.get_ticks_msec()
	elif not evaluator.due(delta):
		return
	var raw: Dictionary = SimReads.read(_world, "get_ui_facts")
	if people >= ASYNC_PEOPLE:
		# PERF2-1 D: a large colony's facts take ~16 ms to adapt and evaluate; off the main thread. The evaluator is not
		# touched on the main thread until the task is joined (_join before every other evaluator use).
		_task = WorkerThreadPool.add_task(func() -> void: evaluator.evaluate(FactsAdapter.adapt(raw)))
		return
	evaluator.evaluate(FactsAdapter.adapt(raw))
	if _mux2_profile: _mux2_record("poll", Time.get_ticks_usec() - started)
	_show_refresh()


func _show_refresh() -> void:
	var rows: Array[Dictionary] = evaluator.active_alerts()
	if rows != _last_rows or evaluator.data_error != _last_error:
		_rebuild()


func _exit_tree() -> void:
	# A worker task still running at quit crashes the engine's teardown (recursive_mutex): finish it first.
	_join()


## Join a running background evaluation and show its result (main thread; card_panel calls it before reading matches).
func sync_evaluation() -> void:
	if _task >= 0:
		_join()
		_show_refresh()


## Wait for a running background evaluation (main thread only).
func _join() -> void:
	if _task >= 0:
		WorkerThreadPool.wait_for_task_completion(_task)
		_task = -1


func _read_facts() -> Dictionary:
	return FactsAdapter.adapt(SimReads.read(_world, "get_ui_facts"))


func _tr(key: String) -> String:
	return KoreanText.words(str(_locale.call("ltr", key))) if _locale != null else key


func _language_changed(_language: String) -> void:
	_rebuild()


func _reset() -> void:
	_join()
	_alert_bucket = -1
	evaluator.reset()
	_rebuild()


func refresh_from_facts(facts: Dictionary) -> bool:
	_join()
	var valid: bool = evaluator.evaluate(facts)
	_rebuild()
	return valid


func _rebuild() -> void:
	if not _mux2_profile:
		_rebuild_rows()
		return
	var started: int = Time.get_ticks_usec()
	_rebuild_rows()
	_mux2_record("rebuild", Time.get_ticks_usec() - started)


func _rebuild_rows() -> void:
	if not is_instance_valid(_list):
		return
	for child: Node in _list.get_children():
		_list.remove_child(child)
		child.queue_free()
	_title.text = _tr("MUX_ALERTS_TITLE")
	_join()
	_last_rows = evaluator.active_alerts()
	_last_error = evaluator.data_error
	var invalid: bool = not evaluator.last_error.is_empty() or not evaluator.data_error.is_empty()
	_status.visible = invalid or _last_rows.is_empty()
	_status.text = _tr("MUX_ALERTS_INVALID" if invalid else "MUX_ALERTS_EMPTY")
	_scroll.visible = not _last_rows.is_empty()
	for alert: Dictionary in _last_rows:
		_add_alert(alert)
	_fit_rows.call_deferred()


func _add_alert(alert: Dictionary) -> void:
	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 4)
	_list.add_child(row)
	var button: Button = Button.new()
	button.name = str(alert["id"])
	button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	button.clip_text = false
	button.autowrap_mode = TextServer.AUTOWRAP_WORD
	button.custom_minimum_size.x = 280.0
	button.custom_minimum_size.y = 40.0
	button.text = "%s %s" % [alert["icon"], _tr("MUX_ALERTS_COUNT").format({"title": _tr(alert["text_key"]).format(alert.get("facts", {})), "count": alert["count"]})]
	button.add_theme_color_override("font_color", Color(alert["color"]))
	button.tooltip_text = "%s\n%s\n%s" % [_tr(alert["text_key"]).format(alert.get("facts", {})), _tr(alert["explanation_key"]).format(alert.get("facts", {})), _tr(alert["fix_key"]).format(alert.get("facts", {}))]
	button.pressed.connect(activate.bind(str(alert["id"])))
	row.add_child(button)
	var dismiss_button: Button = Button.new()
	dismiss_button.text = "×"
	dismiss_button.custom_minimum_size = Vector2(40, 40)
	dismiss_button.tooltip_text = _tr("MUX_ALERTS_DISMISS_TIP")
	dismiss_button.pressed.connect(dismiss.bind(str(alert["id"])))
	row.add_child(dismiss_button)


func activate(id: String) -> void:
	_join()
	var target: Dictionary = evaluator.next_target(id)
	if not target.is_empty():
		jump_requested.emit(target)
		alert_activated.emit(id)


func dismiss(id: String) -> void:
	_join()
	evaluator.dismiss(id)
	_rebuild()


## M-READ: the formatted text of every currently active alert (for plaque deduplication).
func active_alert_texts() -> PackedStringArray:
	var texts: PackedStringArray = PackedStringArray()
	for alert: Dictionary in _last_rows:
		var key: String = str(alert.get("text_key", ""))
		var facts: Dictionary = alert.get("facts", {})
		if not key.is_empty():
			texts.append(_tr(key).format(facts))
	return texts
