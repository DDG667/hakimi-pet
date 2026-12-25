use crate::core::ai::{
    clear_all_memory, execute_ambient_request, load_memory_store_with_gen, memory_generation,
    save_memory_store_if_gen, sync_and_load_ambient_memory, AiResult,
};
use crate::core::config::{
    config_path, is_ai_diagnose_hint_seen, is_roast_disabled, load_config, load_saved_pos,
    mark_ai_diagnose_hint_seen, save_config, save_pos, toggle_roast_disabled, DRAG_CANCEL_DIST_PX,
    LONG_PRESS_MS,
};
use crate::core::i18n::{msg_config_opened, msg_roast_toggled, msg_welcome};
use crate::core::mood::Mood;
use crate::core::pet::{
    AiDialogAction, MenuAction, PetState, Rect, SliderKind, StateOutcome, SurfaceLayout,
};
use crate::core::update::{
    check_latest_release, cleanup_stale_update_artifacts, perform_self_update, UpdateStatus,
};
use crate::platform::linux::ipc::{spawn_ipc_server, IpcEvent, PidLock};
use crate::platform::linux::media::spawn_mpris_listener;
use crate::platform::linux::sysmon::{read_ram_pct, LinuxSysMon};
use crate::platform::{HwStatus, TrackInfo};
use crate::render::text::{AiDialogHitTarget, MenuHitTarget};
use crate::render::{copy_rgba_to_bgra, Renderer};
use calloop::channel::{self, Event as ChannelEvent};
use calloop::signals::{Signal, Signals};
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, LoopHandle, RegistrationToken};
use calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_relative_pointer, delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
        Shape, WpCursorShapeDeviceV1,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{
            cursor_shape::CursorShapeManager, AxisScroll, PointerEvent, PointerEventKind,
            PointerHandler,
        },
        relative_pointer::{RelativeMotionEvent, RelativePointerHandler, RelativePointerState},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure, SurfaceKind,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use wayland_client::{
    backend::ObjectId,
    globals::registry_queue_init,
    protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    relative_pointer::zv1::client::zwp_relative_pointer_v1::ZwpRelativePointerV1,
    viewporter::client::{
        wp_viewport::{self, WpViewport},
        wp_viewporter::{self, WpViewporter},
    },
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

enum ClipboardReadKind {
    KeyOrUrl,
    Model,
    FollowUp,
}

enum LoopMsg {
    Ipc(IpcEvent),
    MediaChanged(bool, Option<TrackInfo>),
    HwUpdated(HwStatus),
    AiCompleted(AiResult),
    UpdateChecked(UpdateStatus),
    UpdateProgress(UpdateStatus),
    ClipboardRead {
        kind: ClipboardReadKind,
        result: Result<String, String>,
    },
    ClipboardWriteFailed(String),
    PackZipImported(Result<Option<crate::core::packs::ImportedPack>, String>),
}

#[derive(Default, Clone, Copy)]
struct ToplevelInfo {
    pending_activated: bool,
    pending_fullscreen: bool,
    activated: bool,
    fullscreen: bool,
}

struct App {
    loop_handle: LoopHandle<'static, App>,
    qh: QueueHandle<App>,
    msg_tx: calloop::channel::Sender<LoopMsg>,
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    shm: Shm,
    layer: LayerSurface,
    current_layer: Layer,
    pool: SlotPool,

    _viewporter: Option<WpViewporter>,
    viewport: Option<WpViewport>,
    _fractional_scale_mgr: Option<WpFractionalScaleManagerV1>,
    _fractional_scale: Option<WpFractionalScaleV1>,
    _toplevel_mgr: Option<ZwlrForeignToplevelManagerV1>,
    toplevels: HashMap<ObjectId, ToplevelInfo>,

    cursor_shape_mgr: Option<CursorShapeManager>,
    cursor_device: Option<WpCursorShapeDeviceV1>,
    relative_pointer_state: RelativePointerState,
    relative_pointer: Option<ZwpRelativePointerV1>,
    pointer: Option<wl_pointer::WlPointer>,
    active_output: Option<wl_output::WlOutput>,

    pet: PetState,
    hw_monitor_enabled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    hw_poll_sec: std::sync::Arc<std::sync::atomic::AtomicU64>,
    renderer: Renderer,
    scale: f64,
    int_scale: i32,
    has_fractional_scale: bool,
    configured: bool,
    startup_heap_trimmed: bool,
    exit: bool,
    dirty: bool,

    last_layout: Option<SurfaceLayout>,
    last_menu_targets: Vec<MenuHitTarget>,
    last_dialog_targets: Vec<AiDialogHitTarget>,
    last_input_rects: Vec<Rect>,
    last_margins: (i32, i32),
    last_surf_size: (i32, i32),
    last_cursor: Option<Shape>,

    // Pointer & 180Hz relative drag state
    pointer_pos: (f64, f64),
    left_pressed: bool,
    press_pos: (f64, f64),
    moved_too_far: bool,
    grab_avatar_rel: (f64, f64),
    drag_acc_x: f64,
    drag_acc_y: f64,
    seen_relative_motion: bool,
    drag_pending_commit: bool,
    drag_frame_pending: bool,
    drag_last_commit: Instant,
    last_enter_serial: u32,

    // Dynamic timer tokens
    long_press_token: Option<RegistrationToken>,
    bubble_timer_token: Option<RegistrationToken>,
    menu_leave_token: Option<RegistrationToken>,
    anim_timer_token: Option<RegistrationToken>,
    pomodoro_timer_token: Option<RegistrationToken>,
    pomodoro_fast: bool,
    scroll_passthrough: bool,
    scroll_passthrough_token: Option<RegistrationToken>,
    last_scroll_restore: Option<Instant>,
}

pub fn run_daemon() -> Result<(), String> {
    let _pid_lock = PidLock::acquire()?;
    cleanup_stale_update_artifacts();

    let conn = Connection::connect_to_env()
        .map_err(|e| format!("failed to connect to Wayland display: {e}"))?;
    let (globals, event_queue) =
        registry_queue_init(&conn).map_err(|e| format!("Wayland registry init failed: {e}"))?;
    let qh = event_queue.handle();

    let registry_state = RegistryState::new(&globals);
    let seat_state = SeatState::new(&globals, &qh);
    let output_state = OutputState::new(&globals, &qh);
    let compositor =
        CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor missing: {e}"))?;
    let layer_shell =
        LayerShell::bind(&globals, &qh).map_err(|e| format!("zwlr_layer_shell_v1 missing: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm missing: {e}"))?;

    let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let fractional_mgr = globals
        .bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ())
        .ok();
    let toplevel_mgr = globals
        .bind::<ZwlrForeignToplevelManagerV1, _, _>(&qh, 1..=3, ())
        .ok();
    let cursor_shape_mgr = CursorShapeManager::bind(&globals, &qh).ok();
    let relative_pointer_state = RelativePointerState::bind(&globals, &qh);

    let saved = load_saved_pos();
    let mut config = load_config();
    let (active_pack, pack_warn) = crate::core::packs::reload_active_pack(&config.active_pack);
    config.active_pack = active_pack.id().to_string();
    crate::core::config::warn_once_if_insecure_http_key(&config.ai);
    let initial_layer = if config.auto_hide_fullscreen {
        Layer::Top
    } else {
        Layer::Overlay
    };

    let surface = compositor.create_surface(&qh);
    let layer =
        layer_shell.create_layer_surface(&qh, surface, initial_layer, Some("hakimi-pet"), None);
    layer.set_anchor(Anchor::BOTTOM | Anchor::RIGHT);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_exclusive_zone(0);

    let mut pet = PetState::new(saved.right, saved.bottom, is_roast_disabled(), config);
    pet.autostart_enabled = crate::platform::is_autostart_enabled();
    pet.ai_diagnose_hint_seen = is_ai_diagnose_hint_seen();
    let (store, amb_gen) = sync_and_load_ambient_memory(&pet.config.ai);
    pet.load_ai_memory_store_with_gen(store, amb_gen);
    if pet.config.hw_monitor {
        pet.hw_status.ram_pct = read_ram_pct();
    }
    let welcome = if let Some(warn) = pack_warn {
        warn
    } else {
        active_pack
            .welcome_override(pet.lang())
            .unwrap_or_else(|| msg_welcome(pet.lang()))
            .to_string()
    };
    pet.show_message(welcome, Mood::Paw, 6);

    let mut renderer = Renderer::new_with_lang(pet.lang());
    let init_frame = renderer.compute_frame_layout(&pet, 1.0);
    layer.set_size(
        init_frame.layout.surf_w as u32,
        init_frame.layout.surf_h as u32,
    );
    layer.set_margin(
        0,
        init_frame.layout.eff_margin_right,
        init_frame.layout.eff_margin_bottom,
        0,
    );

    let viewport = viewporter
        .as_ref()
        .map(|vp| vp.get_viewport(layer.wl_surface(), &qh, ()));
    let fractional_scale = fractional_mgr
        .as_ref()
        .map(|mgr| mgr.get_fractional_scale(layer.wl_surface(), &qh, ()));

    layer.commit();

    let pool = SlotPool::new(1024 * 1024, &shm)
        .map_err(|e| format!("failed to allocate shm pool: {e}"))?;

    let mut event_loop: EventLoop<App> =
        EventLoop::try_new().map_err(|e| format!("failed to create calloop: {e}"))?;
    let loop_handle = event_loop.handle();

    let (msg_tx, msg_rx) = channel::channel::<LoopMsg>();

    let ipc_tx = msg_tx.clone();
    spawn_ipc_server(move |ev| {
        let _ = ipc_tx.send(LoopMsg::Ipc(ev));
    })?;

    let media_tx = msg_tx.clone();
    spawn_mpris_listener(move |playing, track| {
        let _ = media_tx.send(LoopMsg::MediaChanged(playing, track));
    });

    let hw_monitor_enabled =
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(pet.config.hw_monitor));
    let hw_poll_sec =
        std::sync::Arc::new(std::sync::atomic::AtomicU64::new(pet.config.hw_poll_sec));
    let hw_enabled_bg = std::sync::Arc::clone(&hw_monitor_enabled);
    let hw_poll_bg = std::sync::Arc::clone(&hw_poll_sec);
    let hw_tx = msg_tx.clone();
    std::thread::Builder::new()
        .name("hakimi-hwmon".to_string())
        .spawn(move || {
            let mut mon: Option<LinuxSysMon> = None;
            loop {
                if !hw_enabled_bg.load(std::sync::atomic::Ordering::Relaxed) {
                    mon = None;
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
                let hw = mon.get_or_insert_with(LinuxSysMon::new).query();
                if hw_tx.send(LoopMsg::HwUpdated(hw)).is_err() {
                    break;
                }
                let mut waited = 0u64;
                loop {
                    let target = hw_poll_bg
                        .load(std::sync::atomic::Ordering::Relaxed)
                        .clamp(5, 120);
                    if waited >= target || !hw_enabled_bg.load(std::sync::atomic::Ordering::Relaxed)
                    {
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                    waited += 1;
                }
            }
        })
        .ok();

    loop_handle
        .insert_source(msg_rx, |event, _, app| {
            if let ChannelEvent::Msg(msg) = event {
                app.handle_loop_msg(msg);
            }
        })
        .map_err(|e| format!("failed to insert channel source: {e}"))?;

    if let Ok(signals) = Signals::new(&[Signal::SIGINT, Signal::SIGTERM]) {
        let _ = loop_handle.insert_source(signals, |_, _, app| {
            app.exit = true;
        });
    }

    // Idle state machine tick (every 14s)
    let _ = loop_handle.insert_source(
        Timer::from_duration(Duration::from_secs(14)),
        |_, _, app| {
            let out = app.pet.on_idle_tick();
            app.apply_outcome(out);
            TimeoutAction::ToDuration(Duration::from_secs(14))
        },
    );

    // Pomodoro + late-night care timer (scheduled dynamically via app.schedule_pomodoro_timer)

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle.clone())
        .map_err(|e| format!("failed to insert WaylandSource: {e}"))?;

    let mut app = App {
        loop_handle,
        qh,
        msg_tx,
        registry_state,
        seat_state,
        output_state,
        compositor,
        shm,
        layer,
        current_layer: initial_layer,
        pool,
        _viewporter: viewporter,
        viewport,
        _fractional_scale_mgr: fractional_mgr,
        _fractional_scale: fractional_scale,
        _toplevel_mgr: toplevel_mgr,
        toplevels: HashMap::new(),
        cursor_shape_mgr,
        cursor_device: None,
        relative_pointer_state,
        relative_pointer: None,
        pointer: None,
        active_output: None,
        pet,
        hw_monitor_enabled,
        hw_poll_sec,
        renderer,
        scale: 1.0,
        int_scale: 1,
        has_fractional_scale: false,
        configured: false,
        startup_heap_trimmed: false,
        exit: false,
        dirty: true,
        last_layout: None,
        last_menu_targets: Vec::new(),
        last_dialog_targets: Vec::new(),
        last_input_rects: Vec::new(),
        last_margins: (
            init_frame.layout.eff_margin_right,
            init_frame.layout.eff_margin_bottom,
        ),
        last_surf_size: (init_frame.layout.surf_w, init_frame.layout.surf_h),
        last_cursor: None,
        pointer_pos: (0.0, 0.0),
        left_pressed: false,
        press_pos: (0.0, 0.0),
        moved_too_far: false,
        grab_avatar_rel: (0.0, 0.0),
        drag_acc_x: 0.0,
        drag_acc_y: 0.0,
        seen_relative_motion: false,
        drag_pending_commit: false,
        drag_frame_pending: false,
        drag_last_commit: Instant::now(),
        last_enter_serial: 0,
        long_press_token: None,
        bubble_timer_token: None,
        menu_leave_token: None,
        anim_timer_token: None,
        pomodoro_timer_token: None,
        pomodoro_fast: false,
        scroll_passthrough: false,
        scroll_passthrough_token: None,
        last_scroll_restore: None,
    };

    app.schedule_bubble_timer(Duration::from_secs(6));
    app.schedule_anim_timer();
    app.schedule_pomodoro_timer(Duration::from_secs(5));

    while !app.exit {
        if app.dirty && app.configured {
            app.redraw();
        }
        event_loop
            .dispatch(Some(Duration::from_millis(500)), &mut app)
            .map_err(|e| format!("event loop error: {e}"))?;
        if app.dirty && app.configured && !app.exit {
            app.redraw();
        }
    }

    Ok(())
}

