//! rustpaper — a tiny Rust live-wallpaper engine for Wallpaper Engine content.
//!
//! Detects your subscribed Wallpaper Engine Workshop items and renders the
//! `video` and `web` ones onto the Windows desktop (behind the icons), with a
//! system-tray menu to switch between them.
//!
//! Usage:
//!   rustpaper                        start with a system-tray menu
//!   rustpaper --list                 list detected wallpapers and exit
//!   rustpaper --set <id|number>      start on a specific wallpaper
//!   rustpaper --random               start on a random supported wallpaper
//!   rustpaper --dir <path>           override the .../431960 folder

mod workshop;

#[cfg(windows)]
mod desktop;

use anyhow::{bail, Result};
use std::path::PathBuf;
use workshop::{find_workshop_dir, load_wallpapers, Wallpaper, WallpaperKind};

struct Args {
    list: bool,
    random: bool,
    windowed: bool,
    diagnose: bool,
    set: Option<String>,
    dir: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut a = Args {
        list: false,
        random: false,
        windowed: false,
        diagnose: false,
        set: None,
        dir: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--list" | "-l" => a.list = true,
            "--random" | "-r" => a.random = true,
            "--windowed" | "-w" => a.windowed = true,
            "--diagnose" => a.diagnose = true,
            "--set" | "-s" => a.set = it.next(),
            "--dir" | "-d" => a.dir = it.next().map(PathBuf::from),
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown argument: {other}\n");
                print_help();
                std::process::exit(2);
            }
        }
    }
    a
}

fn print_help() {
    println!("rustpaper — tiny Rust live wallpaper for Wallpaper Engine content\n");
    println!("USAGE:");
    println!("  rustpaper                        start with a system-tray menu");
    println!("  rustpaper --list                 list detected wallpapers and exit");
    println!("  rustpaper --set <id|number>      start on a specific wallpaper");
    println!("  rustpaper --random               start on a random supported wallpaper");
    println!("  rustpaper --windowed             show in a normal window (no desktop attach)");
    println!("  rustpaper --diagnose             print the desktop window tree and exit");
    println!("  rustpaper --dir <path>           override the ...\\431960 workshop folder");
    println!("  rustpaper --help                 show this help");
    println!();
    println!("Right-click the tray icon to switch wallpapers or quit.");
}

fn main() -> Result<()> {
    let args = parse_args();

    #[cfg(windows)]
    if args.diagnose {
        desktop::diagnose();
        return Ok(());
    }

    let dir = find_workshop_dir(args.dir.clone())?;
    let wallpapers = load_wallpapers(&dir)?;
    if wallpapers.is_empty() {
        bail!("No Wallpaper Engine items found in {}", dir.display());
    }

    if args.list {
        print_list(&wallpapers);
        return Ok(());
    }

    // Choose the wallpaper to start on.
    let initial = pick(&wallpapers, &args)?;

    #[cfg(windows)]
    {
        run(wallpapers, initial, args.windowed)?;
    }
    #[cfg(not(windows))]
    {
        let _ = initial;
        bail!("rustpaper only runs on Windows.");
    }

    Ok(())
}

fn print_list(wallpapers: &[Wallpaper]) {
    println!("Detected {} Wallpaper Engine item(s):\n", wallpapers.len());
    for (i, w) in wallpapers.iter().enumerate() {
        let mark = if w.kind.supported() { ' ' } else { 'x' };
        println!(
            "[{mark}] {:>3}. {:<42} {:<6}  {}",
            i + 1,
            truncate(&w.title, 42),
            w.kind.label(),
            w.id
        );
    }
    println!("\n  (x = not renderable in this build — only video & web play; scenes show up but won't render)");
}

