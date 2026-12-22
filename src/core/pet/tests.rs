use super::*;
use crate::core::ai::{AiResult, AiTrigger};
use crate::core::config::AppConfig;
use crate::core::i18n::msg_bubble_ask_ai_hint;
use crate::core::ipc::IpcRequest;
use crate::core::mood::Mood;
use crate::core::update::{UpdateStatus, APP_REPO_URL};
use crate::platform::TrackInfo;
use std::time::{Duration, Instant};

#[test]
fn stealth_invariants_hold() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.enter_stealth();
    assert!(pet.stealth);
    assert_eq!(pet.current_mood, Mood::Sleepy);
    assert!(pet.bubble.is_none());

    assert!(!pet.short_click().needs_redraw);
    assert!(pet.bubble.is_none());
    let (out, _) = pet.handle_ipc(IpcRequest::Say {
        text: "hi".into(),
        mood: Mood::Angry,
        duration: 5,
        err_ctx: None,
    });
    assert!(!out.needs_redraw);
    assert_eq!(pet.current_mood, Mood::Sleepy);

    pet.on_media_state(true, None);
    assert!(pet.media_playing);
    assert_eq!(pet.current_mood, Mood::Sleepy);

    pet.enter_drag();
    assert_eq!(pet.current_mood, Mood::Sleepy);
    pet.apply_drag_delta(-20, -30);
    let drag_out = pet.end_drag();
    assert!(drag_out.save_pos.is_some());
    assert!(pet.bubble.is_none());
    assert_eq!(pet.current_mood, Mood::Sleepy);

    let wake = pet.right_click();
    assert!(!pet.stealth);
    assert!(wake.needs_redraw);
    assert!(pet.bubble.is_some());
    pet.config.animations = false;
    pet.hide_bubble();
    assert_eq!(pet.current_mood, Mood::Music);
}

#[test]
fn avatar_screen_position_stays_pinned_in_all_corners() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.update_screen_bounds(1600, 1000);
    let av = pet.avatar_size();

    let corners = [(16, 12), (1400, 12), (16, 820), (1400, 820)];
    for (mr, mb) in corners {
        pet.margin_right = mr;
        pet.margin_bottom = mb;
        pet.clamp_margins();
        let expected_right = pet.margin_right;
        let expected_bottom = pet.margin_bottom;

        for (b, m, d) in [
            (None, None, None),
            (Some((240, 64)), None, None),
            (Some((240, 64)), Some((264, 320)), None),
            (None, Some((264, 320)), None),
            (None, None, Some((392, 260))),
        ] {
            let lay = pet.compute_layout(b, m, d);
            let avatar_screen_right =
                lay.eff_margin_right + (lay.surf_w - (lay.avatar_visual_x + av));
            let avatar_screen_bottom =
                lay.eff_margin_bottom + (lay.surf_h - (lay.avatar_rect.y + lay.avatar_rect.h));
            assert_eq!(avatar_screen_right, expected_right);
            assert_eq!(avatar_screen_bottom, expected_bottom);
        }
    }
}

#[test]
fn poke_combo_and_pomodoro_and_fullscreen_preserve_state() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    for _ in 0..6 {
        pet.short_click();
    }
    assert_eq!(pet.poke_streak, 6);
    assert!(pet.bubble.is_some());

    pet.toggle_pomodoro(Some(25));
    assert!(pet.pomodoro_remaining_secs().is_some());
    pet.pomodoro_end = Some(Instant::now() - Duration::from_secs(1));
    let done = pet.check_timers_tick();
    assert!(done.needs_redraw);
    assert!(pet.pomodoro_end.is_none());

    pet.enter_stealth();
    pet.on_fullscreen_changed(true);
    assert!(pet.is_hidden());
    pet.on_fullscreen_changed(false);
    assert!(!pet.is_hidden());
    assert!(pet.stealth);
    assert_eq!(pet.current_mood, Mood::Sleepy);
}

#[test]
fn dynamic_animation_delay_sleeps_longer_when_idle() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.bounce_started = None;
    pet.bubble = None;
    let idle_delay = pet.next_animation_delay();
    assert!(idle_delay >= Duration::from_millis(40));

    pet.trigger_bounce();
    assert_eq!(pet.next_animation_delay(), Duration::from_millis(16));
}

#[test]
fn mood_variant_seed_cycles_and_stealth_pins_zero() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.set_mood(Mood::Sweat);
    let first = pet.mood_variant_seed;
    pet.set_mood(Mood::Sweat);
    let second = pet.mood_variant_seed;
    assert_ne!(first % 2, second % 2);

    pet.enter_stealth();
    assert_eq!(pet.current_mood, Mood::Sleepy);
    assert_eq!(pet.mood_variant_seed, 0);
}

