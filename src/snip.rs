use std::{ffi::c_void, mem::size_of};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::*,
        },
    },
};
pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    pub rect_x: i32,
    pub rect_y: i32,
    pub rect_w: i32,
    pub rect_h: i32,
}
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
}
impl Surface {
    unsafe fn new(screen: HDC, w: i32, h: i32) -> Result<Self, String> {
        let dc = CreateCompatibleDC(Some(screen));
        if dc.is_invalid() {
            return Err("Ekran belleği oluşturulamadı.".into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        match CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) => {
                let old = SelectObject(dc, HGDIOBJ(bitmap.0));
                Ok(Self {
                    dc,
                    bitmap,
                    old,
                    bits: bits.cast(),
                })
            }
            Err(_) => {
                let _ = DeleteDC(dc);
                Err("Ekran görüntüsü belleği ayrılamadı.".into())
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}
struct Overlay {
    original: Surface,
    dim: Surface,
    frame: Surface,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    start: Option<(i32, i32)>,
    end: (i32, i32),
    done: bool,
    result: Option<Capture>,
}
impl Overlay {
    fn rect(&self) -> RECT {
        let (x, y) = self.start.unwrap_or(self.end);
        RECT {
            left: x.min(self.end.0),
            top: y.min(self.end.1),
            right: x.max(self.end.0),
            bottom: y.max(self.end.1),
        }
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(lp.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Overlay;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => {
            {
                let s = &mut *ptr;
                let point = (
                    (lp.0 as i16 as i32).clamp(0, s.w),
                    ((lp.0 >> 16) as i16 as i32).clamp(0, s.h),
                );
                s.start = Some(point);
                s.end = point;
            }
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            let dragging = {
                let s = &mut *ptr;
                if s.start.is_some() {
                    s.end = (
                        (lp.0 as i16 as i32).clamp(0, s.w),
                        ((lp.0 >> 16) as i16 as i32).clamp(0, s.h),
                    );
                    true
                } else {
                    false
                }
            };
            if dragging {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_LBUTTONUP => {
            // No Overlay reference may survive a synchronous Win32 callback.
            {
                let s = &mut *ptr;
                s.end = (
                    (lp.0 as i16 as i32).clamp(0, s.w),
                    ((lp.0 >> 16) as i16 as i32).clamp(0, s.h),
                );
                let r = s.rect();
                if s.start.is_some() && r.right - r.left >= 8 && r.bottom - r.top >= 8 {
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    let mut bytes = vec![0; (w * h * 4) as usize];
                    for y in 0..h {
                        let src = s
                            .original
                            .bits
                            .add((((r.top + y) * s.w + r.left) * 4) as usize);
                        let dst = bytes.as_mut_ptr().add((y * w * 4) as usize);
                        std::ptr::copy_nonoverlapping(src, dst, (w * 4) as usize);
                    }
                    s.result = Some(Capture {
                        width: w as u32,
                        height: h as u32,
                        bytes,
                        rect_x: s.x + r.left,
                        rect_y: s.y + r.top,
                        rect_w: w,
                        rect_h: h,
                    });
                }
            }
            let _ = ReleaseCapture();
            let _ = ShowWindow(hwnd, SW_HIDE);
            // Hiding can synchronously deactivate and destroy the window.
            if IsWindow(Some(hwnd)).as_bool() {
                let _ = DestroyWindow(hwnd);
            }
        }
        WM_RBUTTONDOWN => {
            let _ = DestroyWindow(hwnd);
        }
        WM_KEYDOWN if wp.0 == 0x1b => {
            let _ = DestroyWindow(hwnd);
        }
        WM_ACTIVATE if wp.0 & 0xffff == 0 => {
            let _ = DestroyWindow(hwnd);
        }
        WM_DESTROY => {
            (*ptr).done = true;
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_PAINT => {
            let (frame, dim, original, width, height, rect) = {
                let s = &*ptr;
                (
                    s.frame.dc,
                    s.dim.dc,
                    s.original.dc,
                    s.w,
                    s.h,
                    s.start.map(|_| s.rect()),
                )
            };
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let _ = BitBlt(frame, 0, 0, width, height, Some(dim), 0, 0, SRCCOPY);
            if let Some(r) = rect {
                let _ = BitBlt(
                    frame,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    Some(original),
                    r.left,
                    r.top,
                    SRCCOPY,
                );
                let brush = CreateSolidBrush(COLORREF(56 | (189 << 8) | (248 << 16)));
                let _ = FrameRect(frame, &r, brush);
                let inner = RECT {
                    left: r.left + 1,
                    top: r.top + 1,
                    right: r.right - 1,
                    bottom: r.bottom - 1,
                };
                let _ = FrameRect(frame, &inner, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
            let _ = BitBlt(dc, 0, 0, width, height, Some(frame), 0, 0, SRCCOPY);
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
pub fn capture() -> Result<Option<Capture>, String> {
    unsafe {
        let (x, y, w, h) = (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        );
        if w <= 0 || h <= 0 {
            return Err("Ekran ölçüleri alınamadı.".into());
        }
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err("Ekrana erişilemedi.".into());
        }
        let surfaces = (|| {
            let original = Surface::new(screen, w, h)?;
            let dim = Surface::new(screen, w, h)?;
            let frame = Surface::new(screen, w, h)?;
            BitBlt(
                original.dc,
                0,
                0,
                w,
                h,
                Some(screen),
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            )
            .map_err(|_| "Ekran yakalanamadı.")?;
            let _ = GdiFlush();
            let len = (w as usize) * (h as usize) * 4;
            let src = std::slice::from_raw_parts(original.bits, len);
            let dst = std::slice::from_raw_parts_mut(dim.bits, len);
            for (a, b) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                for c in 0..3 {
                    b[c] = (a[c] as u16 * 184 / 256) as u8;
                }
                b[3] = 255;
            }
            Ok::<_, String>((original, dim, frame))
        })();
        ReleaseDC(None, screen);
        let (original, dim, frame) = surfaces?;
        let instance = GetModuleHandleW(None).map_err(|_| "Pencere modülü bulunamadı.")?;
        let class = w!("TranslateThatSnip");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: HINSTANCE(instance.0),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let mut state = Box::new(Overlay {
            original,
            dim,
            frame,
            x,
            y,
            w,
            h,
            start: None,
            end: (0, 0),
            done: false,
            result: None,
        });
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            w!(""),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            Some((&mut *state as *mut Overlay).cast()),
        )
        .map_err(|_| "Ekran seçim penceresi açılamadı.")?;
        let _ = SetForegroundWindow(hwnd);
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd));
        let mut msg = MSG::default();
        while !state.done {
            if GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                let _ = DestroyWindow(hwnd);
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(state.result.take())
    }
}
