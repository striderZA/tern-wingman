-- The fixture's host half for the settings command: no tasks; the command only reads home.txt and opens the settings file.
tern.block.define("board", {
	font = "sans",
	init = function(_cx, _args, _saved) end,
	view = function(_state, _cx)
		return { main = tern.ui.col({ tern.ui.text("Wingman fixture") }) }
	end,
})

tern.on("message", function(ev, _cx)
	if ev.data.op == "sidebar" then
		return { rev = "fixture-settings/1", data = { repos = {} } }
	end
end)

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
