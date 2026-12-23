//! The monitor for QML: `MonitorCore`.
//!
//! ```text
//!  QML ── addScreen(item), open(options) ──► MonitorCore ─► Monitor
//!      ◄─ state() as JSON, 10 times a second ─┘             (its own threads)
//! ```

use crate::session::{Options, Session};
use crate::store;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use std::pin::Pin;

#[cxx_qt::bridge]
mod qobject {
    #[namespace = "Qt"]
    #[repr(i32)]
    enum ApplicationAttribute {
        AA_ShareOpenGLContexts = 18,
    }

    #[namespace = "Qt"]
    unsafe extern "C++" {
        include!(<QtCore/QCoreApplication>);
        type ApplicationAttribute;
    }

    unsafe extern "C++" {
        type QCoreApplication;
        #[Self = "QCoreApplication"]
        #[cxx_name = "setAttribute"]
        fn set_attribute(attribute: ApplicationAttribute, on: bool);

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!(<QtQuick/QQuickItem>);
        type QQuickItem;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type MonitorCore = super::MonitorCoreRust;

        /// Pictures are drawn into this `GstGLQt6VideoItem` too. It must be
        /// initialised, and removed before it goes.
        #[qinvokable]
        #[cxx_name = "addScreen"]
        unsafe fn add_screen(self: Pin<&mut Self>, item: *mut QQuickItem);

        #[qinvokable]
        #[cxx_name = "removeScreen"]
        unsafe fn remove_screen(self: Pin<&mut Self>, item: *mut QQuickItem);

        /// The options, as JSON: given by the command line or kept from
        /// the last time.
        #[qinvokable]
        fn options(&self) -> QString;

        /// Takes new options, keeps them and shows the source they name.
        /// Only volume and mute change without a new connection.
        #[qinvokable]
        #[cxx_name = "setOptions"]
        fn set_options(self: Pin<&mut Self>, options: &QString);

        /// Looks which sound outputs there are.
        #[qinvokable]
        #[cxx_name = "findOutputs"]
        fn find_outputs(self: Pin<&mut Self>);

        /// What there is to see now, as JSON. Also keeps the monitor
        /// going: call it several times a second.
        #[qinvokable]
        fn state(self: Pin<&mut Self>) -> QString;
    }
}

/// One picture for the windows of all screens. Before the application.
pub fn share_opengl() {
    qobject::QCoreApplication::set_attribute(
        qobject::ApplicationAttribute::AA_ShareOpenGLContexts,
        true,
    );
}

pub struct MonitorCoreRust {
    session: Session,
}

impl Default for MonitorCoreRust {
    fn default() -> Self {
        Self {
            session: Session::new(store::start_options()),
        }
    }
}

impl qobject::MonitorCore {
    unsafe fn add_screen(mut self: Pin<&mut Self>, item: *mut qobject::QQuickItem) {
        // SAFETY: QML owns the item and removes it here before it goes.
        unsafe { self.as_mut().rust_mut().session.add_screen(item.cast()) };
    }

    unsafe fn remove_screen(mut self: Pin<&mut Self>, item: *mut qobject::QQuickItem) {
        self.as_mut().rust_mut().session.remove_screen(item.cast());
    }

    fn options(&self) -> QString {
        json(self.session.options())
    }

    fn set_options(mut self: Pin<&mut Self>, options: &QString) {
        let options: Options = match serde_json::from_str(&options.to_string()) {
            Ok(options) => options,
            Err(error) => {
                eprintln!("options from QML: {error}");
                return;
            }
        };
        if let Err(error) = store::save(&options) {
            eprintln!("The settings are not kept: {error}");
        }
        self.as_mut().rust_mut().session.set_options(options);
    }

    fn find_outputs(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().session.find_outputs();
    }

    fn state(mut self: Pin<&mut Self>) -> QString {
        json(&self.as_mut().rust_mut().session.state())
    }
}

fn json(value: &impl serde::Serialize) -> QString {
    let text = serde_json::to_string(value).expect("plain structs");
    QString::from(&text)
}
