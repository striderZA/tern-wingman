-- The fixture's host half for the panel case: defines the `board` and `panel` blocks the manifest declares, so the window half's
-- opener can open the panel. The real host half (plugin/host.luau) also runs `tern-wingman serve`; this stub runs nothing.
tern.block.define("board", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({ tern.ui.text("Wingman fixture") }) }
	end,
})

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

tern.on("message", function(ev, _cx)
	if ev.data.op == "sidebar" then
		return { rev = "fixture-show/1", data = { repos = {} } }
	end
end)
