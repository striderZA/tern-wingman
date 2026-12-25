-- The fixture's host half for the focus case: one task whose agent is pane 1, which the scenario opens.
local DATA = {
	repos = {
		{ repo = "fixture", tasks = { { id = "1", title = "Pane was closed", wingman = { key = "todo", text = "to do" }, attention = 0, focus = 99 } } },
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
		return { rev = "fixture-stale/1", data = DATA }
	end
end)

-- The panel block the manifest declares (the opener's target). Not exercised by this case.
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
