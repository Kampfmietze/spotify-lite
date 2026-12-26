//! B9: rechte Scheibe mit „Läuft gerade“, Warteschlange und Geräten.
use crate::{
    Cx, icon, now,
    widgets::{self, Icon, ink, square},
};
use egui::{Id, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use lite_core::{Action, Load, Side, Track, style, text};
use std::sync::Arc;

pub fn show(ui: &mut Ui, pane: Rect, side: Side, cx: &mut Cx<'_>) {
    let store = cx.store;
    let title = match side {
        Side::Now => text::t().now,
        Side::Queue => text::t().queue,
        Side::Devices => text::t().devices,
    };
    widgets::text(ui.painter(), pane.min + vec2(16.0, 16.0), title, style::PANE_TITLE, 1.0, 220.0);
    let closable = side != Side::Now || store.side_open;
    if closable {
        let r = square(pos2(pane.right() - 28.0, pane.top() + 28.0), 32.0);
        if widgets::icon_button(
            ui,
            Id::unique("side-close"),
            r,
            &Icon::new(icon::X, text::t().close).size(16.0),
            cx.accent,
        )
        .clicked()
        {
            cx.act(Action::CloseSide);
        }
    }
    let top = pane.top() + 52.0;
    match side {
        Side::Now => now::now(ui, pane, top, cx),
        Side::Queue => queue(ui, pane, top, cx),
        Side::Devices => devices(ui, pane, top, cx),
    }
}

/// `rest`: dieser Titel und alles danach; leer beim laufenden.
fn small_row(ui: &mut Ui, id: Id, r: Rect, t: &Track, rest: &[Arc<Track>], cx: &mut Cx<'_>) {
    let current = rest.is_empty();
    let inner = r.shrink2(vec2(8.0, 1.0));
    let resp = ui.interact(inner, id, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}, {}", t.name, t.artist_line())));
    widgets::state_fill(ui, &resp, inner, 6.0, false);
    widgets::focus_ring(ui, &resp, inner, 6.0, cx.accent);
    widgets::cover(ui, square(pos2(r.left() + 36.0, r.center().y), 40.0), &t.album.covers, cx);
    let x = r.left() + 68.0;
    let w = inner.right() - x - 8.0;
    let (ty, c) = if current { (style::BODY_STRONG, cx.accent) } else { (style::BODY, ink(1.0)) };
    let (nr, cut) = widgets::text_col(ui.painter(), pos2(x, r.top() + 7.0), &t.name, ty, c, w);
    if cut {
        ui.interact(nr, id.with("tip"), Sense::hover()).on_hover_text(&*t.name);
    }
    widgets::text(ui.painter(), pos2(x, r.top() + 27.0), &t.artist_line(), style::SMALL, style::TEXT_DIM, w);
    if resp.gained_focus() {
        ui.scroll_to_rect(r.expand2(vec2(0.0, style::ROW_H)), None);
    }
    if resp.double_clicked() || (resp.has_focus() && ui.input(|k| k.key_pressed(egui::Key::Enter))) {
        cx.act(if current {
            Action::TogglePlay
        } else {
            Action::PlayTracks(rest.iter().filter(|t| t.playable).map(|t| t.uri()).collect())
        });
    }
    widgets::context_menu(&resp, cx, |ui, cx| {
        if widgets::menu_item(ui, text::t().enqueue, true, cx) {
            cx.act(Action::Enqueue(vec![t.uri()]));
            ui.close();
        }
        widgets::menu_gap(ui);
        crate::menu_links(ui, t.uri(), cx);
    });
}

/// Platz für „Empfohlen“ über den Empfehlungen
const HEAD: f32 = 40.0;

fn queue(ui: &mut Ui, pane: Rect, top: f32, cx: &mut Cx<'_>) {
    let store = cx.store;
    let x = pane.left() + 16.0;
    let w = pane.width() - 32.0;
    let foot = pane.bottom() - 48.0;
    let mut y = top;
    if let Some(t) = &store.playback.track {
        small_row(
            ui,
            Id::unique("queue-now"),
            Rect::from_min_size(pos2(pane.left(), y), vec2(pane.width(), style::ROW_H)),
            t,
            &[],
            cx,
        );
        y += style::ROW_H + style::S8;
    }
    if store.queue.is_empty() {
        widgets::empty(ui, pos2(x, y + 8.0), w, None, text::t().empty_queue);
    } else {
        let list = Rect::from_min_max(pos2(pane.left(), y), pos2(pane.right(), foot));
        let q: &[Arc<Track>] = &store.queue;
        let own = store.queue_own.min(q.len());
        let head = if own < q.len() { HEAD } else { 0.0 };
        widgets::scroll(ui, Id::unique("queue"), list, q.len() as f32 * style::ROW_H + head, |ui, a| {
            let split = a.top + own as f32 * style::ROW_H;
            if head > 0.0 {
                let r = Rect::from_min_size(pos2(x, split), vec2(w, HEAD));
                if r.intersects(a.view) {
                    widgets::scoped(ui, Id::unique("queue-recommended"), r, |ui| {
                        let at = pos2(x, r.bottom() - 28.0);
                        widgets::text(ui.painter(), at, text::t().recommended, style::BODY_STRONG, 1.0, w);
                    });
                }
            }
            for (first, y0, n) in [(0, a.top, own), (own, split + head, q.len() - own)] {
                crate::tracks::block(ui, a, y0, style::ROW_H, n);
                for k in a.rows(y0, style::ROW_H, n) {
                    let at = pos2(a.left(), y0 + k as f32 * style::ROW_H);
                    let r = Rect::from_min_size(at, vec2(a.width(), style::ROW_H));
                    let i = first + k;
                    let id = Id::unique(("queue", i));
                    widgets::scoped(ui, id, r, |ui| small_row(ui, id.with("row"), r, &q[i], &q[i..], cx));
                }
            }
        });
    }
    widgets::paragraph(ui.painter(), pos2(x, foot + 6.0), text::t().queue_note, style::TINY, style::TEXT_DIM, w);
}

fn devices(ui: &mut Ui, pane: Rect, top: f32, cx: &mut Cx<'_>) {
    let store = cx.store;
    let x = pane.left() + 16.0;
    let w = pane.width() - 32.0;
    let mut y = top;
    match &store.devices {
        Load::Ready(d) if !d.is_empty() => {
            for (i, d) in d.iter().enumerate() {
                let here = &*d.name == text::APP;
                let r = Rect::from_min_size(pos2(pane.left() + 8.0, y), vec2(pane.width() - 16.0, style::ROW_H));
                let resp = ui.interact(r.shrink2(vec2(0.0, 1.0)), Id::unique(("device", i)), Sense::click());
                resp.widget_info(|| WidgetInfo::selected(Role::Button, true, d.active, &*d.name));
                widgets::state_fill(ui, &resp, resp.rect, 6.0, d.active);
                widgets::focus_ring(ui, &resp, resp.rect, 6.0, cx.accent);
                let g = match &*d.kind {
                    "smartphone" | "tablet" => icon::DEVICE_MOBILE,
                    "computer" => icon::DESKTOP,
                    _ => icon::SPEAKER_HIGH,
                };
                let ty = if d.active { style::BODY_STRONG } else { style::BODY };
                let c = ink(1.0);
                let gc = if d.active { cx.accent } else { c };
                widgets::glyph(ui.painter(), pos2(r.left() + 24.0, r.center().y), g, 20.0, d.active, gc);
                let ty_y = if here { r.top() + 7.0 } else { r.center().y - 10.0 };
                widgets::text_col(ui.painter(), pos2(r.left() + 52.0, ty_y), &d.name, ty, c, w - 52.0);
                if here {
                    widgets::text(
                        ui.painter(),
                        pos2(r.left() + 52.0, r.top() + 27.0),
                        text::t().this_device,
                        style::SMALL,
                        style::TEXT_DIM,
                        w - 52.0,
                    );
                }
                if resp.clicked() && !d.active {
                    cx.act(Action::SelectDevice(d.id.clone()));
                }
                y += style::ROW_H;
            }
        }
        Load::Failed(f) => y += widgets::empty(ui, pos2(x, y + 8.0), w, Some(icon::WARNING_CIRCLE), &text::fault(f)),
        Load::Loading | Load::Idle => y += widgets::empty(ui, pos2(x, y + 8.0), w, None, text::t().loading),
        Load::Ready(_) => y += widgets::empty(ui, pos2(x, y + 8.0), w, Some(icon::DEVICES), text::t().no_devices),
    }
    if widgets::button(ui, Id::unique("devices-refresh"), pos2(x, y + 24.0), text::t().refresh, false, true, cx)
        .clicked()
    {
        cx.act(Action::RefreshDevices);
    }
    if store.me.is_some() {
        let b = pos2(x, pane.bottom() - 48.0);
        if widgets::button(ui, Id::unique("sign-out"), b, text::t().sign_out, false, true, cx).clicked() {
            cx.act(Action::SignOut);
        }
    }
}
