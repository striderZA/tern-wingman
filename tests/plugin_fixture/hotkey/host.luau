-- The fixture's host half for the sidebar hotkey case: one repo with two tasks, so next and previous both move the cursor.
local DATA = {
	repos = {
		{ repo = "fixture", tasks = {
			{ id = "1", title = "First task", wingman = { key = "todo", text = "to do" }, attention = 0 },
			{ id = "2", title = "Second task", wingman = { key = "working", text = "working" }, attention = 0 },
		} },
	},
}
tern.block.define("board", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({ tern.ui.text("Wingman fixture") }) }
	end,
})

tern.on("message", function(ev, _cx)
	if ev.data.op == "sidebar" then
		return { rev = "fixture-hotkey/1", data = DATA }
	end
end)

-- The panel block the manifest declares. Not exercised by this case.
tern.block.define("panel", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({ tern.ui.text("Wingman panel fixture") }) }
	end,
	title = function(_state)
		return "Wingman"
	end,
})