#[test]
fn ambient_ai_scheduling_cooldown_stale_drop_and_fallback() {
    use crate::core::ai::AiReply;

    let mut cfg = AppConfig::default();
    cfg.ai.enabled = true;
    cfg.ai.base_url = "http://127.0.0.1:11434/v1".to_string();
    cfg.ai.model = "qwen2.5:7b".to_string();
    cfg.ai.poke_chance = 1.0;
    cfg.ai.cooldown_sec = 45;

    let mut pet = PetState::new(16, 12, false, cfg);
    let click_out = pet.short_click();
    let req = click_out.ai_request.expect("expected AI request on poke");
    assert_eq!(pet.current_mood, Mood::Think);
    assert!(req.showed_thinking);

    // Stale result ID is ignored cleanly.
    let stale = pet.on_ai_result(AiResult {
        id: req.id + 99,
        reply: Ok(AiReply {
            mood: Mood::Love,
            bubble: "stale".to_string(),
            detail: None,
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Wink,
        duration_secs: 6,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "stale prompt".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(!stale.needs_redraw);
    assert_eq!(pet.ai_in_flight_id, Some(req.id));

    // Valid error falls back to local quip without leaving "Thinking..." stuck.
    let fb_out = pet.on_ai_result(AiResult {
        id: req.id,
        reply: Err("timeout".to_string()),
        fallback_text: req.fallback_text.clone(),
        fallback_mood: req.fallback_mood,
        duration_secs: req.duration_secs,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "failed prompt".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(fb_out.needs_redraw);
    assert!(pet.ai_in_flight_id.is_none());
    assert_eq!(pet.current_mood, req.fallback_mood);
    assert_eq!(
        pet.bubble.as_ref().map(|b| b.text.as_str()),
        Some(req.fallback_text.as_str())
    );
    assert_eq!(pet.ai_memory_used_turns(), 0);

    // Cooldown prevents spamming another GPU alert AI call right away; shows instant local alert.
    pet.hw_status.gpu_temp = Some(95);
    let hw_out = pet.on_hw_updated(pet.hw_status);
    assert!(hw_out.ai_request.is_none());
    assert!(hw_out.needs_redraw);
    assert_eq!(pet.current_mood, Mood::Angry);

    // Multi-turn memory records successful replies and sends history on next turn.
    pet.last_ai_call = None;
    let req2 = pet
        .short_click()
        .ai_request
        .expect("expected second AI request");
    assert!(req2.history.is_empty());
    let ok_out = pet.on_ai_result(AiResult {
        id: req2.id,
        reply: Ok(AiReply {
            mood: Mood::Sparkle,
            bubble: "记住啦喵~".to_string(),
            detail: None,
        }),
        fallback_text: req2.fallback_text.clone(),
        fallback_mood: req2.fallback_mood,
        duration_secs: 6,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "first poke".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(ok_out.save_ai_memory);
    assert_eq!(pet.ai_memory_used_turns(), 1);
    let first_sid = pet.ai_session_id.clone();

    pet.last_ai_call = None;
    let req3 = pet
        .short_click()
        .ai_request
        .expect("expected third AI request");
    assert_eq!(req3.history.len(), 2);
    assert_eq!(req3.session_id, first_sid);

    // First click on ClearAiMemory arms two-step confirmation without clearing yet.
    let arm_out = pet.execute_menu_action(MenuAction::ClearAiMemory);
    assert!(pet.confirm_clear_memory);
    assert_eq!(arm_out.clear_ai_memory, None);
    assert_eq!(pet.ai_memory_used_turns(), 1);

    // Cancelling resets the confirmation guard.
    pet.execute_menu_action(MenuAction::CancelClearAiMemory);
    assert!(!pet.confirm_clear_memory);
    assert_eq!(pet.ai_memory_used_turns(), 1);

    // Re-arm and confirm to actually clear memory.
    pet.execute_menu_action(MenuAction::ClearAiMemory);
    assert!(pet.confirm_clear_memory);
    let clear_out = pet.execute_menu_action(MenuAction::ClearAiMemory);
    assert!(!pet.confirm_clear_memory);
    assert_eq!(clear_out.clear_ai_memory, Some(AiMemoryClearScope::All));
    assert_eq!(pet.ai_memory_used_turns(), 0);
    assert!(pet.ai_in_flight_id.is_none());

    // Selecting unlimited turns, context size, summary size, and compact ratio via AiMemory menu.
    pet.execute_menu_action(MenuAction::OpenAiMemory);
    assert_eq!(pet.menu_page, MenuPage::AiMemory);
    pet.execute_menu_action(MenuAction::SelectAiMemoryTurns(None));
    assert!(pet.config.ai.memory_unlimited);
    pet.execute_menu_action(MenuAction::SelectAiMemoryContext(192_000));
    assert_eq!(pet.config.ai.memory_context_chars, 192_000);
    pet.execute_menu_action(MenuAction::SelectAiMemorySummary(12_000));
    assert_eq!(pet.config.ai.memory_summary_chars, 12_000);
    pet.execute_menu_action(MenuAction::SelectAiMemoryCompactRatio(70));
    assert_eq!(pet.config.ai.memory_compact_ratio, 70);

    // Reset cooldown to test stealth suppression.
    pet.last_ai_call = None;
    pet.enter_stealth();
    assert!(pet.short_click().ai_request.is_none());
}

#[test]
fn ai_settings_page_clipboard_and_connection_test_work() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.menu_open = true;
    pet.execute_menu_action(MenuAction::OpenAiSettings);
    assert_eq!(pet.menu_page, MenuPage::AiSettings);

    // Clipboard API key
    let k_out = pet.apply_clipboard_ai_text(Ok("sk-testkey123456".to_string()));
    assert!(k_out.save_config);
    assert_eq!(pet.config.ai.api_key, "sk-testkey123456");

    // Clipboard URL switches to custom & auto
    let u_out = pet.apply_clipboard_ai_text(Ok("https://my-proxy.example/v1/".to_string()));
    assert!(u_out.save_config);
    assert_eq!(pet.config.ai.provider, "custom");
    assert_eq!(pet.config.ai.api_format, "auto");
    assert_eq!(pet.config.ai.base_url, "https://my-proxy.example/v1");

    // Invalid multiline clipboard rejected
    let bad_out = pet.apply_clipboard_ai_text(Ok("line1\nline2".to_string()));
    assert!(!bad_out.save_config);
    assert_eq!(pet.config.ai.base_url, "https://my-proxy.example/v1");

    // Provider picker page selection (index 0 = opencode-go, 7 = deepseek)
    pet.execute_menu_action(MenuAction::OpenAiProviders);
    assert_eq!(pet.menu_page, MenuPage::AiProviders);
    let pick_out = pet.execute_menu_action(MenuAction::SelectAiProvider(0));
    assert!(pick_out.save_config);
    assert_eq!(pet.menu_page, MenuPage::AiSettings);
    assert_eq!(pet.config.ai.provider, "opencode-go");

    // Format picker page selection
    pet.execute_menu_action(MenuAction::OpenAiFormats);
    assert_eq!(pet.menu_page, MenuPage::AiFormats);
    let fmt_out = pet.execute_menu_action(MenuAction::SelectAiFormat(2));
    assert!(fmt_out.save_config);
    assert_eq!(pet.menu_page, MenuPage::AiSettings);
    assert_eq!(pet.config.ai.api_format, "openai-responses");

    // Model picker page selection + clipboard paste
    pet.execute_menu_action(MenuAction::OpenAiModels);
    assert_eq!(pet.menu_page, MenuPage::AiModels);
    let mdl_out = pet.execute_menu_action(MenuAction::SelectAiModel(1));
    assert!(mdl_out.save_config);
    assert_eq!(pet.menu_page, MenuPage::AiSettings);
    assert_eq!(pet.config.ai.model, "glm-5.3-flash");

    let bad_mdl = pet.apply_clipboard_ai_model(Ok("https://example.com".to_string()));
    assert!(!bad_mdl.save_config);
    assert_eq!(pet.config.ai.model, "glm-5.3-flash");
    let good_mdl = pet.apply_clipboard_ai_model(Ok("deepseek-v4-pro".to_string()));
    assert!(good_mdl.save_config);
    assert_eq!(pet.config.ai.model, "deepseek-v4-pro");

    // Cycling provider, format, model & sliders
    pet.execute_menu_action(MenuAction::SelectAiProvider(6));
    assert_eq!(pet.config.ai.provider, "openai");
    pet.execute_menu_action(MenuAction::CycleAiFormat);
    assert_eq!(pet.config.ai.api_format, "openai-responses");
    pet.execute_menu_action(MenuAction::CycleAiModel);
    assert_eq!(pet.config.ai.model, "gpt-4.1-mini");

    pet.apply_slider_value(SliderKind::AiPokeChance, 0.5);
    assert!((pet.config.ai.poke_chance - 0.5).abs() < 0.001);
    pet.apply_slider_value(SliderKind::AiCooldown, 0.5);
    assert!((300..=310).contains(&pet.config.ai.cooldown_sec));

    // Provider switches cleared the old key to prevent cross-provider leakage; paste key for new provider.
    assert!(pet.config.ai.api_key.is_empty());
    pet.apply_clipboard_ai_text(Ok("sk-newprovider123456".to_string()));

    // Explicit test bypasses ai.enabled == false and cooldown
    assert!(!pet.config.ai.enabled);
    let test_out = pet.execute_menu_action(MenuAction::TestAiConnection);
    let test_req = test_out
        .ai_request
        .expect("expected ConnectionTest request");
    assert!(matches!(
        test_req.trigger,
        crate::core::ai::AiTrigger::ConnectionTest
    ));

    // Error surfaces detail on explicit test
    pet.on_ai_result(AiResult {
        id: test_req.id,
        reply: Err("HTTP 401: invalid key".to_string()),
        fallback_text: "fail".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 6,
        showed_thinking: true,
        is_test: true,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "test".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(pet
        .bubble
        .as_ref()
        .is_some_and(|b| b.text.contains("HTTP 401")));
}

#[test]
fn drag_drop_reactions_vary_without_immediate_repeat() {
    let mut pet = PetState::new(20, 20, false, AppConfig::default());
    let mut prev: Option<String> = None;
    let mut seen = std::collections::HashSet::new();
    for _ in 0..16 {
        pet.enter_drag();
        pet.end_drag();
        let cur = pet.bubble.as_ref().unwrap().text.clone();
        if let Some(p) = &prev {
            assert_ne!(p, &cur, "drag-drop reaction repeated back-to-back: {cur}");
        }
        seen.insert(cur.clone());
        prev = Some(cur);
    }
    assert!(
        seen.len() >= 4,
        "expected varied drag-drop reactions, got {seen:?}"
    );
}

#[test]
fn clicking_error_bubble_triggers_llm_diagnose_and_result_copies_fix() {
    use crate::core::ai::AiReply;

    let mut cfg = AppConfig {
        auto_hide_fullscreen: true,
        ..Default::default()
    };
    cfg.ai.enabled = false; // on-demand click still works even when ambient AI is off
    cfg.ai.base_url = "http://127.0.0.1:11434/v1".to_string();
    cfg.ai.model = "qwen2.5:7b".to_string();

    let err_ctx = || FailedCmdContext {
        cmd: "cargo test".to_string(),
        exit_code: 101,
        cwd: "/tmp/proj".to_string(),
        local_hint: Some("assertion failed".to_string()),
    };

    let mut pet = PetState::new(16, 12, false, cfg);
    let hint = msg_bubble_ask_ai_hint(pet.lang());

    // Hidden by fullscreen: must not consume the one-time onboarding hint
    pet.fullscreen_active = true;
    let (hidden_out, _) = pet.handle_ipc(IpcRequest::Say {
        text: "cargo test 翻车啦".to_string(),
        mood: Mood::Cry,
        duration: 7,
        err_ctx: Some(err_ctx()),
    });
    assert!(!pet.ai_diagnose_hint_seen);
    assert!(!hidden_out.mark_ai_diagnose_hint_seen);

    // First visible error bubble shows the one-time hint and persists seen state
    pet.fullscreen_active = false;
    let (say_out, _) = pet.handle_ipc(IpcRequest::Say {
        text: "cargo test 翻车啦".to_string(),
        mood: Mood::Cry,
        duration: 7,
        err_ctx: Some(err_ctx()),
    });
    assert!(say_out.needs_redraw);
    assert!(pet.bubble_is_actionable());
    assert!(pet.bubble.as_ref().unwrap().text.contains(hint));
    assert!(say_out.mark_ai_diagnose_hint_seen);
    assert!(pet.ai_diagnose_hint_seen);

    // Subsequent error bubbles stay clean without the hint, while remaining clickable
    let (say_out2, _) = pet.handle_ipc(IpcRequest::Say {
        text: "cargo test 翻车啦".to_string(),
        mood: Mood::Cry,
        duration: 7,
        err_ctx: Some(err_ctx()),
    });
    assert!(say_out2.needs_redraw);
    assert!(!say_out2.mark_ai_diagnose_hint_seen);
    assert!(pet.bubble_is_actionable());
    assert_eq!(pet.bubble.as_ref().unwrap().text, "cargo test 翻车啦");
    assert!(!pet.bubble.as_ref().unwrap().text.contains(hint));

    let click_out = pet.on_bubble_click();
    let req = click_out
        .ai_request
        .expect("expected DiagnoseBubble AI request");
    assert!(matches!(req.trigger, AiTrigger::DiagnoseBubble { .. }));
    assert_eq!(pet.current_mood, Mood::Think);

    let done_out = pet.on_ai_result(AiResult {
        id: req.id,
        reply: Ok(AiReply {
            mood: Mood::Sparkle,
            bubble: "断言挂了，喵~".to_string(),
            detail: Some("Run `cargo test -- --nocapture` to inspect.".to_string()),
        }),
        fallback_text: "fail".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 12,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: true,
        is_dialog_followup: false,
        user_prompt: "diag".to_string(),
        session_id: "ses_diag_1".to_string(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(done_out.needs_redraw);
    assert!(done_out.cancel_bubble_timer);
    assert!(pet.bubble.is_none());
    let dlg = pet
        .ai_dialog
        .as_ref()
        .expect("expected AI diagnosis dialog");
    assert_eq!(dlg.detail, "Run `cargo test -- --nocapture` to inspect.");
    assert_eq!(dlg.summary, "断言挂了，喵~");
    assert!(!dlg.copied);

    // Scroll clamps properly
    if let Some(d) = pet.ai_dialog.as_mut() {
        d.max_scroll_y = 80;
    }
    assert!(pet.scroll_ai_dialog(50));
    assert_eq!(pet.ai_dialog.as_ref().unwrap().scroll_y, 50);
    assert!(pet.scroll_ai_dialog(999));
    assert_eq!(pet.ai_dialog.as_ref().unwrap().scroll_y, 80);
    assert!(pet.scroll_ai_dialog(-999));
    assert_eq!(pet.ai_dialog.as_ref().unwrap().scroll_y, 0);
    assert!(!pet.scroll_ai_dialog(-10));

    // Copy keeps dialog open and marks copied = true
    let copy_out = pet.execute_ai_dialog_action(AiDialogAction::Copy);
    assert_eq!(
        copy_out.copy_to_clipboard.as_deref(),
        Some("Run `cargo test -- --nocapture` to inspect.")
    );
    assert!(pet.ai_dialog.as_ref().unwrap().copied);

    // Dragging pet moves dialog along instead of closing it
    pet.enter_drag();
    assert!(pet.ai_dialog.is_some());
    pet.apply_drag_delta(-30, -20);
    let end_drag_out = pet.end_drag();
    assert!(end_drag_out.needs_redraw);
    assert!(pet.ai_dialog.is_some());
    assert!(pet.bubble.is_none());

    // Right-click menu keeps dialog alive (hidden only while menu is open)
    pet.right_click();
    assert!(pet.menu_open);
    assert!(pet.ai_dialog.is_some());
    pet.dismiss_menu();
    assert!(!pet.menu_open);
    assert!(pet.ai_dialog.is_some());

    // Follow-up drawer & multi-turn actions
    pet.execute_ai_dialog_action(AiDialogAction::ToggleFollowUp);
    assert!(pet.ai_dialog.as_ref().unwrap().follow_up_open);

    let cli_out = pet.execute_ai_dialog_action(AiDialogAction::CopyTerminalAsk);
    assert_eq!(
        cli_out.copy_to_clipboard.as_deref(),
        Some("hakimi-pet ask ")
    );
    assert!(pet.ai_dialog.as_ref().unwrap().cmd_copied);
    assert!(pet.ai_dialog.as_ref().unwrap().status_hint.is_some());

    let clip_req = pet.execute_ai_dialog_action(AiDialogAction::FollowUpClipboard);
    assert!(clip_req.follow_up_ai_clipboard);
    let empty_out = pet.apply_clipboard_ai_followup(Ok("   ".to_string()));
    assert!(empty_out.needs_redraw);
    assert!(!pet.ai_dialog.as_ref().unwrap().loading);
    assert!(pet.ai_dialog.as_ref().unwrap().status_hint.is_some());

    let exp_out = pet.execute_ai_dialog_action(AiDialogAction::FollowUpExplain);
    let fu_req = exp_out.ai_request.expect("expected follow-up request");
    assert!(matches!(fu_req.trigger, AiTrigger::DiagnoseFollowUp { .. }));
    assert!(pet.ai_dialog.as_ref().unwrap().loading);

    // Error preserves existing turns and surfaces hint
    let err_out = pet.on_ai_result(AiResult {
        id: fu_req.id,
        reply: Err("rate limited".to_string()),
        fallback_text: "fail".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 12,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: true,
        is_dialog_followup: true,
        user_prompt: "explain".to_string(),
        session_id: "ses_diag_1".to_string(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(err_out.needs_redraw);
    assert!(!pet.ai_dialog.as_ref().unwrap().loading);
    assert_eq!(pet.ai_dialog.as_ref().unwrap().turns.len(), 1);
    assert!(pet.ai_dialog.as_ref().unwrap().status_hint.is_some());

    // Successful clipboard follow-up appends Turn 2 and scrolls to bottom
    let clip_fu =
        pet.apply_clipboard_ai_followup(Ok("error[E0382]: use of moved value".to_string()));
    let fu_req2 = clip_fu
        .ai_request
        .expect("expected clipboard follow-up request");
    let ok_fu = pet.on_ai_result(AiResult {
        id: fu_req2.id,
        reply: Ok(AiReply {
            mood: Mood::Peace,
            bubble: "所有权移动啦".to_string(),
            detail: Some("## 原因\n- 值已被 move，改用借用 `&` 或 `.clone()`。".to_string()),
        }),
        fallback_text: "fail".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 12,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: true,
        is_dialog_followup: true,
        user_prompt: "clip".to_string(),
        session_id: "ses_diag_1".to_string(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(ok_fu.needs_redraw);
    let dlg2 = pet.ai_dialog.as_ref().unwrap();
    assert_eq!(dlg2.turns.len(), 2);
    assert_eq!(dlg2.dialog_session_id, "ses_diag_1");
    assert_eq!(dlg2.dialog_history.len(), 4);
    assert!(dlg2.turns[1]
        .user_label
        .as_deref()
        .unwrap()
        .contains("E0382"));
    assert!(dlg2.scroll_y > 0);

    // Follow-up still carries dedicated dialog_history even when global memory_turns == 0
    pet.config.ai.memory_turns = 0;
    let fu_zero = pet
        .execute_ai_dialog_action(AiDialogAction::FollowUpAlternative)
        .ai_request
        .expect("expected follow-up request with memory_turns=0");
    assert_eq!(fu_zero.history.len(), 4);
    assert_eq!(fu_zero.session_id, "ses_diag_1");

    // Close dismisses dialog
    let close_out = pet.execute_ai_dialog_action(AiDialogAction::Close);
    assert!(close_out.needs_redraw);
    assert!(pet.ai_dialog.is_none());

    // Stealth still clears dialog cleanly
    pet.ai_dialog = Some(AiDialogState {
        title: "t".to_string(),
        summary: "s".to_string(),
        detail: "d".to_string(),
        turns: vec![AiDialogTurn {
            user_label: None,
            detail: "d".to_string(),
        }],
        copy_text: "d".to_string(),
        copied: false,
        cmd_copied: false,
        follow_up_open: false,
        loading: false,
        status_hint: None,
        pending_user_label: None,
        dialog_session_id: String::new(),
        dialog_summary: String::new(),
        dialog_history: Vec::new(),
        scroll_y: 0,
        max_scroll_y: 0,
    });
    pet.enter_stealth();
    assert!(pet.ai_dialog.is_none());
}

#[test]
fn media_playing_pokes_use_media_quips_without_repeats() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.media_playing = true;
    pet.track = Some(TrackInfo {
        title: "Night Sky".to_string(),
        artist: Some("Kaito".to_string()),
    });
    let mut prev: Option<String> = None;
    for _ in 0..8 {
        pet.short_click();
        let txt = pet.bubble.as_ref().unwrap().text.clone();
        if let Some(ref p) = prev {
            assert_ne!(&txt, p);
        }
        prev = Some(txt);
    }
}

#[test]
fn poke_streak_varies_moods_and_never_repeats_consecutive_quips() {
    use std::collections::HashSet;
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    let mut moods = HashSet::new();
    let mut prev_text: Option<String> = None;
    for i in 1..=25 {
        pet.short_click();
        assert_eq!(pet.poke_streak, i);
        let txt = pet.bubble.as_ref().unwrap().text.clone();
        if let Some(ref p) = prev_text {
            assert_ne!(&txt, p, "repeated consecutive quip at streak {i}: {txt}");
        }
        prev_text = Some(txt);
        moods.insert(pet.current_mood);
    }
    assert!(
        moods.len() >= 4,
        "expected varied moods across 25 pokes, got {moods:?}"
    );
}

#[test]
fn media_toast_suppresses_duplicate_track_within_45s() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    let tr = TrackInfo {
        title: "Test Song".to_string(),
        artist: Some("Artist".to_string()),
    };
    let out1 = pet.on_media_state(true, Some(tr.clone()));
    assert!(out1.needs_redraw);
    assert!(pet.bubble.is_some());
    assert_eq!(pet.current_mood, Mood::Music);

    // Pause and resume same song quickly: mood returns to Music, toast suppressed
    pet.bubble = None;
    let _ = pet.on_media_state(false, None);
    assert_eq!(pet.current_mood, Mood::Wink);
    let out2 = pet.on_media_state(true, Some(tr));
    assert!(out2.needs_redraw);
    assert_eq!(pet.current_mood, Mood::Music);
    assert!(pet.bubble.is_none(), "expected duplicate toast suppressed");
}

#[test]
fn about_page_and_update_flow_work() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.menu_open = true;
    pet.execute_menu_action(MenuAction::OpenAbout);
    assert_eq!(pet.menu_page, MenuPage::About);

    let chk = pet.execute_menu_action(MenuAction::CheckUpdate);
    assert!(chk.check_update);
    assert_eq!(pet.update_status, UpdateStatus::Checking);
    // Duplicate check while already checking is ignored
    assert!(
        !pet.execute_menu_action(MenuAction::CheckUpdate)
            .check_update
    );

    let avail = UpdateStatus::Available {
        latest: "v9.9.9".to_string(),
        url: "https://github.com/DDG667/hakimi-pet/releases/tag/v9.9.9".to_string(),
    };
    let upd_out = pet.on_update_checked(avail.clone());
    assert!(upd_out.needs_redraw);
    assert_eq!(pet.update_status, avail);
    assert!(pet.bubble_is_actionable());

    let click_out = pet.on_bubble_click();
    assert_eq!(
        click_out.open_url.as_deref(),
        Some("https://github.com/DDG667/hakimi-pet/releases/tag/v9.9.9")
    );

    let repo_out = pet.execute_menu_action(MenuAction::OpenRepoUrl);
    assert_eq!(repo_out.open_url.as_deref(), Some(APP_REPO_URL));
}

#[test]
fn clear_ai_memory_ipc_respects_scope() {
    let mut pet = PetState::new(28, 36, false, AppConfig::default());
    pet.ai_history.push(crate::core::ai::ChatMessage {
        role: crate::core::ai::ChatRole::User,
        content: "poke".to_string(),
        ts: 1,
    });
    pet.ai_history.push(crate::core::ai::ChatMessage {
        role: crate::core::ai::ChatRole::Assistant,
        content: "nya".to_string(),
        ts: 1,
    });

    // Clearing chat scope must not wipe ambient in-memory history
    let (chat_out, _) = pet.handle_ipc(IpcRequest::ClearAiMemory {
        scope: Some("chat".to_string()),
    });
    assert_eq!(chat_out.clear_ai_memory, Some(AiMemoryClearScope::Chat));
    assert_eq!(pet.ai_history.len(), 2);

    // Clearing ambient scope clears ambient in-memory history and emits Ambient only
    let (amb_out, _) = pet.handle_ipc(IpcRequest::ClearAiMemory {
        scope: Some("ambient".to_string()),
    });
    assert_eq!(amb_out.clear_ai_memory, Some(AiMemoryClearScope::Ambient));
    assert!(pet.ai_history.is_empty());

    // Omitting scope clears all
    let (all_out, _) = pet.handle_ipc(IpcRequest::ClearAiMemory { scope: None });
    assert_eq!(all_out.clear_ai_memory, Some(AiMemoryClearScope::All));

    // JSON round-trip preserves optional scope
    let parsed = IpcRequest::parse_json(
        &IpcRequest::ClearAiMemory {
            scope: Some("ambient".to_string()),
        }
        .to_json(),
    )
    .expect("parse scoped clear_ai_memory");
    assert_eq!(
        parsed,
        IpcRequest::ClearAiMemory {
            scope: Some("ambient".to_string())
        }
    );
    assert_eq!(
        IpcRequest::parse_json(r#"{"cmd":"clear_ai_memory"}"#).expect("parse legacy clear"),
        IpcRequest::ClearAiMemory { scope: None }
    );
}

#[test]
fn settings_menu_layout_stays_on_screen_across_vertical_positions() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.update_screen_bounds(1600, 1000);
    let mh = 554;
    let mw = 296;
    for bottom in [12, 200, 480, 620, 750, 860] {
        pet.margin_bottom = bottom;
        pet.clamp_margins();
        let lay = pet.compute_layout(None, Some((mw, mh)), None);
        let mr = lay.menu_rect.expect("menu rect");
        let menu_screen_bottom = lay.eff_margin_bottom + (lay.surf_h - (mr.y + mr.h));
        let menu_screen_top = pet.screen_h - menu_screen_bottom - mr.h;
        assert!(
            menu_screen_top >= 0,
            "menu clipped at top for margin_bottom={bottom}: top={menu_screen_top}, surf_h={}, eff_mb={}",
            lay.surf_h,
            lay.eff_margin_bottom
        );
        assert!(
            menu_screen_bottom >= 0,
            "menu clipped at bottom for margin_bottom={bottom}: bottom={menu_screen_bottom}"
        );
    }
}

#[test]
fn audit_state_guards_drag_save_pomodoro_defer_and_loading_reset() {
    let mut cfg = AppConfig {
        auto_hide_fullscreen: true,
        ..Default::default()
    };
    cfg.ai.enabled = true;
    cfg.ai.base_url = "http://127.0.0.1:11434/v1".to_string();
    cfg.ai.model = "qwen2.5:7b".to_string();
    cfg.ai.poke_chance = 1.0;

    let mut pet = PetState::new(20, 20, false, cfg);

    // M7: fullscreen hide while dragging returns save_pos
    pet.enter_drag();
    pet.margin_right = 123;
    pet.margin_bottom = 234;
    let fs_out = pet.on_fullscreen_changed(true);
    assert!(!pet.dragging);
    assert_eq!(fs_out.save_pos, Some((123, 234)));

    // M8: pomodoro expiry during fullscreen hide is deferred until unhidden
    pet.pomodoro_total_mins = 15;
    pet.pomodoro_end = Some(Instant::now() - Duration::from_secs(1));
    let _ = pet.check_timers_tick();
    assert!(pet.pomodoro_end.is_none());
    assert_eq!(pet.pomodoro_pending_done_mins, Some(15));
    let unhide = pet.on_fullscreen_changed(false);
    assert!(pet.pomodoro_pending_done_mins.is_none());
    assert!(unhide.needs_redraw || unhide.ai_request.is_some());

    // M8 + Low: stealth blocks mutating Pomodoro and ResetPos IPC
    pet.enter_stealth();
    let (pomo_out, pomo_reply) = pet.handle_ipc(IpcRequest::Pomodoro {
        action: "start".to_string(),
        mins: Some(25),
    });
    assert!(!pomo_out.needs_redraw);
    assert!(pet.pomodoro_end.is_none());
    assert!(pomo_reply.unwrap_or_default().contains("\"ok\":false"));
    let (reset_out, _) = pet.handle_ipc(IpcRequest::ResetPos);
    assert_eq!(reset_out.save_pos, None);
    assert_eq!(pet.margin_right, 123);

    // Low: exit_stealth while hidden resets mood away from Sleepy
    pet.fullscreen_active = true;
    pet.exit_stealth();
    assert_ne!(pet.current_mood, Mood::Sleepy);
    pet.fullscreen_active = false;

    // M10: early return in on_ai_result resets dialog.loading
    pet.ai_dialog = Some(AiDialogState {
        title: "t".to_string(),
        summary: "s".to_string(),
        detail: "d".to_string(),
        turns: vec![AiDialogTurn {
            user_label: None,
            detail: "d".to_string(),
        }],
        copy_text: "d".to_string(),
        copied: false,
        cmd_copied: false,
        follow_up_open: false,
        loading: true,
        status_hint: None,
        pending_user_label: Some("q".to_string()),
        dialog_session_id: "sid".to_string(),
        dialog_summary: String::new(),
        dialog_history: Vec::new(),
        scroll_y: 0,
        max_scroll_y: 0,
    });
    pet.ai_in_flight_id = Some(42);
    pet.fullscreen_active = true;
    let _ = pet.on_ai_result(AiResult {
        id: 42,
        reply: Ok(crate::core::ai::AiReply {
            mood: Mood::Peace,
            bubble: "ok".to_string(),
            detail: Some("detail".to_string()),
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 6,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: true,
        is_dialog_followup: true,
        user_prompt: "q".to_string(),
        session_id: "sid".to_string(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(!pet.ai_dialog.as_ref().unwrap().loading);
    assert!(pet.ai_dialog.as_ref().unwrap().pending_user_label.is_none());

    // Low: on_idle_tick guarded by menu_open and ai_dialog
    pet.fullscreen_active = false;
    pet.last_interaction = Instant::now() - Duration::from_secs(600);
    pet.set_mood(Mood::Wink);
    assert!(!pet.on_idle_tick().needs_redraw);
    pet.ai_dialog = None;
    pet.menu_open = true;
    assert!(!pet.on_idle_tick().needs_redraw);

    // M9: hw alert while AI is in flight does not consume cooldown or cancel AI
    pet.menu_open = false;
    pet.ai_in_flight_id = Some(7);
    pet.hw_status.gpu_temp = Some(95);
    let _ = pet.on_hw_updated(pet.hw_status);
    assert!(pet.last_gpu_alert.is_none());
    assert_eq!(pet.ai_in_flight_id, Some(7));

    // M11: ReloadConfig cancels pending AI and sets reload_ai_memory (not save_ai_memory)
    let (reload_out, _) = pet.handle_ipc(IpcRequest::ReloadConfig);
    assert!(pet.ai_in_flight_id.is_none());
    assert!(reload_out.reload_ai_memory);
    assert!(!reload_out.save_ai_memory);

    // Low: media track change compares artist too
    pet.last_toasted_track = None;
    pet.config.ai.react_to_media = false;
    let _ = pet.on_media_state(
        true,
        Some(TrackInfo {
            title: "Same".to_string(),
            artist: Some("A".to_string()),
        }),
    );
    let out_artist = pet.on_media_state(
        true,
        Some(TrackInfo {
            title: "Same".to_string(),
            artist: Some("B".to_string()),
        }),
    );
    assert!(out_artist.needs_redraw);
}

#[test]
fn hw_settings_page_sliders_toggles_and_reset_work() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.right_click();
    let out = pet.execute_menu_action(MenuAction::OpenHwSettings);
    assert!(out.needs_redraw);
    assert_eq!(pet.menu_page, MenuPage::HwSettings);

    pet.apply_slider_value(SliderKind::GpuAlertTemp, 0.5);
    assert_eq!(pet.config.gpu_alert_temp, 80);
    pet.apply_slider_value(SliderKind::GpuAlertTemp, 1.0);
    assert_eq!(pet.config.gpu_alert_temp, 105);

    pet.apply_slider_value(SliderKind::RamAlertPct, 0.0);
    assert_eq!(pet.config.ram_alert_pct, 50);

    pet.apply_slider_value(SliderKind::HwPollSec, 0.0);
    assert_eq!(pet.config.hw_poll_sec, 5);
    pet.apply_slider_value(SliderKind::HwPollSec, 1.0);
    assert_eq!(pet.config.hw_poll_sec, 120);

    pet.apply_slider_value(SliderKind::HwAlertCooldown, 0.0);
    assert_eq!(pet.config.hw_alert_cooldown_sec, 60);

    // Turning off GPU/RAM alerts suppresses high-load popups even when threshold is exceeded
    pet.execute_menu_action(MenuAction::ToggleHwGpuAlert);
    pet.execute_menu_action(MenuAction::ToggleHwRamAlert);
    assert!(!pet.config.hw_gpu_alert);
    assert!(!pet.config.hw_ram_alert);
    let suppressed = pet.on_hw_updated(crate::platform::HwStatus {
        gpu_temp: Some(110),
        cpu_temp: Some(90),
        ram_pct: Some(99),
        dgpu_asleep: false,
    });
    assert!(!suppressed.needs_redraw);
    assert!(pet.bubble.is_none());

    // ResetHwConfig restores all hardware defaults without touching unrelated settings
    pet.config.scale = 1.5;
    let rst = pet.execute_menu_action(MenuAction::ResetHwConfig);
    assert!(rst.save_config);
    assert!(pet.config.hw_monitor);
    assert_eq!(pet.config.gpu_alert_temp, 80);
    assert_eq!(pet.config.ram_alert_pct, 90);
    assert_eq!(pet.config.hw_poll_sec, 20);
    assert_eq!(pet.config.hw_alert_cooldown_sec, 600);
    assert!(pet.config.hw_gpu_alert);
    assert!(pet.config.hw_ram_alert);
    assert!((pet.config.scale - 1.5).abs() < 0.01);
}

#[test]
fn drag_entry_guards_allow_motion_and_block_hidden_states() {
    assert!(PetState::can_enter_long_press_drag(true, false, false));
    assert!(!PetState::can_enter_long_press_drag(false, false, false));
    assert!(!PetState::can_enter_long_press_drag(true, true, false));
    assert!(!PetState::can_enter_long_press_drag(true, false, true));

    assert!(PetState::can_start_motion_drag(
        true, false, false, 10.5, 10.0
    ));
    assert!(!PetState::can_start_motion_drag(
        true, false, false, 10.0, 10.0
    ));
    assert!(!PetState::can_start_motion_drag(
        false, false, false, 10.5, 10.0
    ));
    assert!(!PetState::can_start_motion_drag(
        true, true, false, 10.5, 10.0
    ));
    assert!(!PetState::can_start_motion_drag(
        true, false, true, 10.5, 10.0
    ));
}

#[test]
fn sprite_mood_matrix_and_non_cancelling_thinking_drag() {
    use crate::core::ai::AiReply;

    // 1. All 8 (stealth, dragging, thinking) combinations
    for (stealth, dragging, thinking, expected) in [
        (true, false, false, Mood::Sleepy),
        (true, false, true, Mood::Sleepy),
        (true, true, false, Mood::Sleepy),
        (true, true, true, Mood::Sleepy),
        (false, false, false, Mood::Sparkle),
        (false, false, true, Mood::Think),
        (false, true, false, Mood::Drag),
        (false, true, true, Mood::ThinkingDrag),
    ] {
        assert_eq!(
            PetState::select_sprite_mood(stealth, dragging, thinking, Mood::Sparkle),
            expected,
            "mismatch for ({stealth}, {dragging}, {thinking})"
        );
    }

    // 2. Poke AI thinking -> enter_drag -> end_drag -> reply arrives
    let mut cfg = AppConfig::default();
    cfg.ai.enabled = true;
    cfg.ai.base_url = "http://127.0.0.1:11434/v1".to_string();
    cfg.ai.model = "qwen2.5:7b".to_string();
    cfg.ai.poke_chance = 1.0;
    cfg.ai.cooldown_sec = 10;

    let mut pet = PetState::new(16, 12, false, cfg.clone());
    let req = pet.short_click().ai_request.expect("expected poke AI req");
    assert_eq!(pet.effective_sprite_mood(), Mood::Think);

    let drag_out = pet.enter_drag();
    assert!(!drag_out.cancel_bubble_timer);
    assert!(pet.bubble.is_some());
    assert_eq!(pet.ai_in_flight_id, Some(req.id));
    assert_eq!(pet.effective_sprite_mood(), Mood::ThinkingDrag);

    let end_out = pet.end_drag();
    assert!(end_out.save_pos.is_some());
    assert_eq!(pet.ai_in_flight_id, Some(req.id));
    assert_eq!(pet.effective_sprite_mood(), Mood::Think);
    assert!(pet.bubble.is_some());

    let res_out = pet.on_ai_result(AiResult {
        id: req.id,
        reply: Ok(AiReply {
            mood: Mood::Love,
            bubble: "拖完还记得回复喵~".to_string(),
            detail: None,
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 6,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "[poke x1]".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(res_out.needs_redraw);
    assert_eq!(pet.effective_sprite_mood(), Mood::Love);
    assert_eq!(
        pet.bubble.as_ref().map(|b| b.text.as_str()),
        Some("拖完还记得回复喵~")
    );

    // 3. Mid-drag reply arrival: ThinkingDrag -> Drag while held -> result mood on release
    pet.last_ai_call = None;
    let req2 = pet.short_click().ai_request.expect("expected second req");
    pet.enter_drag();
    assert_eq!(pet.effective_sprite_mood(), Mood::ThinkingDrag);
    let mid_out = pet.on_ai_result(AiResult {
        id: req2.id,
        reply: Ok(AiReply {
            mood: Mood::Peace,
            bubble: "半空中回复到啦".to_string(),
            detail: None,
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 6,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "[poke x2]".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(mid_out.needs_redraw);
    assert_eq!(pet.effective_sprite_mood(), Mood::Drag);
    assert_eq!(
        pet.bubble.as_ref().map(|b| b.text.as_str()),
        Some("半空中回复到啦")
    );
    pet.end_drag();
    assert_eq!(pet.effective_sprite_mood(), Mood::Peace);
    assert_eq!(
        pet.bubble.as_ref().map(|b| b.text.as_str()),
        Some("半空中回复到啦")
    );

    // 4. Diagnose bubble & dialog follow-up stay loading across drag
    pet.handle_ipc(IpcRequest::Say {
        text: "cmd failed".to_string(),
        mood: Mood::Sweat,
        duration: 10,
        err_ctx: Some(crate::core::ipc::FailedCmdContext {
            cmd: "cargo build".to_string(),
            exit_code: 101,
            cwd: "/tmp".to_string(),
            local_hint: None,
        }),
    });
    let diag_req = pet
        .on_bubble_click()
        .ai_request
        .expect("expected diagnose req");
    pet.enter_drag();
    assert_eq!(pet.effective_sprite_mood(), Mood::ThinkingDrag);
    pet.end_drag();
    assert_eq!(pet.ai_in_flight_id, Some(diag_req.id));
    assert_eq!(pet.effective_sprite_mood(), Mood::Think);
    pet.on_ai_result(AiResult {
        id: diag_req.id,
        reply: Ok(AiReply {
            mood: Mood::Sparkle,
            bubble: "修好啦".to_string(),
            detail: Some("## 原因\n缺少依赖".to_string()),
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 12,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: true,
        is_dialog_followup: false,
        user_prompt: "cmd".to_string(),
        session_id: "ses_test".to_string(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(pet.ai_dialog.is_some());

    let fu_req = pet
        .execute_ai_dialog_action(AiDialogAction::FollowUpExplain)
        .ai_request
        .expect("expected followup req");
    assert!(pet.ai_dialog.as_ref().unwrap().loading);
    pet.enter_drag();
    assert_eq!(pet.effective_sprite_mood(), Mood::ThinkingDrag);
    assert!(pet.ai_dialog.as_ref().unwrap().loading);
    pet.end_drag();
    assert_eq!(pet.effective_sprite_mood(), Mood::Think);
    assert!(pet.ai_dialog.as_ref().unwrap().loading);
    pet.on_ai_result(AiResult {
        id: fu_req.id,
        reply: Ok(AiReply {
            mood: Mood::Peace,
            bubble: "解释完毕".to_string(),
            detail: Some("详细说明".to_string()),
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 12,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: true,
        is_dialog_followup: true,
        user_prompt: "explain".to_string(),
        session_id: "ses_test".to_string(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert!(!pet.ai_dialog.as_ref().unwrap().loading);
    assert_eq!(pet.effective_sprite_mood(), Mood::Peace);

    // 5. Stealth ignores late in-flight result and stays Sleepy
    pet.enter_stealth();
    pet.ai_in_flight_id = Some(999);
    pet.ai_in_flight_thinking = true;
    pet.on_ai_result(AiResult {
        id: 999,
        reply: Ok(AiReply {
            mood: Mood::Sparkle,
            bubble: "should stay hidden".to_string(),
            detail: None,
        }),
        fallback_text: "fb".to_string(),
        fallback_mood: Mood::Sweat,
        duration_secs: 6,
        showed_thinking: true,
        is_test: false,
        is_diagnose_bubble: false,
        is_dialog_followup: false,
        user_prompt: "x".to_string(),
        session_id: String::new(),
        dialog_summary: String::new(),
        memory_gen: 0,
    });
    assert_eq!(pet.effective_sprite_mood(), Mood::Sleepy);
    assert!(pet.bubble.is_none());
}

#[test]
fn autostart_toggle_refreshes_and_rolls_back_on_error() {
    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    assert!(!pet.autostart_enabled);
    assert!(pet.right_click().refresh_autostart);
    assert!(
        pet.execute_menu_action(MenuAction::OpenSettings)
            .refresh_autostart
    );

    let toggle = pet.execute_menu_action(MenuAction::ToggleAutostart);
    assert_eq!(toggle.set_autostart, Some(true));
    let ok = pet.on_autostart_result(true, Ok(()));
    assert!(ok.needs_redraw);
    assert!(pet.autostart_enabled);

    let toggle_off = pet.execute_menu_action(MenuAction::ToggleAutostart);
    assert_eq!(toggle_off.set_autostart, Some(false));
    let err = pet.on_autostart_result(true, Err("permission denied".to_string()));
    assert!(err.needs_redraw);
    assert!(
        pet.autostart_enabled,
        "switch must roll back to actual system state"
    );
    assert!(pet
        .bubble
        .as_ref()
        .is_some_and(|b| b.text.contains("permission denied")));
}

#[test]
fn install_update_state_machine_and_duplicate_guard() {
    use crate::core::update::UpdateStage;

    let mut pet = PetState::new(16, 12, false, AppConfig::default());
    pet.menu_open = true;
    pet.menu_page = MenuPage::About;
    pet.update_status = UpdateStatus::Available {
        latest: "v9.9.9".to_string(),
        url: "https://github.com/DDG667/hakimi-pet/releases/tag/v9.9.9".to_string(),
    };

    let inst = pet.execute_menu_action(MenuAction::InstallUpdate);
    assert!(inst.install_update);
    assert!(matches!(
        pet.update_status,
        UpdateStatus::Updating {
            stage: UpdateStage::Downloading,
            ..
        }
    ));
    // Duplicate clicks while updating are ignored
    assert!(
        !pet.execute_menu_action(MenuAction::InstallUpdate)
            .install_update
    );
    assert!(
        !pet.execute_menu_action(MenuAction::CheckUpdate)
            .check_update
    );

    let err = pet.on_update_progress(UpdateStatus::Error("SHA-256 mismatch".to_string()));
    assert!(err.needs_redraw);
    assert!(pet
        .bubble
        .as_ref()
        .is_some_and(|b| b.text.contains("SHA-256")));
}
