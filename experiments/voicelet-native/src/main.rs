#![windows_subsystem = "windows"]

mod ui;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let forced_scale = std::env::args()
        .find_map(|a| {
            a.strip_prefix("--scale=")
                .and_then(|v| v.parse::<f32>().ok())
        })
        .filter(|v| (1.0..=2.5).contains(v));
    let gallery = std::env::args().any(|a| a == "--gallery");
    let settings = std::env::args().any(|a| a == "--page=p-set" || a == "--settings");

    if let Err(e) = crate::ui::window::run(forced_scale, gallery, settings) {
        let msg = HSTRING::from(format!("Voicelet Native failed:\n{e:?}"));
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(msg.as_ptr()),
                w!("Voicelet Native"),
                MB_ICONERROR,
            );
        }
    }
}
