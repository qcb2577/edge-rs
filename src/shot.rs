use std::ffi::c_void;

#[repr(C)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels: i32,
    y_pels: i32,
    clr_used: u32,
    clr_important: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    fn GetClientRect(hwnd: isize, r: *mut Rect) -> i32;
    fn PrintWindow(hwnd: isize, hdc: isize, flags: u32) -> i32;
    fn ClientToScreen(hwnd: isize, p: *mut [i32; 2]) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: isize) -> isize;
    fn CreateCompatibleBitmap(hdc: isize, w: i32, h: i32) -> isize;
    fn SelectObject(hdc: isize, obj: isize) -> isize;
    fn DeleteObject(obj: isize) -> i32;
    fn DeleteDC(hdc: isize) -> i32;
    fn GetDIBits(
        hdc: isize,
        bmp: isize,
        start: u32,
        lines: u32,
        bits: *mut c_void,
        bi: *mut BitmapInfoHeader,
        usage: u32,
    ) -> i32;
    fn BitBlt(
        dst: isize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: isize,
        sx: i32,
        sy: i32,
        rop: u32,
    ) -> i32;
}

/// Capture the given window (client area) as top-down BGRA pixels.
pub fn capture(hwnd: isize) -> Option<(i32, i32, Vec<u8>)> {
    unsafe {
        let mut r = Rect {
            l: 0,
            t: 0,
            r: 0,
            b: 0,
        };
        if GetClientRect(hwnd, &mut r) == 0 {
            return None;
        }
        let w = r.r - r.l;
        let h = r.b - r.t;
        if w <= 0 || h <= 0 {
            return None;
        }
        let hdc = GetDC(hwnd);
        if hdc == 0 {
            return None;
        }
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old = SelectObject(mem, bmp);
        let mut ok = PrintWindow(hwnd, mem, 2);
        if ok == 0 {
            let mut pt = [0i32, 0i32];
            ClientToScreen(hwnd, &mut pt);
            let screen = GetDC(0);
            ok = BitBlt(mem, 0, 0, w, h, screen, pt[0], pt[1], 0x00CC0020);
            ReleaseDC(0, screen);
        }
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let mut bi = BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width: w,
            height: -h,
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: 0,
            x_pels: 0,
            y_pels: 0,
            clr_used: 0,
            clr_important: 0,
        };
        let lines = GetDIBits(
            mem,
            bmp,
            0,
            h as u32,
            buf.as_mut_ptr() as *mut c_void,
            &mut bi,
            0,
        );
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(hwnd, hdc);
        if ok == 0 || lines == 0 {
            return None;
        }
        Some((w, h, buf))
    }
}

/// Write a top-down 32-bit BGRA buffer as an uncompressed BMP file.
pub fn write_bmp(path: &std::path::Path, w: i32, h: i32, topdown_bgra: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let row = (w as usize) * 4;
    let need = row * (h as usize);
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let file_size = 54u32 + need as u32;
    f.write_all(b"BM")?;
    f.write_all(&file_size.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    f.write_all(&54u32.to_le_bytes())?;
    f.write_all(&40u32.to_le_bytes())?;
    f.write_all(&w.to_le_bytes())?;
    f.write_all(&h.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&32u16.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    f.write_all(&(need as u32).to_le_bytes())?;
    f.write_all(&2835i32.to_le_bytes())?;
    f.write_all(&2835i32.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    f.write_all(&0u32.to_le_bytes())?;
    for y in (0..h as usize).rev() {
        let start = y * row;
        let end = (start + row).min(topdown_bgra.len());
        if end <= start {
            break;
        }
        f.write_all(&topdown_bgra[start..end])?;
    }
    Ok(())
}
