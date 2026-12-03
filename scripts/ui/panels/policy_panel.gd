# policy_panel.gd (UI/PolicyPanel, created by hud_topbar.gd beside itself): PLAY0a forecast and village policy.
# Forecast (get_ui_facts food_chain, same physical food summary the steward plans with): food days at today's
#   consumption incl. spoilage, days to winter, winter reserve need/missing, the projected shortfall day, firewood days,
#   sick count. Policy levers (each a logged, replayable player command): winter reserve days (auto or 0-30), migrant
#   acceptance (auto / always / never / only while food lasts N days), five domain priorities (1 first .. 5 last).
#   A lever set by the player shows "player order (day n)", the why-chain of every steward act that follows it.
# Opened by the HUD "Policy" button and by the food_forecast alert (jump target "forecast"); polls 2x a second while open.
# Bridge methods: via SimReads.read get_ui_facts, get_policy; via SimReads.mutate cmd_set_reserve_policy,
#   cmd_set_migrant_policy, cmd_set_domain_priority; signal world_reset.
extends Control

const ArtUI = preload("res://scripts/ui/panels/art_ui.gd")
# Review fix Q4: a right-side drawer no wider than 30 % of the screen, below the top bar.
const DRAWER_WIDTH: float = 0.3
const DRAWER_TOP: float = 64.0
const DOMAIN_KEYS: Array[String] = ["PLAY0_DOMAIN_FOOD", "PLAY0_DOMAIN_BUILDING", "PLAY0_DOMAIN_CRAFT", "PLAY0_DOMAIN_TRADE", "PLAY0_DOMAIN_DEFENCE"]
const MIGRANT_FOOD_DAYS: Array[int] = [3, 5, 10]
const MUTED: Color = Color("c8b89a")
const TEXT: Color = Color("f2e6c8")
const ACCENT: Color = Color("e8c46e")
const WARN: Color = Color("f07060")
const TICKS_PER_DAY: int = 1440

var _world_sim: Node = null
var _locale: Node = null
var _panel: PanelContainer
var _title: Label
var _forecast_title: Label
var _lines: Array[Label] = []
var _short: Label
var _policy_title: Label
var _reserve_label: Label
var _reserve: OptionButton
var _reserve_note: Label
var _migrant_label: Label
var _migrants: OptionButton
var _migrant_note: Label
var _priority_label: Label
var _domains: Array[OptionButton] = []
var _domain_labels: Array[Label] = []
var _close: Button
var _rain: Button  # FRAME1 F3: the god's Rain
var _omen: Button  # FRAME1 F3: the god's Omen
var _poll: float = 0.0
var _syncing: bool = false


func _ready() -> void:
	_world_sim = get_node_or_null("/root/Main/WorldSim")
	_locale = get_node_or_null("/root/Locale")
	if _world_sim != null:
		_world_sim.connect("world_reset", func() -> void: visible = false)
	if _locale != null:
		_locale.connect("language_changed", func(_l: String) -> void: _relabel())
	visible = false
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_panel = ArtUI.panel(self, Rect2())
	_panel.clip_contents = true
	get_viewport().size_changed.connect(_place)
	_place()
	_panel.name = "Dialog"
	_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	var column: VBoxContainer = VBoxContainer.new()
	column.add_theme_constant_override("separation", 6)
	_panel.add_child(column)
	_title = _label(column, ACCENT)
	_title.theme_type_variation = &"Heading"
	_forecast_title = _label(column, ACCENT)
	for i: int in 5:
		_lines.append(_label(column, TEXT))
	_short = _label(column, WARN)
	_policy_title = _label(column, ACCENT)
	var reserve_row: HBoxContainer = _row(column)
	_reserve_label = _label(reserve_row, MUTED)
	_reserve = OptionButton.new()
	_reserve.name = "Reserve"
	_reserve.item_selected.connect(_on_reserve)
	reserve_row.add_child(_reserve)
	_reserve_note = _label(reserve_row, ACCENT)
	var migrant_row: HBoxContainer = _row(column)
	_migrant_label = _label(migrant_row, MUTED)
	_migrants = OptionButton.new()
	_migrants.name = "Migrants"
	_migrants.item_selected.connect(_on_migrants)
	migrant_row.add_child(_migrants)
	_migrant_note = _label(migrant_row, ACCENT)
	_priority_label = _label(column, MUTED)
	var grid: GridContainer = GridContainer.new()
	grid.columns = 5
	column.add_child(grid)
	for i: int in DOMAIN_KEYS.size():
		var cell: VBoxContainer = VBoxContainer.new()
		grid.add_child(cell)
		_domain_labels.append(_label(cell, TEXT))
		var option: OptionButton = OptionButton.new()
		option.name = "Domain%d" % i
		for level: int in range(1, 6):
			option.add_item(str(level), level)
		option.item_selected.connect(_on_domain.bind(i))
		cell.add_child(option)
		_domains.append(option)
	_rain = Button.new()
	_rain.name = "DivineRain"
	_rain.pressed.connect(func() -> void:
		SimReads.mutate(_world_sim, "cmd_divine_rain", [])
		_refresh())
	column.add_child(_rain)
	_omen = Button.new()
	_omen.name = "DivineOmen"
	_omen.pressed.connect(func() -> void:
		SimReads.mutate(_world_sim, "cmd_divine_omen", [])
		_refresh())
	column.add_child(_omen)
	_close = Button.new()
	_close.name = "Close"
	_close.pressed.connect(func() -> void: visible = false)
	column.add_child(_close)
	_relabel()


