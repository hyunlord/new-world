# settings_panel.gd: interface preferences backed by settings.cfg, not simulation saves.
# SimReads: reset_world, get_chieftain_orders, cmd_set_chieftain_mode. Preferences remain separate from world saves.
extends PanelContainer

signal defence_toggled(on: bool)
## M-LOOP: "집사가 더 많이" toggle (cmd_set_steward_extended).
signal extended_toggled(on: bool)
var _defence: CheckButton
var _extended: CheckButton

const Catalog = preload("res://scripts/ui/mux/controls_catalog.gd")
const Tooltips = preload("res://scripts/ui/panels/panel_tooltips.gd")
const Store = preload("res://scripts/ui/mux/settings_store.gd")
const THEME = preload("res://assets/ui/worldsim_theme.tres")
const BOOLEAN_KEYS: Dictionary = {"edge_pan": "MUX_SETTING_EDGE_PAN", "invert_pan": "MUX_SETTING_INVERT_PAN", "helper_on": "MUX_SETTING_HELPER", "steward_default": "MUX_SETTING_STEWARD"}
var _store: Store
var _checks: Dictionary = {}
var _title: Label
var _scale_label: Label
var _scale: OptionButton
var _note: Label
var _error: Label
var _close: Button
var _preferences: VBoxContainer
var _new_colony: VBoxContainer
var _new_button: Button
var _new_seed_label: Label
var _new_seed: SpinBox
var _new_mode: CheckButton
var _new_mode_note: Label
var _new_confirm: CheckButton
var _new_warning: Label
var _new_start: Button
var _new_cancel: Button
var _new_error_key: String = ""
var _fitting: bool = false

func _ready() -> void:
	theme = THEME
	var backdrop: StyleBoxFlat = get_theme_stylebox("panel").duplicate()
	backdrop.bg_color.a = 1.0
	add_theme_stylebox_override("panel", backdrop)
	mouse_filter = Control.MOUSE_FILTER_STOP
	custom_minimum_size = Vector2(560, 0)
	var column: VBoxContainer = VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	add_child(column)
	var row: HBoxContainer = HBoxContainer.new()
	column.add_child(row)
	_title = Label.new()
	_title.theme_type_variation = &"Heading"
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(_title)
	_close = Button.new()
	_close.pressed.connect(hide)
	row.add_child(_close)
	_preferences = VBoxContainer.new()
	_preferences.add_theme_constant_override("separation", 12)
	column.add_child(_preferences)
	for key: String in BOOLEAN_KEYS:
		var check: CheckButton = CheckButton.new()
		check.name = key
		check.toggled.connect(_toggle_setting.bind(key))
		_preferences.add_child(check)
		_checks[key] = check
		Tooltips.attach(check, "", str(BOOLEAN_KEYS[key]))
	_defence = CheckButton.new()
	_defence.name = "StewardDefence"
	_defence.toggled.connect(func(on: bool) -> void: defence_toggled.emit(on))
	_preferences.add_child(_defence)
	# M-LOOP: "집사가 더 많이" toggle (off by default; enables rules 4+6).
	_extended = CheckButton.new()
	_extended.name = "StewardExtended"
	_extended.toggled.connect(func(on: bool) -> void: extended_toggled.emit(on))
	_preferences.add_child(_extended)
	var scale_row: HBoxContainer = HBoxContainer.new()
	_preferences.add_child(scale_row)
	_scale_label = Label.new()
	_scale_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scale_row.add_child(_scale_label)
	_scale = OptionButton.new()
	_scale.name = "UIScale"
	# M-LOOP §1.2a: text scale 0.85/1.0/1.15/1.25 (was 1.0/1.25/1.5).
	for factor: float in [0.85, 1.0, 1.15, 1.25]:
		_scale.add_item("%s×" % factor)
	_scale.item_selected.connect(_scale_selected)
	scale_row.add_child(_scale)
	Tooltips.attach(_scale, "", "MUX_SETTING_UI_SCALE")
	_note = Label.new()
	_note.custom_minimum_size.x = 520
	_note.autowrap_mode = TextServer.AUTOWRAP_WORD
	_preferences.add_child(_note)
	_build_new_colony(column)
	_error = Label.new()
	_error.autowrap_mode = TextServer.AUTOWRAP_WORD
	column.add_child(_error)
	var locale: Node = get_node_or_null("/root/Locale")
	if locale != null:
		locale.connect("language_changed", _refresh.unbind(1))
	if _store == null:
		setup(Store.new())
	minimum_size_changed.connect(center_in_viewport)
	_refresh()
	hide()

