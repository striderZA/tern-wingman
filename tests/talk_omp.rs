//! A saved omp conversation is read as its words alone: what was said to it and what it said back, never a tool call, a
//! tool's result or an entry that is no message; a stopped turn says so; a paste is read as what was pasted.
use serde_json::json;
use tw_flow::agents::talk::{can_read_talk, talk_of, Said, STOPPED};

#[test]
fn a_saved_omp_conversation_is_read_as_its_words_alone() {
    let dir = std::env::temp_dir().join(format!("tw-talk-omp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("2026_s1.jsonl");
    let line = |v: serde_json::Value| v.to_string();
    let rows = [
        json!({ "type": "title", "title": "x" }),
        json!({ "type": "message", "timestamp": 1000, "message": { "role": "user", "content": [{ "type": "text", "text": "fix the login" }] } }),
        json!({ "type": "message", "timestamp": 2000, "message": { "role": "assistant", "content": [{ "type": "thinking", "thinking": "hm" }, { "type": "toolCall", "name": "read" }], "stopReason": "toolUse" } }),
        json!({ "type": "message", "timestamp": 3000, "message": { "role": "toolResult", "content": [{ "type": "text", "text": "file contents" }] } }),
        json!({ "type": "message", "timestamp": 4000, "message": { "role": "assistant", "content": [{ "type": "text", "text": "Added proj/1." }], "stopReason": "stop" } }),
        json!({ "type": "custom", "timestamp": 4500 }),
        json!({ "type": "message", "timestamp": 5000, "message": { "role": "user", "content": "<pasted_content>a long paste</pasted_content>" } }),
        json!({ "type": "message", "timestamp": 6000, "message": { "role": "assistant", "content": [], "stopReason": "aborted" } }),
    ];
    std::fs::write(&file, rows.iter().map(|r| format!("{}\n", line(r.clone()))).collect::<String>()).unwrap();
    assert!(can_read_talk("omp") && !can_read_talk("claude"));
    let said = talk_of("omp", Some(&file), "", &dir, 12).expect("readable");
    assert_eq!(said, vec![
        Said { you: true, text: "fix the login".into(), at: 1000 },
        Said { you: false, text: "Added proj/1.".into(), at: 4000 },
        Said { you: true, text: "a long paste".into(), at: 5000 },
        Said { you: false, text: STOPPED.into(), at: 6000 },
    ]);
    assert_eq!(talk_of("omp", Some(&file), "", &dir, 2).unwrap().len(), 2, "the last ones");
    assert!(talk_of("omp", None, "no-such-session", &dir, 12).is_none(), "nothing saved yet");
    let _ = std::fs::remove_dir_all(&dir);
}