func _place() -> void:
	var view: Vector2 = get_viewport_rect().size
	var width: float = floorf(view.x * DRAWER_WIDTH)
	position = Vector2.ZERO
	_panel.custom_minimum_size = Vector2(width, 0)
	_panel.size = Vector2(width, 0)
	_panel.position = Vector2(view.x - width, DRAWER_TOP)


func open() -> void:
	visible = true
	_refresh()


func toggle_visible() -> void:
	if visible:
		visible = false
	else:
		open()


func _process(delta: float) -> void:
	if not visible:
		return
	_poll -= delta
	if _poll <= 0.0:
		_poll = 0.5
		_refresh()


func _unhandled_key_input(event: InputEvent) -> void:
	if visible and event.is_action_pressed("ui_cancel"):
		visible = false
		get_viewport().set_input_as_handled()


func _relabel() -> void:
	_title.text = _tr("PLAY0_POLICY_TITLE")
	_forecast_title.text = _tr("PLAY0_FORECAST_TITLE")
	_policy_title.text = _tr("PLAY0_POLICY_LEVERS")
	_reserve_label.text = _tr("PLAY0_RESERVE_LABEL")
	_migrant_label.text = _tr("PLAY0_MIGRANTS_LABEL")
	_priority_label.text = _tr("PLAY0_PRIORITY_LABEL")
	_close.text = _tr("PLAY0_CLOSE")
	_rain.text = _tr("FRAME1_GOD_RAIN")
	_rain.tooltip_text = _tr("FRAME1_GOD_RAIN_TIP")
	_omen.text = _tr("FRAME1_GOD_OMEN")
	_omen.tooltip_text = _tr("FRAME1_GOD_OMEN_TIP")
	for i: int in DOMAIN_KEYS.size():
		_domain_labels[i].text = _tr(DOMAIN_KEYS[i])
	_syncing = true
	_reserve.clear()
	_reserve.add_item(_tr("PLAY0_AUTO"), 0)
	for days: int in range(0, 31):
		_reserve.add_item(str(days), days + 1)
	_migrants.clear()
	_migrants.add_item(_tr("PLAY0_MIGRANTS_AUTO"), 0)
	_migrants.add_item(_tr("PLAY0_MIGRANTS_ALWAYS"), 1)
	_migrants.add_item(_tr("PLAY0_MIGRANTS_NEVER"), 2)
	for days: int in MIGRANT_FOOD_DAYS:
		_migrants.add_item(_tr("PLAY0_MIGRANTS_FOOD").format({"days": days}), 100 + days)
	_syncing = false
	if visible:
		_refresh()


func _refresh() -> void:
	if _world_sim == null:
		return
	var food: Dictionary = SimReads.read(_world_sim, "get_ui_facts").get("food_chain", {})
	var policy: Dictionary = SimReads.read(_world_sim, "get_policy")
	_show_forecast(food)
	_show_policy(policy)


