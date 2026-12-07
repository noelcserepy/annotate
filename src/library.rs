//! The window with more of the history than the menu has room for.

use gpui::{App, AppContext, Context, MouseButton, ObjectFit, Window, div, img, prelude::*, px, rgb};

use crate::{
    AppState, Command,
    history::{self, Entry},
};

/// How many captures the window lists, newest first.
const SHOWN: usize = 50;
/// Thumbnail size in points. Three to a row fill the window.
const THUMB: (f32, f32) = (168., 108.);

pub struct Library {
    entries: Vec<Entry>,
}

fn entries() -> Vec<Entry> {
    history::list().into_iter().take(SHOWN).collect()
}

pub fn open(cx: &mut App) {
    cx.activate(true);
    if let Some(handle) = cx.global::<AppState>().library_window {
        let shown = handle.update(cx, |library, window, cx| {
            library.entries = entries();
            window.activate_window();
            cx.notify();
        });
        if shown.is_ok() {
            return;
        }
    }
    let mut options = crate::window_options(560., 520., cx);
    options.is_resizable = false;
    let handle = cx.open_window(options, |window, cx| {
        // Windows opens new windows behind the app in front.
        window.activate_window();
        cx.new(|_| Library { entries: entries() })
    });
    cx.global_mut::<AppState>().library_window = handle.ok();
}

impl Render for Library {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = rgb(0x98989d);
        let cards = self.entries.iter().map(|entry| {
            let id = entry.id.clone();
            div()
                .w(px(THUMB.0))
                .flex()
                .flex_col()
                .gap_1()
                .p_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(0x2c2c2e)))
                .child(
                    div()
                        .h(px(THUMB.1))
                        .rounded_sm()
                        .overflow_hidden()
                        .bg(rgb(0x111113))
                        .child(img(entry.thumb.clone()).size_full().object_fit(ObjectFit::Contain)),
                )
                .child(div().text_color(muted).child(entry.taken.format("%b %-d, %H:%M").to_string()))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, window, cx| {
                        crate::run(Command::Open(id.clone()), cx);
                        window.remove_window();
                    }),
                )
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1c1c1e))
            .text_color(rgb(0xe5e5e7))
            .text_size(px(13.))
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(0x3a3a3c))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(format!("Last {} captures", self.entries.len())),
            )
            .child(div().id("captures").flex_1().overflow_y_scroll().p_3().flex().flex_wrap().gap(px(8.)).children(cards))
    }
}
