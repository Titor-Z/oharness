//! OHarness 桌面宿主。
//!
//! 只做三件事：同步绑好本地桥端口、起后台服务线程、用启动动画窗盖住主窗加载。
//! agent 与 HTTP 接口都在 `oharness-serve`，本文件不含业务逻辑。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::{Duration, Instant};

use tauri::WebviewUrl;
use tauri::webview::WebviewWindowBuilder;

/// 启动动画最短停留：描边 480ms + 弹入 380ms + 文字两段淡入。
const SPLASH_MIN: Duration = Duration::from_millis(1400);

/// 本地桥首选端口；被占用时向上试 10 个。
const BRIDGE_PORT: u16 = 8788;

fn main() {
    // 先同步绑定端口：毫秒级，绑定成功后前端拿到的地址一定可用。
    let (listener, port) = match oharness_serve::server::bind_in_range(BRIDGE_PORT, 10) {
        Ok(bound) => bound,
        Err(error) => {
            eprintln!("本地桥无法启动：{error}");
            std::process::exit(1);
        }
    };
    std::thread::spawn(move || {
        if let Err(error) = oharness_serve::server::serve(listener) {
            eprintln!("本地桥启动失败：{error}");
        }
    });

    let started = Instant::now();

    tauri::Builder::default()
        .setup(move |app| {
            let splash =
                WebviewWindowBuilder::new(app, "splash", WebviewUrl::App("splash.html".into()))
                    .title("oharness")
                    .inner_size(480.0, 360.0)
                    .resizable(false)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .center()
                    .build()?;

            let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("oharness")
                .inner_size(1140.0, 760.0)
                .min_inner_size(900.0, 600.0)
                .visible(false)
                .initialization_script(format!(
                    "window.__OHARNESS_BRIDGE__ = 'http://127.0.0.1:{port}';"
                ))
                .build()?;

            // 动画播完再交棒：主窗先隐形加载，到点显示、关掉启动窗。
            std::thread::spawn(move || {
                if let Some(wait) = SPLASH_MIN.checked_sub(started.elapsed()) {
                    std::thread::sleep(wait);
                }
                let _ = main.show();
                let _ = main.set_focus();
                let _ = splash.close();
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 Tauri 失败");
}
