//! B7: Player und Soundbar. Die Linie selbst zeichnet der Glas-Shader, hier sitzt ihre Bedienung.
use crate::{
    Cx, Layout, icon, tracks,
    widgets::{self, Icon, Slider, ink, square, white},
};
use egui::{CursorIcon, Id, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use lite_core::{Action, PlayStatus, Repeat, Side, style, text};

pub fn show(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let p = l.player;
    widgets::veil_block(ui.painter(), p.shrink2(vec2(style::S16, style::S24)));
    soundbar(ui, l, cx);
    let store = cx.store;
    let pb = &store.playback;
    let cy = p.center().y;
    let duration = pb.track.as_ref().map_or(0, |t| u64::from(t.duration_ms));

    // Mitte: Zeiten außen, dazwischen die Knöpfe
    let mid = p.center().x;
    let half = 150.0;
    let left_end = mid - half - 56.0;
    let right_start = mid + half + 56.0;
    if let Some(t) = &pb.track {
        if !cx.view.cover_away {
            widgets::cover(ui, l.cover, &t.album.covers, cx);
        }
        let x = l.cover.right() + style::S12;
        let w = (left_end - x - 40.0).clamp(40.0, 260.0);
        let g = widgets::galley(ui.painter(), &t.name, style::BODY_STRONG, ink(1.0), w);
        let name_w = g.size().x;
        let at = pos2(x, cy - 19.0);
        let r = widgets::link(ui, Id::unique("player-title"), at, &t.name, style::BODY_STRONG, 1.0, w, cx);
        if r.clicked() {
            cx.act(Action::Go(crate::library::route_of(lite_core::Uri::new(lite_core::Kind::Album, t.album.id))));
        }
        tracks::artists(ui, Id::unique("player-artists"), pos2(x, cy + 1.0), t, style::SMALL, style::TEXT_DIM, w, cx);
        let saved = store.saved.contains(&t.uri());
        let artist_w = widgets::galley(ui.painter(), &t.artist_line(), style::SMALL, ink(1.0), w).size().x;
        let h = square(pos2(x + name_w.max(artist_w) + 24.0, cy), 32.0);
        let i = Icon::new(icon::HEART, if saved { text::t().unlike } else { text::t().like }).size(18.0).on(saved);
        if widgets::icon_button(ui, Id::unique("player-heart"), h, &i, cx.accent).clicked() {
            cx.act(Action::SetSaved(vec![t.uri()], !saved));
        }
    }
    let ready = pb.track.is_some();
    let btn = |ui: &Ui, n: &str, dx: f32, i: Icon<'_>, cx: &Cx<'_>| {
        widgets::icon_button(
            ui,
            Id::unique(("player", n)),
            square(pos2(mid + dx, cy), 36.0),
            &i.enabled(ready),
            cx.accent,
        )
        .clicked()
    };
    if btn(ui, "shuffle", -108.0, Icon::new(icon::SHUFFLE, text::t().shuffle).plate().on(pb.shuffle), cx) {
        cx.act(Action::ToggleShuffle);
    }
    if btn(ui, "prev", -58.0, Icon::new(icon::SKIP_BACK, text::t().prev).size(22.0), cx) {
        cx.act(Action::Prev);
    }
    if btn(ui, "next", 58.0, Icon::new(icon::SKIP_FORWARD, text::t().next).size(22.0), cx) {
        cx.act(Action::Next);
    }
    let rep = if pb.repeat == Repeat::Track {
        (icon::REPEAT_ONCE, text::t().repeat_one)
    } else {
        (icon::REPEAT, text::t().repeat)
    };
    if btn(ui, "repeat", 108.0, Icon::new(rep.0, rep.1).plate().on(pb.repeat != Repeat::Off), cx) {
        cx.act(Action::CycleRepeat);
    }
    let playing = matches!(pb.status, PlayStatus::Playing | PlayStatus::Buffering);
    let label = if playing { text::t().pause } else { text::t().play };
    if ready {
        if widgets::play_button(ui, Id::unique("player-play"), pos2(mid, cy), 44.0, playing, label, cx).clicked() {
            cx.act(Action::TogglePlay);
        }
    } else {
        ui.painter().circle_filled(pos2(mid, cy), 22.0, white(style::FILL_HOVER));
        widgets::glyph(ui.painter(), pos2(mid, cy), icon::PLAY, 20.0, true, ink(style::TEXT_DISABLED));
    }
    if ready {
        let pos = (f64::from(crate::bar_position(store, cx.view)) * duration as f64) as u64;
        let a = widgets::galley(ui.painter(), &text::time(pos), style::TINY, ink(style::TEXT_DIM), 60.0);
        widgets::put(ui.painter(), pos2(mid - half - a.size().x, cy - 8.0), a, ink(1.0));
        widgets::text(
            ui.painter(),
            pos2(mid + half, cy - 8.0),
            &text::time(duration),
            style::TINY,
            style::TEXT_DIM,
            60.0,
        );
    }

    // Rechts: Lyrics, Warteschlange, Geräte, Lautstärke
    let vol_w = (p.right() - right_start - 4.0 * 40.0 - 32.0).clamp(56.0, 104.0);
    let mut x = p.right() - style::S16 - vol_w;
    let track = Rect::from_center_size(pos2(x + vol_w / 2.0, cy), vec2(vol_w, 24.0));
    let s = Slider {
        label: text::t().volume,
        value: f32::from(pb.volume) / 100.0,
        step: style::VOLUME_WHEEL as f32 / 100.0,
        spoken: f64::from(pb.volume),
    };
    let (r, new) = widgets::slider(ui, Id::unique("volume"), track, &s, cx, |p, bar, v| {
        p.rect_filled(bar, 2.0, white(0.16));
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * v, bar.height())), 2.0, ink(1.0));
    });
    let volume = new.map(|v| (v * 100.0).round() as u8);
    if let Some(v) = volume {
        cx.act(Action::Volume(v));
    }
    r.on_hover_text(text::percent(volume.unwrap_or(pb.volume)));
    x -= 20.0;
    let (g, label) = match pb.volume {
        0 => (icon::SPEAKER_X, text::t().unmute),
        1..=49 => (icon::SPEAKER_LOW, text::t().mute),
        _ => (icon::SPEAKER_HIGH, text::t().mute),
    };
    if widgets::icon_button(ui, Id::unique("mute"), square(pos2(x, cy), 36.0), &Icon::new(g, label), cx.accent)
        .clicked()
    {
        cx.act(Action::ToggleMute);
    }
    let wide = l.window.width() >= style::BP_NOW;
    let shows = |s: Side| store.side == s && !store.lyrics_big && (wide || store.side_open);
    let icons = [
        (
            icon::DEVICES,
            text::t().devices,
            shows(Side::Devices) || (ready && !pb.here),
            Action::ShowSide(Side::Devices),
        ),
        (icon::QUEUE, text::t().queue, shows(Side::Queue), Action::ShowSide(Side::Queue)),
        (icon::MICROPHONE_STAGE, text::t().lyrics, store.lyrics_big, Action::ToggleLyrics),
    ];
    for (g, label, on, a) in icons {
        x -= 40.0;
        if widgets::icon_button(
            ui,
            Id::unique(("right", label)),
            square(pos2(x, cy), 36.0),
            &Icon::new(g, label).plate().on(on),
            cx.accent,
        )
        .clicked()
        {
            cx.act(a);
        }
    }
    // Schmale Fenster: Hier geht „Läuft gerade“ als Einblendfenster auf.
    if !wide {
        x -= 40.0;
        let on = shows(Side::Now);
        if widgets::icon_button(
            ui,
            Id::unique("right-now"),
            square(pos2(x, cy), 36.0),
            &Icon::new(icon::MUSIC_NOTES, text::t().now).plate().on(on),
            cx.accent,
        )
        .clicked()
        {
            cx.act(Action::ShowSide(Side::Now));
        }
    }
}

