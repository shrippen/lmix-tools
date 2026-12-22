use gstreamer::glib;

/// How strongly the picture is compressed; the values are libomt's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, glib::Enum)]
#[repr(i32)]
#[enum_type(name = "GstOmtQuality")]
pub enum Quality {
    /// A sender follows its receivers, a receiver has no wish.
    #[default]
    #[enum_value(name = "Whatever the other side asks for", nick = "default")]
    Default = 0,
    #[enum_value(name = "Low", nick = "low")]
    Low = 1,
    #[enum_value(name = "Medium", nick = "medium")]
    Medium = 50,
    #[enum_value(name = "High", nick = "high")]
    High = 100,
}