func setup(store: Store) -> void:
	if _store != null and _store.is_connected("changed", _store_changed):
		_store.disconnect("changed", _store_changed)
	_store = store
	_store.changed.connect(_store_changed)
	_refresh()

func toggle_panel() -> void:
	visible = not visible
	if visible:
		_cancel_new_colony()
		center_in_viewport()

func center_in_viewport() -> void:
	if _fitting:
		return
	_fitting = true
	reset_size()
	position = ((get_viewport_rect().size - size * scale) * 0.5).max(Vector2(8, 8))
	_fitting = false

func _toggle_setting(enabled: bool, key: String) -> void:
	_store.set_value(key, enabled)

func _scale_selected(index: int) -> void:
	var factors: Array[float] = [0.85, 1.0, 1.15, 1.25]
	_store.set_value("ui_scale", factors[index])

func _store_changed(_key: String, _value: Variant) -> void:
	_refresh()

func _refresh() -> void:
	if _title == null or _store == null:
		return
	_title.text = _loc("M2_NEW_COLONY" if _new_colony.visible else "MUX_SETTINGS_TITLE")
	_close.text = _loc("MUX_CLOSE")
	_close.tooltip_text = "Esc"
	_scale_label.text = _loc("MUX_SETTING_UI_SCALE")
	_defence.text = _loc("MUX_STEWARD_DEFENCE")
	_defence.tooltip_text = _loc("MUX_STEWARD_DEFENCE_TIP")
	if _extended != null:
		_extended.text = _loc("LOOP_STEWARD_EXTENDED")
		_extended.tooltip_text = _loc("LOOP_STEWARD_EXTENDED_TIP")
	_note.text = _loc("MUX_SETTING_STEWARD_NOTE")
	for key: String in BOOLEAN_KEYS:
		var check: CheckButton = _checks[key]
		check.text = _loc(str(BOOLEAN_KEYS[key]))
		check.set_pressed_no_signal(bool(_store.value(key)))
	var factors: Array[float] = [0.85, 1.0, 1.15, 1.25]
	_scale.select(factors.find(float(_store.value("ui_scale"))))
	_new_button.text = _loc("M2_NEW_COLONY")
	_new_seed_label.text = _loc("M2_NEW_SEED")
	_new_mode.text = _loc("M2_NEW_CHIEFTAIN")
	_new_mode_note.text = _loc("M2_NEW_CHIEFTAIN_NOTE" if _new_mode.button_pressed else "M2_NEW_AUTONOMOUS_NOTE")
	_new_warning.text = _loc("M2_NEW_WARNING")
	_new_confirm.text = _loc("M2_NEW_CONFIRM")
	_new_start.text = _loc("M2_NEW_START")
	_new_cancel.text = _loc("UI_ORDER_CANCEL")
	_error.text = _loc(_new_error_key) if not _new_error_key.is_empty() else (_loc("MUX_SETTINGS_SAVE_FAILED") if _store.last_error != OK else "")

func _unhandled_key_input(event: InputEvent) -> void:
	if visible and event is InputEventKey and event.pressed and not event.is_echo() and event.keycode == KEY_ESCAPE:
		hide()
		get_viewport().set_input_as_handled()

