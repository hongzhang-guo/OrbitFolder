//! Windows 原生图标协议 `sysicon://`
//!
//! 前端用 `http://sysicon.localhost/?path=<urlencoded>` 取图：Tauri 在 Windows
//! 会把自定义协议映射为 `http://<scheme>.localhost`。
//!
//! 实现链路：
//! 1. `SHGetFileInfoW` 取大图标 `HICON`；
//! 2. `GetIconInfo` + `GetDIBits` 还原 32bpp 位图，必要时用掩码位图补 alpha；
//! 3. `png` 编码后返回；
//! 4. 按「文件夹路径 / 文件扩展名」做内存 LRU 缓存；
//! 5. 任一环节失败一律 404，前端平滑回退到内置 SVG 图标。

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use tauri::http::{header, Request, Response, StatusCode};

/// 缓存上限：每个条目最大 256×256 RGBA 压缩后约几十 KB，300 条足够翻遍常用目录
const CACHE_CAP: usize = 300;

struct IconCache {
    map: HashMap<String, Option<Vec<u8>>>,
    order: VecDeque<String>,
}

impl IconCache {
    fn new() -> Self {
        Self { map: HashMap::new(), order: VecDeque::new() }
    }

    fn get(&mut self, key: &str) -> Option<Option<Vec<u8>>> {
        self.map.get(key).cloned()
    }

    fn put(&mut self, key: String, value: Option<Vec<u8>>) {
        if self.map.contains_key(&key) {
            self.map.insert(key, value);
            return;
        }
        if self.map.len() >= CACHE_CAP {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }
}

fn cache() -> &'static Mutex<IconCache> {
    static CACHE: OnceLock<Mutex<IconCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(IconCache::new()))
}

/// 极简百分比解码：前端用 `encodeURIComponent` 编码，只会出现 `%XX`
fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

/// 协议入口：`?path=<urlencoded 绝对路径>`
pub fn handle(request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let query = request.uri().query().unwrap_or_default();
    let Some(path) = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("path="))
        .map(percent_decode)
    else {
        return not_found();
    };
    if path.trim().is_empty() {
        return not_found();
    }

    let key = cache_key(&path);
    if let Some(hit) = cache().lock().ok().and_then(|mut c| c.get(&key)) {
        return hit.map(png_response).unwrap_or_else(not_found);
    }

    let png = extract_png(&path);
    if let Ok(mut c) = cache().lock() {
        c.put(key, png.clone());
    }
    png.map(png_response).unwrap_or_else(not_found)
}

fn png_response(bytes: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CACHE_CONTROL, "public, max-age=86400")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(bytes)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

/// 缓存键：文件夹按路径（可能被用户自定义图标），文件按扩展名（同扩展名图标一致）
fn cache_key(path: &str) -> String {
    let p = std::path::Path::new(path);
    if p.is_dir() {
        format!("dir:{}", path.to_lowercase())
    } else {
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        format!("ext:{ext}")
    }
}

#[cfg(windows)]
fn extract_png(path: &str) -> Option<Vec<u8>> {
    win32::icon_png(path)
}

