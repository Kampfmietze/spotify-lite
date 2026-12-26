//! B8: „Läuft gerade“ und Lyrics, kompakt und groß.
use crate::{
    Cx, icon, tracks,
    widgets::{self, Icon, square},
};
use egui::{Id, Rect, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use lite_core::{Action, Load, LyricLine, Lyrics, Uri, style, style::Type, text};

/// Rollzustand der mitlaufenden Lyrics.
#[derive(Default)]
pub struct LyricsView {
    track: Option<lite_core::Id>,
    big: bool,
    y: f32,
    v: f32,
    free: bool,
    ready: bool,
}

pub fn active(lines: &[LyricLine], ms: u64) -> Option<usize> {
    lines.partition_point(|l| u64::from(l.at_ms) <= ms).checked_sub(1)
}

/// Kritisch gedämpfte Feder für die Spalte, nach 350 ms praktisch am Ziel
pub fn spring(y: &mut f32, v: &mut f32, goal: f32, dt: f32) {
    let w = 5.8 / style::T_LYRIC_MOVE;
    for _ in 0..4 {
        let h = dt / 4.0;
        *v += (w * w * (goal - *y) - 2.0 * w * *v) * h;
        *y += *v * h;
    }
}

pub fn now(ui: &mut Ui, pane: Rect, top: f32, cx: &mut Cx<'_>) {
    let store = cx.store;
    let x = pane.left() + style::S16;
    let w = pane.width() - 32.0;
    let Some(t) = &store.playback.track else {
        widgets::empty(ui, pos2(x, top + 8.0), w, Some(icon::MUSIC_NOTES), text::t().nothing_playing);
        return;
    };
    let foot = pane.bottom() - 44.0;
    // Auf niedrigen Fenstern wird das Cover kleiner, damit Lyrics Platz behalten.
    let side = w.min((foot - top) * 0.5).floor();
    widgets::cover(ui, Rect::from_min_size(pos2(x, top), Vec2::splat(side)), &t.album.covers, cx);
    let mut y = top + side + style::S16;
    widgets::text_tip(ui, Id::unique("now-title"), pos2(x, y), &t.name, style::SECTION, 1.0, w - 40.0);
    let saved = store.saved.contains(&t.uri());
    let i = Icon::new(icon::HEART, if saved { text::t().unlike } else { text::t().like }).on(saved);
    if widgets::icon_button(ui, Id::unique("now-heart"), square(pos2(x + w - 10.0, y + 22.0), 36.0), &i, cx.accent)
        .clicked()
    {
        cx.act(Action::SetSaved(vec![t.uri()], !saved));
    }
    tracks::artists(ui, Id::unique("now-artists"), pos2(x, y + 27.0), t, style::BODY, style::TEXT_DIM, w - 40.0, cx);
    y += 60.0;
    if foot - y > 60.0 {
        lyrics(ui, Rect::from_min_max(pos2(x, y), pos2(x + w, foot - 4.0)), style::LYRICS_SMALL, false, cx);
    }
    credit(ui, pos2(x, foot + 8.0), w, t.uri(), cx);
}
/// Herkunft: Spotify verlangt sein Logo neben Covern und Titeln und einen Link.
fn credit(ui: &Ui, at: egui::Pos2, w: f32, uri: Uri, cx: &mut Cx<'_>) {
    if let Some((tex, size)) = cx.covers.spotify_logo() {
        let lw = 80.0_f32;
        let r = Rect::from_min_size(at, vec2(lw, lw * size.y / size.x));
        egui::Image::new((tex, r.size())).paint_at(ui, r);
    } else {
        widgets::text(
            ui.painter(),
            at + vec2(0.0, 2.0),
            text::t().spotify_credit,
            style::TINY,
            style::TEXT_DIM,
            w - 120.0,
        );
    }
    let g = widgets::galley(ui.painter(), text::t().open_in_spotify, style::TINY, widgets::ink(1.0), 140.0).size().x;
    if widgets::link(
        ui,
        Id::unique("now-open"),
        pos2(at.x + w - g, at.y + 2.0),
        text::t().open_in_spotify,
        style::TINY,
        1.0,
        140.0,
        cx,
    )
    .clicked()
    {
        cx.act(Action::OpenInSpotify(uri));
    }
}

pub fn lyrics_big(ui: &mut Ui, pane: Rect, cx: &mut Cx<'_>) {
    let store = cx.store;
    let pad = style::S48.min(pane.width() * 0.06);
    let mut y = pane.top() + style::S24;
    let x = pane.left() + pad;
    let close = square(pos2(pane.right() - 32.0, pane.top() + 32.0), 32.0);
    if widgets::icon_button(
        ui,
        Id::unique("lyrics-close"),
        close,
        &Icon::new(icon::X, text::t().close).size(18.0),
        cx.accent,
    )
    .clicked()
    {
        cx.act(Action::ToggleLyrics);
    }
    if let Some(t) = &store.playback.track {
        let c = Rect::from_min_size(pos2(x, y), Vec2::splat(56.0));
        widgets::cover(ui, c, &t.album.covers, cx);
        let w = pane.right() - c.right() - 80.0;
        widgets::text_tip(
            ui,
            Id::unique("lyrics-title"),
            pos2(c.right() + 16.0, y + 4.0),
            &t.name,
            style::SECTION,
            1.0,
            w,
        );
        tracks::artists(
            ui,
            Id::unique("lyrics-artists"),
            pos2(c.right() + 16.0, y + 32.0),
            t,
            style::BODY,
            style::TEXT_DIM,
            w,
            cx,
        );
        y += 56.0 + style::S16;
    } else {
        widgets::empty(ui, pos2(x, y), pane.width() - 2.0 * pad, Some(icon::MUSIC_NOTES), text::t().nothing_playing);
        return;
    }
    let w = (pane.width() - 2.0 * pad).min(900.0);
    lyrics(ui, Rect::from_min_max(pos2(x, y), pos2(x + w, pane.bottom() - 8.0)), style::LYRICS_BIG, true, cx);
}

fn lyrics(ui: &mut Ui, area: Rect, ty: Type, big: bool, cx: &mut Cx<'_>) {
    let store = cx.store;
    let src_h = 24.0;
    let body = Rect::from_min_max(area.min, area.max - vec2(0.0, src_h));
    let quiet = |ui: &Ui, s: &str| {
        widgets::paragraph(
            ui.painter(),
            body.min + vec2(0.0, 8.0),
            s,
            style::BODY,
            style::TEXT_DIM,
            body.width().min(420.0),
        );
    };
    match &store.lyrics {
        Load::Ready(Lyrics::Synced(l)) if !l.is_empty() => synced(ui, body, l, ty, big, cx),
        Load::Ready(Lyrics::Plain(s)) => {
            let c = widgets::ink(1.0);
            let t = if big { style::SECTION } else { style::BODY };
            let g = ui.painter().layout_job(widgets::job(s, Type { weight: 400.0, ..t }, c, body.width(), usize::MAX));
            // Ein einziger Textblock kann zeilenweise nicht auslaufen, deshalb Zeile für Zeile.
            widgets::scroll(
                ui,
                Id::unique(("plain", store.playback.track.as_ref().map(|t| t.id), big)),
                body,
                g.size().y + style::S24,
                |ui, a| {
                    let mut y = a.top;
                    for (i, line) in s.lines().enumerate() {
                        let g = ui.painter().layout_job(widgets::job(
                            line,
                            Type { weight: 400.0, ..t },
                            c,
                            body.width(),
                            usize::MAX,
                        ));
                        let r = Rect::from_min_size(pos2(a.left(), y), vec2(a.width(), g.size().y.max(t.line)));
                        if r.intersects(a.view) {
                            widgets::scoped(ui, Id::unique(("plain-line", i)), r, |ui| {
                                widgets::put(ui.painter(), r.min, g, c)
                            });
                        }
                        y = r.bottom();
                    }
                },
            );
        }
        Load::Ready(Lyrics::Instrumental) => quiet(ui, text::t().lyrics_instrumental),
        Load::Ready(_) => quiet(ui, text::t().lyrics_missing),
        Load::Failed(f) => {
            quiet(ui, &text::fault(f));
            let at = body.min + vec2(0.0, 64.0);
            if at.y + style::S32 < body.bottom()
                && widgets::button(ui, Id::unique(("lyrics-retry", big)), at, text::t().retry, false, true, cx)
                    .clicked()
            {
                cx.act(Action::Retry);
            }
        }
        Load::Loading => return quiet(ui, text::t().loading),
        Load::Idle => return,
    }
    widgets::text(
        ui.painter(),
        pos2(area.left(), area.bottom() - 18.0),
        text::t().lyrics_source,
        style::TINY,
        style::TEXT_DIM,
        160.0,
    );
}

fn synced(ui: &mut Ui, body: Rect, lines: &[LyricLine], ty: Type, big: bool, cx: &mut Cx<'_>) {
    let store = cx.store;
    let track = store.playback.track.as_ref().map(|t| t.id);
    let gap = if big { 16.0 } else { 8.0 };
    let act = active(lines, store.playback.position_ms(store.now_ms));
    // Höhen bei jedem Bild neu, egui merkt sich den Umbruch.
    let galleys: Vec<_> = lines
        .iter()
        .map(|l| {
            let s = if l.text.is_empty() { "…" } else { &*l.text };
            ui.painter().layout_job(widgets::job(s, ty, widgets::ink(1.0), body.width(), usize::MAX))
        })
        .collect();
    let mut tops = Vec::with_capacity(lines.len());
    let mut total = 0.0;
    for g in &galleys {
        tops.push(total);
        total += g.size().y + gap;
    }
    let anchor = body.height() * 0.4;
    let goal = act.map_or(-style::S8, |i| tops[i] + galleys[i].size().y / 2.0 - anchor);
    let hit = ui.interact(body, Id::unique(("lyrics", big)), Sense::hover());
    let wheel = if hit.contains_pointer() { ui.input(|i| i.smooth_scroll_delta().y) } else { 0.0 };
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let v = &mut cx.view.lyrics;
    if v.track != track || v.big != big || !v.ready {
        *v = LyricsView { track, big, y: goal, v: 0.0, free: false, ready: true };
    }
    if wheel != 0.0 {
        v.free = true;
        v.y -= wheel;
    }
    let (lo, hi) = (-anchor, (total - anchor).max(0.0));
    if v.free {
        v.y = v.y.clamp(lo, hi);
        v.v = 0.0;
    } else if store.animate && !store.playback.playing() && (goal - v.y).abs() < 0.5 || !store.animate {
        v.y = goal;
    } else {
        spring(&mut v.y, &mut v.v, goal, dt);
        if (goal - v.y).abs() > 0.3 {
            ui.ctx().request_repaint();
        }
    }
    let (off, free) = (v.y, v.free);
    ui.scope_builder(UiBuilder::new().max_rect(body).id_salt(("lyr", big)), |ui| {
        ui.set_clip_rect(body.expand2(vec2(8.0, 0.0)).intersect(ui.clip_rect()));
        let secs = if store.animate { style::T_LYRIC_FADE } else { 0.0 };
        for (i, g) in galleys.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(body.left(), body.top() + tops[i] - off), vec2(body.width(), g.size().y));
            if r.bottom() < body.top() || r.top() > body.bottom() {
                continue;
            }
            let id = Id::unique(("lyric", track, big, i));
            let on = ui.ctx().animate_bool_with_time(id, act == Some(i), secs);
            let resp = ui.interact(r, id.with("r"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, act == Some(i), &*lines[i].text));
            if resp.clicked() {
                cx.act(Action::Seek(u64::from(lines[i].at_ms)));
                cx.view.lyrics.free = false;
            }
            let idle =
                if resp.hovered() || resp.has_focus() { style::TEXT_LYRIC_HOVER } else { style::TEXT_LYRIC_IDLE };
            let a = idle + (1.0 - idle) * on;
            widgets::put_faded(ui.painter(), r.min, g, a);
            widgets::focus_ring(ui, &resp, r.expand(4.0), 4.0, cx.accent);
        }
        // In flachen Fenstern kürzer, sonst träfe es die aktive Zeile.
        let h = style::FADE.min(body.height() * 0.2);
        widgets::veil_block(ui.painter(), body);
        widgets::fade_edges(ui, body.expand2(vec2(8.0, 0.0)), h, h);
    });
    if free && act.is_some() {
        let at = pos2(body.left(), body.bottom() - 40.0);
        let g = widgets::galley(ui.painter(), text::t().lyrics_follow, style::BODY, widgets::ink(1.0), 300.0).size().x
            + 32.0;
        ui.painter().rect_filled(Rect::from_min_size(at, vec2(g, 32.0)), 6.0, widgets::popup_fill(&store.palette));
        if widgets::button(ui, Id::unique(("follow", big)), at, text::t().lyrics_follow, false, true, cx).clicked() {
            cx.view.lyrics.free = false;
        }
    }
}
