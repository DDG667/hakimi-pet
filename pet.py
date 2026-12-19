#!/usr/bin/env python3
"""
HAKIMI-23 Wayland/Niri Desktop Pet (GTK4 + Gtk4LayerShell)
Features:
  - 9 expressions/poses: wink, stare, angry, sweat, sparkle, sleepy, peace, shock, paw
  - Autonomous idle state machine (natural pose shifts, drifts to sleepy after 3 min idle)
  - Edge-aware speech bubble auto-flip (flips below near top edge, left-aligns near left edge)
  - Left-click short press: poke Hakimi for live HW stats & random quips
  - Left-click long press (>= 220ms): frame-synced smooth drag anywhere on screen (persisted)
  - Right-click (normal mode): translucent cosmic context menu (sleepy stealth / pose / reset / quit)
  - Stealth/transparent mode (opacity 0.36): locked to sleepy, silent, ONLY supports long-press drag & right-click wake
  - Unix socket IPC for Zsh terminal fail-roast linkage
"""
import ctypes
import json
import math
import os
import random
import signal
import socket
import subprocess
import threading
import time

# Must load libgtk4-layer-shell before GTK/Wayland initializes
try:
    ctypes.CDLL("libgtk4-layer-shell.so.0")
except OSError:
    pass

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gdk, Gio, GLib, Gtk, Gtk4LayerShell

REPO_DIR = os.path.dirname(os.path.abspath(__file__))
SPRITE_DIR = os.path.join(REPO_DIR, "sprites")
MOODS = ("wink", "stare", "angry", "sweat", "sparkle", "sleepy", "peace", "shock", "paw", "drag", "laugh", "music")
AWAKE_IDLE_MOODS = ("wink", "paw", "peace", "wink", "stare")

STATE_DIR = os.path.join(os.environ.get("XDG_STATE_HOME", os.path.expanduser("~/.local/state")))
POS_PATH = os.path.join(STATE_DIR, "hakimi-pet-pos.json")
SOCK_PATH = f"/tmp/hakimi_pet_{os.getuid()}.sock"
PID_PATH = f"/tmp/hakimi_pet_{os.getuid()}.pid"

DEFAULT_MARGIN_RIGHT = 16
DEFAULT_MARGIN_BOTTOM = 12
AVATAR_SIZE = 136
LONG_PRESS_MS = 220
IDLE_SLEEP_SEC = 180

CSS = """
@define-color window_bg_color rgba(0, 0, 0, 0);

window.hakimi-window,
window.hakimi-window.background,
window.hakimi-window.csd,
.hakimi-window,
.hakimi-window > box,
.pet-root {
    background-color: transparent;
    background: none;
    background-image: none;
    box-shadow: none;
    border: none;
}

.pet-root {
    padding: 4px;
}

.speech-bubble {
    background-color: rgba(20, 14, 44, 0.91);
    color: #eef6ff;
    border: 1.5px solid rgba(130, 226, 255, 0.80);
    border-radius: 14px;
    padding: 9px 13px;
    font-size: 13px;
    font-weight: 600;
    box-shadow: 0 6px 18px rgba(8, 4, 24, 0.55);
}

.speech-bubble.roast {
    border-color: rgba(255, 130, 200, 0.88);
    background-color: rgba(34, 14, 42, 0.93);
}

.speech-bubble.angry {
    border-color: rgba(255, 92, 118, 0.92);
    background-color: rgba(46, 14, 30, 0.94);
}

popover.hakimi-popover > contents {
    background-color: rgba(20, 15, 42, 0.94);
    border: 1.5px solid rgba(130, 226, 255, 0.72);
    border-radius: 12px;
    padding: 6px;
    box-shadow: 0 8px 24px rgba(6, 4, 20, 0.65);
}

button.hakimi-menu-btn {
    background: transparent;
    color: #eef6ff;
    border: none;
    border-radius: 8px;
    padding: 6px 12px;
    font-size: 13px;
    font-weight: 600;
    box-shadow: none;
}

button.hakimi-menu-btn:hover {
    background-color: rgba(130, 180, 255, 0.22);
}

.pet-avatar {
    background: transparent;
}

.pet-stealth {
    opacity: 0.36;
}
"""


