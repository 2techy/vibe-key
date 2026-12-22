//! Small, on-demand executable icon cache for the profiles page.

use std::{
    fs,
    path::{Path, PathBuf},
};

use windows::Win32::{
    Graphics::Gdi::BITMAPINFO, Graphics::Gdi::BITMAPINFOHEADER, Graphics::Gdi::CreateCompatibleDC,
    Graphics::Gdi::CreateDIBSection, Graphics::Gdi::DIB_RGB_COLORS, Graphics::Gdi::DeleteDC,
    Graphics::Gdi::DeleteObject, Graphics::Gdi::GetDC, Graphics::Gdi::HBITMAP, Graphics::Gdi::HDC,
    Graphics::Gdi::HGDIOBJ, Graphics::Gdi::ReleaseDC, Graphics::Gdi::SelectObject,
    UI::Shell::ExtractIconExW, UI::WindowsAndMessaging::DI_NORMAL,
    UI::WindowsAndMessaging::DestroyIcon, UI::WindowsAndMessaging::DrawIconEx,
    UI::WindowsAndMessaging::HICON,
};
use windows::core::PCWSTR;

const ICON_SIZE: i32 = 96;

pub(crate) fn app_icon_uri(executable_path: Option<&str>, basename: &str) -> Option<String> {
    let cache_dir = icon_cache_dir()?;
    let cache_file = cache_dir.join(format!("{}@96.png", basename.to_ascii_lowercase()));
    if cache_file.is_file() {
        return Some(file_uri(&cache_file));
    }
    let path = executable_path?;
    let icon = extract_icon(path)?;
    let result = save_icon_as_png(icon, &cache_file);
    // SAFETY: `extract_icon` returns an owned icon handle that must be released
    // after the pixels have been copied into the cache file.
    unsafe {
        let _ = DestroyIcon(icon);
    }
    result.then(|| file_uri(&cache_file))
}

fn icon_cache_dir() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let directory = PathBuf::from(local_app_data).join("VibeKey").join("icons");
    fs::create_dir_all(&directory).ok()?;
    Some(directory)
}

fn extract_icon(path: &str) -> Option<HICON> {
    let wide_path = path
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let mut icon = HICON::default();
    // SAFETY: `wide_path` is NUL-terminated and lives for the duration of the
    // call. The returned icon is owned by this module and released by caller.
    let count = unsafe { ExtractIconExW(PCWSTR(wide_path.as_ptr()), 0, Some(&mut icon), None, 1) };
    (count > 0 && !icon.0.is_null()).then_some(icon)
}

struct IconSurface {
    screen_dc: HDC,
    memory_dc: HDC,
    bitmap: HBITMAP,
    previous_obj: HGDIOBJ,
    bits: *mut u8,
}

fn create_icon_surface() -> Option<IconSurface> {
    // SAFETY: Retrieves standard screen DC.
    let screen_dc = unsafe { GetDC(None) };
    if screen_dc.0.is_null() {
        return None;
    }
    // SAFETY: Creates compatible memory DC for icon rasterization.
    let memory_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
    if memory_dc.0.is_null() {
        unsafe { ReleaseDC(None, screen_dc) };
        return None;
    }

    let mut raw_bits = std::ptr::null_mut();
    let bitmap_info = icon_bitmap_info();
    // SAFETY: CreateDIBSection allocates raster memory mapped into `raw_bits`.
    let bitmap = unsafe {
        CreateDIBSection(
            Some(memory_dc),
            &bitmap_info,
            DIB_RGB_COLORS,
            &mut raw_bits,
            None,
            0,
        )
    };
    let Ok(bitmap) = bitmap else {
        unsafe {
            let _ = DeleteDC(memory_dc);
            let _ = ReleaseDC(None, screen_dc);
        }
        return None;
    };
    if raw_bits.is_null() {
        // SAFETY: The bitmap has not yet been selected into the DC.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(memory_dc);
            let _ = ReleaseDC(None, screen_dc);
        }
        return None;
    }

    // SAFETY: Select bitmap into memory DC to prepare drawing target.
    let previous_obj = unsafe { SelectObject(memory_dc, HGDIOBJ(bitmap.0)) };
    Some(IconSurface {
        screen_dc,
        memory_dc,
        bitmap,
        previous_obj,
        bits: raw_bits.cast::<u8>(),
    })
}

