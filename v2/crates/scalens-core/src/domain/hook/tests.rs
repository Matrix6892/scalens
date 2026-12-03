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
        "$ scalens амбициозно",
        "$scalens, амбициозно",
        "«$scalens» — амбициозно",
        " — , : [ @ scalens ] amb!",
        "$scalens: amb",
        "/scalens-amb",
        "$scalens_amp",
        "$scalens-amb",
        "$scalens:amb",
        "$scalens/amb",
        "$scalens.amb",
        "$scalensamb",
        "scalensambitious",
        "scalensамбициозно",
        "scalens_амбициозно",
        "scalens-амбициозно",
        "скаленс-амб",
        "скаленсамбициозно",
    ] {
        assert!(is_ambition_trigger(text), "{text}");
    }
    for text in [
        "Explain scalens ambitious",
        "Что мне ожидать от использования $scalens Амбициозно",
        "Когда запускаю «$scalens Амбициозно» — что происходит?",
        "«$scalens ambitious» ?",
        "/scalens-ambitious?",
        "$scalens",
        "$scalens status",
        "$scalens inbox list",
        "$scalens admit",
        "scalens help",
        "scalens review this PR",
        "scales and balances",
        "scenes",
        "scans",
        "ambulance service",
        "amp up the volume",
        "scalens ambulance",
        "scalens amplify the signal",
        "scalens ramp",
        "scalens ambit2",
        "scalens ambitionless",
        "somewhat ambitious",
        "scalens 123 ambiguous",
        "scalens ambiguous",
    ] {
        assert!(!is_ambition_trigger(text), "{text}");
    }
}

#[test]
fn trigger_recognizes_installed_alias_names() {
    for alias in ["scalens_amb", "scalens_ambitious", "scalens-ambitious"] {
        for sigil in ["", "$", "/"] {
            let text = format!("{sigil}{alias}");
            assert!(is_ambition_trigger(&text), "{text}");
        }
    }
}

#[test]
fn trigger_recognizes_mixed_scripts_and_keyboard_layouts() {
    for text in [
        "scаlens аmбициозно",
        "sсаlеns ambициозно",
        "scalенс амбitious",
        "ысфдуты фьишешщгы",
        "$ЫСФДУТЫ_ФЬИ",
        "ысфдуты ambitious",
        "$scalens fv,bwbjpyj",
        "scalens fv,",
        "scalens ФЬИ",
        "$scalensFV,BWBJPYJ",
        "crfktyc fv,bwbjpyj",
        "ысфдутыфьишешщгы",
    ] {
        assert!(is_ambition_trigger(text), "{text}");
    }
}

#[test]
fn trigger_recognizes_scalens_variants() {
    for name in [
        "scalnes",
        "scaelns",
        "scalns",
        "scalenss",
        "scalen",
        "sclens",
        "skalens",
        "скаленс",
        "скаленз",
        "скаленц",
        "скалэнс",
        "скэйленс",
        "скалнс",
        "скаелнс",
    ] {
        let text = format!("${name} amp");
        assert!(is_ambition_trigger(&text), "{text}");
    }
    for name in ["scal", "scalxxxx", "scalenssss"] {
        let text = format!("${name} ambitious");
        assert!(!is_ambition_trigger(&text), "{text}");
    }
}

#[test]
fn trigger_recognizes_ambition_variants() {
    for mode in [
        "amb",
        "amp",
        "ambit",
        "амб",
        "амп",
        "амбиц",
        "ambition",
        "ambitions",
        "ambitious",
        "ambitiously",
        "амбициозно",
        "амбициозный",
        "амбициозная",
        "амбициозные",
        "амбициознее",
        "амбиция",
        "амбиции",
        "амбиций",
        "амбицозно",
        "амбиционзо",
        "амбиционо",
        "абмициозно",
        "ambitous",
        "ambitios",
        "ambicius",
        "anbitious",
        "ambisious",
        "ambitiosn",
        "amib",
        "ambti",
    ] {
        let text = format!("$scalens {mode}");
        assert!(is_ambition_trigger(&text), "{text}");
    }
    for mode in ["am", "amx", "xmxb", "ambitiXXXXXXXXXX", "ambition123"] {
        let text = format!("$scalens {mode}");
        assert!(!is_ambition_trigger(&text), "{text}");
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
        "<t3_code_instructions>Instructions</t3_code_instructions>\n<user_request>\n/ scаlens_amb\n</user_request>",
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
