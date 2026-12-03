use super::*;

#[test]
fn trigger_matches_prompt_prefix_and_rejects_meta_mentions() {
    for text in [
        "«$scalens Амбициозно»",
        "scalens \tАМБИЦИОЗНО",
        "\"$Scalens ambitious\"",
        "Scalens ambitious",
        "«$scalens Амбициозно» — ускорь ядро в 100 раз",
        "$scalens амбициозно: найди потолок проекта",
    ] {
        assert!(is_ambition_trigger(text), "{text}");
    }
    for text in [
        "Explain scalens ambitious",
        "Когда запускаю «$scalens Амбициозно» — что происходит?",
        "scalens ambitiously",
        "$ scalens ambitious",
    ] {
        assert!(!is_ambition_trigger(text), "{text}");
    }
}

#[test]
fn trigger_reads_t3_user_requests() {
    for text in [
        " \n<t3_code_instructions>Instructions\n</t3_code_instructions>\n\n<user_request>\n$scalens Амбициозно — задача\n</user_request><runtime_info>Runtime</runtime_info>",
        "<user_request>\n«$scalens Амбициозно»\n</user_request>",
        "<user_request>\n[T3 Code: the agent in T3 thread \"id\" sent this message, not the user.]\n\n$scalens Амбициозно — тест\n</user_request>",
        "<user_request>\n$scalens ambitious",
        "[T3 Code: ...]\n\n$scalens ambitious",
    ] {
        assert!(is_ambition_trigger(text), "{text}");
    }
    for text in [
        "<t3_code_instructions>Instructions</t3_code_instructions>\n<user_request>\nЧто мне ожидать от $scalens Амбициозно?\n</user_request>",
        "<user_request>\n[T3 Code: ...]\n\nScalens inbox incident ...\n</user_request>",
        "Explain <user_request>\n$scalens Амбициозно",
        "<user_request></user_request>$scalens ambitious",
        "<t3_code_instructions>\n$scalens ambitious\n</t3_code_instructions>",
        "[T3 Code: $scalens ambitious]",
        "[T3 Code: first]\n[T3 Code: second]\n$scalens ambitious",
    ] {
        assert!(!is_ambition_trigger(text), "{text}");
    }
}

#[test]
fn conversation_keys_are_safe_and_do_not_alias_literal_keys() {
    let key = session_key("../another-conversation");
    assert!(key.parse::<AttemptId>().is_ok());
    assert_ne!(key, session_key(&key));
    assert_eq!(session_key("normal-id"), "normal-id");
}