fn icon_bitmap_info() -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ICON_SIZE,
            biHeight: -ICON_SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn cleanup_icon_surface(surface: IconSurface) {
    // SAFETY: Revert previous DC object selection and delete allocated handles.
    unsafe {
        SelectObject(surface.memory_dc, surface.previous_obj);
        let _ = DeleteObject(HGDIOBJ(surface.bitmap.0));
        let _ = DeleteDC(surface.memory_dc);
        let _ = ReleaseDC(None, surface.screen_dc);
    }
}

fn render_icon_to_pixels(surface: &IconSurface, icon: HICON) -> Option<&[u8]> {
    // SAFETY: DrawIconEx renders the icon into the memory DC backed by surface.bits.
    let drawn = unsafe {
        DrawIconEx(
            surface.memory_dc,
            0,
            0,
            icon,
            ICON_SIZE,
            ICON_SIZE,
            0,
            None,
            DI_NORMAL,
        )
    };
    if drawn.is_err() {
        return None;
    }
    // SAFETY: DIBSection owns ICON_SIZE * ICON_SIZE * 4 bytes while surface is alive.
    Some(unsafe { std::slice::from_raw_parts(surface.bits, (ICON_SIZE * ICON_SIZE * 4) as usize) })
}

fn save_icon_as_png(icon: HICON, path: &Path) -> bool {
    let Some(surface) = create_icon_surface() else {
        return false;
    };
    let pixels = render_icon_to_pixels(&surface, icon);
    let success = pixels.is_some_and(|px| write_png(path, px));
    cleanup_icon_surface(surface);
    success
}

fn write_png(path: &Path, bgra: &[u8]) -> bool {
    let raw = encode_rgba_scanlines(bgra);
    let zlib = compress_uncompressed_zlib(&raw);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(ICON_SIZE as u32).to_be_bytes());
    ihdr.extend_from_slice(&(ICON_SIZE as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    png_chunk(&mut png, b"IHDR", &ihdr);
    png_chunk(&mut png, b"IDAT", &zlib);
    png_chunk(&mut png, b"IEND", &[]);
    fs::write(path, png).is_ok()
}

fn encode_rgba_scanlines(bgra: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4 + ICON_SIZE) as usize);
    for row in bgra.chunks_exact((ICON_SIZE * 4) as usize) {
        raw.push(0);
        for pixel in row.chunks_exact(4) {
            raw.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    raw
}

fn compress_uncompressed_zlib(raw: &[u8]) -> Vec<u8> {
    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let length = (raw.len() - offset).min(u16::MAX as usize);
        let final_block = offset + length == raw.len();
        zlib.push(u8::from(final_block));
        zlib.extend_from_slice(&(length as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(length as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + length]);
        offset += length;
    }
    zlib.extend_from_slice(&adler32(raw).to_be_bytes());
    zlib
}

fn png_chunk(output: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    output.extend_from_slice(&(data.len() as u32).to_be_bytes());
    output.extend_from_slice(kind);
    output.extend_from_slice(data);
    let mut checksum = Vec::with_capacity(kind.len() + data.len());
    checksum.extend_from_slice(kind);
    checksum.extend_from_slice(data);
    output.extend_from_slice(&crc32(&checksum).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn file_uri(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut uri = String::from("file:///");
    for byte in path.bytes() {
        match byte {
            b' ' => uri.push_str("%20"),
            b'#' => uri.push_str("%23"),
            b'?' => uri.push_str("%3F"),
            _ => uri.push(byte as char),
        }
    }
    uri
}
