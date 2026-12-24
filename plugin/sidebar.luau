-- The repo sidebar's view: the window half mounts it in Tern's sidebar and sends its model: the rows to show (repos, tasks,
-- agents, with their words and live omp state), and the row the cursor is on. The window half owns the rows, the folds and the
-- cursor, and runs each action; this bundle only draws the model and forwards what the user does. A click on a row, a row taking
-- the focus (a Tab into the sidebar), or one of its keys while focus is in the sidebar, goes back as an event. A row is a button,
-- so it can take focus.
local kit = tern.kit

-- The keyed box that holds the rows. The sidebar's keys are claimed on it, and its events are sent from it.
local BOX = "rows"

local view = nil
local ui_ref = nil
-- Where the focus is: `inside` while a row has it, and `focus_row` names that row. A cursor move while the focus is inside the
-- sidebar (a key, or a command from a chord) moves the focus to the cursor's row too, so the focus ring and the cursor agree.
-- A cursor move from outside the sidebar leaves the focus where it is.
local inside = false
local focus_row = nil
-- The rows of the model as they show, by their place: a click handler reads the row that is there when it runs.
local shown = {}
local shown_cursor = nil

local function full_key(idx)
	return BOX .. "/row:" .. idx
end

-- A row's handlers. Focus landing on a row (a Tab, a click, the window's own focus) makes it the cursor, so the sidebar's keys
-- act on the row that has the focus; a click folds or opens it as before.
local function row_on(i)
	return {
		focusin = function()
			local row = shown[i]
			if row then
				inside = true
				focus_row = row.id
				ui_ref.send(full_key(i), "focused", row.id)
			end
		end,
		focusout = function()
			local row = shown[i]
			if row and focus_row == row.id then
				focus_row = nil
				inside = false
			end
		end,
		click = function()
			local row = shown[i]
			if row then
				ui_ref.send(full_key(i), "row", row.id)
			end
		end,
	}
end

local function render(ui, model)
	view = view or kit.view()
	view.render(ui, "", nil, function(root)
		local box = kit.el(root, BOX, "div", { class = "wm-rows" })
		if model.empty then
			kit.el(box, "idle", "div", { class = "wm-idle", text = "No tasks yet." })
			return
		end
		for i, r in ipairs(model.rows) do
			local cur = r.id == model.cursor and " wm-cursor" or ""
			local on = row_on(i)
			if r.kind == "repo" then
				kit.el(box, "row:" .. i, "button", { class = "wm-repo" .. cur, text = r.text, on = on })
			elseif r.kind == "task" then
				local node = kit.el(box, "row:" .. i, "button", { class = "wm-task" .. cur, on = on })
				kit.el(node, "title", "div", { class = "wm-task-title", text = r.title })
				kit.el(node, "wingman", "div", { class = "wm-wingman wm-st-" .. r.wingman.key, text = "Wingman: " .. r.wingman.text })
			else
				local open = r.pane and " wm-open" or ""
				local text = r.role .. (r.pane and "" or " (tab not open yet)")
				kit.el(box, "row:" .. i, "button", { class = "wm-agent" .. open .. cur, text = text, on = on })
				kit.el(box, "row:" .. i .. "-omp", "div", { class = "wm-omp wm-omp-" .. r.omp, text = r.words })
			end
		end
		kit.el(box, "hint", "div", {
			class = "wm-hint",
			text = "Ctrl+Alt+M/H row · O fold · I open · N needs you",
		})
	end)
end

-- Applies the model: the rows, and the cursor scrolled into sight when it moved (the keys and commands move it).
local function apply(ui, model)
	ui_ref = ui
	shown = model.rows or {}
	render(ui, model)
	-- A row that left the model (a fold, a task gone) takes the focus with it. Its focusout may not arrive, so forget it here.
	if focus_row then
		local present = false
		for _, r in ipairs(shown) do
			if r.id == focus_row then
				present = true
			end
		end
		if not present then
			focus_row = nil
			inside = false
		end
	end
	if model.cursor ~= shown_cursor and not model.empty then
		shown_cursor = model.cursor
		for i, r in ipairs(shown) do
			if r.id == model.cursor then
				ui.scroll_into_view(full_key(i), "nearest")
				if inside and focus_row ~= r.id then
					focus_row = r.id
					ui.focus(full_key(i))
				end
			end
		end
	end
end

-- The sidebar's own keys, claimed while focus is inside it. Focus enters the sidebar from Tern's own fields (a Tab from the
-- "Filter tabs" field reaches the rows), and the commands and chords move the cursor, so the keys work from there.
local function bind_keys(ui)
	local bindings = {
		{ "down", "next", "Next row" },
		{ "up", "prev", "Previous row" },
		{ "right", "right", "Unfold repo" },
		{ "left", "left", "Fold repo" },
		{ "enter", "open", "Open row or fold repo" },
		{ "n", "attention", "Next task that needs you" },
	}
	for _, b in ipairs(bindings) do
		ui.shortcut(BOX, b[1], b[2], { label = b[3], category = "Wingman sidebar" })
	end
end

return {
	mount = function(ui, model)
		apply(ui, model)
		bind_keys(ui)
	end,
	update = function(ui, model)
		apply(ui, model)
	end,
	event = function(ui, ev)
		if ev.ev == "shortcut" then
			ui.send(BOX, "key", ev.value)
		end
		if view then
			view.event(ui, ev)
		end
	end,
}