fn pick(list: &[Wallpaper], args: &Args) -> Result<Wallpaper> {
    if let Some(sel) = &args.set {
        if let Ok(n) = sel.parse::<usize>() {
            if n >= 1 && n <= list.len() {
                return ensure_supported(list[n - 1].clone());
            }
        }
        if let Some(w) = list.iter().find(|w| w.id == *sel) {
            return ensure_supported(w.clone());
        }
        bail!("No wallpaper matches '{}'. Run `rustpaper --list` to see them.", sel);
    }

    let supported: Vec<&Wallpaper> = list.iter().filter(|w| w.kind.supported()).collect();
    if supported.is_empty() {
        bail!("No supported (video/web) wallpapers found to display.");
    }

    if args.random {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0) as usize;
        return Ok(supported[nanos % supported.len()].clone());
    }

    Ok(supported[0].clone())
}

fn ensure_supported(w: Wallpaper) -> Result<Wallpaper> {
    if !w.kind.supported() {
        bail!(
            "'{}' is a {} wallpaper — this build only renders video and web wallpapers.",
            w.title,
            w.kind.label()
        );
    }
    Ok(w)
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n.saturating_sub(1)).collect();
        format!("{t}…")
    }
}

// ---------------------------------------------------------------------------
// Windows rendering + tray
// ---------------------------------------------------------------------------

#[cfg(windows)]
enum Source {
    Html(String),
    Url(String),
}

/// Build the content source for a wallpaper:
/// - video -> inline HTML page with a full-bleed looping <video>
/// - web   -> file:// URL to the wallpaper's index.html
#[cfg(windows)]
fn build_source(w: &Wallpaper) -> Result<Source> {
    match w.kind {
        WallpaperKind::Video => {
            let path = w.file.to_string_lossy().replace('\\', "/");
            let html = format!(
                "<!doctype html><html><head><meta charset=\"utf-8\">\
                 <style>html,body{{margin:0;height:100%;overflow:hidden;background:#000}}\
                 video{{position:fixed;inset:0;width:100%;height:100%;object-fit:cover}}</style></head>\
                 <body><video autoplay muted loop playsinline src=\"file:///{path}\"></video></body></html>"
            );
            Ok(Source::Html(html))
        }
        WallpaperKind::Web => {
            let path = w.file.to_string_lossy().replace('\\', "/");
            Ok(Source::Url(format!("file:///{path}")))
        }
        _ => bail!(
            "'{}' is a {} wallpaper — not supported in this build.",
            w.title,
            w.kind.label()
        ),
    }
}

#[cfg(windows)]
#[derive(Debug)]
enum UserEvent {
    MenuClick(String),
}

#[cfg(windows)]
fn make_tray_icon() -> tray_icon::Icon {
    // Simple 32x32 purple square so the app has a tray presence without
    // shipping an .ico file.
    let (w, h) = (32u32, 32u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        rgba.extend_from_slice(&[0x7c, 0x3a, 0xed, 0xff]); // #7C3AED
    }
    tray_icon::Icon::from_rgba(rgba, w, h).expect("valid icon")
}

