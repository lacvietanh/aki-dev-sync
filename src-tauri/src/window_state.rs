//! The one owner of `window.json`: the main window reopens at the frame and full-screen state it last had (docs/feat/window-presets.md § 2).

use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{Monitor, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};

use crate::{app_paths, logger, system};

const FILE_NAME: &str = "window.json";
/// `--titlebar-h`: the strip a hand drags the window by.
const TITLEBAR_HEIGHT: f64 = 42.0;
const GRAB_WIDTH: f64 = 60.0;
const GRAB_HEIGHT: f64 = 20.0;

/// Logical points, top-left origin. The window is borderless, so its outer size is also the size `inner_size` takes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Saved {
    #[serde(flatten)]
    frame: Frame,
    fullscreen: bool,
}

fn logical(position: PhysicalPosition<i32>, size: PhysicalSize<u32>, scale: f64) -> Frame {
    let position = position.to_logical::<f64>(scale);
    let size = size.to_logical::<f64>(scale);
    Frame {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    }
}

fn screen(monitor: &Monitor) -> Frame {
    logical(*monitor.position(), *monitor.size(), monitor.scale_factor())
}

fn work_area(monitor: &Monitor) -> Frame {
    let area = monitor.work_area();
    logical(area.position, area.size, monitor.scale_factor())
}

fn overlap(start: f64, length: f64, other_start: f64, other_length: f64) -> f64 {
    (start + length).min(other_start + other_length) - start.max(other_start)
}

/// `saved` untouched, unless no monitor shows a grabbable piece of its titlebar: then the same size centred on `primary`, its top never above it.
fn reachable(saved: Frame, monitors: &[Frame], primary: Frame) -> Frame {
    let grabbable = monitors.iter().any(|m| {
        overlap(saved.x, saved.width, m.x, m.width) >= GRAB_WIDTH
            && overlap(saved.y, TITLEBAR_HEIGHT, m.y, m.height) >= GRAB_HEIGHT
    });
    if grabbable {
        return saved;
    }
    Frame {
        x: primary.x + (primary.width - saved.width) / 2.0,
        y: (primary.y + (primary.height - saved.height) / 2.0).max(primary.y),
        ..saved
    }
}

/// `Ok(None)` when there is no file yet.
fn load(path: &Path) -> Result<Option<Saved>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn save(path: &Path, saved: &Saved) -> Result<(), String> {
    let json = serde_json::to_string(saved).map_err(|e| e.to_string())?;
    system::write_atomic(path, &json)
}

/// Builds the main window (`"create": false` in tauri.conf.json) where the last run left it, then keeps `window.json` current.
pub fn open_main_window(app: &tauri::AppHandle) -> tauri::Result<()> {
    let config = &app.config().app.windows[0];
    let path = app_paths::app_data_dir().map(|dir| dir.join(FILE_NAME));
    let saved = path.as_deref().ok().and_then(|path| {
        load(path).unwrap_or_else(|e| {
            logger::error("WINDOW", &format!("{FILE_NAME} ignored: {e}"));
            None
        })
    });

    let mut builder = tauri::WebviewWindowBuilder::from_config(app, config)?;
    if let Some(saved) = saved {
        let frame = match app.primary_monitor()? {
            Some(primary) => {
                let screens: Vec<Frame> = app.available_monitors()?.iter().map(screen).collect();
                reachable(saved.frame, &screens, work_area(&primary))
            }
            None => saved.frame,
        };
        builder = builder
            .position(frame.x, frame.y)
            .inner_size(frame.width, frame.height);
    }
    let window = builder.build()?;
    // Entered after the build so the saved frame is what leaving full screen returns to; a hidden agent-mode window stays off screen.
    if config.visible && saved.is_some_and(|s| s.fullscreen) {
        window.set_fullscreen(true)?;
    }

    let Ok(path) = path else {
        return Ok(());
    };
    let minimum = (
        config.min_width.unwrap_or(1.0),
        config.min_height.unwrap_or(1.0),
    );
    let mut last = saved;
    record(&window, &path, minimum, &mut last);
    let last = Mutex::new(last);
    let observed = window.clone();
    // Written on every change because Cmd+Q and `killall` deliver no window event to save on.
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
            record(&observed, &path, minimum, &mut last.lock().unwrap());
        }
    });
    Ok(())
}

