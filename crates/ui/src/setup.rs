//! B10: Einrichtung in drei Schritten.
use crate::{
    Cx, icon,
    widgets::{self, Icon, ink, square, white},
};
use egui::{Id, Rect, Ui, pos2, vec2};
use lite_core::{Action, SecretText, SetupStep, style, text};

const DASHBOARD: &str = "https://developer.spotify.com/dashboard";
const SOLOIST: &str = "https://developer.spotify.com/dashboard/soloist";

pub fn show(ui: &mut Ui, pane: Rect, cx: &mut Cx<'_>) {
    let store = cx.store;
    let Some(step) = &store.setup else { return };
    let x = pane.left() + style::S48;
    let w = (pane.width() - 96.0).min(520.0);
    let mut y = pane.top() + style::S48;
    widgets::text(ui.painter(), pos2(x, y), text::t().setup_title, style::PAGE_TITLE, 1.0, w);
    y += 44.0 + style::S24;
    let now = match step {
        SetupStep::Account => 0,
        SetupStep::Soloist { .. } => 1,
        SetupStep::Pair => 2,
    };
    let mut sx = x;
    for (i, s) in [text::t().setup_1, text::t().setup_2, text::t().setup_3].into_iter().enumerate() {
        let on = i == now;
        let t = if on { style::BODY_STRONG } else { style::BODY };
        let r = widgets::text(
            ui.painter(),
            pos2(sx, y),
            &format!("{}. {s}", i + 1),
            t,
            if on { 1.0 } else { style::TEXT_DIM },
            220.0,
        )
        .0;
        sx = r.right() + style::S24;
    }
    y += 20.0 + style::S32;
    let busy = store.setup_busy;
    match step {
        SetupStep::Account => {
            y += widgets::paragraph(ui.painter(), pos2(x, y), text::t().setup_1_text, style::BODY, 1.0, w) + style::S16;
            // Redirect-URI zum Kopieren
            let r = Rect::from_min_size(pos2(x, y), vec2(w, 36.0));
            ui.painter().rect_filled(r, 6.0, white(style::FILL_HOVER));
            widgets::text(ui.painter(), pos2(x + 12.0, y + 8.0), text::SETUP_REDIRECT, style::BODY, 1.0, w - 60.0);
            if widgets::icon_button(
                ui,
                Id::unique("copy-redirect"),
                square(pos2(r.right() - 20.0, r.center().y), 28.0),
                &Icon::new(icon::COPY, text::t().copy).size(16.0),
                cx.accent,
            )
            .clicked()
            {
                ui.ctx().copy_text(text::SETUP_REDIRECT.into());
            }
            y += 36.0 + style::S16;
            if !std::mem::replace(&mut cx.view.client_id_shown, true)
                && let Some(id) = &store.settings.client_id
            {
                cx.view.client_id = id.clone();
            }
            let mut s = std::mem::take(&mut cx.view.client_id);
            widgets::field(
                ui,
                Id::unique("client-id"),
                Rect::from_min_size(pos2(x, y), vec2(w, 36.0)),
                &mut s,
                text::CLIENT_ID,
                None,
                false,
                cx,
            );
            let ok = s.trim().len() == 32 && s.trim().bytes().all(|b| b.is_ascii_hexdigit());
            let id = s.trim().to_owned();
            cx.view.client_id = s;
            y += 36.0 + style::S24;
            let b = widgets::button(ui, Id::unique("sign-in"), pos2(x, y), text::t().sign_in, true, ok, cx);
            if b.clicked() {
                cx.act(Action::SetupClientId(id));
            }
            if widgets::button(
                ui,
                Id::unique("open-dash"),
                pos2(b.rect.right() + 8.0, y),
                text::t().open_dashboard,
                false,
                true,
                cx,
            )
            .clicked()
            {
                cx.act(Action::OpenUrl(DASHBOARD.into()));
            }
            y += 32.0 + style::S16;
            if busy {
                widgets::text(ui.painter(), pos2(x, y), text::t().setup_wait_browser, style::BODY, style::TEXT_DIM, w);
                y += 32.0;
            }
        }
        SetupStep::Soloist { progress, installed } => {
            let s = if *installed { text::t().setup_2_key } else { text::t().setup_2_text };
            y += widgets::paragraph(ui.painter(), pos2(x, y), s, style::BODY, 1.0, w) + style::S16;
            if !*installed {
                let b = widgets::button(
                    ui,
                    Id::unique("get-soloist"),
                    pos2(x, y),
                    text::t().download_soloist,
                    true,
                    !busy,
                    cx,
                );
                if b.clicked() {
                    cx.act(Action::SetupInstall);
                }
                y += 32.0 + style::S16;
                if let Some(p) = progress {
                    let r = Rect::from_min_size(pos2(x, y), vec2(w, 4.0));
                    ui.painter().rect_filled(r, 2.0, white(0.16));
                    ui.painter().rect_filled(
                        Rect::from_min_size(r.min, vec2(w * p.clamp(0.0, 1.0), 4.0)),
                        2.0,
                        ink(1.0),
                    );
                    y += 4.0 + style::S16;
                }
            } else {
                let mut s = std::mem::take(&mut cx.view.soloist_key);
                widgets::field(
                    ui,
                    Id::unique("soloist-key"),
                    Rect::from_min_size(pos2(x, y), vec2(w, 36.0)),
                    &mut s,
                    text::t().soloist_key,
                    None,
                    true,
                    cx,
                );
                cx.view.soloist_key = s;
                y += 36.0 + style::S24;
                let ok = !busy && !cx.view.soloist_key.trim().is_empty();
                let b = widgets::button(ui, Id::unique("save-key"), pos2(x, y), text::t().continue_, true, ok, cx);
                if b.clicked() {
                    // Der Schlüssel verlässt das Feld sofort.
                    let k = std::mem::take(&mut cx.view.soloist_key);
                    cx.act(Action::SetupKey(SecretText(k.trim().to_owned())));
                }
                if widgets::button(
                    ui,
                    Id::unique("open-soloist"),
                    pos2(b.rect.right() + 8.0, y),
                    text::t().open_soloist,
                    false,
                    true,
                    cx,
                )
                .clicked()
                {
                    cx.act(Action::OpenUrl(SOLOIST.into()));
                }
                y += 32.0 + style::S16;
            }
        }
        SetupStep::Pair => {
            y += widgets::paragraph(ui.painter(), pos2(x, y), text::t().setup_3_text, style::BODY, 1.0, w) + style::S16;
            if store.setup_fault.is_none() || !busy {
                let s = if busy { text::t().setup_wait_pair } else { text::t().setup_paired };
                widgets::text(ui.painter(), pos2(x, y), s, style::BODY, style::TEXT_DIM, w);
                y += 20.0 + style::S24;
            }
            let mut bx = x;
            for (label, strong, on, a) in [
                (text::t().done, true, !busy, Action::SetupDone),
                (text::t().retry, false, busy, Action::SetupPair),
                (text::t().change_key, false, true, Action::SetupChangeKey),
            ] {
                let b = widgets::button(ui, Id::unique(("pair", label)), pos2(bx, y), label, strong, on, cx);
                if b.clicked() {
                    cx.act(a);
                }
                bx = b.rect.right() + style::S8;
            }
            y += 32.0 + style::S16;
        }
    }
    if let Some(f) = &store.setup_fault {
        y += 8.0 + widgets::empty(ui, pos2(x, y + 8.0), w, Some(icon::WARNING_CIRCLE), &text::fault(f)) + style::S16;
    }
    // Wer schon eingerichtet war, kommt auch ohne neue Fassung zurück zur Musik.
    if store.settings.setup_done
        && store.me.is_some()
        && widgets::button(ui, Id::unique("setup-cancel"), pos2(x, y), text::t().cancel, false, true, cx).clicked()
    {
        cx.act(Action::SetupCancel);
    }
}