impl App {
    fn handle_loop_msg(&mut self, msg: LoopMsg) {
        match msg {
            LoopMsg::Ipc(IpcEvent::Request { req, reply_tx }) => {
                let (out, reply) = self.pet.handle_ipc(req);
                if let (Some(tx), Some(body)) = (reply_tx, reply) {
                    let _ = tx.send(body);
                }
                self.apply_outcome(out);
            }
            LoopMsg::MediaChanged(playing, track) => {
                let out = self.pet.on_media_state(playing, track);
                self.apply_outcome(out);
            }
            LoopMsg::HwUpdated(hw) => {
                let out = self.pet.on_hw_updated(hw);
                self.apply_outcome(out);
            }
            LoopMsg::AiCompleted(res) => {
                let out = self.pet.on_ai_result(res);
                self.apply_outcome(out);
            }
            LoopMsg::UpdateChecked(status) => {
                let out = self.pet.on_update_checked(status);
                self.apply_outcome(out);
            }
            LoopMsg::UpdateProgress(status) => {
                let out = self.pet.on_update_progress(status);
                self.apply_outcome(out);
            }
            LoopMsg::ClipboardRead { kind, result } => {
                let out = match kind {
                    ClipboardReadKind::KeyOrUrl => self.pet.apply_clipboard_ai_text(result),
                    ClipboardReadKind::Model => self.pet.apply_clipboard_ai_model(result),
                    ClipboardReadKind::FollowUp => self.pet.apply_clipboard_ai_followup(result),
                };
                self.apply_outcome(out);
            }
            LoopMsg::ClipboardWriteFailed(err) => {
                if let Some(dlg) = self.pet.ai_dialog.as_mut() {
                    dlg.copied = false;
                    dlg.cmd_copied = false;
                    dlg.status_hint = Some(format!("❌ {err}"));
                    self.dirty = true;
                } else {
                    let out = self.pet.show_message(format!("❌ {err}"), Mood::Sweat, 4);
                    self.apply_outcome(out);
                }
            }
            LoopMsg::PackZipImported(result) => {
                let out = self.pet.on_pack_zip_imported(result);
                self.apply_outcome(out);
            }
        }
    }