def get_hw_status():
    gpu_temp = None
    try:
        out = subprocess.check_output(
            ["nvidia-smi", "--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"],
            stderr=subprocess.DEVNULL,
            timeout=1.5,
            text=True,
        ).strip()
        if out:
            gpu_temp = int(out.splitlines()[0].strip())
    except Exception:
        pass

    ram_pct = None
    try:
        mem = {}
        with open("/proc/meminfo", "r", encoding="utf-8") as f:
            for line in f:
                parts = line.split()
                if len(parts) >= 2:
                    mem[parts[0].rstrip(":")] = int(parts[1])
        total = mem.get("MemTotal", 0)
        avail = mem.get("MemAvailable", 0)
        if total > 0:
            ram_pct = int(round((total - avail) * 100.0 / total))
    except Exception:
        pass
    return gpu_temp, ram_pct


def is_media_playing():
    """Detect active music or video playback via MPRIS (playerctl)."""
    try:
        out = subprocess.check_output(
            ["playerctl", "-a", "status"],
            stderr=subprocess.DEVNULL,
            timeout=1.0,
            text=True,
        )
        return any(line.strip() == "Playing" for line in out.splitlines())
    except Exception:
        return False


def load_saved_pos():
    try:
        with open(POS_PATH, "r", encoding="utf-8") as f:
            d = json.load(f)
            return int(d.get("right", DEFAULT_MARGIN_RIGHT)), int(d.get("bottom", DEFAULT_MARGIN_BOTTOM))
    except Exception:
        return DEFAULT_MARGIN_RIGHT, DEFAULT_MARGIN_BOTTOM


def save_pos(right, bottom):
    try:
        os.makedirs(STATE_DIR, exist_ok=True)
        with open(POS_PATH, "w", encoding="utf-8") as f:
            json.dump({"right": int(right), "bottom": int(bottom)}, f)
    except Exception:
        pass