func _show_forecast(food: Dictionary) -> void:
	if not bool(food.get("found", false)) or not food.has("food_days"):
		for line: Label in _lines:
			line.text = ""
		_short.text = _tr("PLAY0_FC_NONE")
		return
	_lines[0].text = _tr("PLAY0_FC_FOOD_DAYS").format({"days": int(food["food_days"]), "spoil": int(food["spoil_units"])})
	var winter_in: int = int(food.get("winter_in", 0))
	_lines[1].text = _tr("PLAY0_FC_IN_WINTER") if winter_in == 0 else _tr("PLAY0_FC_WINTER_IN").format({"days": winter_in})
	_lines[2].text = _tr("PLAY0_FC_RESERVE").format({"days": int(food["reserve_days"]), "need": int(food["reserve_need_units"]), "missing": int(food["reserve_missing_units"])})
	var wood: int = int(food.get("firewood_days", -1))
	_lines[3].text = _tr("PLAY0_FC_FIREWOOD_NONE") if wood < 0 else _tr("PLAY0_FC_FIREWOOD").format({"days": wood})
	_lines[4].text = _tr("PLAY0_FC_SICK").format({"count": int(food["sick"])})
	# Review fix Q2: warn on the gap left after the steward's expected harvest; the raw stores-only day stays visible.
	var short_in: int = int(food.get("short_in", -1))
	var warn_in: int = int(food.get("warn_in", -1))
	var warn: bool = bool(food.get("short", false))
	if warn:
		_short.text = _tr("PLAY0_FC_SHORT").format({"days": warn_in})
	elif warn_in >= 0 or short_in >= 0:
		_short.text = _tr("PLAY0_FC_COVERED").format({"days": short_in if short_in >= 0 else warn_in})
	else:
		_short.text = _tr("PLAY0_FC_OK")
	_short.add_theme_color_override("font_color", WARN if warn else Color("8ee07a"))


func _show_policy(policy: Dictionary) -> void:
	if policy.is_empty():
		return
	_syncing = true
	var days: int = int(policy.get("reserve_days", -1))
	_reserve.select(_reserve.get_item_index(0 if days < 0 else days + 1))
	_reserve.set_item_text(0, _tr("PLAY0_AUTO_FMT").format({"days": int(policy.get("reserve_auto_days", 0))}))
	_reserve_note.text = _order_note(int(policy.get("reserve_set_tick", -1)))
	var mode: int = int(policy.get("migrant_mode", 0))
	var id: int = 100 + int(policy.get("migrant_days", 0)) if mode == 3 else mode
	if _migrants.get_item_index(id) < 0:
		_migrants.add_item(_tr("PLAY0_MIGRANTS_FOOD").format({"days": int(policy.get("migrant_days", 0))}), id)
	_migrants.select(_migrants.get_item_index(id))
	_migrant_note.text = _order_note(int(policy.get("migrants_set_tick", -1)))
	var levels: PackedInt32Array = policy.get("domains", PackedInt32Array())
	for i: int in mini(levels.size(), _domains.size()):
		_domains[i].select(_domains[i].get_item_index(levels[i]))
	_syncing = false


## The why-chain label of a lever the player set: "플레이어 지시(○일)".
func _order_note(tick: int) -> String:
	return "" if tick < 0 else _tr("PLAY0_PLAYER_ORDER").format({"day": floori(float(tick) / TICKS_PER_DAY) + 1})


func _on_reserve(index: int) -> void:
	if _syncing:
		return
	var id: int = _reserve.get_item_id(index)
	SimReads.mutate(_world_sim, "cmd_set_reserve_policy", [-1 if id == 0 else id - 1])
	_refresh()


func _on_migrants(index: int) -> void:
	if _syncing:
		return
	var id: int = _migrants.get_item_id(index)
	SimReads.mutate(_world_sim, "cmd_set_migrant_policy", [3 if id >= 100 else id, id - 100 if id >= 100 else 0])
	_refresh()


func _on_domain(index: int, domain: int) -> void:
	if _syncing:
		return
	SimReads.mutate(_world_sim, "cmd_set_domain_priority", [domain, _domains[domain].get_item_id(index)])
	_refresh()


func _tr(key: String) -> String:
	return str(_locale.call("ltr", key)) if _locale != null else key


func _label(parent: Control, colour: Color) -> Label:
	var label: Label = Label.new()
	label.add_theme_color_override("font_color", colour)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(label)
	return label


func _row(parent: Control) -> HBoxContainer:
	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	parent.add_child(row)
	return row