    fn sync_hidden_pointer_state(&mut self) {
        if self.pet.is_hidden() {
            self.left_pressed = false;
            self.moved_too_far = false;
            self.drag_acc_x = 0.0;
            self.drag_acc_y = 0.0;
            self.seen_relative_motion = false;
            self.drag_pending_commit = false;
            self.drag_frame_pending = false;
            self.cancel_long_press_timer();
            self.cancel_menu_leave_timer();
            self.set_cursor(Shape::Default);
        }
    }

    fn save_config_checked(&mut self) {
        if let Err(e) = save_config(&self.pet.config) {
            eprintln!("[hakimi-pet] {e}");
        }
    }

    fn apply_outcome(&mut self, out: StateOutcome) {
        if out.quit {
            self.exit = true;
            return;
        }
        if let Some((r, b)) = out.save_pos {
            save_pos(r, b);
        }
        self.hw_monitor_enabled.store(
            self.pet.config.hw_monitor,
            std::sync::atomic::Ordering::Relaxed,
        );
        self.hw_poll_sec.store(
            self.pet.config.hw_poll_sec,
            std::sync::atomic::Ordering::Relaxed,
        );
        if out.save_config {
            self.save_config_checked();
        }
        if out.reload_pack {
            self.renderer.reload_pack_assets();
        }
        if out.reload_ai_memory {
            crate::core::config::warn_once_if_insecure_http_key(&self.pet.config.ai);
            let (store, gen) = sync_and_load_ambient_memory(&self.pet.config.ai);
            self.pet.load_ai_memory_store_with_gen(store, gen);
        } else if out.save_ai_memory {
            if !self.pet.config.ai.persist_context || !self.pet.config.ai.memory_enabled() {
                let (store, gen) = sync_and_load_ambient_memory(&self.pet.config.ai);
                self.pet.load_ai_memory_store_with_gen(store, gen);
            } else {
                match save_memory_store_if_gen(
                    "ambient",
                    &self.pet.ai_memory_store(),
                    self.pet.ai_ambient_gen,
                ) {
                    Ok(true) => {}
                    Ok(false) => {
                        let (amb_max_chars, amb_max_summary, amb_ratio) =
                            self.pet.config.ai.effective_context_limits("ambient");
                        let (store, gen) = load_memory_store_with_gen(
                            "ambient",
                            self.pet.config.ai.effective_memory_turns(),
                            self.pet.config.ai.memory_ttl_mins,
                            amb_max_chars,
                            amb_max_summary,
                            amb_ratio,
                        );
                        self.pet.load_ai_memory_store_with_gen(store, gen);
                    }
                    Err(e) => {
                        eprintln!("[hakimi-pet] warning: failed to save AI memory: {e}");
                    }
                }
            }
        }
        if let Some(scope) = out.clear_ai_memory {
            match scope {
                crate::core::pet::AiMemoryClearScope::Ambient => {
                    crate::core::ai::clear_memory("ambient");
                    self.pet.ai_ambient_gen = memory_generation("ambient");
                }
                crate::core::pet::AiMemoryClearScope::Chat => {
                    crate::core::ai::clear_memory("chat");
                }
                crate::core::pet::AiMemoryClearScope::All => {
                    clear_all_memory();
                    self.pet.ai_ambient_gen = memory_generation("ambient");
                }
            }
        }
        if out.mark_ai_diagnose_hint_seen {
            mark_ai_diagnose_hint_seen();
        }
        if let Some(clip) = out.copy_to_clipboard {
            let tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-clip-write".to_string())
                .spawn(move || {
                    if let Err(e) = crate::platform::write_clipboard_text(&clip) {
                        let _ = tx.send(LoopMsg::ClipboardWriteFailed(e));
                    }
                });
        }
        if let Some(url) = out.open_url {
            let _ = crate::platform::open_url(&url);
        }
        if out.check_update {
            let upd_tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-update".to_string())
                .spawn(move || {
                    let status = check_latest_release();
                    let _ = upd_tx.send(LoopMsg::UpdateChecked(status));
                });
        }
        if out.install_update {
            let upd_tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-updater".to_string())
                .spawn(move || {
                    let tx_stage = upd_tx.clone();
                    match perform_self_update(
                        |st| {
                            let _ = tx_stage.send(LoopMsg::UpdateProgress(st));
                        },
                        true,
                    ) {
                        Ok(crate::core::update::UpdateOutcome::AlreadyUpToDate { latest }) => {
                            let _ = upd_tx
                                .send(LoopMsg::UpdateChecked(UpdateStatus::UpToDate { latest }));
                        }
                        Ok(crate::core::update::UpdateOutcome::UpdatedAndRestarting { .. }) => {}
                        Err(e) => {
                            let _ = upd_tx.send(LoopMsg::UpdateProgress(UpdateStatus::Error(e)));
                        }
                    }
                });
        }
        if out.refresh_autostart {
            let actual = crate::platform::is_autostart_enabled();
            if self.pet.autostart_enabled != actual {
                self.pet.autostart_enabled = actual;
                self.dirty = true;
            }
        }
        if let Some(target) = out.set_autostart {
            let res = crate::platform::set_autostart_enabled(target);
            let actual = crate::platform::is_autostart_enabled();
            let r_out = self.pet.on_autostart_result(actual, res);
            self.apply_outcome(r_out);
        }
        if out.toggle_roast {
            self.pet.roast_disabled = toggle_roast_disabled();
            let msg = msg_roast_toggled(self.pet.lang(), self.pet.roast_disabled);
            let mood = if self.pet.roast_disabled {
                Mood::Sleepy
            } else {
                Mood::Sparkle
            };
            let msg_out = self.pet.show_message(msg, mood, 4);
            self.apply_outcome(msg_out);
        }
        if out.paste_ai_clipboard {
            let tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-clip-read".to_string())
                .spawn(move || {
                    let result = crate::platform::read_clipboard_text();
                    let _ = tx.send(LoopMsg::ClipboardRead {
                        kind: ClipboardReadKind::KeyOrUrl,
                        result,
                    });
                });
        }
        if out.paste_ai_model_clipboard {
            let tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-clip-read".to_string())
                .spawn(move || {
                    let result = crate::platform::read_clipboard_text();
                    let _ = tx.send(LoopMsg::ClipboardRead {
                        kind: ClipboardReadKind::Model,
                        result,
                    });
                });
        }
        if out.follow_up_ai_clipboard {
            let tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-clip-read".to_string())
                .spawn(move || {
                    let result = crate::platform::read_clipboard_text();
                    let _ = tx.send(LoopMsg::ClipboardRead {
                        kind: ClipboardReadKind::FollowUp,
                        result,
                    });
                });
        }
        if out.open_config_file {
            self.save_config_checked();
            let path = config_path();
            let msg_out = match crate::platform::open_config_file(&path) {
                Ok(()) => self
                    .pet
                    .show_message(msg_config_opened(self.pet.lang()), Mood::Peace, 5),
                Err(e) => self
                    .pet
                    .show_message(format!("open config failed: {e}"), Mood::Sweat, 5),
            };
            self.apply_outcome(msg_out);
        }
        if out.import_pack_zip {
            let tx = self.msg_tx.clone();
            let title = crate::core::i18n::msg_pack_picker_title(self.pet.lang()).to_string();
            let _ = std::thread::Builder::new()
                .name("hakimi-pack-import".to_string())
                .spawn(move || {
                    let res = match crate::platform::pick_zip_file(&title) {
                        Ok(Some(path)) => crate::core::packs::import_pack_from_zip(&path).map(Some),
                        Ok(None) => Ok(None),
                        Err(e) => Err(e),
                    };
                    let _ = tx.send(LoopMsg::PackZipImported(res));
                });
        }
        if out.cancel_bubble_timer {
            if let Some(tok) = self.bubble_timer_token.take() {
                self.loop_handle.remove(tok);
            }
        }
        if let Some(dur) = out.bubble_timeout {
            self.schedule_bubble_timer(dur);
        }
        if let Some(req) = out.ai_request {
            let ai_tx = self.msg_tx.clone();
            let _ = std::thread::Builder::new()
                .name("hakimi-ai".to_string())
                .spawn(move || {
                    let res = execute_ambient_request(req);
                    let _ = ai_tx.send(LoopMsg::AiCompleted(res));
                });
        }
        if self.pet.pomodoro_end.is_some() && !self.pomodoro_fast {
            self.schedule_pomodoro_timer(Duration::from_secs(1));
        }
        self.sync_hidden_pointer_state();
        if out.needs_redraw {
            self.dirty = true;
            self.schedule_anim_timer();
        }
    }

