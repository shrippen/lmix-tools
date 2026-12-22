use cxx_qt_build::{CxxQtBuilder, QmlModule};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const QML: [&str; 7] = [
    "qml/Main.qml",
    "qml/MonitorView.qml",
    "qml/ControlBar.qml",
    "qml/Panel.qml",
    "qml/SourcePicker.qml",
    "qml/ViewPanel.qml",
    "qml/SoundPanel.qml",
];
const KANTE: &str = "qml/Kante";
const TRANSLATIONS: &str = "i18n";

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("org.lmix.tools").qml_files(QML))
        .files(["src/bridge.rs"])
        .qrc(resource("kante", "/qt/qml/Kante", &files(Path::new(KANTE))))
        .qrc(resource(
            "i18n",
            "/qt/qml/org/lmix/tools/qml/i18n",
            &translations(),
        ))
        .qt_module("Quick")
        .build();
}

/// Every file below `folder`, each with its name there.
fn files(folder: &Path) -> Vec<(String, PathBuf)> {
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut open = vec![folder.to_owned()];
    let mut found = Vec::new();

    while let Some(next) = open.pop() {
        for entry in fs::read_dir(next).expect("a folder of this crate") {
            let path = entry.expect("its entry").path();
            if path.is_dir() {
                open.push(path);
                continue;
            }
            let name = path.strip_prefix(folder).expect("found below it");
            found.push((name.display().to_string(), path.clone()));
        }
    }
    found.sort();
    found
}

/// Writes a .qrc that puts the files at `prefix` in the program.
fn resource(name: &str, prefix: &str, files: &[(String, PathBuf)]) -> PathBuf {
    let mut qrc = format!("<RCC>\n  <qresource prefix=\"{prefix}\">\n");
    for (alias, path) in files {
        let path = path.canonicalize().expect("a file just found");
        writeln!(qrc, "    <file alias=\"{alias}\">{}</file>", path.display()).unwrap();
    }
    qrc.push_str("  </qresource>\n</RCC>\n");

    let file = out(&format!("{name}.qrc"));
    fs::write(&file, qrc).expect("write to OUT_DIR");
    file
}

/// `i18n/qml_<language>.ts` as .qm, where QQmlApplicationEngine looks for
/// them: beside the first QML file.
fn translations() -> Vec<(String, PathBuf)> {
    let sources = files(Path::new(TRANSLATIONS));
    sources
        .iter()
        .map(|(name, source)| {
            let name = name.replace(".ts", ".qm");
            let target = out(&name);
            let status = Command::new(lrelease())
                .arg("-silent")
                .arg(source)
                .arg("-qm")
                .arg(&target)
                .status()
                .expect("lrelease of Qt's Linguist tools");
            assert!(status.success(), "lrelease failed on {}", source.display());
            (name, target)
        })
        .collect()
}

/// Qt keeps it beside its other build tools, outside the PATH. qmake names
/// the place; cxx-qt needs it as well, and reads the same variable.
fn lrelease() -> PathBuf {
    let qmake = env::var("QMAKE").unwrap_or_else(|_| "qmake6".to_owned());
    let query = Command::new(qmake)
        .args(["-query", "QT_HOST_BINS"])
        .output()
        .expect("qmake6 of Qt 6");
    let folder = String::from_utf8_lossy(&query.stdout);
    Path::new(folder.trim()).join("lrelease")
}

fn out(name: &str) -> PathBuf {
    PathBuf::from(env::var("OUT_DIR").expect("set by Cargo")).join(name)
}
