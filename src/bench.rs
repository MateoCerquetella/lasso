//! Frame-cost benchmark: builds, lays out and draws the panel the way the runtime does
//! after every message, with a large history. Run it with
//! `cargo test --release frame_cost -- --ignored --nocapture`.

use crate::{Lasso, Message, Mode, view};
use iced_core::renderer::Headless as _;
use std::time::{Duration, Instant};

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

#[test]
#[ignore = "benchmark"]
fn frame_cost() {
    let home = std::env::temp_dir().join(format!("lasso-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    // SAFETY: single-threaded test setup, before anything reads the environment.
    unsafe { std::env::set_var("LASSO_HOME", &home) };
    let (mut lasso, _) = Lasso::boot();
    {
        let mut fonts = iced_graphics::text::font_system().write().expect("font system");
        for font in view::FONTS {
            fonts.load_font(font.into());
        }
    }
    let words = "the quick brown fox jumps over a lazy dog while the launcher stays fast";
    for i in 0..500 {
        let text = match i % 5 {
            0 => format!("https://example.com/docs/page-{i}?ref=bench"),
            1 => format!("#{:06X}", i * 2_654_435 % 0xFF_FFFF),
            2 => format!("fn item_{i}() {{\n    let x = {i};\n    println!(\"{{x}}\");\n}}"),
            _ => format!("{i}: {}", words.repeat(1 + i % 4)),
        };
        lasso.history.add_text(text, Some(["Safari", "Notes", "Zed", "Mail"][i % 4].into()));
    }
    lasso.visible = true;
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let _guard = rt.enter();
    let mut renderer = rt.block_on(iced::Renderer::new(view::FONT, iced::Pixels(14.0), Some("tiny-skia"))).expect("renderer");
    let theme = iced::Theme::Dark;
    let style = iced_core::renderer::Style { text_color: view::Theme::Dark.palette().text };
    let window = iced::window::Id::unique();

    // The clipboard shelf as a strip, then dragged tall into the grid, then the launcher.
    for (mode, shelf) in [(Mode::Clipboard, view::COMPACT_H), (Mode::Clipboard, 760.0), (Mode::Launcher, view::COMPACT_H)] {
        lasso.mode = mode;
        lasso.shelf_h = shelf;
        lasso.query.clear();
        lasso.refresh();
        let size = iced::Size::new(lasso.body().width + 2.0 * view::EAR, lasso.body().height + 24.0);
        let mode = if lasso.expanded() { "Clipboard grid".to_string() } else { format!("{mode:?}") };
        let mut cache = iced_runtime::user_interface::Cache::default();
        let mut frames = Vec::new();
        for i in 0..60 {
            lasso.selected = i % 12;
            let start = Instant::now();
            let mut ui = iced_runtime::UserInterface::build(lasso.view(window), size, cache, &mut renderer);
            ui.draw(&mut renderer, &theme, &style, iced::mouse::Cursor::Unavailable);
            cache = ui.into_cache();
            if i >= 10 {
                frames.push(start.elapsed());
            }
        }
        // The first frame after the panel opens: nothing cached, every text shaped again.
        let mut cold = Vec::new();
        for i in 0..15 {
            lasso.selected = i % 12;
            let start = Instant::now();
            let mut ui = iced_runtime::UserInterface::build(lasso.view(window), size, iced_runtime::user_interface::Cache::default(), &mut renderer);
            ui.draw(&mut renderer, &theme, &style, iced::mouse::Cursor::Unavailable);
            cold.push(start.elapsed());
        }
        // Typing in the search field: the search itself, then the frame that shows its results.
        let mut typing = Vec::new();
        let mut typing_frame = Vec::new();
        for query in ["e", "ex", "exa", "exam", "examp", "", "f", "fo", "fox", "fox ", "fox l", "fox la", "", "i", "it", "ite", "item", "item_", "item_4"] {
            let start = Instant::now();
            let _ = lasso.update(Message::Query(query.into()));
            typing.push(start.elapsed());
            let mut ui = iced_runtime::UserInterface::build(lasso.view(window), size, cache, &mut renderer);
            ui.draw(&mut renderer, &theme, &style, iced::mouse::Cursor::Unavailable);
            cache = ui.into_cache();
            typing_frame.push(start.elapsed());
        }
        println!(
            "BENCH {mode}: {} clips, frame (view+layout+draw) median {:.2} ms, first frame on open {:.2} ms, search per keystroke median {:.3} ms, keystroke to drawn results median {:.2} ms max {:.2} ms",
            lasso.history.clips.len(),
            median(frames).as_secs_f64() * 1e3,
            median(cold).as_secs_f64() * 1e3,
            median(typing).as_secs_f64() * 1e3,
            median(typing_frame.clone()).as_secs_f64() * 1e3,
            typing_frame.iter().max().unwrap().as_secs_f64() * 1e3,
        );
    }
    // While hidden the runtime still rebuilds the view after every clipboard poll (400 ms).
    let mut hidden = Vec::new();
    lasso.visible = false;
    lasso.mode = Mode::Clipboard;
    lasso.shelf_h = view::COMPACT_H;
    lasso.query.clear();
    lasso.refresh();
    let size = view::panel_size(Mode::Clipboard, 24.0);
    let mut cache = iced_runtime::user_interface::Cache::default();
    for i in 0..50 {
        // A new copy arrives every fifth tick.
        if i % 5 == 0 {
            lasso.history.add_text(format!("copied while hidden {i}"), None);
            lasso.refresh();
        }
        let start = Instant::now();
        let mut ui = iced_runtime::UserInterface::build(lasso.view(window), size, cache, &mut renderer);
        ui.draw(&mut renderer, &theme, &style, iced::mouse::Cursor::Unavailable);
        cache = ui.into_cache();
        hidden.push(start.elapsed());
    }
    let start = Instant::now();
    lasso.history.save();
    println!("BENCH saving history on the UI thread {:.2} ms", start.elapsed().as_secs_f64() * 1e3);
    println!("BENCH idle tick while hidden (view+layout+draw, a copy every 5th) median {:.3} ms", median(hidden).as_secs_f64() * 1e3);
    let _ = std::fs::remove_dir_all(&home);
}