    fn schedule_pomodoro_timer(&mut self, initial: Duration) {
        if let Some(tok) = self.pomodoro_timer_token.take() {
            self.loop_handle.remove(tok);
        }
        self.pomodoro_fast = self.pet.pomodoro_end.is_some();
        if let Ok(tok) =
            self.loop_handle
                .insert_source(Timer::from_duration(initial), |_, _, app| {
                    let out = app.pet.check_timers_tick();
                    app.apply_outcome(out);
                    if app.pet.menu_open && app.pet.pomodoro_remaining_secs().is_some() {
                        app.dirty = true;
                    }
                    app.pomodoro_fast = app.pet.pomodoro_end.is_some();
                    let next = if app.pomodoro_fast {
                        Duration::from_secs(1)
                    } else {
                        Duration::from_secs(15)
                    };
                    TimeoutAction::ToDuration(next)
                })
        {
            self.pomodoro_timer_token = Some(tok);
        }
    }

    fn schedule_anim_timer(&mut self) {
        if let Some(tok) = self.anim_timer_token.take() {
            self.loop_handle.remove(tok);
        }
        let delay = self.pet.next_animation_delay();
        if let Ok(tok) = self
            .loop_handle
            .insert_source(Timer::from_duration(delay), |_, _, app| {
                if app.pet.advance_animation() && app.configured && !app.pet.dragging {
                    app.dirty = true;
                }
                TimeoutAction::ToDuration(app.pet.next_animation_delay())
            })
        {
            self.anim_timer_token = Some(tok);
        }
    }

    fn schedule_bubble_timer(&mut self, dur: Duration) {
        if let Some(tok) = self.bubble_timer_token.take() {
            self.loop_handle.remove(tok);
        }
        if let Ok(tok) = self
            .loop_handle
            .insert_source(Timer::from_duration(dur), |_, _, app| {
                app.bubble_timer_token = None;
                let out = app.pet.on_bubble_timeout();
                app.apply_outcome(out);
                TimeoutAction::Drop
            })
        {
            self.bubble_timer_token = Some(tok);
        }
    }

    fn cancel_long_press_timer(&mut self) {
        if let Some(tok) = self.long_press_token.take() {
            self.loop_handle.remove(tok);
        }
    }

    fn cancel_menu_leave_timer(&mut self) {
        if let Some(tok) = self.menu_leave_token.take() {
            self.loop_handle.remove(tok);
        }
    }

    fn set_cursor(&mut self, shape: Shape) {
        if self.last_cursor == Some(shape) {
            return;
        }
        if let Some(dev) = &self.cursor_device {
            if self.last_enter_serial != 0 {
                dev.set_shape(self.last_enter_serial, shape);
                self.last_cursor = Some(shape);
            }
        }
    }

    fn sync_output_bounds(&mut self, output: &wl_output::WlOutput) {
        if let Some(info) = self.output_state.info(output) {
            if let Some((w, h)) = info.logical_size {
                if self.pet.update_screen_bounds(w, h) {
                    self.dirty = true;
                }
            }
        }
    }