/// Writes the window's state when it differs from `last`; full screen only raises the flag and keeps the normal frame.
fn record(window: &WebviewWindow, path: &Path, minimum: (f64, f64), last: &mut Option<Saved>) {
    let next = if window.is_fullscreen().unwrap_or(false) {
        let Some(saved) = *last else {
            return;
        };
        Saved {
            fullscreen: true,
            ..saved
        }
    } else {
        let Some(frame) = current_frame(window) else {
            return;
        };
        let usable = [frame.x, frame.y, frame.width, frame.height]
            .iter()
            .all(|v| v.is_finite())
            && frame.width >= minimum.0
            && frame.height >= minimum.1;
        // A screen-sized frame is full screen animating, which `is_fullscreen` does not always cover.
        let resized =
            last.is_some_and(|s| (s.frame.width, s.frame.height) != (frame.width, frame.height));
        if !usable || (resized && fills_a_monitor(window, frame)) {
            return;
        }
        Saved {
            frame,
            fullscreen: false,
        }
    };
    if *last == Some(next) {
        return;
    }
    match save(path, &next) {
        Ok(()) => *last = Some(next),
        Err(e) => logger::error("WINDOW", &format!("{FILE_NAME} not written: {e}")),
    }
}

fn current_frame(window: &WebviewWindow) -> Option<Frame> {
    Some(logical(
        window.outer_position().ok()?,
        window.outer_size().ok()?,
        window.scale_factor().ok()?,
    ))
}

fn fills_a_monitor(window: &WebviewWindow, frame: Frame) -> bool {
    window.available_monitors().is_ok_and(|monitors| {
        monitors
            .iter()
            .map(screen)
            .any(|m| (m.width, m.height) == (frame.width, frame.height))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    const fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    const LAPTOP: Frame = frame(0.0, 0.0, 1440.0, 900.0);
    const EXTERNAL: Frame = frame(1440.0, 0.0, 2560.0, 1440.0);
    const PRIMARY_AREA: Frame = frame(0.0, 25.0, 1440.0, 875.0);

    #[test]
    fn a_frame_half_off_the_edge_is_restored_unchanged() {
        let saved = frame(-360.0, 500.0, 720.0, 768.0);
        assert_eq!(reachable(saved, &[LAPTOP], PRIMARY_AREA), saved);
    }

    #[test]
    fn a_frame_straddling_two_monitors_is_restored_unchanged() {
        let saved = frame(1100.0, 100.0, 720.0, 768.0);
        assert_eq!(reachable(saved, &[LAPTOP, EXTERNAL], PRIMARY_AREA), saved);
    }

    #[test]
    fn a_frame_on_a_removed_monitor_is_centred_on_the_primary_at_its_size() {
        let saved = frame(2000.0, 100.0, 720.0, 775.0);
        assert_eq!(
            reachable(saved, &[LAPTOP], PRIMARY_AREA),
            frame(360.0, 75.0, 720.0, 775.0)
        );
    }

    #[test]
    fn a_frame_with_its_titlebar_above_every_monitor_comes_back_below_the_menu_bar() {
        let saved = frame(100.0, -200.0, 720.0, 1200.0);
        assert_eq!(
            reachable(saved, &[LAPTOP], PRIMARY_AREA),
            frame(360.0, 25.0, 720.0, 1200.0)
        );
    }

    #[test]
    fn a_saved_window_reads_back_as_written() {
        let dir = TestDir::new("window", "round-trip");
        let path = dir.join(FILE_NAME);
        assert_eq!(load(&path), Ok(None));
        let saved = Saved {
            frame: frame(-12.5, 30.0, 720.0, 768.0),
            fullscreen: true,
        };
        save(&path, &saved).unwrap();
        assert_eq!(load(&path), Ok(Some(saved)));
    }

    #[test]
    fn a_corrupt_file_yields_no_window() {
        let dir = TestDir::new("window", "corrupt");
        let path = dir.join(FILE_NAME);
        std::fs::write(&path, "{\"x\":1,").unwrap();
        assert!(load(&path).is_err());
    }
}
