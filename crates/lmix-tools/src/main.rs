//! lmix-tools: the tools with a window (Qt Quick). Today: Monitor.

mod bridge;
mod screen;
mod session;
mod store;
#[cfg(test)]
mod window_tests;

use clap::Parser;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use std::process::exit;

const MAIN_QML: &str = "qrc:/qt/qml/org/lmix/tools/qml/Main.qml";

fn main() {
    store::set_args(store::Args::parse());

    // qml6glsink draws with the window's own OpenGL.
    // SAFETY: the only thread so far.
    unsafe { std::env::set_var("QSG_RHI_BACKEND", "opengl") };
    if let Err(error) = lmix_tools_core::start_engine() {
        eprintln!("GStreamer: {error}");
        exit(1);
    }
    // Once loaded, the plugin tells QML about GstGLQt6VideoItem.
    if gstreamer::ElementFactory::make("qml6glsink")
        .build()
        .is_err()
    {
        eprintln!(
            "GStreamer's Qt 6 plugin is missing (Arch: gst-plugin-qml6, Debian: gstreamer1.0-qt6)"
        );
        exit(1);
    }

    bridge::share_opengl();
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(mut engine) = engine.as_mut() {
        // Without its window the program would run on, unseen.
        engine
            .as_mut()
            .on_object_creation_failed(|_, _| exit(1))
            .release();
        engine.load(&QUrl::from(MAIN_QML));
    }

    let code = app.as_mut().map_or(1, |app| app.exec());
    // Ends the pipeline, which may still draw, while its OpenGL is there.
    drop(engine);
    drop(app);
    exit(code);
}
