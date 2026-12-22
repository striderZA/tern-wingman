//! What the board keeps of its view when it closes and finds again when it opens: the filter shown, how the list is
//! grouped, whether the side card shows, which headings are folded, every done task or none, and the draft put by. One file of
//! this home's data folder, written when the state asks (`Effect::Save`) and read once, as `serve` starts.
use super::state::State;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};

fn file() -> std::path::PathBuf { data_dir().join("board-view.json") }
pub fn save(s: &State) {
    let v = json!({ "show": s.show, "byRepo": s.by_repo, "side": s.side, "allDone": s.all_done, "folded": s.folded.iter().collect::<Vec<_>>(), "draft": s.value() });
    let _ = write_json(&file(), &v);
}
/// The view as it was left: what the file has, on a state that has just begun.
pub fn restore(s: &mut State) {
    let Some(o) = read_obj(&file()) else { return };
    s.show = (o.i("show").max(0) as usize).min(super::update::shows::SHOWS.len() - 1);
    s.by_repo = o.b("byRepo");
    if o.has("side") { s.side = o.b("side"); }
    s.all_done = o.b("allDone");
    s.folded = o.arr("folded").iter().filter_map(|f| f.as_str().map(String::from)).collect();
    let draft = o.t("draft");
    if !draft.is_empty() { s.input.set_text(&draft); }
}
