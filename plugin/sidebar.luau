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
-- A key of the sidebar's own moved the cursor: the row it moves to takes the focus when the model names it. (A command does
-- not: it leaves the focus where it is.)
local want_focus = false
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
				ui_ref.send(full_key(i), "focused", row.id)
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
	if model.cursor ~= shown_cursor and not model.empty then
		shown_cursor = model.cursor
		for i, r in ipairs(shown) do
			if r.id == model.cursor then
				ui.scroll_into_view(full_key(i), "nearest")
				if want_focus then
					ui.focus(full_key(i))
				end
			end
		end
	end
	-- The window half answers each key with a model, so the first model after a key is its answer: the request ends there.
	want_focus = false
end

-- The sidebar's own keys, claimed while focus is inside it (a mount cannot take focus from outside, so the commands are the
-- way in; these are for when focus is there already).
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
			want_focus = true
			ui.send(BOX, "key", ev.value)
		end
		if view then
			view.event(ui, ev)
		end
	end,
}