class HakimiPetApp(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="org.cplusarch.hakimi.pet", flags=Gio.ApplicationFlags.NON_UNIQUE)
        self.win = None
        self.root = None
        self.bubble = None
        self.avatar = None
        self.popover = None
        self.textures = {}
        self.current_mood = "wink"
        self.hide_timer_id = None
        self.long_press_timer_id = None
        self.dragging = False
        self.drag_wait_frame = False
        self.stealth = False
        self.media_playing = False
        self.last_hot_alert = 0.0
        self.last_interaction = time.time()
        self.float_phase = 0.0
        self.last_float_px = -1
        self.margin_right, self.margin_bottom = load_saved_pos()
        self.screen_w = 1600
        self.screen_h = 1000

    def _update_screen_bounds(self):
        try:
            display = Gdk.Display.get_default()
            monitors = display.get_monitors()
            if monitors.get_n_items() > 0:
                geo = monitors.get_item(0).get_geometry()
                if geo.width > 0 and geo.height > 0:
                    self.screen_w = geo.width
                    self.screen_h = geo.height
        except Exception:
            pass

    def _apply_margins(self):
        max_r = max(20, self.screen_w - AVATAR_SIZE - 16)
        max_b = max(20, self.screen_h - AVATAR_SIZE - 40)
        self.margin_right = max(0, min(int(self.margin_right), max_r))
        self.margin_bottom = max(0, min(int(self.margin_bottom), max_b))
        Gtk4LayerShell.set_margin(self.win, Gtk4LayerShell.Edge.RIGHT, self.margin_right)
        Gtk4LayerShell.set_margin(self.win, Gtk4LayerShell.Edge.BOTTOM, self.margin_bottom)

    def _update_bubble_layout(self):
        """Auto-flip speech bubble below when near top edge, left-align when near left edge."""
        if not self.root or not self.bubble or not self.avatar:
            return
        near_top = self.margin_bottom > (self.screen_h - AVATAR_SIZE - 140)
        near_left = self.margin_right > (self.screen_w - 300)

        align = Gtk.Align.START if near_left else Gtk.Align.END
        self.root.set_halign(align)
        self.bubble.set_halign(align)
        self.avatar.set_halign(align)

        if near_top:
            self.root.reorder_child_after(self.bubble, self.avatar)
        else:
            self.root.reorder_child_after(self.avatar, self.bubble)

    def _build_context_menu(self):
        pop = Gtk.Popover()
        pop.set_parent(self.avatar)
        pop.set_has_arrow(False)
        pop.add_css_class("hakimi-popover")

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        items = [
            ("🌙 透明打盹模式", self.enter_stealth),
            ("🎭 随机换个动作", self.random_pose),
            ("📍 瞬移回右下角", self.reset_position),
            ("💤 下班退出", self.quit),
        ]
        for label, cb in items:
            btn = Gtk.Button(label=label)
            btn.add_css_class("hakimi-menu-btn")
            btn.set_halign(Gtk.Align.FILL)
            btn.connect("clicked", lambda _b, fn=cb: (pop.popdown(), fn()))
            box.append(btn)

        pop.set_child(box)
        self.popover = pop

    def do_activate(self):
        provider = Gtk.CssProvider()
        provider.load_from_string(CSS)
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(),
            provider,
            Gtk.STYLE_PROVIDER_PRIORITY_USER + 10,
        )

        for mood in MOODS:
            path = os.path.join(SPRITE_DIR, f"{mood}.png")
            if os.path.exists(path):
                self.textures[mood] = Gdk.Texture.new_from_filename(path)

        self._update_screen_bounds()

        self.win = Gtk.ApplicationWindow(application=self)
        self.win.add_css_class("hakimi-window")
        self.win.set_decorated(False)
        self.win.set_resizable(False)

        Gtk4LayerShell.init_for_window(self.win)
        Gtk4LayerShell.set_namespace(self.win, "hakimi-pet")
        Gtk4LayerShell.set_layer(self.win, Gtk4LayerShell.Layer.TOP)
        Gtk4LayerShell.set_keyboard_mode(self.win, Gtk4LayerShell.KeyboardMode.NONE)
        Gtk4LayerShell.set_anchor(self.win, Gtk4LayerShell.Edge.BOTTOM, True)
        Gtk4LayerShell.set_anchor(self.win, Gtk4LayerShell.Edge.RIGHT, True)
        self._apply_margins()

        self.root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        self.root.add_css_class("pet-root")
        self.root.set_valign(Gtk.Align.END)

        self.bubble = Gtk.Label(label="")
        self.bubble.add_css_class("speech-bubble")
        self.bubble.set_wrap(True)
        self.bubble.set_max_width_chars(24)
        self.bubble.set_xalign(0.0)
        self.bubble.set_visible(False)
        self.root.append(self.bubble)

        self.avatar = Gtk.Picture.new_for_paintable(self.textures["wink"])
        self.avatar.set_can_shrink(True)
        self.avatar.set_content_fit(Gtk.ContentFit.CONTAIN)
        self.avatar.set_size_request(AVATAR_SIZE, AVATAR_SIZE)
        self.avatar.add_css_class("pet-avatar")
        self.root.append(self.avatar)

        self._update_bubble_layout()
        self._build_context_menu()

        # Left-button unified gesture: short click = poke (disabled in stealth), long press = drag
        drag = Gtk.GestureDrag.new()
        drag.set_button(1)
        drag.connect("drag-begin", self.on_drag_begin)
        drag.connect("drag-update", self.on_drag_update)
        drag.connect("drag-end", self.on_drag_end)
        self.avatar.add_controller(drag)

        # Middle-click dismisses bubble (normal mode only)
        mid_click = Gtk.GestureClick.new()
        mid_click.set_button(2)
        mid_click.connect("pressed", lambda *_: None if self.stealth else self.hide_bubble())
        self.avatar.add_controller(mid_click)

        # Right-click: wake from stealth, or open context menu in normal mode
        right_click = Gtk.GestureClick.new()
        right_click.set_button(3)
        right_click.connect("pressed", self.on_right_click)
        self.avatar.add_controller(right_click)

        # Clicking bubble dismisses it
        bubble_click = Gtk.GestureClick.new()
        bubble_click.connect("pressed", lambda *_: self.hide_bubble())
        self.bubble.add_controller(bubble_click)

        self.win.set_child(self.root)
        self.win.present()

        with open(PID_PATH, "w", encoding="utf-8") as f:
            f.write(str(os.getpid()))

        threading.Thread(target=self.ipc_loop, daemon=True).start()
        GLib.timeout_add_seconds(20, self.hw_poll_tick)
        GLib.timeout_add_seconds(5, self.media_poll_tick)
        GLib.timeout_add_seconds(14, self.idle_tick)
        GLib.timeout_add(16, self.float_tick)

        self.show_message("🎧 12 套动作全装弹完毕！放歌看视频时本猫会自动戴耳机哦，喵！", mood="paw", duration=6)

    def _cancel_long_press_timer(self):
        if self.long_press_timer_id is not None:
            GLib.source_remove(self.long_press_timer_id)
            self.long_press_timer_id = None

    def _enter_drag_mode(self):
        self.long_press_timer_id = None
        if self.dragging:
            return False
        self.dragging = True
        self.drag_wait_frame = False
        self._update_screen_bounds()
        if self.popover:
            self.popover.popdown()
        if self.hide_timer_id is not None:
            GLib.source_remove(self.hide_timer_id)
            self.hide_timer_id = None
        self.bubble.set_visible(False)
        # In stealth mode, stay peacefully asleep while being moved!
        if self.stealth:
            self.set_mood("sleepy")
        else:
            self.set_mood("drag")
        self.avatar.add_css_class("pet-dragging")
        self.avatar.set_cursor_from_name("grabbing")
        return False

    def on_drag_begin(self, _gesture, _start_x, _start_y):
        self.dragging = False
        self.drag_wait_frame = False
        self._cancel_long_press_timer()
        self.long_press_timer_id = GLib.timeout_add(LONG_PRESS_MS, self._enter_drag_mode)

    def _on_drag_frame_done(self, _widget, _frame_clock):
        self.drag_wait_frame = False
        return False

    def on_drag_update(self, _gesture, offset_x, offset_y):
        if not self.dragging or self.drag_wait_frame:
            return
        dx = int(round(offset_x))
        dy = int(round(offset_y))
        if abs(dx) < 1 and abs(dy) < 1:
            return
        self.drag_wait_frame = True
        self.margin_right -= dx
        self.margin_bottom -= dy
        self._apply_margins()
        self.win.add_tick_callback(self._on_drag_frame_done)

    def on_drag_end(self, _gesture, _offset_x, _offset_y):
        self._cancel_long_press_timer()
        if self.dragging:
            self.dragging = False
            self.drag_wait_frame = False
            self.avatar.remove_css_class("pet-dragging")
            self.avatar.set_cursor_from_name("default")
            save_pos(self.margin_right, self.margin_bottom)
            self._update_bubble_layout()
            # Stay silently asleep in stealth mode; speak normally otherwise
            if self.stealth:
                self.set_mood("sleepy")
            else:
                self.last_interaction = time.time()
                self.show_message("就蹲这儿了，视野还挺不错嘛，喵~", mood="peace", duration=4)
        else:
            # In stealth mode, short left-click does nothing!
            if not self.stealth:
                self.on_short_click()

    def enter_stealth(self):
        self.stealth = True
        if self.hide_timer_id is not None:
            GLib.source_remove(self.hide_timer_id)
            self.hide_timer_id = None
        self.bubble.set_visible(False)
        self.set_mood("sleepy")
        self.avatar.add_css_class("pet-stealth")

    def exit_stealth(self):
        self.stealth = False
        self.last_interaction = time.time()
        self.avatar.remove_css_class("pet-stealth")
        self.show_message("睡醒啦，继续监工，喵！", mood="paw", duration=3)

    def set_mood(self, mood):
        if self.stealth:
            mood = "sleepy"
        tex = self.textures.get(mood) or self.textures.get("wink")
        if tex:
            self.current_mood = mood
            self.avatar.set_paintable(tex)
        self.bubble.remove_css_class("roast")
        self.bubble.remove_css_class("angry")
        if mood in ("stare", "sweat", "shock", "laugh"):
            self.bubble.add_css_class("roast")
        elif mood == "angry":
            self.bubble.add_css_class("angry")

    def show_message(self, text, mood="wink", duration=6):
        if self.stealth:
            return
        self.last_interaction = time.time()
        if self.hide_timer_id is not None:
            GLib.source_remove(self.hide_timer_id)
            self.hide_timer_id = None

        self._update_bubble_layout()
        self.set_mood(mood)
        self.bubble.set_text(text)
        self.bubble.set_visible(True)
        self.hide_timer_id = GLib.timeout_add_seconds(max(2, int(duration)), self.hide_bubble)

    def hide_bubble(self):
        if self.hide_timer_id is not None:
            GLib.source_remove(self.hide_timer_id)
            self.hide_timer_id = None
        self.bubble.set_visible(False)
        self.set_mood("sleepy" if self.stealth else ("music" if self.media_playing else "wink"))
        return False

    def random_pose(self):
        if self.stealth:
            return
        self.last_interaction = time.time()
        choices = [m for m in MOODS if m not in (self.current_mood, "sleepy", "drag")]
        self.set_mood(random.choice(choices))

    def reset_position(self):
        self.margin_right = DEFAULT_MARGIN_RIGHT
        self.margin_bottom = DEFAULT_MARGIN_BOTTOM
        self._apply_margins()
        save_pos(self.margin_right, self.margin_bottom)
        self._update_bubble_layout()
        if not self.stealth:
            self.show_message("瞬移回右下角老窝啦，喵！", mood="sparkle", duration=4)

    def on_short_click(self):
        self.last_interaction = time.time()
        gpu_temp, ram_pct = get_hw_status()
        status_bits = []
        if gpu_temp is not None:
            status_bits.append(f"GPU {gpu_temp}°C")
        if ram_pct is not None:
            status_bits.append(f"内存 {ram_pct}%")
        hw_str = " · ".join(status_bits) if status_bits else "系统运行中"

        quips = [
            ("wink", f"戳我干嘛？当前 {hw_str}，还挺稳的嘛，喵~"),
            ("stare", "别光顾着戳猫，刚才敲的代码编译过了没，喵？"),
            ("peace", "比个耶！今天折腾 Arch 还算顺利吧，喵！"),
            ("laugh", "噗嗤，你不会以为本猫没看见你刚才偷偷摸鱼吧，喵？"),
            ("paw", f"举爪报数！当前 {hw_str}，一切尽在本猫掌握中，喵~"),
            ("shock", "哇！突然戳我一下吓本猫一跳，耳朵都要竖直了，喵！"),
            ("angry", "再戳本猫就要咬你光标了啊！长按可以拖我去别处，喵！"),
            ("sweat", "Niri 窗口滑这么快，本猫在角落里都要晕车了，喵..."),
            ("sparkle", f"巡检报告：{hw_str}。右键可以开菜单让我透明打盹哦，喵~"),
        ]
        mood, msg = random.choice(quips)
        self.show_message(msg, mood=mood, duration=6)

    def on_right_click(self, _gesture, _n_press, _x, _y):
        if self.stealth:
            self.exit_stealth()
        elif self.popover:
            self.popover.popup()

    def float_tick(self):
        """60Hz-capped gentle float: only updates widget margin when integer pixel actually changes."""
        if self.dragging or not self.avatar:
            return True
        period = 4.5 if self.stealth else 2.8
        self.float_phase = (self.float_phase + 0.016 / period) % 1.0
        px = int(round(3.0 * (1.0 - math.cos(2.0 * math.pi * self.float_phase))))
        if px != self.last_float_px:
            self.last_float_px = px
            self.avatar.set_margin_bottom(px)
            self.avatar.set_margin_top(6 - px)
        return True

    def idle_tick(self):
        """Autonomous idle animation: vibing in music pose while media plays, else natural poses / sleepy."""
        if self.stealth or self.dragging or self.bubble.get_visible():
            return True
        if self.media_playing:
            if self.current_mood != "music":
                self.set_mood("music")
            return True
        idle_s = time.time() - self.last_interaction
        if idle_s >= IDLE_SLEEP_SEC:
            if self.current_mood != "sleepy":
                self.set_mood("sleepy")
        elif idle_s >= 25 and random.random() < 0.45:
            next_mood = random.choice(AWAKE_IDLE_MOODS)
            if next_mood != self.current_mood:
                self.set_mood(next_mood)
        return True

    def media_poll_tick(self):
        """Check MPRIS playback every 5s: automatically wear headphones when music/video plays."""
        playing = is_media_playing()
        if playing != self.media_playing:
            self.media_playing = playing
            if not self.stealth and not self.dragging and not self.bubble.get_visible():
                self.set_mood("music" if playing else "wink")
        return True

    def hw_poll_tick(self):
        if self.stealth:
            return True

        gpu_temp, ram_pct = get_hw_status()
        now = time.time()
        if gpu_temp is not None and gpu_temp >= 80 and (now - self.last_hot_alert) > 600:
            self.last_hot_alert = now
            self.show_message(f"🔥 显卡都飙到 {gpu_temp}°C 了，机箱马上能煎猫粮了，喵！", mood="angry", duration=7)
        elif ram_pct is not None and ram_pct >= 90 and (now - self.last_hot_alert) > 600:
            self.last_hot_alert = now
            self.show_message(f"⚠️ 内存吃到 {ram_pct}% 了，浏览器标签页该清清了吧，喵！", mood="sweat", duration=7)
        return True

    def ipc_loop(self):
        try:
            if os.path.exists(SOCK_PATH):
                os.unlink(SOCK_PATH)
        except OSError:
            pass

        srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        srv.bind(SOCK_PATH)
        os.chmod(SOCK_PATH, 0o600)
        srv.listen(8)

        while True:
            try:
                conn, _ = srv.accept()
                with conn:
                    raw = conn.recv(4096).decode("utf-8", errors="ignore").strip()
                    if not raw:
                        continue
                    data = json.loads(raw)
                    cmd = data.get("cmd")
                    if cmd == "quit":
                        GLib.idle_add(self.quit)
                        break
                    if cmd == "reset_pos":
                        GLib.idle_add(self.reset_position)
                        continue
                    if cmd == "mood":
                        mood = str(data.get("mood", "wink"))
                        GLib.idle_add(self.set_mood, mood)
                        continue
                    text = str(data.get("text", "")).strip()
                    if text:
                        mood = data.get("mood", "wink")
                        duration = int(data.get("duration", 6))
                        GLib.idle_add(self.show_message, text, mood, duration)
            except Exception:
                continue

    def cleanup(self):
        for p in (SOCK_PATH, PID_PATH):
            try:
                if os.path.exists(p):
                    os.unlink(p)
            except OSError:
                pass


def main():
    app = HakimiPetApp()

    def handle_sig(*_):
        GLib.idle_add(app.quit)

    signal.signal(signal.SIGTERM, handle_sig)
    signal.signal(signal.SIGINT, handle_sig)
    try:
        app.run(None)
    finally:
        app.cleanup()


if __name__ == "__main__":
    main()
