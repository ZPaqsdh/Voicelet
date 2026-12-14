use voicelet_ime::{CLSID_VOICELET_IME, GUID_VOICELET_PROFILE, LANG_ID_ZH_CN};
use windows::core::Interface;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    ITfInputProcessorProfileMgr, ITfInputProcessorProfiles, CLSID_TF_InputProcessorProfiles,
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
        let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE | TF_IPPMF_ENABLEPROFILE;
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
