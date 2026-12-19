# Real-scene chieftain controls and authoritative display checkpoint.
# SimReads: reset_world, advance_ticks, get_chieftain_orders; panel/tool command handlers.
# Direct bridge: get_command_log(start) checks recorded commands; get_chieftain_orders times uncached reads.
extends SceneTree
const KoreanText = preload("res://scripts/ui/mux/korean_text.gd")
const Text = preload("res://scripts/ui/chieftain_text.gd")
const MapLabels = preload("res://scripts/world3d/labels3d.gd")
const ChiefPanel = preload("res://scripts/ui/panels/chieftain_panel.gd")
const Store = preload("res://scripts/ui/mux/settings_store.gd")
var _out: String
var _failures: Array[String] = []
var _main: Node
var _world: Node
var _panel: Control
func _init() -> void:
	call_deferred("_run")
func _check(label: String, ok: bool) -> void:
	print("M2_UI_%s %s" % ["PASS" if ok else "FAIL", label])
	if not ok: _failures.append(label)
func _run() -> void:
	_out = OS.get_environment("M2_UI_OUT")
	if _out.is_empty():
		quit(2)
		return
	_main = (load("res://scenes/main.tscn") as PackedScene).instantiate()
	_main.get_node("UI/MuxHud").set("store", Store.new(_out.path_join("settings.cfg")))
	root.add_child(_main)
	for _i: int in 10: await process_frame
	_world = _main.get_node("WorldSim")
	_world.set_sim_speed(0.0)
	await _new_game_flow()
	_check("new colony", bool(SimReads.mutate(_world, "reset_world", [0])))
	await process_frame
	_world.set_sim_speed(0.0)
	_panel = _main.get_node("UI/ChieftainPanel")
	var locale: Node = root.get_node("Locale")
	locale.set_language("ko")
	var button: Button = _main.get_node("UI/MuxHud/Actions/ChieftainButton")
	button.pressed.emit()
	_check("HUD opens panel", _panel.visible)
	_check("new colony chief on", bool(SimReads.read(_world, "get_chieftain_orders").get("enabled", false)))
	_panel.call("_order_food")
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	_check("food target six", snapshot.get("orders", []).size() == 1 and int(snapshot["orders"][0].get("days", 0)) == 6)
	await _shot("01-orders-ko")
	await _gather_materials()
	_panel.open()
	var world_info: Dictionary = SimReads.read(_world, "get_world_info")
	var tool: Node = _main.get_node("ColonyView/OrderTool")
	var templates: OptionButton = _panel.get("_templates")
	var placed: bool = false
	for option: int in templates.item_count:
		var choice: Dictionary = templates.get_item_metadata(option)
		if not _choice_affordable(choice):
			continue
		templates.select(option)
		_panel.call("_order_build")
		for y: int in range(1, int(world_info.get("height", 128)) - 4, 3):
			for x: int in range(1, int(world_info.get("width", 128)) - 4, 3):
				var result: Dictionary = tool.place_at(Vector2i(x, y))
				if bool(result.get("accepted", false)):
					placed = true
					break
			if placed: break
		if placed: break
	if not placed:
		print("M2_UI_PLACEMENT_DIAGNOSTIC ", JSON.stringify({"preview": tool.template_preview(), "building": SimReads.read(_world, "get_building_snapshot")}))
	_check("chief construction placement", placed)
	tool.set_build("hut")
	_check("normal tool clears chief parameters", (tool.get("_chieftain_build") as Array).is_empty())
	_panel.open()
	var resources: OptionButton = _panel.get("_resources")
	var zone_sent: bool = false
	for index: int in resources.item_count:
		resources.select(index)
		_panel.call("_order_zone")
		var result: Dictionary = tool.area(Vector2i(95, 95), Vector2i(32, 32))
		if bool(result.get("accepted", false)):
			zone_sent = true
			break
	_check("reversed zone rectangle", zone_sent)
	tool.set_mode(0)
	SimReads.mutate(_world, "advance_ticks", [600])
	_panel.open()
	await _shot("02-decisions-ko")
	snapshot = SimReads.read(_world, "get_chieftain_orders")
	var seen: Dictionary = {}
	var person: int = -1
	for row: Variant in snapshot.get("orders", []):
		seen[str(row.get("family", ""))] = true
		for decision: Variant in row.get("decisions", []):
			person = int(decision.get("agent_id", -1))
			_check("native hold contract %d" % person, decision.has("hold_reason") and (str(decision["hold_reason"]).is_empty() or not bool(decision.get("may_work", true))))
	_check("three families retained", seen.size() == 3)
	_check("live decision observed", person >= 0)
	if person >= 0:
		_panel.call("_inspect", person)
		await _shot("03-person-ko")
		var inspector: Node = _main.get_node("UI/AgentInspectorPanel")
		var status: Label = inspector.get("_chieftain_status")
		_check("person card actual W", status.visible and status.text.contains("W "))
		_check_person_reason(inspector, snapshot, person, "live ko")
		inspector.close()
	locale.set_language("en")
	_panel.open()
	await _shot("04-orders-en")
	_check("result relocalized", str((_panel.get("_result") as Label).text) == "Order recorded.")
	var boundary: String = Text.decision(locale, {"band": "refuse", "score_milli": 24975, "active": false}, false)
	_check("integer rounding retains authoritative refusal", boundary.contains("W 25") and boundary.contains("Refuse") and not boundary.contains(".975"))
	_check("unobserved person empty", Text.person(locale, snapshot, -999).is_empty())
	_check("cancelled status explicit", Text.order_status(locale, {"status": "cancelled"}) == "Cancelled")
	var delay: Dictionary = {"band": "delay", "score_milli": 50000, "ready_at": 100}
	_check("delay tracks clock", Text.decision(locale, delay, false, 1) != Text.decision(locale, delay, false, 2))
	_hold_text_checks(locale)
	_order_reason_checks(locale)
	_map_feedback_checks(locale)
	_map_cluster_checks()
	if not OS.get_environment("M2_THIRTY_FIXTURE").is_empty():
		await _thirty_flow()
	if not OS.get_environment("M2_REST_FIXTURE").is_empty():
		await _rest_flow()
	if not OS.get_environment("M2_RATION_FIXTURE").is_empty():
		await _ration_flow()
	if not OS.get_environment("M2_MAP_REFUSAL_FIXTURE").is_empty():
		await _refusal_map_flow()
	if not OS.get_environment("M2_RETURN_FIXTURE").is_empty():
		await _return_flow()
	if not OS.get_environment("M2_ESCORT_FIXTURE").is_empty():
		await _escort_flow()
	if not OS.get_environment("M2_REASSIGN_FIXTURE").is_empty():
		await _reassign_flow()
	if not OS.get_environment("M2_PREASSIGN_FIXTURE").is_empty():
		await _preassignment_flow()
	if not OS.get_environment("M2_PREFILTER_FIXTURE").is_empty():
		await _prefilter_flow()
	var file: FileAccess = FileAccess.open(_out.path_join("ui-check.json"), FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({"failures": _failures, "snapshot": snapshot, "windowed": DisplayServer.get_name() != "headless"}, "  "))
	print("M2_UI_DONE failures=%d" % _failures.size())
	quit(0 if _failures.is_empty() else 1)
func _shot(name: String) -> void:
	for _i: int in 4: await process_frame
	if DisplayServer.get_name() == "headless": return
	await RenderingServer.frame_post_draw
	var image: Image = root.get_texture().get_image()
	_check("capture " + name, image.save_png(_out.path_join(name + ".png")) == OK)
	# Optional movie pacing holds actual rendered frames; it never advances the sim.
	for _frame: int in clampi(int(OS.get_environment("M2_SHOT_HOLD_FRAMES")), 0, 300):
		await process_frame

