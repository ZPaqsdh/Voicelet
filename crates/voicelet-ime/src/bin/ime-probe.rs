use voicelet_ime::{CLSID_VOICELET_IME, GUID_VOICELET_PROFILE, LANG_ID_ZH_CN};
use windows::core::Interface;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, ITfInputProcessorProfiles,
    TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_ENABLEPROFILE, TF_IPPMF_FORSESSION,
    TF_LANGUAGEPROFILE, TF_PROFILETYPE_INPUTPROCESSOR,
};

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let profiles: ITfInputProcessorProfiles = match unsafe {
        CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
    } {
        Ok(p) => p,
        Err(e) => {
            println!("cocreate profiles err: {e:?}");
            return;
        }
    };
    if let Ok(e) = unsafe { profiles.EnumLanguageProfiles(LANG_ID_ZH_CN) } {
        let mut buf = [TF_LANGUAGEPROFILE::default(); 32];
        let mut fetched = 0u32;
        let _ = unsafe { e.Next(&mut buf, &mut fetched) };
        println!("profiles for 0x{LANG_ID_ZH_CN:04X}: {fetched}");
        for p in buf.iter().take(fetched as usize) {
            let ours = p.clsid == CLSID_VOICELET_IME && p.guidProfile == GUID_VOICELET_PROFILE;
            println!(
                "  clsid={:?} guid={:?} active={} {}",
                p.clsid,
                p.guidProfile,
                p.fActive.as_bool(),
                if ours { "<== OURS" } else { "" }
            );
        }
    } else {
        println!("EnumLanguageProfiles failed");
    }
    if std::env::args().any(|a| a == "--enabled") {
        for lg in [0x0804u16, 0x0409u16] {
            println!(
                "enabled_tip_for_langid(0x{lg:04X}) = {:?}",
                voicelet_ime::enabled_tip_for_langid(lg)
            );
        }
    }
    if std::env::args().any(|a| a == "--defaults") {
        let cat = windows::Win32::UI::TextServices::GUID_TFCAT_TIP_KEYBOARD;
        let mut clsid = windows::core::GUID::from_u128(0);
        let mut guid = windows::core::GUID::from_u128(0);
        let r = unsafe {
            profiles.GetDefaultLanguageProfile(LANG_ID_ZH_CN, &cat, &mut clsid, &mut guid)
        };
        println!("GetDefaultLanguageProfile(0x0804) -> {r:?} clsid={clsid:?} guid={guid:?}");
    }
    if std::env::args().any(|a| a == "--profiles") {
        use windows::Win32::UI::TextServices::TF_INPUTPROCESSORPROFILE;
        if let Ok(mgr) = profiles.cast::<ITfInputProcessorProfileMgr>() {
            for lg in [0x0804u16, 0x0409u16, 0u16] {
                match unsafe { mgr.EnumProfiles(lg) } {
                    Ok(en) => {
                        let mut buf = [TF_INPUTPROCESSORPROFILE::default(); 16];
                        let mut n = 0u32;
                        let _ = unsafe { en.Next(&mut buf, &mut n) };
                        println!("-- EnumProfiles(0x{lg:04X}) -> {n}");
                        for p in buf.iter().take(n as usize) {
                            println!("  type={} lang=0x{:04X} clsid={:?} guid={:?} hklSub={:#x} hkl={:#x} flags={:#x}",
                                p.dwProfileType, p.langid, p.clsid, p.guidProfile, p.hklSubstitute.0 as isize, p.hkl.0 as isize, p.dwFlags);
                        }
                    }
                    Err(e) => println!("-- EnumProfiles(0x{lg:04X}) err {e:?}"),
                }
            }
        }
        let fg = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        let tid =
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(fg, None) };
        let hkl = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout(tid) };
        println!("fg tid={tid} hkl={:#x}", hkl.0 as isize);
    }
    if std::env::args().any(|a| a == "--active") {
        match voicelet_ime::get_active_profile() {
            Some(p) => println!(
                "ACTIVE: type={} lang=0x{:04X} clsid={:?} guid={:?} hkl={:#x}",
                p.profile_type, p.langid, p.clsid, p.guid_profile, p.hkl
            ),
            None => println!("ACTIVE: none"),
        }
    }
    if std::env::args().any(|a| a == "--client-probe") {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(voicelet_ime::PIPE_NAME)
        {
            Ok(mut f) => {
                use std::io::Write;
                let _ = f.write_all(&std::process::id().to_le_bytes());
                let _ = f.flush();
                println!("client open OK + hello sent");
            }
            Err(e) => println!("client open ERR: {e:?}"),
        }
    }
    if let Some(h) = std::env::args()
        .position(|a| a == "--restore-hkl")
        .and_then(|i| std::env::args().nth(i + 1))
    {
        let v = usize::from_str_radix(h.trim_start_matches("0x"), 16).unwrap_or(0) as isize;
        let r = voicelet_ime::restore_input_for_hkl(v);
        println!("restore-hkl {h} -> {r}");
    }
    if std::env::args().any(|a| a == "--restore") {
        // 切回 Microsoft Pinyin（默认中文输入法）
        let ms_clsid = windows::core::GUID::from_u128(0x81d4e9c9_1d3b_41bc_9e6c_4b40bf79e35e);
        let ms_guid = windows::core::GUID::from_u128(0xfa550b04_5ad7_411f_a5ac_ca038ec515d7);
        if let Ok(mgr) = profiles.cast::<ITfInputProcessorProfileMgr>() {
            let r = unsafe {
                mgr.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANG_ID_ZH_CN,
                    &ms_clsid,
                    &ms_guid,
                    HKL(std::ptr::null_mut()),
                    TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
                )
            };
            println!("Restore MS Pinyin: {r:?}");
        }
    }
    if std::env::args().any(|a| a == "--activate") {
        let mgr: ITfInputProcessorProfileMgr = match profiles.cast() {
            Ok(m) => m,
            Err(e) => {
                println!("cast mgr err: {e:?}");
                return;
            }
        };
        let hkl = HKL(std::ptr::null_mut());
        let flags =
            TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE | TF_IPPMF_ENABLEPROFILE;
        let r = unsafe {
            mgr.ActivateProfile(
                TF_PROFILETYPE_INPUTPROCESSOR,
                LANG_ID_ZH_CN,
                &CLSID_VOICELET_IME,
                &GUID_VOICELET_PROFILE,
                hkl,
                flags,
            )
        };
        println!("ActivateProfile(FORSESSION|DONTCARE|ENABLE): {r:?}");
    }
}