static func _loc(key: String) -> String:
	return Catalog._text(key, Callable())

func set_defence_state(on: bool) -> void:
	if _defence != null:
		_defence.set_pressed_no_signal(on)


## M-LOOP: set the "집사가 더 많이" toggle state from the steward read.
func set_extended_state(on: bool) -> void:
	if _extended != null:
		_extended.set_pressed_no_signal(on)


func _build_new_colony(column: VBoxContainer) -> void:
	_new_button = Button.new()
	_new_button.name = "NewColonyButton"
	_new_button.pressed.connect(_open_new_colony)
	_preferences.add_child(_new_button)
	_new_colony = VBoxContainer.new()
	_new_colony.add_theme_constant_override("separation", 12)
	column.add_child(_new_colony)
	_new_seed_label = Label.new()
	_new_colony.add_child(_new_seed_label)
	_new_seed = SpinBox.new()
	_new_seed.name = "NewColonySeed"
	_new_seed.min_value = 0
	_new_seed.max_value = 2147483647
	_new_seed.step = 1
	_new_colony.add_child(_new_seed)
	_new_mode = CheckButton.new()
	_new_mode.name = "NewColonyChieftain"
	_new_mode.set_pressed_no_signal(true)
	_new_mode.toggled.connect(func(_on: bool) -> void: _refresh())
	_new_colony.add_child(_new_mode)
	_new_mode_note = Label.new()
	_new_mode_note.custom_minimum_size.x = 520
	_new_mode_note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_new_colony.add_child(_new_mode_note)
	_new_warning = Label.new()
	_new_warning.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_new_colony.add_child(_new_warning)
	_new_confirm = CheckButton.new()
	_new_confirm.name = "NewColonyConfirm"
	_new_confirm.toggled.connect(func(on: bool) -> void: _new_start.disabled = not on)
	_new_colony.add_child(_new_confirm)
	var buttons := HBoxContainer.new()
	_new_colony.add_child(buttons)
	_new_cancel = Button.new()
	_new_cancel.pressed.connect(_cancel_new_colony)
	buttons.add_child(_new_cancel)
	_new_start = Button.new()
	_new_start.name = "NewColonyStart"
	_new_start.disabled = true
	_new_start.pressed.connect(_start_new_colony)
	buttons.add_child(_new_start)
	_new_colony.hide()

func _open_new_colony() -> void:
	_new_error_key = ""
	_new_seed.value = 0
	_new_mode.set_pressed_no_signal(true)
	_new_confirm.set_pressed_no_signal(false)
	_new_start.disabled = true
	_preferences.hide()
	_new_colony.show()
	_refresh()
	center_in_viewport.call_deferred()

func _cancel_new_colony() -> void:
	_new_error_key = ""
	_new_confirm.set_pressed_no_signal(false)
	_new_start.disabled = true
	_new_colony.hide()
	_preferences.show()
	_refresh()
	center_in_viewport.call_deferred()

func _start_new_colony() -> void:
	if not _new_colony.visible or not _new_confirm.button_pressed:
		return
	var world: Node = get_node_or_null("/root/Main/WorldSim")
	if world == null:
		return
	_new_seed.apply()
	var chieftain: bool = _new_mode.button_pressed
	if not bool(SimReads.mutate(world, "reset_world", [int(_new_seed.value)])):
		_new_error_key = "M2_NEW_FAILED"
		_refresh()
		return
	var actual: Dictionary = SimReads.read(world, "get_chieftain_orders")
	if bool(actual.get("enabled", false)) != chieftain:
		var result: Variant = SimReads.mutate(world, "cmd_set_chieftain_mode", [chieftain])
		if result is not Dictionary or not bool(result.get("accepted", false)):
			_new_error_key = "M2_NEW_MODE_FAILED"
			_new_confirm.set_pressed_no_signal(false)
			_new_start.disabled = true
			_refresh()
			return
	_cancel_new_colony()
	hide()