func _gather_materials() -> void:
	var initial: Dictionary = SimReads.read(_world, "get_building_snapshot")
	print("M2_UI_INITIAL_OPTIONS ", JSON.stringify(initial.get("template_options", [])))
	if _has_materials(initial):
		return
	# Ordinary gathered logs supply real template costs; never inject stock or bypass affordability.
	SimReads.mutate(_world, "cmd_set_steward", [false, 0])
	var people: Dictionary = SimReads.read(_world, "get_agent_snapshot")
	var xs: PackedInt32Array = people.get("xs", PackedInt32Array())
	var ys: PackedInt32Array = people.get("ys", PackedInt32Array())
	var center := Vector2i(64, 64)
	if not xs.is_empty() and not ys.is_empty():
		center = Vector2i(int(xs[0]), int(ys[0]))
	var gathered: Variant = SimReads.mutate(_world, "cmd_designate_chop", [maxi(0, center.x - 24), maxi(0, center.y - 24), center.x + 24, center.y + 24])
	print("M2_UI_MATERIAL_ORDER ", JSON.stringify(gathered))
	for _day: int in 4:
		SimReads.mutate(_world, "advance_ticks", [1440])
		await process_frame
		var snapshot: Dictionary = SimReads.read(_world, "get_building_snapshot")
		print("M2_UI_MATERIAL_PROGRESS ", JSON.stringify(snapshot.get("template_options", [])))
		if _has_materials(snapshot):
			return

func _has_materials(snapshot: Dictionary) -> bool:
	for row: Variant in snapshot.get("template_options", []):
		if row is Dictionary and bool(row.get("known", false)) and bool(row.get("affordable", false)):
			return true
	return false

func _choice_affordable(choice: Dictionary) -> bool:
	var snapshot: Dictionary = SimReads.read(_world, "get_building_snapshot")
	for row: Variant in snapshot.get("template_options", []):
		if row is Dictionary and row.get("id") == choice["row"]["id"] and row.get("station", "") == choice["station"]:
			return bool(row.get("affordable", false))
	return false

func _new_game_flow() -> void:
	var hud: Node = _main.get_node("UI/MuxHud")
	var settings: Control = hud.get("settings")
	var locale: Node = root.get_node("Locale")
	var store: RefCounted = hud.get("store")
	store.set_value("ui_scale", 1.25)
	locale.set_language("ko")
	SimReads.mutate(_world, "cmd_order_food_stock", [6, 2])
	var before: String = JSON.stringify(SimReads.read(_world, "get_chieftain_orders"))
	var before_log: int = int(_world.get_command_log(0).get("total", -1))
	(hud.get_node("Actions/SettingsButton") as Button).pressed.emit()
	(settings.get("_new_button") as Button).pressed.emit()
	var mode: CheckButton = settings.get("_new_mode")
	var confirm: CheckButton = settings.get("_new_confirm")
	var start: Button = settings.get("_new_start")
	_check("new-game chief default ON", mode.button_pressed)
	_check("new-game start requires acknowledgement", start.disabled)
	start.pressed.emit()
	_check("unconfirmed start does not reset", before == JSON.stringify(SimReads.read(_world, "get_chieftain_orders")))
	await _shot("00-new-colony-ko")
	print("M2_NEW_LAYOUT ", settings.size, " minimum=", settings.get_combined_minimum_size(), " scale=", settings.scale, " rect=", settings.get_global_rect())
	_check("Korean new-game fits viewport at 1.25", root.get_visible_rect().encloses(settings.get_global_rect()))
	mode.button_pressed = false
	_check("new-game mode is draft only", before == JSON.stringify(SimReads.read(_world, "get_chieftain_orders")) and before_log == int(_world.get_command_log(0).get("total", -1)))
	locale.set_language("en")
	await _shot("00-new-colony-en")
	_check("English new-game fits viewport at 1.25", root.get_visible_rect().encloses(settings.get_global_rect()))
	_check("autonomous description relocalizes", (settings.get("_new_mode_note") as Label).text.begins_with("Autonomous village:"))
	(settings.get("_new_cancel") as Button).pressed.emit()
	_check("cancel keeps current orders and log", before == JSON.stringify(SimReads.read(_world, "get_chieftain_orders")) and before_log == int(_world.get_command_log(0).get("total", -1)))
	(settings.get("_new_button") as Button).pressed.emit()
	_check("reopen defaults chief and clears acknowledgement", mode.button_pressed and not confirm.button_pressed and start.disabled)
	confirm.button_pressed = true
	(settings.get("_close") as Button).pressed.emit()
	settings.toggle_panel()
	(settings.get("_new_button") as Button).pressed.emit()
	_check("close reopen clears acknowledgement", not confirm.button_pressed and start.disabled)
	var seed_input: LineEdit = (settings.get("_new_seed") as SpinBox).get_line_edit()
	seed_input.text = "17"
	mode.button_pressed = false
	confirm.button_pressed = true
	_check("acknowledgement enables start", not start.disabled)
	print("M2_NEW_SEED_BEFORE text=", seed_input.text, " value=", (settings.get("_new_seed") as SpinBox).value)
	start.pressed.emit()
	print("M2_NEW_SEED_AFTER ", JSON.stringify(SimReads.read(_world, "get_world_info")), " orders=", JSON.stringify(SimReads.read(_world, "get_chieftain_orders")))
	_check("autonomous colony selected", not bool(SimReads.read(_world, "get_chieftain_orders").get("enabled", true)))
	_check("requested seed and cleared orders", int(SimReads.read(_world, "get_world_info").get("seed", -1)) == 17 and SimReads.read(_world, "get_chieftain_orders").get("orders", []).is_empty())
	_check("new colony closes settings", not settings.visible)
	_check_mode_command("autonomous")
	settings.toggle_panel()
	(settings.get("_new_button") as Button).pressed.emit()
	confirm.button_pressed = true
	start.pressed.emit()
	_check("chief colony selected", bool(SimReads.read(_world, "get_chieftain_orders").get("enabled", false)))
	var chief_log: Dictionary = _world.get_command_log(0)
	var chief_kinds: PackedStringArray = chief_log.get("kinds", PackedStringArray())
	_check("chief default needs no mode command", not chief_kinds.has("SetChieftainMode"))
	_check("chief start closes without error", not settings.visible and str(settings.get("_new_error_key")).is_empty())
	store.set_value("ui_scale", 1.0)
	locale.set_language("ko")
	await process_frame

func _check_mode_command(label: String) -> void:
	var log: Dictionary = _world.get_command_log(0)
	var kinds: PackedStringArray = log.get("kinds", PackedStringArray())
	var accepted: PackedByteArray = log.get("accepted", PackedByteArray())
	var index: int = kinds.find("SetChieftainMode")
	_check(label + " mode is recorded and accepted", index >= 0 and kinds.count("SetChieftainMode") == 1 and index < accepted.size() and accepted[index] == 1)


