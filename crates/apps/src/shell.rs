//! Lettura della cartella virtuale `AppsFolder` di Windows.

use opendocky_core::lang::tr;
use opendocky_core::tf;
use std::ffi::c_void;

use image::RgbaImage;
use windows::{
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW,
            HBITMAP, ReleaseDC,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx},
        UI::Shell::{
            BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory, KF_FLAG_DEFAULT,
            SHCreateItemFromParsingName, SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY,
            SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
        },
    },
    core::{HSTRING, Interface},
};

use crate::{App, tidy};

/// Inizializza COM per il tempo di una chiamata.
struct Com(bool);

impl Com {
    fn start() -> Self {
        // se il thread è già inizializzato in altro modo va bene lo stesso, ma non va chiuso
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

fn text(item: &IShellItem, kind: SIGDN) -> Option<String> {
    unsafe {
        let raw = item.GetDisplayName(kind).ok()?;
        let value = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        value
    }
}

pub fn list() -> Result<Vec<App>, String> {
    let _com = Com::start();
    let fail = |e: windows::core::Error| tf!("non riesco a leggere le app installate: {e}", "I cannot read the installed apps: {e}");
    unsafe {
        let folder: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).map_err(fail)?;
        let items: IEnumShellItems = folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems).map_err(fail)?;
        let mut apps = Vec::new();
        loop {
            let mut next = [None];
            let mut got = 0;
            if items.Next(&mut next, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = next[0].take() else { break };
            if let (Some(name), Some(id)) =
                (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING))
            {
                apps.push(App { id, name });
            }
        }
        Ok(tidy(apps))
    }
}

/// L'icona di un'app o di un file, quadrata, con trasparenza.
pub fn icon(path: &str, size: u32) -> Result<RgbaImage, String> {
    if !crate::is_local(path) {
        return Err(tr("icona non disponibile: il file non è su questo computer", "icon not available: the file is not on this computer").into());
    }
    let _com = Com::start();
    let fail = |e: windows::core::Error| tf!("icona non disponibile: {e}", "icon not available: {e}");
    unsafe {
        let item: IShellItem =
            SHCreateItemFromParsingName(&HSTRING::from(path), None::<&IBindCtx>).map_err(fail)?;
        let factory: IShellItemImageFactory = item.cast().map_err(fail)?;
        let side = size as i32;
        let bitmap = factory
            .GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
            .map_err(fail)?;
        let picture = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        picture.ok_or_else(|| tr("icona illeggibile", "unreadable icon").into())
    }
}

/// Da bitmap di Windows (BGRA con alfa premoltiplicato) a RGBA.
unsafe fn pixels(bitmap: HBITMAP) -> Option<RgbaImage> {
    unsafe {
        let mut info = BITMAP::default();
        let read = GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast()));
        let (width, height) = (info.bmWidth, info.bmHeight.abs());
        if read == 0 || width <= 0 || height <= 0 || width > 1024 || height > 1024 {
            return None;
        }
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // dall'alto verso il basso
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut data = vec![0u8; (width * height * 4) as usize];
        let screen = GetDC(None);
        let lines = GetDIBits(
            screen,
            bitmap,
            0,
            height as u32,
            Some(data.as_mut_ptr().cast()),
            &mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, screen);
        if lines == 0 {
            return None;
        }
        // alcune icone vecchie non hanno il canale alfa: vanno considerate piene
        let no_alpha = data.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
        for p in data.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            if no_alpha {
                p[3] = 255;
            } else if p[3] > 0 && p[3] < 255 {
                let alpha = u16::from(p[3]);
                for c in &mut p[..3] {
                    *c = (u16::from(*c) * 255 / alpha).min(255) as u8;
                }
            }
        }
        RgbaImage::from_raw(width as u32, height as u32, data)
    }
}
