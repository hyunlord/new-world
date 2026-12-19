# Player-owned orders, map placement and stored will decisions.
# SimReads: get_chieftain_orders, get_content_catalog, get_building_snapshot,
# cmd_set_chieftain_mode, cmd_order_food_stock. Map commands use OrderTool.
extends PanelContainer

const Text = preload("res://scripts/ui/chieftain_text.gd")
const EconomyText = preload("res://scripts/ui/economy_text.gd")
const Names = preload("res://scripts/ui/person_names.gd")
var _world: Node
var _locale: Node
var _column: VBoxContainer
var _mode: CheckButton
var _days: SpinBox
var _food_workers: SpinBox
var _priority: SpinBox
var _builders: SpinBox
var _zone_workers: SpinBox
var _zone_days: SpinBox
var _stock: SpinBox
var _templates: OptionButton
var _resources: OptionButton
var _orders: VBoxContainer
var _result: Label
var _last_result: Dictionary = {}
var _labels: Array[Array] = []
var _elapsed: float = 0.0
var _signature: String = ""

func _ready() -> void:
	theme = preload("res://assets/ui/worldsim_theme.tres")
	var backdrop: StyleBoxFlat = get_theme_stylebox("panel").duplicate()
	backdrop.bg_color.a = 1.0
	add_theme_stylebox_override("panel", backdrop)
	custom_minimum_size = Vector2(760, 840)
	mouse_filter = Control.MOUSE_FILTER_STOP
	_world = get_node("/root/Main/WorldSim")
	_locale = get_node("/root/Locale")
	_column = VBoxContainer.new()
	_column.add_theme_constant_override("separation", 8)
	var body := ScrollContainer.new()
	body.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	add_child(body)
	_column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	body.add_child(_column)
	var heading := HBoxContainer.new()
	_column.add_child(heading)
	_label(heading, "M2_TITLE").size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_button(heading, "UI_CLOSE", hide)
	_mode = CheckButton.new()
	_column.add_child(_mode)
	_labels.append([_mode, "M2_MODE"])
	_mode.toggled.connect(_set_mode)
	_label(_column, "M2_FOOD")
	var food := HBoxContainer.new()
	_column.add_child(food)
	_days = _spin(food, "M2_DAYS", 2, 12, 6)
	_food_workers = _spin(food, "M2_MIN_WORKERS", 0, 10, 2)
	_button(food, "M2_SET", _order_food)
	_column.add_child(HSeparator.new())
	_label(_column, "M2_BUILD")
	_templates = OptionButton.new()
	_column.add_child(_templates)
	var build := HBoxContainer.new()
	_column.add_child(build)
	_priority = _spin(build, "M2_PRIORITY", 1, 3, 1)
	_builders = _spin(build, "M2_MAX_WORKERS", 1, 8, 4)
	_button(build, "M2_PLACE", _order_build)
	_column.add_child(HSeparator.new())
	_label(_column, "M2_ZONE")
	_resources = OptionButton.new()
	_column.add_child(_resources)
	var zone := HBoxContainer.new()
	_column.add_child(zone)
	_zone_workers = _spin(zone, "M2_WORKERS", 1, 6, 3)
	_zone_days = _spin(zone, "M2_DAYS", 1, 4, 2)
	_stock = _spin(zone, "M2_STOCK", 0, 99999, 0)
	_button(zone, "M2_DRAW", _order_zone)
	_label(_column, "M2_RETURN_HINT")
	_result = _label(_column, "")
	_column.add_child(HSeparator.new())
	_label(_column, "M2_ACTIVE_ORDERS")
	var scroll := ScrollContainer.new()
	scroll.custom_minimum_size.y = 200
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_column.add_child(scroll)
	_orders = VBoxContainer.new()
	_orders.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_orders)
	_locale.connect("language_changed", _localize)
	_world.connect("world_reset", _reset)
	_localize("")
	hide()

func _label(parent: Node, key: String) -> Label:
	var label := Label.new()
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	parent.add_child(label)
	if not key.is_empty():
		_labels.append([label, key])
	return label

func _button(parent: Node, key: String, action: Callable) -> Button:
	var button := Button.new()
	parent.add_child(button)
	_labels.append([button, key])
	button.pressed.connect(action)
	return button

func _spin(parent: Node, key: String, low: int, high: int, initial: int) -> SpinBox:
	var column := VBoxContainer.new()
	parent.add_child(column)
	_label(column, key)
	var spin := SpinBox.new()
	spin.min_value = low
	spin.max_value = high
	spin.value = initial
	spin.custom_minimum_size.x = 140
	column.add_child(spin)
	return spin

func _localize(_language: String) -> void:
	for pair: Array in _labels:
		pair[0].text = Text.loc(_locale, str(pair[1]))
	_signature = ""
	_render_result()
	if visible:
		_choices()
		_refresh()

func toggle_visible() -> void:
	if visible:
		hide()
	else:
		open()

func open() -> void:
	_choices()
	_refresh()
	position = (get_viewport_rect().size - custom_minimum_size) * 0.5
	show()