    fn hit_menu_target(&self, x: f64, y: f64) -> Option<(usize, &MenuHitTarget, f64)> {
        let lay = self.last_layout.as_ref()?;
        let m_rect = lay.menu_rect?;
        if !m_rect.contains(x, y) {
            return None;
        }
        let lx = x - m_rect.x as f64;
        let ly = y - m_rect.y as f64;
        for (idx, target) in self.last_menu_targets.iter().enumerate() {
            match target {
                MenuHitTarget::Click { rect, .. } => {
                    if rect.contains(lx, ly) {
                        return Some((idx, target, 0.0));
                    }
                }
                MenuHitTarget::Slider {
                    rect, track_rect, ..
                } => {
                    if rect.contains(lx, ly) {
                        let ratio = ((lx - track_rect.x as f64) / track_rect.w.max(1) as f64)
                            .clamp(0.0, 1.0);
                        return Some((idx, target, ratio));
                    }
                }
            }
        }
        None
    }

    fn hit_dialog_target(&self, x: f64, y: f64) -> Option<(usize, AiDialogAction)> {
        let lay = self.last_layout.as_ref()?;
        let d_rect = lay.dialog_rect?;
        if !d_rect.contains(x, y) {
            return None;
        }
        let lx = x - d_rect.x as f64;
        let ly = y - d_rect.y as f64;
        for (idx, target) in self.last_dialog_targets.iter().enumerate() {
            if target.rect.contains(lx, ly) {
                return Some((idx, target.action));
            }
        }
        None
    }

    fn set_empty_input_region_now(&mut self) {
        if let Ok(region) = Region::new(&self.compositor) {
            self.layer
                .wl_surface()
                .set_input_region(Some(region.wl_region()));
            self.layer.commit();
            self.last_input_rects.clear();
        }
    }

    fn restore_input_region_now(&mut self) {
        let target = if self.pet.is_hidden() {
            Vec::new()
        } else {
            self.last_layout
                .as_ref()
                .map(|l| l.input_rects.clone())
                .unwrap_or_default()
        };
        if self.last_input_rects != target {
            if let Ok(region) = Region::new(&self.compositor) {
                for r in &target {
                    region.add(r.x, r.y, r.w, r.h);
                }
                self.layer
                    .wl_surface()
                    .set_input_region(Some(region.wl_region()));
                self.layer.commit();
            }
            self.last_input_rects = target;
        }
    }

