//! A provider error the board does not know by its code: told apart by its words alone, as passing (tried again) or
//! one waiting cannot fix (a missing model, a login). The conversations' own readers are the excluded agent kinds.
use tw_flow::agents::provider_error::provider_error;

#[test]
fn a_provider_error_without_a_known_code_is_told_apart_by_its_words_alone() {
    let p = provider_error("boom", "server_overloaded", 0); assert_eq!((p.passing, p.reason.as_str(), p.auth), (true, "provider is overloaded", false));
    assert!(!provider_error("stream closed", "usage_limit_exceeded", 0).passing);
    assert!(!provider_error("You've hit your session limit · resets 3pm", "rate_limit", 429).passing);
    assert!(!provider_error("something odd happened", "", 0).passing);
    for (code, status) in [("rate_limit", 429), ("other", 0), ("", 0)] { let p = provider_error("Rate limit reached. Please try again in 2 seconds.", code, status); assert_eq!((p.passing, p.reason.as_str()), (true, "model is rate limited")); }
    assert!(provider_error("Rate limit reached for gpt-6.1 on requests per min.", "", 429).passing);
    assert!(!provider_error("Claude usage limit reached. Your limit will reset at 3pm.", "rate_limit", 429).passing);
    assert!(!provider_error("Weekly limit reached", "", 0).passing);
}