func _reset() -> void:
	_signature = ""
	_last_result = {}
	_result.text = ""
	hide()

func _choices() -> void:
	_templates.clear()
	_resources.clear()
	var catalog: Dictionary = SimReads.read(_world, "get_content_catalog")
	var building: Dictionary = SimReads.read(_world, "get_building_snapshot")
	for raw: Variant in building.get("template_options", []):
		if raw is not Dictionary or not bool(raw.get("known", false)):
			continue
		for row: Variant in catalog.get("buildings", []):
			if row is Dictionary and row.get("id") == raw.get("id") and bool(row.get("connected", false)):
				var title: String = Text.loc(_locale, str(row.get("name_key", "UI_UNKNOWN")))
				var station: String = str(raw.get("station", ""))
				if not station.is_empty():
					title += " · " + EconomyText.building(_locale, EconomyText.build_code(station))
				_templates.add_item(title)
				_templates.set_item_metadata(_templates.item_count - 1, {"row": row, "station": station})
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	for id: Variant in snapshot.get("resources", []):
		_resources.add_item(EconomyText.item(_locale, EconomyText.item_code(str(id))))
		_resources.set_item_metadata(_resources.item_count - 1, str(id))

func _set_mode(enabled: bool) -> void:
	_show_result(SimReads.mutate(_world, "cmd_set_chieftain_mode", [enabled]))

func _order_food() -> void:
	_show_result(SimReads.mutate(_world, "cmd_order_food_stock", [int(_days.value), int(_food_workers.value)]))

func _order_build() -> void:
	if _templates.selected < 0:
		return
	var selected: Dictionary = _templates.get_item_metadata(_templates.selected)
	get_node("/root/Main/ColonyView/OrderTool").set_chieftain_template(selected["row"], selected["station"], int(_priority.value), int(_builders.value))
	hide()

func _order_zone() -> void:
	if _resources.selected < 0:
		return
	get_node("/root/Main/ColonyView/OrderTool").set_chieftain_zone(str(_resources.get_item_metadata(_resources.selected)), int(_zone_workers.value), int(_zone_days.value), int(_stock.value))
	hide()

func _show_result(raw: Variant) -> void:
	if raw is Dictionary:
		_last_result = raw.duplicate()
		_render_result()
	_signature = ""
	_refresh()

func _process(delta: float) -> void:
	if not visible:
		return
	_elapsed += delta
	if _elapsed >= 0.5:
		_elapsed = 0.0
		_refresh()

func _refresh() -> void:
	var snapshot: Dictionary = SimReads.read(_world, "get_chieftain_orders")
	_mode.set_pressed_no_signal(bool(snapshot.get("enabled", false)))
	var signature: String = JSON.stringify([snapshot.get("tick", 0), snapshot.get("orders", []), snapshot.get("returns", []), snapshot.get("resident_holds", [])])
	if signature == _signature:
		return
	_signature = signature
	for child: Node in _orders.get_children():
		_orders.remove_child(child)
		child.queue_free()
	if snapshot.get("orders", []).is_empty() and snapshot.get("returns", []).is_empty() and snapshot.get("resident_holds", []).is_empty():
		_label(_orders, "").text = Text.loc(_locale, "M2_NO_ORDERS")
	for trip: Variant in snapshot.get("returns", []):
		if trip is not Dictionary:
			continue
		var person := Button.new()
		var id: int = int(trip.get("agent_id", -1))
		person.name = "ReturnPerson%d" % id
		person.text = Names.display_name(id, str(_locale.get("_current_lang"))) + "\n" + Text.returning(_locale, trip)
		person.alignment = HORIZONTAL_ALIGNMENT_LEFT
		person.pressed.connect(_inspect.bind(id))
		_orders.add_child(person)
	for raw: Variant in snapshot.get("orders", []):
		if raw is not Dictionary:
			continue
		var title: String = "%s #%s" % [Text.family(_locale, str(raw.get("family", ""))), raw.get("id", 0)]
		title += " · " + Text.order_status(_locale, raw)
		var units: Dictionary = {"pieces": "M2_PROGRESS_PIECES", "food_units": "M2_PROGRESS_FOOD", "ticks": "M2_PROGRESS_TICKS"}
		title += " · %s/%s %s" % [raw.get("progress_done", 0), raw.get("progress_total", 0), Text.loc(_locale, str(units.get(str(raw.get("progress_kind", "")), "UI_UNKNOWN")))]
		_label(_orders, "").text = title
		var parameters: Dictionary = raw.duplicate()
		parameters["resource"] = EconomyText.item(_locale, EconomyText.item_code(str(raw.get("resource", "")))) if raw.has("resource") else ""
		_label(_orders, "").text = Text.parameters(_locale, parameters)
		if str(raw.get("status", "")) in ["active", "building"]:
			_label(_orders, "").text = feedback_summary(_locale, raw)
		if raw.get("decisions", []).is_empty():
			_label(_orders, "").text = Text.loc(_locale, "M2_NOT_EVALUATED")
		for blocked: Variant in raw.get("prefilters", []):
			if blocked is not Dictionary:
				continue
			var person := Button.new()
			var id: int = int(blocked.get("agent_id", -1))
			person.name = "BlockedPerson%d_%d" % [int(raw.get("id", -1)), id]
			person.text = Names.display_name(id, str(_locale.get("_current_lang"))) + "\n" + Text.impossible(_locale, blocked)
			person.alignment = HORIZONTAL_ALIGNMENT_LEFT
			person.pressed.connect(_inspect.bind(id))
			_orders.add_child(person)
		for decision: Variant in raw.get("decisions", []):
			if decision is not Dictionary:
				continue
			var person := Button.new()
			var id: int = int(decision.get("agent_id", -1))
			person.text = Names.display_name(id, str(_locale.get("_current_lang"))) + " · " + Text.decision(_locale, decision, false, int(snapshot.get("tick", 0)))
			person.alignment = HORIZONTAL_ALIGNMENT_LEFT
			person.pressed.connect(_inspect.bind(id))
			_orders.add_child(person)
		_orders.add_child(HSeparator.new())
	if not snapshot.get("resident_holds", []).is_empty():
		_label(_orders, "").text = Text.loc(_locale, "M2_WAITING_ASSIGNMENT")
		for row: Variant in snapshot.get("resident_holds", []):
			if row is not Dictionary:
				continue
			var person := Button.new()
			var id: int = int(row.get("agent_id", -1))
			person.name = "WaitingPerson%d" % id
			person.text = Names.display_name(id, str(_locale.get("_current_lang"))) + "\n" + Text.waiting(_locale, row)
			person.alignment = HORIZONTAL_ALIGNMENT_LEFT
			person.pressed.connect(_inspect.bind(id))
			_orders.add_child(person)

