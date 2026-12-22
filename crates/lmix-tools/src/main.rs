//! lmix-tools: the tools with a window (Qt Quick).

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use std::process::exit;

const MAIN_QML: &str = "qrc:/qt/qml/org/lmix/tools/qml/Main.qml";

fn main() {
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

    exit(app.as_mut().map_or(1, |app| app.exec()));
}