func _rest_flow() -> void:
	_check("load controlled rest fixture", bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_REST_FIXTURE")])))
	await process_frame
	_world.set_sim_speed(0.0)
	_panel.hide()
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	var selected: int = -1
	var order_id: int = -1
	var prediction: Dictionary = {}
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			for remedy: Variant in row.get("remedies", []):
				if remedy.get("kind", "") == "rest_first" and bool(remedy.get("available", false)):
					selected = int(row.get("agent_id", -1))
					order_id = int(order.get("id", -1))
					prediction = remedy.duplicate(true)
	_check("actual rest remedy available", selected >= 0)
	if selected < 0:
		return
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	locale.set_language("ko")
	inspector.show_person(selected)
	var actions: VBoxContainer = inspector.get("_chieftain_actions")
	for _i: int in 4: await process_frame
	_check("rest action button present", _remedy_button(actions, "M2_REMEDY_REST") != null)
	if _remedy_button(actions, "M2_REMEDY_REST") == null:
		return
	(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(actions)
	await _shot("05-rest-action-ko")
	locale.set_language("en")
	inspector.show_person(selected)
	for _i: int in 4: await process_frame
	(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(actions)
	await _shot("06-rest-action-en")
	_check("rest action relocalizes", _remedy_button(actions, "M2_REMEDY_REST") != null)
	locale.set_language("ko")
	inspector.show_person(selected)
	_remedy_button(actions, "M2_REMEDY_REST").pressed.emit()
	snapshot = SimReads.read(_world, "get_chieftain_orders")
	_check("rest command changes authoritative pending", _has_rest_pending(snapshot, selected))
	_check("pending rest disables work", _rest_disables_work(snapshot, selected))
	var log: Dictionary = _world.get_command_log(0)
	var kinds: PackedStringArray = log.get("kinds", PackedStringArray())
	var accepted: PackedByteArray = log.get("accepted", PackedByteArray())
	var index: int = kinds.find("OrderRestFirst")
	_check("rest command logged accepted", index >= 0 and index < accepted.size() and accepted[index] == 1)
	_check("duplicate rest rejected", not bool(SimReads.mutate(_world, "cmd_order_rest_first", [order_id, selected]).get("accepted", true)))
	inspector.show_person(selected)
	_check("pending localized in person card", (inspector.get("_chieftain_status") as Label).text.contains("수면 회복 대기 중"))
	await _shot("07-rest-pending-ko")
	await _hold_order_layout("ko")
	inspector.show_person(selected)
	locale.set_language("en")
	inspector.show_person(selected)
	_check("rest hold is separate from held W", (inspector.get("_chieftain_status") as Label).text.contains("On hold: Waiting for sleep recovery\nheld decision:"))
	_check_person_reason(inspector, snapshot, selected, "rest en")
	await _shot("07-rest-pending-en")
	await _hold_order_layout("en")
	inspector.show_person(selected)
	locale.set_language("ko")
	var resumed: bool = false
	var actual: Dictionary = {}
	for _step: int in 144:
		SimReads.mutate(_world, "advance_ticks", [30])
		snapshot = SimReads.read(_world, "get_chieftain_orders")
		for order: Variant in snapshot.get("orders", []):
			for row: Variant in order.get("decisions", []):
				if int(row.get("agent_id", -1)) == selected and bool(row.get("active", false)) and not _has_rest_pending(snapshot, selected):
					resumed = true
					actual = row.duplicate(true)
		if resumed: break
		await process_frame
	_check("sleep completes and actual work resumes", resumed)
	_check("rest predicted band matches actual resumed decision", resumed and not prediction.is_empty() and prediction.get("band", "predicted missing") == actual.get("band", "actual missing"))
	inspector.show_person(selected)
	await _shot("08-rest-resumed-ko")
	var evidence: FileAccess = FileAccess.open(_out.path_join("rest-final.json"), FileAccess.WRITE)
	if evidence != null:
		evidence.store_string(JSON.stringify({"fixture": "controlled Rust integration fixture", "person": selected, "resumed": resumed, "prediction": prediction, "actual": actual, "snapshot": snapshot}, "  "))


func _has_rest_pending(snapshot: Dictionary, person: int) -> bool:
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			if int(row.get("agent_id", -1)) == person and bool(row.get("rest_pending", false)):
				return true
	return false


func _rest_disables_work(snapshot: Dictionary, person: int) -> bool:
	var found: bool = false
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			if int(row.get("agent_id", -1)) == person and bool(row.get("rest_pending", false)):
				found = true
				if bool(row.get("may_work", true)) or bool(row.get("active", true)):
					return false
	return found


func _check_person_reason(inspector: Node, snapshot: Dictionary, person: int, label: String) -> void:
	var locale: Node = root.get_node("Locale")
	var reason: String = KoreanText.raw((inspector.get("_reason") as LinkButton).text)
	var expected: String = Text.person_reason(locale, snapshot, person)
	_check(label + " card reason agrees with W", not expected.is_empty() and reason == Text.loc(locale, "UI1_REASON").format({"reason": expected}) and not reason.contains(Text.loc(locale, "MIND_REASON_UNAVAILABLE")))


func _order_reason_checks(locale: Node) -> void:
	_check("integer scores round signed terms", Text.score(50000) == "50" and Text.score(-22500) == "-23" and Text.score(67499) == "67")
	for language: String in ["en", "ko"]:
		locale.set_language(language)
		var row: Dictionary = {"agent_id": 7, "band": "delay", "score_milli": 64975, "active": false, "terms": [{"term": "legitimacy", "value_milli": 10000}, {"term": "fatigue", "value_milli": -22500}, {"term": "risk", "value_milli": -3000}]}
		var snapshot: Dictionary = {"orders": [{"id": 2, "decisions": [row]}]}
		var expected: String = Text.loc(locale, "M2_LAST_DECISION") + ": " + Text.band(locale, "delay") + " — " + Text.loc(locale, "M2_TERM_FATIGUE") + " -23"
		_check(language + " reason names strongest negative", Text.person_reason(locale, snapshot, 7) == expected)
		var shown: String = Text.decision(locale, row)
		_check(language + " rounded W keeps stored delay band", shown.contains("W 65") and shown.contains(Text.loc(locale, "M2_BAND_DELAY")) and not shown.contains(".975"))
		row["hold_reason"] = "food"
		_check(language + " reason prioritizes current hold", Text.person_reason(locale, snapshot, 7) == Text.loc(locale, "M2_ON_HOLD").format({"reason": Text.loc(locale, "M2_HOLD_FOOD")}))
		_check(language + " absent order retains ordinary reason", Text.person_reason(locale, snapshot, 99).is_empty())
		var active: Dictionary = {"agent_id": 7, "band": "accept", "active": true}
		snapshot["orders"].append({"id": 1, "decisions": [active]})
		_check(language + " current work outranks newer held decision", Text.person_reason(locale, snapshot, 7) == Text.band(locale, "accept"))
	locale.set_language("en")


func _hold_text_checks(locale: Node) -> void:
	for language: String in ["en", "ko"]:
		locale.set_language(language)
		for reason: String in Text.HOLDS:
			var row: Dictionary = {"band": "refuse", "score_milli": 24975, "hold_reason": reason, "active": false}
			var shown: String = Text.decision(locale, row, false)
			_check(language + " hold separate " + reason, shown.begins_with("On hold:" if language == "en" else "보류:") and shown.contains("\n" + Text.loc(locale, "M2_LAST_DECISION") + ":") and shown.contains("W 25") and not shown.contains("M2_"))
		var delay: Dictionary = {"band": "delay", "score_milli": 50000, "ready_at": 100, "hold_reason": "food"}
		_check(language + " held need hides delay countdown", Text.decision(locale, delay, false, 1) == Text.decision(locale, delay, false, 2))
		delay["hold_reason"] = ""
		_check(language + " cleared hold restores delay", Text.decision(locale, delay, false, 1) != Text.decision(locale, delay, false, 2))
	locale.set_language("en")


func _hold_order_layout(language: String) -> void:
	_panel.open()
	for _frame: int in 4: await process_frame
	var orders: VBoxContainer = _panel.get("_orders")
	var scroll: ScrollContainer = (_panel.get("_column") as VBoxContainer).get_parent()
	var found: bool = false
	for child: Node in orders.get_children():
		if child is Button and child.text.contains(Text.loc(root.get_node("Locale"), "M2_REST_PENDING")):
			found = true
			scroll.ensure_control_visible(child)
			for _frame: int in 4: await process_frame
			_check(language + " hold row fits order panel", child.size.x <= _panel.size.x)
			break
	_check(language + " hold row observed in order panel", found)
	_check(language + " hold panel fits viewport", root.get_visible_rect().encloses(_panel.get_global_rect()))
	await _shot("07-hold-order-" + language)
	_panel.hide()


func _thirty_flow() -> void:
	_check("load controlled thirty-person actual-admission fixture", bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_THIRTY_FIXTURE")])))
	await process_frame
	_world.set_sim_speed(0.0)
	root.get_node("Locale").set_language("ko")
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	inspector.close()
	_panel.open()
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	var people: Dictionary = {}
	var bands: Dictionary = {}
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			people[int(row.get("agent_id", -1))] = true
			bands[str(row.get("band", ""))] = int(row.get("agent_id", -1))
	_check("thirty actual held decisions cross bridge", people.size() == 30)
	_check("same danger produces different observed bands", bands.size() >= 2)
	var getter_us: Array[int] = []
	for _warmup: int in 5:
		_world.get_chieftain_orders()
	for _sample: int in 50:
		var started: int = Time.get_ticks_usec()
		_world.get_chieftain_orders()
		getter_us.append(Time.get_ticks_usec() - started)
	getter_us.sort()
	var timing: FileAccess = FileAccess.open(_out.path_join("thirty-getter-timing.json"), FileAccess.WRITE)
	if timing != null:
		timing.store_string(JSON.stringify({"scope": "direct uncached bridge getter, paused controlled 30-person fixture; not frame or tick cost", "samples": 50, "median_us": getter_us[25], "p95_us": getter_us[47], "max_us": getter_us[49]}, "  "))
	await _shot("09-thirty-actual-orders-ko")
	await _map_capture(int(bands.values()[0]), "11-map-orders-ko")
	await _cluster_zoom_flow(snapshot)
	root.get_node("Locale").set_language("en")
	_panel.open()
	await _shot("11-summary-en")
	root.get_node("Locale").set_language("ko")
	for band: String in bands:
		_panel.call("_inspect", int(bands[band]))
		_check_person_reason(inspector, snapshot, int(bands[band]), "thirty " + band)
		await _shot("10-thirty-person-" + band + "-ko")
		inspector.close()
	var file: FileAccess = FileAccess.open(_out.path_join("thirty-bridge.json"), FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({"fixture": "controlled thirty-person actual JobAssign admission; not natural colony acceptance", "snapshot": snapshot}, "  "))


func _remedy_button(actions: VBoxContainer, key: String, fields: Dictionary = {}) -> Button:
	var label: String = str(root.get_node("Locale").ltr(key)).format(fields)
	for child: Node in actions.get_children():
		if child is Button and KoreanText.raw(child.text).begins_with(label):
			return child
	return null


func _ration_flow() -> void:
	_check("load controlled ration fixture", bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_RATION_FIXTURE")])))
	await process_frame
	_world.set_sim_speed(0.0)
	_panel.hide()
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	var selected: int = -1
	var order_id: int = -1
	var prediction: Dictionary = {}
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			for remedy: Variant in row.get("remedies", []):
				if remedy.get("kind", "") == "extra_ration" and bool(remedy.get("available", false)):
					selected = int(row.get("agent_id", -1))
					order_id = int(order.get("id", -1))
					prediction = remedy.duplicate(true)
	_check("actual ration remedy available", selected >= 0)
	if selected < 0:
		return
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	var actions: VBoxContainer = inspector.get("_chieftain_actions")
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		inspector.show_person(selected)
		for _i: int in 4: await process_frame
		var button: Button = _remedy_button(actions, "M2_REMEDY_RATION")
		_check("ration button localized " + language, button != null)
		if button == null:
			return
		_check("ration physical cost explained " + language, KoreanText.raw(button.tooltip_text) == locale.ltr("M2_RATION_LOCAL_NOTE"))
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(actions)
		await _shot("09-ration-action-" + language)
	locale.set_language("ko")
	inspector.show_person(selected)
	_remedy_button(actions, "M2_REMEDY_RATION").pressed.emit()
	_check("ration receipt visible", KoreanText.raw((inspector.get("_chieftain_result") as Label).text) == locale.ltr("M2_RATION_GRANTED"))
	_check("ration repeat button removed", _remedy_button(actions, "M2_REMEDY_RATION") == null)
	var log: Dictionary = _world.get_command_log(0)
	var kinds: PackedStringArray = log.get("kinds", PackedStringArray())
	var accepted: PackedByteArray = log.get("accepted", PackedByteArray())
	var index: int = kinds.find("OrderExtraRation")
	_check("ration command logged accepted", index >= 0 and index < accepted.size() and accepted[index] == 1)
	_check("duplicate ration rejected", not bool(SimReads.mutate(_world, "cmd_order_extra_ration", [order_id, selected]).get("accepted", true)))
	await _shot("10-ration-granted-ko")
	var actual: Dictionary = {}
	for _step: int in 60:
		SimReads.mutate(_world, "advance_ticks", [1])
		snapshot = SimReads.read(_world, "get_chieftain_orders")
		for order: Variant in snapshot.get("orders", []):
			if int(order.get("id", -1)) != order_id:
				continue
			for row: Variant in order.get("decisions", []):
				if int(row.get("agent_id", -1)) == selected and bool(row.get("active", false)):
					actual = row.duplicate(true)
		if not actual.is_empty(): break
		await process_frame
	_check("ration actual work begins", not actual.is_empty())
	_check("ration predicted band matches actual decision", not actual.is_empty() and prediction.get("band", "missing prediction") == actual.get("band", "missing actual"))
	inspector.show_person(selected)
	await _shot("11-ration-working-ko")
	var evidence: FileAccess = FileAccess.open(_out.path_join("ration-final.json"), FileAccess.WRITE)
	if evidence != null:
		evidence.store_string(JSON.stringify({"fixture": "controlled Rust integration fixture with real local food debit", "person": selected, "order": order_id, "prediction": prediction, "actual": actual}, "  "))


func _map_feedback_checks(locale: Node) -> void:
	var decisions: Array = [
		{"agent_id": 1, "band": "accept", "active": true},
		{"agent_id": 2, "band": "delay"},
		{"agent_id": 3, "band": "petition"},
		{"agent_id": 4, "band": "refuse", "terms": [{"term": "fatigue", "value_milli": -23000}]},
		{"agent_id": 5, "band": "refuse", "hold_reason": "sleep"},
		{"agent_id": 6, "band": "accept", "active": false}]
	var order: Dictionary = {"id": 1, "status": "active", "family": "work_zone", "workers": 3, "decisions": decisions}
	var snapshot: Dictionary = {"orders": [order]}
	var marks: Dictionary = MapLabels.order_marks(snapshot)
	_check("map five states, omit completed acceptance", marks.size() == 5 and not marks.has(6))
	_check("map current hold overrides stored refusal", marks[5]["state"] == "on_hold")
	for language: String in ["en", "ko"]:
		locale.set_language(language)
		var text: String = ChiefPanel.feedback_summary(locale, order)
		_check(language + " summary staffed versus requested", text.contains("3") and text.contains("1"))
		_check(language + " summary hold and refusal reason", text.contains(Text.loc(locale, "M2_SUMMARY_HOLD")) and text.contains(Text.loc(locale, "M2_TERM_FATIGUE")))
		_check(language + " summary counts held refusal once", text.contains("1 " + Text.loc(locale, "M2_BAND_REFUSE")) and not text.contains("2 " + Text.loc(locale, "M2_BAND_REFUSE")))
	order["status"] = "complete"
	_check("completed order clears all map states", MapLabels.order_marks(snapshot).is_empty())
	order["status"] = "active"
	snapshot["orders"].append({"id": 2, "status": "active", "decisions": [{"agent_id": 1, "band": "refuse"}]})
	_check("physical work wins over other candidate refusal", MapLabels.order_marks(snapshot)[1]["state"] == "accept")
	var old_refusal: Dictionary = {"id": 1, "status": "active", "decisions": [{"agent_id": 9, "band": "refuse"}]}
	var finished_accept: Dictionary = {"id": 2, "status": "active", "decisions": [{"agent_id": 9, "band": "accept", "active": false}]}
	_check("finished acceptance hides older refusal", MapLabels.order_marks({"orders": [old_refusal, finished_accept]}).is_empty())
	_check("winner independent of order iteration", MapLabels.order_marks({"orders": [finished_accept, old_refusal]}).is_empty())
	var labels: Node = _main.get_node("World3D/LabelLayer/Labels")
	labels.call("_update_order_marks", {"orders": []})
	labels.call("_update_order_marks", snapshot)
	var timers: Dictionary = (labels.get("_refusal_until") as Dictionary).duplicate()
	_check("new refusal starts one bubble", timers.size() == 1 and timers.has(4))
	labels.call("_update_order_marks", snapshot)
	_check("unchanged refusal does not restart bubble", timers == labels.get("_refusal_until"))
	labels.call("_update_order_marks", {"orders": []})
	_check("removed order clears bubble", (labels.get("_refusal_until") as Dictionary).is_empty())
	locale.set_language("en")


func _map_cluster_checks() -> void:
	var font: Font = load(MapLabels.FONT_PATH) as Font
	var rows: Array[Dictionary] = [
		{"agent_id": 1, "bits": 11, "state": "petition", "at": Vector2(100, 100)},
		{"agent_id": 2, "bits": 22, "state": "delay", "at": Vector2(100, 114)},
		{"agent_id": 3, "bits": 33, "state": "petition", "at": Vector2(100, 128)},
		{"agent_id": 4, "bits": 44, "state": "accept", "at": Vector2(400, 100)}]
	var groups: Array[Dictionary] = MapLabels.order_clusters(rows, font, 12)
	_check("overlapping glyph chain forms one mixed group", groups.size() == 2 and groups[0]["members"].size() == 3)
	_check("cluster counts retain every actual band", groups[0]["counts"] == {"petition": 2, "delay": 1} and str(groups[0]["text"]).contains("? 2") and str(groups[0]["text"]).contains("◷ 1"))
	_check("separate person retains individual glyph", groups[1]["text"] == "●" and groups[1]["members"][0]["agent_id"] == 4)
	var reversed: Array[Dictionary] = rows.duplicate()
	reversed.reverse()
	_check("cluster result independent of snapshot iteration", MapLabels.order_clusters(reversed, font, 12) == groups)
	var pair: Array[Dictionary] = [rows[0], rows[1]]
	var pair_box: Rect2 = MapLabels.order_clusters(pair, font, 12)[0]["box"]
	var glyph_box: Rect2 = MapLabels.label_rect(font, "?", Vector2.ZERO, 12)
	rows[2]["at"] = Vector2(pair_box.end.x + glyph_box.size.x * 0.5 - 1.0, 107)
	groups = MapLabels.order_clusters(rows, font, 12)
	_check("expanded count label absorbs its overlapping neighbour", groups.size() == 2 and groups[0]["members"].size() == 3)
	for i: int in rows.size():
		rows[i]["at"] = Vector2(100 + 100 * i, 100)
	groups = MapLabels.order_clusters(rows, font, 12)
	_check("separation restores all individual icons", groups.size() == rows.size() and groups.all(func(row: Dictionary) -> bool: return row["members"].size() == 1))
	_check("empty scene has no retained cluster", MapLabels.order_clusters([], font, 12).is_empty())


func _cluster_zoom_flow(snapshot: Dictionary) -> void:
	var rig: Node = _main.get_node("World3D/CameraRig")
	var labels: Node = _main.get_node("World3D/LabelLayer/Labels")
	var marks: Dictionary = MapLabels.order_marks(snapshot)
	var people: Dictionary = SimReads.read(_world, "get_agent_snapshot")
	var ids: PackedInt64Array = people.get("agent_ids", PackedInt64Array())
	var bits: PackedInt64Array = people.get("ids", PackedInt64Array())
	var xs: PackedInt32Array = people.get("xs", PackedInt32Array())
	var ys: PackedInt32Array = people.get("ys", PackedInt32Array())
	var centre: Vector2 = Vector2.ZERO
	for i: int in ids.size():
		centre += Vector2(xs[i], ys[i]) + Vector2(0.5, 0.5)
	rig.set_focus(centre / float(ids.size()))
	var far_singles: int = 0
	var evidence: Array[Dictionary] = []
	for zoom: float in [0.5, 4.0]:
		rig.set_legacy_zoom(zoom)
		for _i: int in 20: await process_frame
		var rows: Array[Dictionary] = []
		var seen: Dictionary = {}
		var singles: int = 0
		var clusters: int = 0
		var identities: bool = true
		var nonoverlap: bool = true
		for row: Dictionary in labels.drawn():
			if row.get("kind", "") not in ["order", "order_cluster"]: continue
			for prior: Dictionary in rows:
				nonoverlap = nonoverlap and not (row["box"] as Rect2).intersects(prior["box"] as Rect2)
			rows.append(row)
			singles += 1 if row["kind"] == "order" else 0
			clusters += 1 if row["kind"] == "order_cluster" else 0
			var counts: Dictionary = {}
			for member: Dictionary in row["members"]:
				var aid: int = int(member["agent_id"])
				var index: int = ids.find(aid)
				identities = identities and not seen.has(aid) and index >= 0 and int(member["bits"]) == bits[index] and str(member["state"]) == str(marks.get(aid, {}).get("state", ""))
				seen[aid] = true
				var state: String = str(member["state"])
				counts[state] = int(counts.get(state, 0)) + 1
			identities = identities and counts == row["counts"]
		_check("zoom %s counts each of thirty actual people exactly once" % zoom, identities and seen.size() == marks.size() and seen.size() == 30)
		_check("zoom %s badge rectangles do not overlap" % zoom, nonoverlap)
		if zoom < 1.0:
			far_singles = singles
			_check("far view merges the actual crowd", clusters > 0 and rows.size() < 30)
		else:
			_check("zoom in restores separated individual icons", singles > far_singles)
		await _shot("20-map-cluster-%s-ko" % ("far" if zoom < 1.0 else "near"))
		var projected: Array[Dictionary] = []
		for row: Dictionary in rows: projected.append_array(row["members"])
		var font: Font = load(MapLabels.FONT_PATH) as Font
		var px: int = int(MapLabels.ArtData.param("labels.order_font_px", 12))
		var started: int = Time.get_ticks_usec()
		for _sample: int in 100: MapLabels.order_clusters(projected, font, px)
		var cluster_mean_usec: float = float(Time.get_ticks_usec() - started) / 100.0
		evidence.append({"zoom": zoom, "single_badges": singles, "group_badges": clusters, "people": seen.size(), "nonoverlap": nonoverlap, "identities": identities, "drawn": rows,
			"cluster_timing": {"samples": 100, "visible_people": projected.size(), "mean_usec": cluster_mean_usec, "scope": "order_clusters only; not frame or simulation tick acceptance"}})
	var file: FileAccess = FileAccess.open(_out.path_join("map-clusters.json"), FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({"fixture": "paused controlled thirty-person actual admission; camera-only changes", "views": evidence}, "  "))
	await _co_located_count_flow(marks)
	rig.set_legacy_zoom(1.0)


func _co_located_count_flow(marks: Dictionary) -> void:
	# Presentation-only collision fixture: move drawn bodies, never their simulation positions.
	var people: Node = _main.get_node("World3D/People")
	var labels: Node = _main.get_node("World3D/LabelLayer/Labels")
	var rig: Node = _main.get_node("World3D/CameraRig")
	var before: Dictionary = SimReads.read(_world, "get_agent_snapshot").duplicate(true)
	var ids: PackedInt64Array = before.get("agent_ids", PackedInt64Array())
	var bits: PackedInt64Array = before.get("ids", PackedInt64Array())
	var selected: PackedInt64Array = ids.slice(0, 4)
	var selected_bits: PackedInt64Array = bits.slice(0, 4)
	_check("co-location fixture has four real marked people", selected.size() == 4 and Array(selected).all(func(aid: int) -> bool: return marks.has(aid)))
	if selected.size() != 4: return
	var prior_state: Dictionary = people.get("_state")
	var state: Dictionary = prior_state.duplicate(true)
	var prior_people: Dictionary = labels.get("_people")
	var prior_marks: Dictionary = labels.get("_order_marks")
	var prior_refusals: Dictionary = labels.get("_refusal_until")
	var people_processing: bool = people.is_processing()
	var labels_processing: bool = labels.is_processing()
	people.set_process(false)
	labels.set_process(false)
	var feet: Vector3 = state[int(selected[0])]["feet"]
	rig.set_focus(Vector2(feet.x, feet.z))
	rig.set_legacy_zoom(0.5)
	var transforms: Array[Dictionary] = []
	for i: int in selected.size():
		state[int(selected[i])]["feet"] = feet
		state[int(selected[i])]["h"] = 1.7
		for instance: Array in people.call("figure_instances", int(selected_bits[i])):
			var mesh: MultiMesh = instance[0]
			var index: int = int(instance[1])
			var prior: Transform3D = mesh.get_instance_transform(index)
			transforms.append({"mesh": mesh, "index": index, "transform": prior})
			var moved: Transform3D = prior
			moved.origin = feet
			mesh.set_instance_transform(index, moved)
	people.set("_state", state)
	labels.set("_people", {"ids": selected_bits, "agent_ids": selected})
	labels.set("_refusal_until", {})
	var font: Font = load(MapLabels.FONT_PATH) as Font
	for marked: int in [4, 2, 0]:
		var subset: Dictionary = {}
		for i: int in marked: subset[int(selected[i])] = marks[int(selected[i])]
		labels.set("_order_marks", subset)
		labels.queue_redraw()
		for _i: int in 3: await process_frame
		var counts: Array[Dictionary] = []
		var badges: Array[Dictionary] = []
		for row: Dictionary in labels.drawn():
			if row.get("kind", "") == "count": counts.append(row)
			if row.get("kind", "") in ["order", "order_cluster"]: badges.append(row)
		var label: String = "all-marked" if marked == 4 else ("mixed" if marked == 2 else "unmarked")
		_check("co-located %s retains exact badge membership" % label, badges.is_empty() if marked == 0 else badges.size() == 1 and badges[0]["members"].size() == marked)
		_check("co-located %s population count is useful, not redundant" % label, counts.is_empty() if marked == 4 else counts.size() == 1 and counts[0]["text"] == "4")
		var nonoverlap: bool = true
		for count: Dictionary in counts:
			var box: Rect2 = MapLabels.label_rect(font, str(count["text"]), count["at"], int(MapLabels.ArtData.param("labels.font_px", 24)))
			for badge: Dictionary in badges:
				nonoverlap = nonoverlap and not box.intersects(badge["box"] as Rect2)
		_check("co-located %s population count does not cover order badge" % label, nonoverlap)
		await _shot("21-map-colocated-%s-ko" % label)
	for item: Dictionary in transforms:
		(item["mesh"] as MultiMesh).set_instance_transform(int(item["index"]), item["transform"])
	people.set("_state", prior_state)
	labels.set("_people", prior_people)
	labels.set("_order_marks", prior_marks)
	labels.set("_refusal_until", prior_refusals)
	people.set_process(people_processing)
	labels.set_process(labels_processing)
	labels.queue_redraw()
	_check("co-location rendering leaves native people unchanged", SimReads.read(_world, "get_agent_snapshot") == before)


func _map_capture(agent_id: int, name: String) -> void:
	_panel.hide()
	_main.get_node("UI/AgentInspectorPanel").close()
	var people: Dictionary = SimReads.read(_world, "get_agent_snapshot")
	var ids: PackedInt64Array = people.get("agent_ids", PackedInt64Array())
	var index: int = ids.find(agent_id)
	_check("map person joins stable AgentId", index >= 0)
	if index < 0: return
	var xs: PackedInt32Array = people.get("xs", PackedInt32Array())
	var ys: PackedInt32Array = people.get("ys", PackedInt32Array())
	var rig: Node = _main.get_node("World3D/CameraRig")
	rig.set_focus(Vector2(xs[index], ys[index]) + Vector2(0.5, 0.5))
	rig.set_legacy_zoom(1.0)
	for _i: int in 20: await process_frame
	var labels: Node = _main.get_node("World3D/LabelLayer/Labels")
	var count: int = 0
	var selected_drawn: bool = false
	var entity_ids: PackedInt64Array = people.get("ids", PackedInt64Array())
	var expected: Dictionary = MapLabels.order_marks(SimReads.read(_world, "get_chieftain_orders"))
	for row: Dictionary in labels.drawn():
		if row.get("kind", "") in ["order", "order_cluster"]:
			count += 1
			for member: Dictionary in row.get("members", []):
				if int(member.get("agent_id", -1)) == agent_id:
					selected_drawn = int(member.get("bits", -1)) == entity_ids[index] and member.get("state", "") == expected.get(agent_id, {}).get("state", "")
	_check("real map renders actual order marks " + name, count > 0)
	_check("map mark uses selected person identity and actual band " + name, selected_drawn)
	if name.begins_with("12-map-refusal-"):
		var bubble: bool = false
		for row: Dictionary in labels.drawn():
			if row.get("kind", "") == "order_refusal":
				bubble = row.get("text", "") == Text.loc(root.get_node("Locale"), "M2_REFUSAL_BUBBLE")
		_check("localized real refusal bubble " + name, bubble)
	await _shot(name)


func _refusal_map_flow() -> void:
	for language: String in ["ko", "en"]:
		root.get_node("Locale").set_language(language)
		_check("load real refusal fixture " + language, bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_MAP_REFUSAL_FIXTURE")])))
		await process_frame
		_world.set_sim_speed(0.0)
		var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
		var marks: Dictionary = MapLabels.order_marks(snapshot)
		var person: int = -1
		for aid: int in marks:
			if marks[aid]["state"] == "refuse": person = aid
		_check("real refusal has no need hold " + language, person >= 0)
		if person < 0: return
		await _map_capture(person, "12-map-refusal-" + language)
		var labels: Node = _main.get_node("World3D/LabelLayer/Labels")
		_panel.open()
		await _shot("13-refusal-summary-" + language)
		_panel.hide()
		var until: float = float(labels.get("_presentation_seconds")) + 4.2
		while float(labels.get("_presentation_seconds")) < until: await process_frame
		var found: bool = false
		for row: Dictionary in labels.drawn():
			if row.get("kind", "") == "order_refusal": found = true
		_check("refusal bubble expires while paused " + language, not found)


func _return_flow() -> void:
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		_check("load controlled return fixture " + language, bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_RETURN_FIXTURE")])))
		await process_frame
		_world.set_sim_speed(0.0)
		var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
		_check("return survives absent order " + language, snapshot.get("orders", []).is_empty() and snapshot.get("returns", []).size() == 2)
		if snapshot.get("returns", []).size() != 2: return
		var trip: Dictionary = snapshot["returns"][1]
		var aid: int = int(trip["agent_id"])
		_check("return has no invented W " + language, not Text.person(locale, snapshot, aid).contains("W "))
		_check("return destination localized " + language, Text.person(locale, snapshot, aid).contains(locale.ltr("M2_RETURN_HOME").format(trip)))
		_check("return map state " + language, MapLabels.order_marks(snapshot).get(aid, {}).get("state", "") == "returning")
		var held: Dictionary = snapshot["returns"][0]
		_check("sleep pauses return on map " + language, MapLabels.order_marks(snapshot).get(int(held["agent_id"]), {}).get("state", "") == "on_hold")
		_check("sleep pause explained " + language, Text.person_reason(locale, snapshot, int(held["agent_id"])).contains(locale.ltr("M2_HOLD_SLEEP")))
		await _map_capture(aid, "14-return-map-" + language)
		_panel.open()
		await _shot("15-return-list-" + language)
		var person_button: Button = (_panel.get("_orders") as VBoxContainer).get_node_or_null("ReturnPerson%d" % aid)
		if person_button != null:
			person_button.pressed.emit()
		_check("return list opens exact person " + language, person_button != null and inspector.visible and int(inspector.get("_selected_person")) == aid)
		await process_frame
		var status: Label = inspector.get("_chieftain_status")
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(status)
		await _shot("16-return-person-" + language)
		_check("actual return card " + language, status.visible and KoreanText.raw(status.text).contains(locale.ltr("M2_RETURN_HOME").format(trip)))
		_check_person_reason(inspector, snapshot, aid, "return " + language)
		for _step: int in 60:
			SimReads.mutate(_world, "advance_ticks", [10])
			if Text.return_for(SimReads.read(_world, "get_chieftain_orders"), aid).is_empty(): break
		var arrived: Dictionary = SimReads.read(_world, "get_agent_snapshot")
		var ids: PackedInt64Array = arrived.get("agent_ids", PackedInt64Array())
		var at: int = ids.find(aid)
		var xs: PackedInt32Array = arrived.get("xs", PackedInt32Array())
		var ys: PackedInt32Array = arrived.get("ys", PackedInt32Array())
		_check("physical return ends at camp " + language, at >= 0 and absi(int(xs[at]) - int(trip["home_x"])) <= 1 and absi(int(ys[at]) - int(trip["home_y"])) <= 1 and Text.return_for(SimReads.read(_world, "get_chieftain_orders"), aid).is_empty())
		inspector.close()


func _escort_flow() -> void:
	_check("load controlled escort colony fixture", bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_ESCORT_FIXTURE")])))
	await process_frame
	_world.set_sim_speed(0.0)
	_panel.hide()
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	var selected: int = -1
	var order_id: int = -1
	var prediction: Dictionary = {}
	var before: Dictionary = {}
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			for remedy: Variant in row.get("remedies", []):
				if remedy.get("kind", "") == "escorts" and bool(remedy.get("available", false)):
					selected = int(row.get("agent_id", -1))
					order_id = int(order.get("id", -1))
					prediction = remedy.duplicate(true)
					before = row.duplicate(true)
	_check("actual escort remedy available", selected >= 0)
	if selected < 0:
		return
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	var actions: VBoxContainer = inspector.get("_chieftain_actions")
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		inspector.show_person(selected)
		for _i: int in 4: await process_frame
		var button: Button = _remedy_button(actions, "M2_REMEDY_ESCORTS")
		_check("escort button localized " + language, button != null)
		if button == null:
			return
		_check("escort prerequisites explained " + language, KoreanText.raw(button.tooltip_text) == locale.ltr("M2_ESCORT_NOTE"))
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(actions)
		await _shot("17-escort-action-" + language)
	locale.set_language("ko")
	inspector.show_person(selected)
	_remedy_button(actions, "M2_REMEDY_ESCORTS").pressed.emit()
	_check("escort request receipt visible", KoreanText.raw((inspector.get("_chieftain_result") as Label).text) == locale.ltr("M2_ESCORT_REQUESTED"))
	_check("escort repeat button removed", _remedy_button(actions, "M2_REMEDY_ESCORTS") == null)
	var log: Dictionary = _world.get_command_log(0)
	var kinds: PackedStringArray = log.get("kinds", PackedStringArray())
	var accepted: PackedByteArray = log.get("accepted", PackedByteArray())
	var index: int = kinds.find("OrderEscorts")
	_check("escort command logged accepted", index >= 0 and index < accepted.size() and accepted[index] == 1)
	_check("duplicate escort rejected", not bool(SimReads.mutate(_world, "cmd_order_escorts", [order_id, selected]).get("accepted", true)))
	await _shot("18-escort-rendezvous-ko")
	var actual: Dictionary = {}
	var ticks: int = 0
	for _step: int in 300:
		SimReads.mutate(_world, "advance_ticks", [1])
		ticks += 1
		snapshot = SimReads.read(_world, "get_chieftain_orders")
		for order: Variant in snapshot.get("orders", []):
			if int(order.get("id", -1)) != order_id:
				continue
			for row: Variant in order.get("decisions", []):
				if int(row.get("agent_id", -1)) == selected and bool(row.get("active", false)):
					actual = row.duplicate(true)
		if not actual.is_empty(): break
		await process_frame
	_check("escort actual work begins", not actual.is_empty())
	_check("escort predicted band matches actual decision", not actual.is_empty() and prediction.get("band", "missing prediction") == actual.get("band", "missing actual"))
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		inspector.show_person(selected)
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(inspector.get("_chieftain_status") as Control)
		await _shot("19-escort-working-" + language)
	var evidence: FileAccess = FileAccess.open(_out.path_join("escort-final.json"), FileAccess.WRITE)
	if evidence != null:
		evidence.store_string(JSON.stringify({"fixture": "controlled native colony with full systems; not natural owner play", "person": selected, "order": order_id, "before": before, "prediction": prediction, "actual": actual, "ticks_until_work": ticks}, "  "))


func _reassign_flow() -> void:
	_check("load controlled replacement colony", bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_REASSIGN_FIXTURE")])))
	await process_frame
	_world.set_sim_speed(0.0)
	_panel.hide()
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	var source: int = -1
	var order_id: int = -1
	var prediction: Dictionary = {}
	for order: Variant in snapshot.get("orders", []):
		for row: Variant in order.get("decisions", []):
			for remedy: Variant in row.get("remedies", []):
				if remedy.get("kind", "") == "pick_someone_else" and bool(remedy.get("available", false)):
					source = int(row.get("agent_id", -1))
					order_id = int(order.get("id", -1))
					prediction = remedy.duplicate(true)
	var replacement: int = int(prediction.get("replacement_id", -1))
	_check("replacement names different real person", source >= 0 and replacement >= 0 and source != replacement)
	if source < 0 or replacement < 0:
		return
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	var actions: VBoxContainer = inspector.get("_chieftain_actions")
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		inspector.show_person(source)
		for _i: int in 4: await process_frame
		var button: Button = _remedy_button(actions, "M2_REMEDY_REASSIGN", prediction)
		_check("replacement button exact identity " + language, button != null)
		if button == null: return
		_check("replacement forecast localized " + language, KoreanText.raw((inspector.get("_chieftain_status") as Label).text).contains(locale.ltr("M2_REMEDY_REASSIGN").format(prediction)))
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(actions)
		await _shot("20-replacement-action-" + language)
	locale.set_language("ko")
	inspector.show_person(source)
	_remedy_button(actions, "M2_REMEDY_REASSIGN", prediction).pressed.emit()
	_check("replacement receipt", KoreanText.raw((inspector.get("_chieftain_result") as Label).text) == locale.ltr("M2_REASSIGN_REQUESTED").format(prediction))
	_check("replacement button removed", _remedy_button(actions, "M2_REMEDY_REASSIGN", prediction) == null)
	snapshot = SimReads.read(_world, "get_chieftain_orders")
	_check("source historical reason", Text.person_reason(locale, snapshot, source).contains(str(replacement)))
	_check("source map refusal removed", not MapLabels.order_marks(snapshot).has(source))
	for order: Variant in snapshot.get("orders", []):
		if int(order.get("id", -1)) != order_id: continue
		var without_source: Dictionary = order.duplicate(true)
		without_source["decisions"] = order.get("decisions", []).filter(func(row: Dictionary) -> bool: return int(row.get("agent_id", -1)) != source)
		_check("replaced source excluded from response summary", ChiefPanel.feedback_summary(locale, order) == ChiefPanel.feedback_summary(locale, without_source))
	var log: Dictionary = _world.get_command_log(0)
	var kinds: PackedStringArray = log.get("kinds", PackedStringArray())
	var accepted: PackedByteArray = log.get("accepted", PackedByteArray())
	var index: int = kinds.find("OrderReassign")
	_check("replacement accepted command logged", index >= 0 and index < accepted.size() and accepted[index] == 1)
	_check("repeat replacement rejects", not bool(SimReads.mutate(_world, "cmd_order_reassign", [order_id, source, replacement]).get("accepted", true)))
	await _shot("21-replacement-source-ko")
	var actual: Dictionary = {}
	var ticks: int = 0
	for _step: int in 360:
		SimReads.mutate(_world, "advance_ticks", [1])
		ticks += 1
		snapshot = SimReads.read(_world, "get_chieftain_orders")
		for order: Variant in snapshot.get("orders", []):
			if int(order.get("id", -1)) != order_id: continue
			for row: Variant in order.get("decisions", []):
				if int(row.get("agent_id", -1)) == replacement and bool(row.get("active", false)):
					actual = row.duplicate(true)
		if not actual.is_empty(): break
		await process_frame
	_check("replacement actual job assigned", not actual.is_empty())
	_check("replacement predicted band matches actual", not actual.is_empty() and prediction.get("band", "prediction missing") == actual.get("band", "actual missing"))
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		inspector.show_person(replacement)
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(inspector.get("_chieftain_status") as Control)
		await _shot("22-replacement-working-" + language)
	var evidence: FileAccess = FileAccess.open(_out.path_join("replacement-final.json"), FileAccess.WRITE)
	if evidence != null:
		evidence.store_string(JSON.stringify({"fixture": "controlled full-system colony; not natural owner play", "source": source, "replacement": replacement, "order": order_id, "prediction": prediction, "actual": actual, "ticks_until_work": ticks}, "  "))


func _preassignment_flow() -> void:
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		_check("load controlled preassignment fixture " + language, bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_PREASSIGN_FIXTURE")])))
		await process_frame
		_world.set_sim_speed(0.0)
		var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
		var waiting: Array = snapshot.get("resident_holds", [])
		_check("six preassignment holds " + language, waiting.size() == 6)
		if waiting.size() != 6: return
		for row: Dictionary in waiting:
			_check("unassigned row has only observed facts " + language, row.size() == 2 and row.has("agent_id") and row.has("hold_reason"))
			_check("unassigned has no map will badge " + language, not MapLabels.order_marks(snapshot).has(int(row["agent_id"])))
		for order: Dictionary in snapshot.get("orders", []):
			_check("no invented decisions " + language, order.get("decisions", []).is_empty())
		_panel.open()
		for _i: int in 4: await process_frame
		var orders: VBoxContainer = _panel.get("_orders")
		var scroll: ScrollContainer = (_panel.get("_column") as VBoxContainer).get_parent()
		var selected: int = int(waiting[0]["agent_id"])
		var selected_button: Button
		for row: Dictionary in waiting:
			var aid: int = int(row["agent_id"])
			var button: Button = orders.get_node_or_null("WaitingPerson%d" % aid)
			_check("selectable preassignment row " + language, button != null)
			if button == null: return
			_check("waiting row fits panel " + language, button.size.x <= _panel.size.x)
			_check("waiting row has no W " + language, not button.text.contains("W ") and not button.text.contains("M2_"))
			if aid == selected: selected_button = button
		_check("waiting panel fits viewport " + language, root.get_visible_rect().encloses(_panel.get_global_rect()))
		scroll.ensure_control_visible(selected_button)
		await _shot("23-preassignment-list-" + language)
		selected_button.pressed.emit()
		await process_frame
		_check("waiting row selects exact person " + language, inspector.visible and int(inspector.get("_selected_person")) == selected)
		var status: Label = inspector.get("_chieftain_status")
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(status)
		await _shot("24-preassignment-person-" + language)
		var shown: String = KoreanText.raw(status.text)
		_check("waiting person observes hold only " + language, status.visible and shown == Text.waiting(locale, waiting[0]) and not shown.contains("W "))
		_check("waiting has no remedy buttons " + language, (inspector.get("_chieftain_actions") as VBoxContainer).get_child_count() == 0)
		_check_person_reason(inspector, snapshot, selected, "preassignment " + language)
		_check("load cleared preassignment fixture " + language, bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_PREASSIGN_CLEARED_FIXTURE")])))
		await process_frame
		_world.set_sim_speed(0.0)
		var cleared: Dictionary = SimReads.read(_world, "get_chieftain_orders")
		_check("cleared hold projection empty " + language, cleared.get("resident_holds", []).is_empty())
		_check("cleared person has no chieftain reason " + language, Text.person(locale, cleared, selected).is_empty() and Text.person_reason(locale, cleared, selected).is_empty())
		inspector.show_person(selected)
		for _i: int in 4: await process_frame
		_check("cleared inspector hides stale hold " + language, not status.visible and status.text.is_empty())
		_panel.open()
		await process_frame
		_check("cleared waiting row removed " + language, (_panel.get("_orders") as VBoxContainer).get_node_or_null("WaitingPerson%d" % selected) == null)
		inspector.close()


func _prefilter_flow() -> void:
	var inspector: Control = _main.get_node("UI/AgentInspectorPanel")
	var locale: Node = root.get_node("Locale")
	for language: String in ["ko", "en"]:
		locale.set_language(language)
		_check("load blocked assignment fixture " + language, bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_PREFILTER_FIXTURE")])))
		await process_frame
		_world.set_sim_speed(0.0)
		var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
		var blocked: Array[Dictionary] = []
		for order: Dictionary in snapshot.get("orders", []):
			for row: Dictionary in order.get("prefilters", []):
				_check("prefilter has no invented W " + language, row.size() == 2 and row.has("agent_id") and row.has("reason"))
				_check("prefilter observes supported cause " + language, str(row.get("reason", "")) in ["path", "knowledge"])
				blocked.append({"order": int(order["id"]), "row": row})
		_check("physical blockers present " + language, not blocked.is_empty())
		if blocked.is_empty(): return
		_panel.open()
		for _i: int in 4: await process_frame
		var orders: VBoxContainer = _panel.get("_orders")
		var scroll: ScrollContainer = (_panel.get("_column") as VBoxContainer).get_parent()
		var selected: int = int(blocked[0]["row"]["agent_id"])
		var selected_button: Button
		for entry: Dictionary in blocked:
			var aid: int = int(entry["row"]["agent_id"])
			var button: Button = orders.get_node_or_null("BlockedPerson%d_%d" % [int(entry["order"]), aid])
			_check("blocked row selectable " + language, button != null)
			if button == null: return
			_check("blocked row fits panel " + language, button.size.x <= _panel.size.x)
			_check("blocked row localized without W " + language, not button.text.contains("W ") and not button.text.contains("M2_"))
			_check("blocked resident is not a refusal mark " + language, not MapLabels.order_marks(snapshot).has(aid))
			if aid == selected and selected_button == null: selected_button = button
		_check("blocked panel fits viewport " + language, root.get_visible_rect().encloses(_panel.get_global_rect()))
		scroll.ensure_control_visible(selected_button)
		await _shot("25-prefilter-list-" + language)
		selected_button.pressed.emit()
		await process_frame
		_check("blocked row selects exact resident " + language, inspector.visible and int(inspector.get("_selected_person")) == selected)
		var status: Label = inspector.get("_chieftain_status")
		(inspector.get("_scroll") as ScrollContainer).ensure_control_visible(status)
		await _shot("26-prefilter-person-" + language)
		_check("blocked person observes reason without W " + language, status.visible and KoreanText.raw(status.text) == Text.prefilters_for(locale, snapshot, selected) and not status.text.contains("W "))
		_check("blocked person has no will remedies " + language, (inspector.get("_chieftain_actions") as VBoxContainer).get_child_count() == 0)
		_check_person_reason(inspector, snapshot, selected, "prefilter " + language)
		_check("load cleared blocker fixture " + language, bool(SimReads.mutate(_world, "load_world", [OS.get_environment("M2_PREFILTER_CLEARED_FIXTURE")])))
		await process_frame
		_world.set_sim_speed(0.0)
		var cleared: Dictionary = SimReads.read(_world, "get_chieftain_orders")
		_check("cleared blocker no stale person text " + language, Text.prefilters_for(locale, cleared, selected).is_empty())
		_panel.open()
		for _i: int in 4: await process_frame
		for entry: Dictionary in blocked:
			_check("cleared blocker row removed " + language, (_panel.get("_orders") as VBoxContainer).get_node_or_null("BlockedPerson%d_%d" % [int(entry["order"]), int(entry["row"]["agent_id"])]) == null)
		inspector.close()