#[cfg(windows)]
fn run(all: Vec<Wallpaper>, initial: Wallpaper, windowed: bool) -> Result<()> {
    use tao::dpi::{PhysicalPosition, PhysicalSize};
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget};
    use tao::platform::windows::WindowExtWindows;
    use tao::window::{Window, WindowBuilder};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::TrayIconBuilder;
    use winapi::shared::windef::HWND;
    use wry::{WebView, WebViewBuilder, WebViewBuilderExtWindows};

    const BROWSER_ARGS: &str =
        "--autoplay-policy=no-user-gesture-required --allow-file-access-from-files";

    // Only video/web wallpapers can appear as switchable tray entries.
    let supported: Vec<Wallpaper> = all.into_iter().filter(|w| w.kind.supported()).collect();

    // Build tray menu: one item per wallpaper (id stored on the item), then Quit.
    let menu = Menu::new();
    let mut entries: Vec<(String, Wallpaper)> = Vec::new(); // (menu_item_id, wallpaper)
    for w in &supported {
        let item = MenuItem::new(truncate(&w.title, 48), true, None);
        entries.push((item.id().0.clone(), w.clone()));
        menu.append(&item).ok();
    }
    menu.append(&PredefinedMenuItem::separator()).ok();
    let quit_item = MenuItem::new("Quit rustpaper", true, None);
    let quit_id = quit_item.id().0.clone();
    menu.append(&quit_item).ok();

    let _tray = TrayIconBuilder::new()
        .with_tooltip("rustpaper")
        .with_icon(make_tray_icon())
        .with_menu(Box::new(menu))
        .build()?;

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    // Forward tray-menu clicks into the event loop so it wakes and reacts.
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {
        let rx = MenuEvent::receiver();
        while let Ok(ev) = rx.recv() {
            if proxy.send_event(UserEvent::MenuClick(ev.id.0.clone())).is_err() {
                break;
            }
        }
    });

    // Decide where to render: attached to the desktop (normal Windows), or a
    // plain preview window when there's no WorkerW layer (custom shells) or the
    // user asked for --windowed. The preview path never blanks the screen.
    let attach: Option<HWND> = if windowed {
        None
    } else {
        match desktop::find_workerw()? {
            Some(h) => Some(h),
            None => {
                eprintln!(
                    "note: no WorkerW desktop layer found — your shell may not provide one.\n\
                     Showing a normal preview window instead of attaching (no blank screen)."
                );
                None
            }
        }
    };

    fn make_webview(window: &Window, source: &Source, browser_args: &str) -> Result<WebView> {
        let mut builder = WebViewBuilder::new(window)
            .with_transparent(false)
            .with_additional_browser_args(browser_args);
        builder = match source {
            Source::Html(html) => builder.with_html(html.clone()),
            Source::Url(url) => builder.with_url(url.clone()),
        };
        Ok(builder.build()?)
    }

    // (Re)build the wallpaper surface(s): attached per-monitor, or one preview window.
    fn build_layers(
        target: &EventLoopWindowTarget<UserEvent>,
        attach: Option<HWND>,
        source: &Source,
        browser_args: &str,
    ) -> Result<Vec<(WebView, Window)>> {
        let mut layers = Vec::new();
        match attach {
            Some(host) => {
                for monitor in target.available_monitors() {
                    let pos = monitor.position();
                    let size = monitor.size();
                    let window = WindowBuilder::new()
                        .with_decorations(false)
                        .with_resizable(false)
                        .with_visible(true)
                        .with_position(PhysicalPosition::new(pos.x, pos.y))
                        .with_inner_size(PhysicalSize::new(size.width, size.height))
                        .build(target)?;
                    let hwnd = window.hwnd() as *mut std::ffi::c_void as HWND;
                    desktop::attach_to_desktop(hwnd, host)?;
                    let webview = make_webview(&window, source, browser_args)?;
                    layers.push((webview, window)); // drop order: WebView before Window
                }
            }
            None => {
                let window = WindowBuilder::new()
                    .with_title("rustpaper (preview)")
                    .with_decorations(true)
                    .with_resizable(true)
                    .with_inner_size(PhysicalSize::new(1280u32, 720u32))
                    .with_visible(true)
                    .build(target)?;
                let webview = make_webview(&window, source, browser_args)?;
                layers.push((webview, window));
            }
        }
        Ok(layers)
    }

    let mut layers: Vec<(WebView, Window)> = Vec::new();
    let mut current_title = initial.title.clone();
    match build_source(&initial).and_then(|s| build_layers(&event_loop, attach, &s, BROWSER_ARGS)) {
        Ok(l) => layers = l,
        Err(e) => eprintln!("failed to show '{current_title}': {e:#}"),
    }
    let mode = if attach.is_some() { "on the desktop" } else { "in a preview window" };
    println!("rustpaper running {mode} — '{current_title}'. Right-click the tray icon to switch or quit.");

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::MenuClick(id)) => {
                if id == quit_id {
                    *control_flow = ControlFlow::Exit;
                    return;
                }
                if let Some((_, w)) = entries.iter().find(|(mid, _)| mid == &id) {
                    match build_source(w)
                        .and_then(|s| build_layers(target, attach, &s, BROWSER_ARGS))
                    {
                        Ok(new_layers) => {
                            layers = new_layers; // old windows/webviews dropped here
                            current_title = w.title.clone();
                            println!("switched to '{current_title}'");
                        }
                        Err(e) => eprintln!("failed to switch to '{}': {e:#}", w.title),
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