fn soundbar(ui: &mut Ui, l: &Layout, cx: &mut Cx<'_>) {
    let p = l.player;
    let hit = Rect::from_center_size(pos2(p.center().x, p.top() + 1.0), vec2(p.width(), style::BAR_HIT_H));
    let Some(t) = &cx.store.playback.track else {
        cx.view.scrub = None;
        cx.view.bar_hover = 0.0;
        return;
    };
    let duration = u64::from(t.duration_ms);
    let id = Id::unique("soundbar");
    let r = ui.interact(hit, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let now = cx.store.playback.position_ms(cx.store.now_ms);
    r.widget_info(|| WidgetInfo {
        role: Role::Slider,
        ..WidgetInfo::slider(true, now as f64 / 1000.0, text::t().position)
    });
    cx.view.bar_hover = widgets::hover_t(ui, id, r.hovered() || r.dragged());
    let at = |x: f32| ((x - p.left()) / p.width()).clamp(0.0, 1.0);
    let ms = |f: f32| (f64::from(f) * duration as f64) as u64;
    if r.drag_started() {
        cx.act(Action::Scrubbing(true));
    }
    if r.dragged()
        && !cx.view.scrub_dropped
        && let Some(q) = r.interact_pointer_pos()
    {
        cx.view.scrub = Some(at(q.x));
    }
    if r.drag_stopped() {
        if let Some(f) = cx.view.scrub.take() {
            cx.act(Action::Seek(ms(f)));
        }
        cx.view.scrub_dropped = false;
        cx.act(Action::Scrubbing(false));
    } else if r.clicked()
        && let Some(q) = r.interact_pointer_pos()
    {
        cx.act(Action::Seek(ms(at(q.x))));
    }
    let mut by = 0i64;
    if r.hovered() {
        by += i64::from(widgets::wheel_steps(ui));
    }
    if r.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() })
        });
        by += ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i64 - i.num_presses(egui::Key::ArrowLeft) as i64);
        widgets::focus_ring(ui, &r, hit, 4.0, cx.accent);
    }
    if by != 0 {
        let to = (now as i64 + by * style::SEEK_WHEEL_MS).clamp(0, duration.saturating_sub(500) as i64);
        cx.act(Action::Seek(to as u64));
    }
    // Zeit an der Maus
    let tip = r.hover_pos().or_else(|| r.interact_pointer_pos().filter(|_| r.dragged()));
    if let Some(q) = tip {
        let g = widgets::galley(ui.painter(), &text::time(ms(at(q.x))), style::TINY, ink(1.0), 80.0);
        let size = g.size() + vec2(16.0, 8.0);
        let x = (q.x - size.x / 2.0).clamp(p.left(), p.right() - size.x);
        let box_ = Rect::from_min_size(pos2(x, p.top() - 46.0), size);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("bar-time")));
        widgets::popup(&painter, box_, 6.0, &cx.store.palette);
        painter.galley(box_.min + vec2(8.0, 4.0), g, ink(1.0));
    }
}
