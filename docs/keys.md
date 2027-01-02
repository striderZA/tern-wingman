# Keys

Every key of the board, with the name `board.keys` knows it by. `?` on the board shows the same list with your own chords. This table is made from `crates/flow/src/board/keys.rs`; the descriptions are short, see [board.md](board.md#keys) for the main ones.

## Moving a key

`board.keys` takes `name=chord` pairs separated by commas:

```
tern-wingman set board.keys "chatMessage=ctrl+g, menu=f1"
tern-wingman unset board.keys
```

A chord is a key (a letter, `f1` to `f12`, `up`, `enter`, `space`, …) after `ctrl`, `alt` or `shift`, joined by `+`. The board applies these rules when it reads the list; a pair that breaks one is left out and the key keeps its own chord:

1. the name must be one in the table below (names are not case sensitive);
2. `newline` is the text box's own key and cannot be moved;
3. a plain character with no `ctrl` or `alt` is refused, because it would be typed into the text box (the exception is `menu`, `talk`, `sayYes` and `sayNo`, which are typed characters already);
4. two keys cannot share a chord, and a chord that is already another key's built-in chord needs that key moved too. The chord Tern uses to open the board, and its keymap prefix when that shortcut is a prefix chord, are not available either; the plugin's default `Ctrl+Alt+W` stays unavailable unless Tern's settings bind it to something else.

`tern-wingman set board.keys` refuses a value that breaks one of these rules with the reason and changes nothing. A value edited into the config by hand that breaks one is left out (the key keeps its own chord), and `tern-wingman show` lists it under "Your keys not counted". The active overrides are shown by `show` in the `board.keys` row and by `?` on the board.

| Name | Built-in | Does | Movable |
|---|---|---|---|
| `up` | `↑`, `up` | move up | yes |
| `down` | `↓`, `down` | move down | yes |
| `fold` | `←`, `left` | fold a heading; on a task, go to its heading | yes |
| `unfold` | `→`, `right` | unfold a heading | yes |
| `pageUp` | `pgup`, `pageUp` | a page up | yes |
| `pageDown` | `pgdn`, `pageDown` | a page down | yes |
| `filter` | `tab`, `shift+tab` | next / previous filter | yes |
| `enter` | `enter`, `return` | send what you typed; fold or unfold a heading | yes |
| `newline` | `shift+enter` | new line in the text box | no |
| `talk` | `space` | talk to the row's agent; again, back to the Coordinator | yes |
| `back` | `esc`, `escape` | back one step | yes |
| `menu` | `?` | the key menu | yes |
| `sayYes` | `y`, `shift+y` | answer yes to a question | yes |
| `sayNo` | `n`, `shift+n` | answer no to a question | yes |
| `yes` | `ctrl+l` | yes: approve, keep an attempt, retry | yes |
| `sendBack` | `ctrl+r` | send what went wrong back to the agent | yes |
| `nextAttempt` | `ctrl+n` | next attempt in the task panel | yes |
| `delegate` | `ctrl+s` | put an agent on the task | yes |
| `stop` | `ctrl+x` | stop the agent | yes |
| `archive` | `ctrl+a` | archive or restore | yes |
| `pin` | `ctrl+p` | pin or unpin | yes |
| `openLink` | `ctrl+d` | open its report or pull request | yes |
| `settings` | `ctrl+e` | the task's settings | yes |
| `putBack` | `ctrl+u` | put a setting back (in the settings page) | yes |
| `undo` | `ctrl+z` | undo | yes |
| `find` | `ctrl+f` | find | yes |
| `free` | `ctrl+k` | end a remote view that holds the board at another size | yes |
| `close` | `ctrl+c` | close the board (twice) | yes |
| `chatMessage` | `alt+c` | the chat's latest message | yes |
| `chatScrollUp` | `alt+k` | scroll the chat message up | yes |
| `chatScrollDown` | `alt+j` | scroll the chat message down | yes |
| `side` | `alt+p` | side panel | yes |
| `panel` | `alt+t` | the whole task | yes |
| `archiveView` | `alt+a` | the archive | yes |
| `byRepo` | `alt+s` | group by status or by repo | yes |
| `allDone` | `alt+d` | show or hide done tasks | yes |
| `open` | `alt+o` | go into the row's agent tab | yes |

The Tern-level shortcuts (`Ctrl+Alt+W`, `Ctrl+Alt+A`, `Ctrl+Alt+E`, `Ctrl+Alt+K`, `Ctrl+Alt+N`, `Ctrl+Alt+M`, `Ctrl+Alt+H`, `Ctrl+Alt+O`, `Ctrl+Alt+I`) belong to the plugin, not to this table; see [board.md](board.md#tern-shortcuts).