static func feedback_summary(locale: Node, order: Dictionary) -> String:
	var counts: Dictionary = {"accept": 0, "delay": 0, "petition": 0, "refuse": 0, "hold": 0}
	var refusal_terms: Dictionary = {}
	var assigned: int = 0
	for row: Variant in order.get("decisions", []):
		if row is not Dictionary or int(row.get("reassigned_to", -1)) >= 0:
			continue
		if bool(row.get("active", false)):
			assigned += 1
		if not str(row.get("hold_reason", "")).is_empty() or bool(row.get("rest_pending", false)):
			counts["hold"] += 1
			continue
		var band: String = str(row.get("band", ""))
		if not Text.BANDS.has(band):
			continue
		counts[band] += 1
		if band == "refuse":
			var negative: Dictionary = {}
			for term: Variant in row.get("terms", []):
				if term is Dictionary and int(term.get("value_milli", 0)) < int(negative.get("value_milli", 0)):
					negative = term
			if not negative.is_empty():
				var reason: String = str(negative.get("term", ""))
				refusal_terms[reason] = int(refusal_terms.get(reason, 0)) + 1
	var staffing_key: String = "M2_SUMMARY_REQUESTED"
	var requested: int = int(order.get("workers", 0))
	match str(order.get("family", "")):
		"build":
			staffing_key = "M2_SUMMARY_CAP"
			requested = int(order.get("max_workers", 0))
		"food_stock":
			staffing_key = "M2_SUMMARY_MIN"
			requested = int(order.get("min_workers", 0))
	var summary: String = Text.loc(locale, staffing_key).format({"count": requested, "assigned": assigned})
	var parts := PackedStringArray()
	var dominant: String = ""
	var reasons: Array = refusal_terms.keys()
	reasons.sort()
	for reason: String in reasons:
		if int(refusal_terms[reason]) > int(refusal_terms.get(dominant, 0)):
			dominant = reason
	for band: String in ["accept", "delay", "petition", "refuse", "hold"]:
		if int(counts[band]) == 0:
			continue
		var key: String = "M2_SUMMARY_HOLD" if band == "hold" else str(Text.BANDS[band])
		var part: String = "%s %s" % [counts[band], Text.loc(locale, key)]
		if band == "refuse" and not dominant.is_empty():
			part += " (%s)" % Text.loc(locale, str(Text.TERMS.get(dominant, "UI_UNKNOWN")))
		parts.append(part)
	if not parts.is_empty():
		summary += "\n" + Text.loc(locale, "M2_SUMMARY_DECISIONS").format({"counts": ", ".join(parts)})
	return summary

func _inspect(id: int) -> void:
	hide()
	get_node("/root/Main/UI/AgentInspectorPanel").show_person(id)

func _unhandled_input(event: InputEvent) -> void:
	if visible and event is InputEventKey and event.pressed and event.keycode == KEY_ESCAPE:
		hide()
		get_viewport().set_input_as_handled()

func _render_result() -> void:
	if _result == null:
		return
	_result.text = ""
	if not _last_result.is_empty():
		_result.text = Text.loc(_locale, "M2_ACCEPTED") if bool(_last_result.get("accepted", false)) else EconomyText.reason(_locale, str(_last_result.get("reason", "nothing")))
