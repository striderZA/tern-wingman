-- The fixture's host half: defines the `board` and `panel` blocks the manifest declares. The board block is the command's
-- target: it opens one when none is open and focuses it when one already is. The panel is not exercised by this case. The
-- real host half (plugin/host.luau) also runs `tern-wingman serve`; this stub runs nothing.
tern.block.define("board", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({ tern.ui.text("Wingman board fixture") }) }
	end,
	title = function(_state)
		return "Wingman board"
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
		return { rev = "fixture-board/1", data = { repos = {} } }
	end
end)