#[cfg(not(windows))]
fn extract_png(_path: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    type Handle = *mut c_void;

    const SHGFI_ICON: u32 = 0x0000_0100;
    const SHGFI_LARGEICON: u32 = 0x0000_0000;
    const DIB_RGB_COLORS: u32 = 0;
    const BI_RGB: u32 = 0;

    #[repr(C)]
    struct ShFileInfoW {
        h_icon: Handle,
        i_icon: i32,
        dw_attributes: u32,
        sz_display_name: [u16; 260],
        sz_type_name: [u16; 80],
    }

    #[repr(C)]
    struct IconInfo {
        f_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        hbm_mask: Handle,
        hbm_color: Handle,
    }

    #[repr(C)]
    struct Bitmap {
        bm_type: i32,
        bm_width: i32,
        bm_height: i32,
        bm_width_bytes: i32,
        bm_planes: u16,
        bm_bits_pixel: u16,
        bm_bits: Handle,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels: i32,
        bi_y_pels: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colors: [u32; 1],
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHGetFileInfoW(
            psz_path: *const u16,
            dw_file_attributes: u32,
            psfi: *mut ShFileInfoW,
            cb_file_info: u32,
            u_flags: u32,
        ) -> usize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn DestroyIcon(hicon: Handle) -> i32;
        fn GetIconInfo(hicon: Handle, pii: *mut IconInfo) -> i32;
        fn GetDC(hwnd: Handle) -> Handle;
        fn ReleaseDC(hwnd: Handle, hdc: Handle) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn GetObjectW(h: Handle, c: i32, pv: *mut c_void) -> i32;
        fn GetDIBits(
            hdc: Handle,
            hbm: Handle,
            start: u32,
            lines: u32,
            bits: *mut c_void,
            bmi: *mut BitmapInfo,
            usage: u32,
        ) -> i32;
        fn DeleteObject(h: Handle) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    struct IconGuard(Handle);

    impl Drop for IconGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DestroyIcon(self.0);
                }
            }
        }
    }

    /// 取系统大图标 → RGBA → PNG
    pub fn icon_png(path: &str) -> Option<Vec<u8>> {
        let path_w = wide(path);
        let mut info: ShFileInfoW = unsafe { std::mem::zeroed() };
        let flags = SHGFI_ICON | SHGFI_LARGEICON;
        let ok = unsafe {
            SHGetFileInfoW(
                path_w.as_ptr(),
                0,
                &mut info,
                std::mem::size_of::<ShFileInfoW>() as u32,
                flags,
            )
        };
        // 返回 0 或没有图标句柄都算失败
        if ok == 0 || info.h_icon.is_null() {
            return None;
        }
        let _guard = IconGuard(info.h_icon);

        let (width, height, rgba) = unsafe { hicon_to_rgba(info.h_icon) }?;
        encode_png(width, height, &rgba)
    }

    unsafe fn hicon_to_rgba(hicon: Handle) -> Option<(u32, u32, Vec<u8>)> {
        let mut ii: IconInfo = std::mem::zeroed();
        if GetIconInfo(hicon, &mut ii) == 0 {
            return None;
        }
        if ii.hbm_color.is_null() {
            if !ii.hbm_mask.is_null() {
                DeleteObject(ii.hbm_mask);
            }
            return None;
        }

        let mut bmp: Bitmap = std::mem::zeroed();
        let got = GetObjectW(
            ii.hbm_color,
            std::mem::size_of::<Bitmap>() as i32,
            &mut bmp as *mut _ as *mut c_void,
        );
        if got == 0 {
            DeleteObject(ii.hbm_mask);
            DeleteObject(ii.hbm_color);
            return None;
        }

        let width = bmp.bm_width.max(1) as u32;
        let height = bmp.bm_height.max(1) as u32;
        let mut pixels = vec![0u8; (width * height * 4) as usize];

        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            DeleteObject(ii.hbm_mask);
            DeleteObject(ii.hbm_color);
            return None;
        }

        let mut bi: BitmapInfo = std::mem::zeroed();
        bi.header.bi_size = std::mem::size_of::<BitmapInfoHeader>() as u32;
        bi.header.bi_width = width as i32;
        bi.header.bi_height = -(height as i32); // 负高度 = 自上而下
        bi.header.bi_planes = 1;
        bi.header.bi_bit_count = 32;
        bi.header.bi_compression = BI_RGB;

        let lines = GetDIBits(
            hdc,
            ii.hbm_color,
            0,
            height,
            pixels.as_mut_ptr() as *mut c_void,
            &mut bi,
            DIB_RGB_COLORS,
        );

        let has_alpha = pixels.chunks_exact(4).any(|p| p[3] != 0);
        if !has_alpha && !ii.hbm_mask.is_null() {
            // 老式图标没有 alpha 通道：从 1bpp 掩码位图还原透明度（1 = 透明）
            let stride = ((width + 31) / 32 * 4) as usize;
            let mut mask = vec![0u8; stride * height as usize];
            let mut mi: BitmapInfo = std::mem::zeroed();
            mi.header.bi_size = std::mem::size_of::<BitmapInfoHeader>() as u32;
            mi.header.bi_width = width as i32;
            mi.header.bi_height = -(height as i32);
            mi.header.bi_planes = 1;
            mi.header.bi_bit_count = 1;
            mi.header.bi_compression = BI_RGB;
            let mask_lines = GetDIBits(
                hdc,
                ii.hbm_mask,
                0,
                height,
                mask.as_mut_ptr() as *mut c_void,
                &mut mi,
                DIB_RGB_COLORS,
            );
            if mask_lines > 0 {
                for y in 0..height as usize {
                    for x in 0..width as usize {
                        let byte = mask[y * stride + x / 8];
                        let transparent = byte >> (7 - (x % 8)) & 1 == 1;
                        let idx = (y * width as usize + x) * 4 + 3;
                        pixels[idx] = if transparent { 0 } else { 255 };
                    }
                }
            } else {
                for p in pixels.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
        } else if !has_alpha {
            for p in pixels.chunks_exact_mut(4) {
                p[3] = 255;
            }
        }

        ReleaseDC(std::ptr::null_mut(), hdc);
        if !ii.hbm_mask.is_null() {
            DeleteObject(ii.hbm_mask);
        }
        DeleteObject(ii.hbm_color);

        if lines == 0 {
            return None;
        }

        // BGRA → RGBA
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        Some((width, height, pixels))
    }

    fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let mut out: Vec<u8> = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, width, height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().ok()?;
            writer.write_image_data(rgba).ok()?;
        }
        Some(out)
    }
}
