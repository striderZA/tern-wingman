-- The fixture's host half: answers the window half's `sidebar` request with one repo holding one task that has no open pane.
-- The real host half (plugin/host.luau) runs `tern-wingman serve`; this stub runs nothing, so the click path is the only thing tested.
local DATA = {
	repos = {
		{ repo = "fixture", tasks = { { id = "1", title = "No pane yet", wingman = { key = "todo", text = "to do" }, attention = 0 } } },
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
		return { rev = "fixture-nopane/1", data = DATA }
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