    fn activate_scroll_passthrough(&mut self) {
        self.scroll_passthrough = true;
        self.set_empty_input_region_now();
        if let Some(tok) = self.scroll_passthrough_token.take() {
            self.loop_handle.remove(tok);
        }
        let dur = if self
            .last_scroll_restore
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            Duration::from_millis(1500)
        } else {
            Duration::from_millis(900)
        };
        if let Ok(tok) = self
            .loop_handle
            .insert_source(Timer::from_duration(dur), |_, _, app| {
                app.scroll_passthrough_token = None;
                app.scroll_passthrough = false;
                app.last_scroll_restore = Some(Instant::now());
                app.restore_input_region_now();
                TimeoutAction::Drop
            })
        {
            self.scroll_passthrough_token = Some(tok);
        }
    }

    fn slider_ratio_at_x(&self, kind: SliderKind, x: f64) -> Option<f32> {
        let lay = self.last_layout.as_ref()?;
        let m_rect = lay.menu_rect?;
        let lx = x - m_rect.x as f64;
        for target in &self.last_menu_targets {
            if let MenuHitTarget::Slider {
                track_rect,
                kind: k,
                ..
            } = target
            {
                if *k == kind {
                    return Some(
                        ((lx - track_rect.x as f64) / track_rect.w.max(1) as f64).clamp(0.0, 1.0)
                            as f32,
                    );
                }
            }
        }
        None
    }

    fn start_drag_now(&mut self, initial_delta: Option<(f64, f64)>) {
        self.cancel_long_press_timer();
        if initial_delta.is_none() {
            if let Some(lay) = self.last_layout.as_ref() {
                self.grab_avatar_rel = (
                    self.pointer_pos.0 - lay.avatar_rect.x as f64,
                    self.pointer_pos.1 - lay.avatar_rect.y as f64,
                );
            }
        }
        let (dx, dy) = initial_delta.unwrap_or((0.0, 0.0));
        self.drag_acc_x = dx;
        self.drag_acc_y = dy;
        self.seen_relative_motion = false;
        self.drag_pending_commit = false;
        self.drag_frame_pending = false;
        let out = self.pet.enter_drag();
        self.apply_outcome(out);
        self.set_cursor(Shape::Grabbing);
        if dx != 0.0 || dy != 0.0 {
            self.flush_drag_frame();
        }
    }

    fn flush_drag_frame(&mut self) {
        self.drag_pending_commit = false;
        let step_x = self.drag_acc_x.trunc() as i32;
        let step_y = self.drag_acc_y.trunc() as i32;
        if step_x == 0 && step_y == 0 {
            return;
        }
        self.drag_acc_x -= step_x as f64;
        self.drag_acc_y -= step_y as f64;

        let moved = self.pet.apply_drag_delta(step_x, step_y);
        if moved {
            let (eff_r, eff_b) = if let Some(lay) = self.last_layout.as_ref() {
                let av = self.pet.avatar_size();
                let extra_r = (lay.surf_w - (lay.avatar_visual_x + av)).max(0);
                let extra_b = (lay.surf_h - (lay.avatar_rect.y + lay.avatar_rect.h)).max(0);
                (
                    (self.pet.margin_right - extra_r).max(0),
                    (self.pet.margin_bottom - extra_b).max(0),
                )
            } else {
                (self.pet.margin_right, self.pet.margin_bottom)
            };
            if self.last_margins != (eff_r, eff_b) {
                self.layer.set_margin(0, eff_r, eff_b, 0);
                self.last_margins = (eff_r, eff_b);
            }
            if self.pet.ai_dialog.is_some() || (self.pet.config.animations && !self.pet.stealth) {
                self.redraw_core(false);
            }
            self.drag_frame_pending = true;
            self.drag_last_commit = Instant::now();
            let surf = self.layer.wl_surface();
            surf.frame(&self.qh, surf.clone());
            self.layer.commit();
        }
    }

    fn redraw(&mut self) {
        self.redraw_core(true);
    }

    fn redraw_core(&mut self, request_commit: bool) {
        let frame = self.renderer.compute_frame_layout(&self.pet, self.scale);
        if let Some(dlg) = self.pet.ai_dialog.as_mut() {
            dlg.max_scroll_y = frame.dialog_max_scroll_y;
            dlg.scroll_y = dlg.scroll_y.clamp(0, dlg.max_scroll_y);
        }
        let float_px = self.pet.current_float_px();
        let rgba = self
            .renderer
            .render_frame(&self.pet, &frame, self.scale, float_px);

        let phys_w = frame.phys_w as i32;
        let phys_h = frame.phys_h as i32;
        let stride = phys_w * 4;
        let frame_bytes = (stride as usize).saturating_mul(phys_h as usize);
        if frame_bytes <= 1024 * 1024 && self.pool.len() >= 4 * 1024 * 1024 {
            if let Ok(fresh) = SlotPool::new((frame_bytes * 2).max(1024 * 1024), &self.shm) {
                self.pool = fresh;
            }
        }

        let Ok((buffer, canvas)) =
            self.pool
                .create_buffer(phys_w, phys_h, stride, wl_shm::Format::Argb8888)
        else {
            return;
        };
        self.dirty = false;
        copy_rgba_to_bgra(rgba, &mut canvas[..rgba.len()]);

        let surf_w = frame.layout.surf_w;
        let surf_h = frame.layout.surf_h;
        if self.last_surf_size != (surf_w, surf_h) {
            self.layer.set_size(surf_w as u32, surf_h as u32);
            self.last_surf_size = (surf_w, surf_h);
        }

        let margins = (
            frame.layout.eff_margin_right,
            frame.layout.eff_margin_bottom,
        );
        if self.last_margins != margins {
            self.layer.set_margin(0, margins.0, margins.1, 0);
            self.last_margins = margins;
        }

        if let Some(vp) = &self.viewport {
            vp.set_destination(surf_w, surf_h);
        } else {
            self.layer.wl_surface().set_buffer_scale(self.int_scale);
        }

        let target_input_rects = if self.pet.is_hidden() || self.scroll_passthrough {
            Vec::new()
        } else {
            frame.layout.input_rects.clone()
        };
        if self.last_input_rects != target_input_rects {
            if let Ok(region) = Region::new(&self.compositor) {
                for r in &target_input_rects {
                    region.add(r.x, r.y, r.w, r.h);
                }
                self.layer
                    .wl_surface()
                    .set_input_region(Some(region.wl_region()));
            }
            self.last_input_rects = target_input_rects;
        }

        let desired_layer = if self.pet.config.auto_hide_fullscreen {
            Layer::Top
        } else {
            Layer::Overlay
        };
        if self.current_layer != desired_layer {
            let supports_set_layer =
                matches!(self.layer.kind(), SurfaceKind::Wlr(wlr) if wlr.version() >= 2);
            if supports_set_layer {
                self.layer.set_layer(desired_layer);
                self.current_layer = desired_layer;
            }
        }

        let wl_surf = self.layer.wl_surface();
        let _ = buffer.attach_to(wl_surf);
        wl_surf.damage_buffer(0, 0, phys_w, phys_h);
        if request_commit {
            self.layer.commit();
        }

        self.last_menu_targets = frame.menu_targets;
        self.last_dialog_targets = frame.dialog_targets;
        self.last_layout = Some(frame.layout);

        if !self.startup_heap_trimmed && self.configured {
            self.startup_heap_trimmed = true;
            crate::render::release_heap_to_os();
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        if surface != self.layer.wl_surface() || new_factor <= 0 {
            return;
        }
        self.int_scale = new_factor;
        if !self.has_fractional_scale {
            self.scale = new_factor as f64;
            self.dirty = true;
        }
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        if surface == self.layer.wl_surface() {
            self.drag_frame_pending = false;
            if self.pet.dragging && self.drag_pending_commit {
                self.flush_drag_frame();
            }
        }
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
    ) {
        if surface == self.layer.wl_surface() {
            self.active_output = Some(output.clone());
            self.sync_output_bounds(output);
        }
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if self.active_output.is_none() {
            self.active_output = Some(output.clone());
            self.sync_output_bounds(&output);
        }
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if self.active_output.as_ref() == Some(&output) || self.active_output.is_none() {
            self.sync_output_bounds(&output);
        }
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if self.active_output.as_ref() == Some(&output) {
            self.active_output = None;
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if !self.configured {
            self.configured = true;
            self.dirty = true;
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            if let Ok(pointer) = self.seat_state.get_pointer(qh, &seat) {
                if let Some(mgr) = &self.cursor_shape_mgr {
                    self.cursor_device = Some(mgr.get_shape_device(&pointer, qh));
                }
                self.relative_pointer = self
                    .relative_pointer_state
                    .get_relative_pointer(&pointer, qh)
                    .ok();
                self.pointer = Some(pointer);
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            self.cancel_long_press_timer();
            self.left_pressed = false;
            self.moved_too_far = false;
            if self.pet.active_slider.take().is_some() {
                self.save_config_checked();
            }
            if self.pet.dragging {
                self.flush_drag_frame();
                self.drag_pending_commit = false;
                self.drag_frame_pending = false;
                let out = self.pet.end_drag();
                self.apply_outcome(out);
            }
            if let Some(rp) = self.relative_pointer.take() {
                rp.destroy();
            }
            if let Some(dev) = self.cursor_device.take() {
                dev.destroy();
            }
            if let Some(ptr) = self.pointer.take() {
                ptr.release();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl RelativePointerHandler for App {
    fn relative_pointer_motion(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _relative_pointer: &ZwpRelativePointerV1,
        _pointer: &wl_pointer::WlPointer,
        event: RelativeMotionEvent,
    ) {
        if !self.pet.dragging || self.pet.is_hidden() {
            return;
        }
        self.seen_relative_motion = true;
        self.drag_acc_x += event.delta.0;
        self.drag_acc_y += event.delta.1;
        self.drag_pending_commit = true;

        if !self.drag_frame_pending || self.drag_last_commit.elapsed() >= Duration::from_millis(16)
        {
            self.flush_drag_frame();
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for ev in events {
            if &ev.surface != self.layer.wl_surface() {
                continue;
            }
            match ev.kind {
                PointerEventKind::Enter { serial } => {
                    self.last_enter_serial = serial;
                    self.pointer_pos = ev.position;
                    self.cancel_menu_leave_timer();
                    self.last_cursor = None;
                    if self.pet.dragging {
                        self.set_cursor(Shape::Grabbing);
                    } else if self.hit_menu_target(ev.position.0, ev.position.1).is_some()
                        || self
                            .hit_dialog_target(ev.position.0, ev.position.1)
                            .is_some()
                        || (self.pet.bubble_is_actionable()
                            && self
                                .last_layout
                                .as_ref()
                                .and_then(|l| l.bubble_rect)
                                .is_some_and(|b| b.contains(ev.position.0, ev.position.1)))
                    {
                        self.set_cursor(Shape::Pointer);
                    } else {
                        self.set_cursor(Shape::Default);
                    }
                }
                PointerEventKind::Leave { .. } => {
                    if self.pet.menu_open && self.pet.active_slider.is_none() {
                        self.cancel_menu_leave_timer();
                        if let Ok(tok) = self.loop_handle.insert_source(
                            Timer::from_duration(Duration::from_millis(1600)),
                            |_, _, app| {
                                app.menu_leave_token = None;
                                let out = app.pet.dismiss_menu();
                                app.apply_outcome(out);
                                TimeoutAction::Drop
                            },
                        ) {
                            self.menu_leave_token = Some(tok);
                        }
                    }
                    if self.pet.menu_hover.is_some() && self.pet.active_slider.is_none() {
                        self.pet.menu_hover = None;
                        self.dirty = true;
                    }
                    if self.pet.ai_dialog_hover.is_some() {
                        self.pet.ai_dialog_hover = None;
                        self.dirty = true;
                    }
                }
                PointerEventKind::Motion { .. } => {
                    if self.pet.is_hidden() {
                        self.sync_hidden_pointer_state();
                        continue;
                    }
                    self.pointer_pos = ev.position;
                    let (mx, my) = ev.position;

                    if let Some(kind) = self.pet.active_slider {
                        if let Some(ratio) = self.slider_ratio_at_x(kind, mx) {
                            let out = self.pet.apply_slider_value(kind, ratio);
                            self.apply_outcome(out);
                        }
                        continue;
                    }

                    if self.pet.dragging {
                        // RelativePointerHandler drives 180Hz dragging; fallback only if unavailable.
                        if !self.seen_relative_motion {
                            if let Some(lay) = self.last_layout.as_ref() {
                                let curr_rel_x = mx - lay.avatar_rect.x as f64;
                                let curr_rel_y = my - lay.avatar_rect.y as f64;
                                self.drag_acc_x = curr_rel_x - self.grab_avatar_rel.0;
                                self.drag_acc_y = curr_rel_y - self.grab_avatar_rel.1;
                                self.drag_pending_commit = true;
                                if !self.drag_frame_pending
                                    || self.drag_last_commit.elapsed() >= Duration::from_millis(16)
                                {
                                    self.flush_drag_frame();
                                }
                            }
                        }
                        continue;
                    }

                    if self.left_pressed {
                        let dist = ((mx - self.press_pos.0).powi(2)
                            + (my - self.press_pos.1).powi(2))
                        .sqrt();
                        if PetState::can_start_motion_drag(
                            self.left_pressed,
                            self.pet.dragging,
                            self.pet.is_hidden(),
                            dist,
                            DRAG_CANCEL_DIST_PX,
                        ) {
                            self.moved_too_far = true;
                            self.start_drag_now(Some((
                                mx - self.press_pos.0,
                                my - self.press_pos.1,
                            )));
                            continue;
                        }
                    }

                    if self.pet.menu_open {
                        let new_hover = self.hit_menu_target(mx, my).map(|(i, _, _)| i);
                        if new_hover != self.pet.menu_hover {
                            self.pet.menu_hover = new_hover;
                            self.dirty = true;
                        }
                        self.set_cursor(if new_hover.is_some() {
                            Shape::Pointer
                        } else {
                            Shape::Default
                        });
                    } else if self.pet.ai_dialog.is_some() {
                        let new_hover = self.hit_dialog_target(mx, my).map(|(i, _)| i);
                        if new_hover != self.pet.ai_dialog_hover {
                            self.pet.ai_dialog_hover = new_hover;
                            self.dirty = true;
                        }
                        self.set_cursor(if new_hover.is_some() {
                            Shape::Pointer
                        } else {
                            Shape::Default
                        });
                    } else if self.pet.bubble_is_actionable()
                        && self
                            .last_layout
                            .as_ref()
                            .and_then(|l| l.bubble_rect)
                            .is_some_and(|b| b.contains(mx, my))
                    {
                        self.set_cursor(Shape::Pointer);
                    } else {
                        self.set_cursor(Shape::Default);
                    }
                }
                PointerEventKind::Press { button, .. } => {
                    if self.pet.is_hidden() {
                        self.sync_hidden_pointer_state();
                        continue;
                    }
                    let (px, py) = ev.position;
                    self.pointer_pos = ev.position;

                    if button == BTN_LEFT {
                        if self.pet.menu_open {
                            enum HitKind {
                                Action(MenuAction),
                                Slider(SliderKind, f32),
                                InsidePadding,
                                Outside,
                            }
                            let in_menu = self
                                .last_layout
                                .as_ref()
                                .and_then(|l| l.menu_rect)
                                .is_some_and(|r| r.contains(px, py));
                            let hit = match self.hit_menu_target(px, py) {
                                Some((_, MenuHitTarget::Click { action, .. }, _)) => {
                                    HitKind::Action(*action)
                                }
                                Some((_, MenuHitTarget::Slider { kind, .. }, ratio)) => {
                                    HitKind::Slider(*kind, ratio as f32)
                                }
                                None if in_menu => HitKind::InsidePadding,
                                None => HitKind::Outside,
                            };

                            match hit {
                                HitKind::Action(action) => {
                                    let out = self.pet.execute_menu_action(action);
                                    self.apply_outcome(out);
                                    self.set_cursor(Shape::Default);
                                }
                                HitKind::Slider(kind, ratio) => {
                                    self.pet.active_slider = Some(kind);
                                    let out = self.pet.apply_slider_value(kind, ratio);
                                    self.apply_outcome(out);
                                }
                                HitKind::InsidePadding => {}
                                HitKind::Outside => {
                                    let out = self.pet.dismiss_menu();
                                    self.apply_outcome(out);
                                    self.set_cursor(Shape::Default);
                                }
                            }
                            continue;
                        }

                        if self.pet.ai_dialog.is_some()
                            && self
                                .last_layout
                                .as_ref()
                                .and_then(|l| l.dialog_rect)
                                .is_some_and(|r| r.contains(px, py))
                        {
                            if let Some((_, action)) = self.hit_dialog_target(px, py) {
                                let out = self.pet.execute_ai_dialog_action(action);
                                self.apply_outcome(out);
                                self.set_cursor(Shape::Default);
                            }
                            continue;
                        }

                        if let Some(lay) = self.last_layout.as_ref() {
                            if let Some(b_rect) = lay.bubble_rect {
                                if b_rect.contains(px, py) {
                                    let out = self.pet.on_bubble_click();
                                    self.apply_outcome(out);
                                    continue;
                                }
                            }
                            if lay.avatar_rect.contains(px, py) {
                                self.left_pressed = true;
                                self.press_pos = ev.position;
                                self.moved_too_far = false;
                                self.grab_avatar_rel =
                                    (px - lay.avatar_rect.x as f64, py - lay.avatar_rect.y as f64);
                                self.cancel_long_press_timer();
                                if let Ok(tok) = self.loop_handle.insert_source(
                                    Timer::from_duration(Duration::from_millis(LONG_PRESS_MS)),
                                    |_, _, app| {
                                        app.long_press_token = None;
                                        if PetState::can_enter_long_press_drag(
                                            app.left_pressed,
                                            app.pet.dragging,
                                            app.pet.is_hidden(),
                                        ) {
                                            app.moved_too_far = true;
                                            app.start_drag_now(None);
                                        }
                                        TimeoutAction::Drop
                                    },
                                ) {
                                    self.long_press_token = Some(tok);
                                }
                            }
                        }
                    } else if button == BTN_RIGHT {
                        if let Some(lay) = self.last_layout.as_ref() {
                            if lay.avatar_rect.contains(px, py) || self.pet.menu_open {
                                let out = self.pet.right_click();
                                self.apply_outcome(out);
                            }
                        }
                    } else if button == BTN_MIDDLE && !self.pet.stealth {
                        let out = self.pet.hide_bubble();
                        self.apply_outcome(out);
                    }
                }
                PointerEventKind::Release { button, .. } => {
                    if button == BTN_LEFT {
                        if self.pet.is_hidden() {
                            self.sync_hidden_pointer_state();
                            continue;
                        }
                        if self.pet.active_slider.take().is_some() {
                            self.save_config_checked();
                            continue;
                        }
                        self.cancel_long_press_timer();
                        let was_pressed = self.left_pressed;
                        self.left_pressed = false;
                        if self.pet.dragging {
                            self.flush_drag_frame();
                            self.drag_pending_commit = false;
                            self.drag_frame_pending = false;
                            let out = self.pet.end_drag();
                            self.apply_outcome(out);
                            self.set_cursor(Shape::Default);
                        } else if was_pressed && !self.moved_too_far && !self.pet.stealth {
                            if self.pet.config.hw_monitor {
                                self.pet.hw_status.ram_pct = read_ram_pct();
                            }
                            let out = self.pet.short_click();
                            self.apply_outcome(out);
                        }
                    }
                }
                PointerEventKind::Axis {
                    horizontal,
                    vertical,
                    ..
                } => {
                    if self.pet.is_hidden() {
                        continue;
                    }
                    let delta = axis_scroll_steps(vertical);
                    let h_delta = axis_scroll_steps(horizontal);
                    if delta.abs() <= 0.01 && h_delta.abs() <= 0.01 {
                        continue;
                    }
                    let over_scrollable_dialog = !self.pet.menu_open
                        && self
                            .pet
                            .ai_dialog
                            .as_ref()
                            .is_some_and(|d| d.max_scroll_y > 0)
                        && self
                            .last_layout
                            .as_ref()
                            .and_then(|l| l.dialog_rect)
                            .is_some_and(|r| r.contains(self.pointer_pos.0, self.pointer_pos.1));
                    if over_scrollable_dialog && delta.abs() > 0.01 {
                        if self.pet.scroll_ai_dialog((delta * 32.0).round() as i32) {
                            self.dirty = true;
                        }
                        continue;
                    }
                    if self.pet.menu_open {
                        if delta.abs() > 0.01 {
                            enum WheelHit {
                                Slider(SliderKind),
                                Action(MenuAction),
                            }
                            let hit = match self
                                .hit_menu_target(self.pointer_pos.0, self.pointer_pos.1)
                            {
                                Some((_, MenuHitTarget::Slider { kind, .. }, _)) => {
                                    Some(WheelHit::Slider(*kind))
                                }
                                Some((_, MenuHitTarget::Click { action, .. }, _)) => match action {
                                    MenuAction::OpenAiProviders => {
                                        Some(WheelHit::Action(if delta < 0.0 {
                                            MenuAction::CycleAiProviderPrev
                                        } else {
                                            MenuAction::CycleAiProvider
                                        }))
                                    }
                                    MenuAction::OpenAiFormats => {
                                        Some(WheelHit::Action(if delta < 0.0 {
                                            MenuAction::CycleAiFormatPrev
                                        } else {
                                            MenuAction::CycleAiFormat
                                        }))
                                    }
                                    MenuAction::OpenAiModels => {
                                        Some(WheelHit::Action(if delta < 0.0 {
                                            MenuAction::CycleAiModelPrev
                                        } else {
                                            MenuAction::CycleAiModel
                                        }))
                                    }
                                    MenuAction::OpenAiMemory => {
                                        Some(WheelHit::Action(if delta < 0.0 {
                                            MenuAction::CycleAiMemoryTurnsPrev
                                        } else {
                                            MenuAction::CycleAiMemoryTurns
                                        }))
                                    }
                                    _ => None,
                                },
                                None => None,
                            };
                            match hit {
                                Some(WheelHit::Slider(kind)) => {
                                    let step = if delta < 0.0 { 0.04 } else { -0.04 };
                                    let cur_ratio = self.pet.slider_ratio(kind);
                                    let mut out =
                                        self.pet.apply_slider_value(kind, cur_ratio + step);
                                    out.save_config = true;
                                    self.apply_outcome(out);
                                }
                                Some(WheelHit::Action(act)) => {
                                    let out = self.pet.execute_menu_action(act);
                                    self.apply_outcome(out);
                                }
                                None => {}
                            }
                        }
                    } else if !self.pet.dragging
                        && !self.left_pressed
                        && self.pet.active_slider.is_none()
                    {
                        self.activate_scroll_passthrough();
                    }
                }
            }
        }
    }
}

fn axis_scroll_steps(axis: AxisScroll) -> f64 {
    if axis.discrete != 0 {
        axis.discrete as f64
    } else if axis.absolute.abs() > 0.0 {
        axis.absolute / 15.0
    } else {
        0.0
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

impl Dispatch<WpViewporter, ()> for App {
    fn event(
        _: &mut Self,
        _: &WpViewporter,
        _: wp_viewporter::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpViewport, ()> for App {
    fn event(
        _: &mut Self,
        _: &WpViewport,
        _: wp_viewport::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleManagerV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &WpFractionalScaleManagerV1,
        _: wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            let f = (scale as f64 / 120.0).clamp(0.5, 4.0);
            state.has_fractional_scale = true;
            if (state.scale - f).abs() > 0.005 {
                state.scale = f;
                state.dirty = true;
            }
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } => {
                state
                    .toplevels
                    .insert(toplevel.id(), ToplevelInfo::default());
            }
            zwlr_foreign_toplevel_manager_v1::Event::Finished => {
                state.toplevels.clear();
                let out = state.pet.on_fullscreen_changed(false);
                state.sync_hidden_pointer_state();
                state.apply_outcome(out);
            }
            _ => {}
        }
    }

    wayland_client::event_created_child!(App, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for App {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = handle.id();
        match event {
            zwlr_foreign_toplevel_handle_v1::Event::State { state: raw } => {
                let mut activated = false;
                let mut fullscreen = false;
                for chunk in raw.as_chunks::<4>().0 {
                    let val = u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    if val == 2 {
                        activated = true;
                    } else if val == 3 {
                        fullscreen = true;
                    }
                }
                if let Some(info) = state.toplevels.get_mut(&id) {
                    info.pending_activated = activated;
                    info.pending_fullscreen = fullscreen;
                }
            }
            zwlr_foreign_toplevel_handle_v1::Event::Done => {
                if let Some(info) = state.toplevels.get_mut(&id) {
                    info.activated = info.pending_activated;
                    info.fullscreen = info.pending_fullscreen;
                }
                let any_fs = state
                    .toplevels
                    .values()
                    .any(|info| info.activated && info.fullscreen);
                let out = state.pet.on_fullscreen_changed(any_fs);
                state.sync_hidden_pointer_state();
                state.apply_outcome(out);
            }
            zwlr_foreign_toplevel_handle_v1::Event::Closed => {
                state.toplevels.remove(&id);
                handle.destroy();
                let any_fs = state
                    .toplevels
                    .values()
                    .any(|info| info.activated && info.fullscreen);
                let out = state.pet.on_fullscreen_changed(any_fs);
                state.sync_hidden_pointer_state();
                state.apply_outcome(out);
            }
            _ => {}
        }
    }
}

delegate_compositor!(App);
delegate_output!(App);
delegate_layer!(App);
delegate_seat!(App);
delegate_pointer!(App);
delegate_relative_pointer!(App);
delegate_shm!(App);
delegate_registry!(App);
