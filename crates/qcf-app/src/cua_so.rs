//! Cửa sổ Win32: hàng tab và nút có biểu tượng (`ruy.rs`), thanh kiểu chữ và công cụ vẽ, cột ảnh trang, khung xem và khung soát.
//! Chỉ dùng control có sẵn của Windows; mặt nút do `nut.rs` tự vẽ.
//!
//! Mọi hàm ở đây chạy trên luồng giao diện. Hộp thoại của Windows bơm tin nhắn trong lúc chờ, nên các hàm
//! không giữ tham chiếu tới `App` qua lời gọi hộp thoại mà lấy lại sau đó.
use crate::doc_nen::{DocNen, Tin, Viec};
use crate::loi::{But, CheDo, DangSua, Loi};
use crate::{hinh, nut::{BieuTuong, Dang as Dang2}};
use qcf_pdf::CanMatKhau;
use crate::viec_phu::{TinPhu, ViecPhu};
use qcf_export::{qc, so_sanh::KetQuaSo, tim::{Kim, Thay, TongKet}};
use std::{cell::Cell, ffi::OsStr, os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED}, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
    UI::{
        Controls::{Dialogs::*, *},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};

mod hang;
mod ruy;
mod tep;
mod thanh;
use hang::{lenh_hang, Hang};
use ruy::*;
use tep::{dong_tab, tt_tep, Tep};
use thanh::{Thanh, ThanhKieu};

// Hằng số của SDK Windows mà windows-sys đặt ở nhóm tính năng khác
const SS_CENTER: u32 = 1;
const SS_RIGHT: u32 = 2;
const SS_NOPREFIX: u32 = 0x80;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_LEFTNOWORDWRAP: u32 = 0xC;
const SS_PATHELLIPSIS: u32 = 0x8000;
const MK_SHIFT: usize = 4;
const MK_CONTROL: usize = 8;

const TIN_OCR: u32 = WM_APP + 1;
const TIN_MO: u32 = WM_APP + 2;
const TIN_PHU: u32 = WM_APP + 3;
const TIN_KQ_TIM: u32 = WM_APP + 4;
const TIN_NEN: u32 = WM_APP + 5;
const TIN_MO_HANG: u32 = WM_APP + 6;

// Số hiệu lệnh
const MO: usize = 100;
const LUU: usize = 101;
const THOAT: usize = 102;
const OCR: usize = 105;
const TIM: usize = 107;
const SUA_DONG: usize = 120;
const SUA_DOAN: usize = 121;
const THEM_CHU: usize = 122;
const THEM_ANH: usize = 123;
const CHE: usize = 124;
const HOAN_TAC: usize = 125;
const XOA_VUNG: usize = 126;
const GHEP: usize = 130;
const TACH: usize = 131;
const XOAY_P: usize = 132;
const XOAY_T: usize = 133;
const LEN: usize = 134;
const XUONG: usize = 135;
const XOA: usize = 136;
const COT: usize = 137;
const X_EXCEL: usize = 140;
const X_WORD: usize = 141;
const X_TXT: usize = 142;
const X_LO: usize = 143;
const X_KIEM: usize = 144;
const TIM_NHIEU: usize = 160;
const SO_SANH: usize = 161;
const SUA_HONG: usize = 162;
const TO_SANG: usize = 108;
const VE: usize = 109;
const XEM: usize = 110;
const V_BUT: usize = 111; // ..116
const SANG_TOI: usize = 117;
const R_KE: usize = 118;
const R_GAP: usize = 119;
const XOAY_XEM: usize = 190;
const XEM_CHU: usize = 191;
const HANG_LOAT: usize = 192;
const DONG_TAB: usize = 193;
const R_TAB: usize = 170; // ..174
const CS_THU: usize = 180;
const CS_PHONG: usize = 181;
const CS_DONG: usize = 182;
const PHONG_TO: usize = 156;
const THU_NHO: usize = 157;
// Thanh kiểu chữ và công cụ vẽ
const F_FONT: usize = 310;
const F_CO: usize = 311;
const F_DAM: usize = 312;
const F_NGHIENG: usize = 313;
const F_MAU_KHAC: usize = 314;
const F_DAY: usize = 315;
const F_XONG: usize = 316;
const F_MAU: usize = 320; // ..327
const F_BUT: usize = 330; // ..335
const CHEP: usize = 150;
const OCR_LAI: usize = 151;
const TU_DIEN: usize = 152;
const KHUNG: usize = 153;
const GIOI_THIEU: usize = 154;
const VUA_NGANG: usize = 155;
// Khung soát
const S_CHU: usize = 200;
const S_XN: usize = 201;
const S_KE: usize = 202;
const S_TD: usize = 203;
const S_C1: usize = 204; // ..206
const L_O: usize = 220; // ..224
const L_C: usize = 230; // ..234
const L_GHI: usize = 240;
const DS_TRANG: usize = 260;
// Khung tìm trong nhiều file
const T_MUC: usize = 270;
const T_CHU: usize = 271;
const T_TIM: usize = 272;
const T_DS: usize = 273;
// Khung xử lý hàng loạt
const H_THEM: usize = 280;
const H_BO: usize = 281;
const H_NOI: usize = 282;
const H_CHAY: usize = 283;
const H_DS: usize = 284;
/// Danh sách dài hơn thì người dùng cũng không đọc hết, chỉ làm app chậm.
const T_TOI_DA: usize = 5000;

/// Chỗ cho tên khung và nút đóng ở đầu khung bên phải.
const DAU_KHUNG: i32 = 42;

#[derive(Clone, Copy, PartialEq)]
enum Khung {
    An,
    Soat,
    Lo,
    Kiem,
    Tim,
    Hang,
}

struct App {
    l: Loi,
    ocr: DocNen,
    chinh: HWND,
    xem: HWND,
    khung: HWND,
    ds: HWND,
    tim: HWND,
    trang_thai: HWND,
    /// Số trang và độ phóng ở góc phải dưới, kèm ba nút phóng.
    tt_trang: HWND,
    tt_phong: HWND,
    nut_phong: Vec<HWND>,
    r: Ruy,
    ruy: HWND,
    /// Cửa sổ hẹp: nút trên ribbon chỉ còn biểu tượng.
    gon: bool,
    /// Mép trên của khung xem.
    y_xem: i32,
    chu_thich: HWND,
    thanh: HWND,
    k: ThanhKieu,
    but: But,
    /// Khung ô tìm, vẽ lên thanh tiêu đề.
    o_tim: RECT,
    dong_khung: HWND,
    co_nen: HBRUSH,
    co_khung: HBRUSH,
    co_vien: HBRUSH,
    co_o: HBRUSH,
    font_dam: HFONT,
    /// Chữ to hơn, cho phần xem dạng chữ.
    font_doc: HFONT,
    sua: HWND,
    /// Trang và hộp của chỗ đang sửa.
    o_sua: Option<(usize, [f32; 4])>,
    soat: Vec<HWND>,
    lo: Vec<HWND>,
    kiem: HWND,
    kiem_nhan: HWND,
    phu: ViecPhu,
    /// Khung tìm nhiều file: nhãn thư mục, nút chọn, ô chữ, nút tìm, nhãn kết quả, danh sách.
    tn: Vec<HWND>,
    tn_goc: Option<PathBuf>,
    tn_chu: String,
    tn_kq: Vec<Thay>,
    so_voi: PathBuf,
    /// Tên và các file nguồn của tài liệu đang được so, vì người dùng có thể đã sang tab khác.
    so_goc: (String, Vec<PathBuf>),
    t: Tep,
    h: Hang,
    /// Số của tài liệu đang được OCR; 0 là đang xử lý hàng loạt.
    ocr_so: u32,
    /// Đang xem dạng chữ, và khung chứa chữ đó.
    xem_chu: bool,
    van: HWND,
    font: HFONT,
    dpi: i32,
    kieu_khung: Khung,
    hien_cot: bool,
    lo_tt: Option<qc::ThongTinLo>,
    da_luu: Option<PathBuf>,
    keo: Option<(usize, f32, f32)>,
    loi_nhan: String,
    /// `loi_nhan` đang là tiến độ OCR hoặc so sánh.
    nhan_tien_do: bool,
    /// Mã các trang được tự xoay trong lượt OCR đang chạy.
    da_xoay: Vec<u32>,
}

thread_local!(static APP: Cell<*mut App> = const { Cell::new(null_mut()) });

/// Trạng thái app. Chỉ gọi trên luồng giao diện, sau khi cửa sổ chính đã dựng xong.
fn app() -> Option<&'static mut App> {
    let p = APP.with(Cell::get);
    // An toàn: con trỏ từ Box::into_raw, sống tới hết chương trình, chỉ một luồng chạm vào
    unsafe { p.as_mut() }
}

fn w(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn chuoi(b: &[u16]) -> std::ffi::OsString {
    std::ffi::OsString::from_wide(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}
fn doc_chu(h: HWND) -> String {
    unsafe {
        let mut b = vec![0u16; GetWindowTextLengthW(h) as usize + 1];
        GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
        chuoi(&b).to_string_lossy().to_string()
    }
}
fn dat_chu(h: HWND, s: &str) {
    unsafe { SetWindowTextW(h, w(s).as_ptr()) };
}
fn hien(h: HWND, co: bool) {
    unsafe { ShowWindow(h, if co { SW_SHOW } else { SW_HIDE }) };
}
fn ve_lai(h: HWND) {
    unsafe { InvalidateRect(h, null(), 0) };
}
fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}
fn vung(h: HWND) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(h, &mut r) };
    (r.right, r.bottom)
}
fn vi_tri(l: LPARAM) -> (i32, i32) {
    ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32)
}
fn phim_giu(k: u16) -> bool {
    unsafe { GetKeyState(k as i32) < 0 }
}

fn hop_bao(s: &str, kieu: u32) -> i32 {
    let h = app().map_or(null_mut(), |a| a.chinh);
    unsafe { MessageBoxW(h, w(s).as_ptr(), w("QCReaderPDF").as_ptr(), kieu) }
}
fn bao_loi(e: impl std::fmt::Display) {
    hop_bao(&e.to_string(), MB_OK | MB_ICONWARNING);
    // Thao tác hỏng cũng hủy các hình đang vẽ dở: gọi vẽ lại
    if let Some(a) = app() {
        ve_lai(a.xem);
        ve_lai(a.ds);
    }
}

// ---- Hộp thoại chọn file ----

fn bo_loc(ds: &[(&str, &str)]) -> Vec<u16> {
    ds.iter().flat_map(|(a, b)| [w(a), w(b)]).flatten().chain([0]).collect()
}

fn chon_mo(loc: &[(&str, &str)], nhieu: bool) -> Vec<PathBuf> {
    let mut b = vec![0u16; 32768];
    let f = bo_loc(loc);
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = app().map_or(null_mut(), |a| a.chinh);
    o.lpstrFilter = f.as_ptr();
    o.lpstrFile = b.as_mut_ptr();
    o.nMaxFile = b.len() as u32;
    o.Flags = OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_EXPLORER | OFN_NOCHANGEDIR | if nhieu { OFN_ALLOWMULTISELECT } else { 0 };
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return vec![];
    }
    // Chọn nhiều: thư mục, rồi từng tên, ngăn bằng ký tự 0
    let p: Vec<PathBuf> = b.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(|s| std::ffi::OsString::from_wide(s).into()).collect();
    if p.len() <= 1 { p } else { p[1..].iter().map(|t| p[0].join(t)).collect() }
}

fn chon_luu(ten: &str, loc: &[(&str, &str)], duoi: &str) -> Option<PathBuf> {
    let mut b = vec![0u16; 32768];
    let t = w(ten);
    b[..t.len()].copy_from_slice(&t);
    let (f, d) = (bo_loc(loc), w(duoi));
    let thu_muc = app().and_then(|a| a.l.nguon.first().and_then(|n| n.parent()).map(w));
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = app().map_or(null_mut(), |a| a.chinh);
    o.lpstrFilter = f.as_ptr();
    o.lpstrFile = b.as_mut_ptr();
    o.nMaxFile = b.len() as u32;
    o.lpstrDefExt = d.as_ptr();
    o.lpstrInitialDir = thu_muc.as_ref().map_or(null(), |t| t.as_ptr());
    o.Flags = OFN_OVERWRITEPROMPT | OFN_HIDEREADONLY | OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    (unsafe { GetSaveFileNameW(&mut o) } != 0).then(|| chuoi(&b).into())
}

fn chon_thu_muc(t: &str) -> Option<PathBuf> {
    let t = w(t);
    let mut b = [0u16; 32768];
    unsafe {
        let o = BROWSEINFOW { hwndOwner: app().map_or(null_mut(), |a| a.chinh), lpszTitle: t.as_ptr(), ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE, ..std::mem::zeroed() };
        let id = SHBrowseForFolderW(&o);
        if id.is_null() {
            return None;
        }
        let co = SHGetPathFromIDListEx(id, b.as_mut_ptr(), b.len() as u32, 0);
        CoTaskMemFree(id as _);
        (co != 0).then(|| chuoi(&b).into())
    }
}

const LOC_MO: &[(&str, &str)] = &[("PDF và ảnh quét", "*.pdf;*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.bmp"), ("Mọi file", "*.*")];
const LOC_PDF: &[(&str, &str)] = &[("PDF", "*.pdf")];
const LOC_ANH: &[(&str, &str)] = &[("Ảnh", "*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.bmp")];

/// Hỏi mật khẩu của một file. None nếu người dùng bấm Hủy.
fn hoi_mat_khau(p: &Path, sai: bool) -> Option<String> {
    const O_MK: usize = 300;
    /// Trong lúc hộp mở, `lp` lúc khởi tạo trỏ tới chỗ nhận mật khẩu.
    unsafe extern "system" fn tt(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> isize {
        match m {
            WM_INITDIALOG => {
                SetWindowLongPtrW(h, GWLP_USERDATA, lp);
                SetFocus(GetDlgItem(h, O_MK as i32));
                0
            }
            WM_COMMAND if wp & 0xFFFF == IDOK as usize => {
                let ra = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Option<String>;
                let c = doc_chu(GetDlgItem(h, O_MK as i32));
                if !c.is_empty() {
                    *ra = Some(c);
                    EndDialog(h, 1);
                }
                1
            }
            WM_COMMAND if wp & 0xFFFF == IDCANCEL as usize => {
                EndDialog(h, 0);
                1
            }
            _ => 0,
        }
    }
    let ten: String = p.file_name().unwrap_or_default().to_string_lossy().chars().take(90).collect();
    let loi = format!("{}\r\n{ten}\r\n\r\nFile lưu ra từ app sẽ không còn mật khẩu; file gốc giữ nguyên.", if sai { "Mật khẩu không đúng, hãy gõ lại:" } else { "File này có mật khẩu. Hãy gõ mật khẩu để mở:" });
    // Mẫu hộp thoại dựng trong bộ nhớ: mỗi phần gồm kiểu, vị trí, cỡ, mã, lớp, chữ
    let mut b: Vec<u16> = vec![];
    let so = |b: &mut Vec<u16>, v: u32| b.extend([v as u16, (v >> 16) as u16]);
    so(&mut b, WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32);
    so(&mut b, 0);
    b.extend([4, 0, 0, 230, 92, 0, 0]);
    b.extend(w("Mật khẩu"));
    b.push(9);
    b.extend(w("Segoe UI"));
    let nut = WS_CHILD | WS_VISIBLE | WS_TABSTOP;
    for (lop, chu, kieu, o, id) in [
        (0x82u16, loi.as_str(), WS_CHILD | WS_VISIBLE | SS_NOPREFIX, [8u16, 7, 214, 42], 0usize),
        (0x81, "", nut | WS_BORDER | (ES_PASSWORD | ES_AUTOHSCROLL) as u32, [8, 51, 214, 13], O_MK),
        (0x80, "Mở", nut | BS_DEFPUSHBUTTON as u32, [116, 71, 50, 14], IDOK as usize),
        (0x80, "Hủy", nut, [172, 71, 50, 14], IDCANCEL as usize),
    ] {
        // Mỗi phần phải bắt đầu ở địa chỉ chia hết cho 4
        if b.len() % 2 == 1 {
            b.push(0);
        }
        so(&mut b, kieu);
        so(&mut b, 0);
        b.extend(o);
        b.extend([id as u16, 0xFFFF, lop]);
        b.extend(w(chu));
        b.push(0);
    }
    // Chép sang vùng nhớ canh theo 4 byte
    let mau: Vec<u32> = b.chunks(2).map(|c| c[0] as u32 | (*c.get(1).unwrap_or(&0) as u32) << 16).collect();
    let mut ra: Option<String> = None;
    let cha = app().map_or(null_mut(), |a| a.chinh);
    unsafe { DialogBoxIndirectParamW(instance(), mau.as_ptr() as _, cha, Some(tt), &mut ra as *mut _ as LPARAM) };
    ra
}

/// Chạy việc có mở file; file nào có mật khẩu thì hỏi rồi làm lại. None nếu lỗi (đã báo) hoặc người dùng thôi.
fn mo_khoa<T>(viec: impl Fn(&mut Loi) -> anyhow::Result<T>) -> Option<T> {
    loop {
        match viec(&mut app()?.l) {
            Ok(v) => return Some(v),
            Err(e) => {
                let Some(CanMatKhau { tep, sai }) = e.downcast_ref::<CanMatKhau>().cloned() else {
                    bao_loi(format!("{e:#}"));
                    return None;
                };
                let mk = hoi_mat_khau(&tep, sai);
                let l = &mut app()?.l;
                match mk {
                    Some(mk) => l.dat_mat_khau(&tep, &mk),
                    None => {
                        l.quen_mat_khau(&tep);
                        return None;
                    }
                }
            }
        }
    }
}

/// Cho người dùng biết file vừa mở bị thiếu hoặc hỏng chỗ nào. Trả về true nếu có gì để báo.
fn bao_nhac() -> bool {
    let n = app().map(|a| a.l.lay_nhac()).unwrap_or_default();
    if !n.is_empty() {
        hop_bao(&n.join("\n\n"), MB_OK | MB_ICONWARNING);
    }
    !n.is_empty()
}

// ---- Dựng cửa sổ ----

pub fn chay() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let ic = INITCOMMONCONTROLSEX { dwSize: 8, dwICC: ICC_LISTVIEW_CLASSES | ICC_BAR_CLASSES | ICC_STANDARD_CLASSES };
        InitCommonControlsEx(&ic);
        // Hộp chọn thư mục kiểu mới cần COM
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let icon = LoadIconW(instance(), 1 as _);
        let lop = |ten: &str, p: WNDPROC, nen: HBRUSH, kieu: u32| {
            let t = w(ten);
            let c = WNDCLASSW { style: kieu, lpfnWndProc: p, cbClsExtra: 0, cbWndExtra: 0, hInstance: instance(), hIcon: icon, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: nen, lpszMenuName: null(), lpszClassName: t.as_ptr() };
            RegisterClassW(&c);
        };
        // Nền do từng cửa sổ tự tô, vì màu đổi theo chế độ sáng, tối
        lop("QCFChinh", Some(tt_chinh), null_mut(), 0);
        lop("QCFXem", Some(tt_xem), null_mut(), 0);
        lop("QCFKhung", Some(tt_khung), null_mut(), 0);
        lop("QCFThanh", Some(thanh::tt_thanh), null_mut(), 0);
        lop("QCFRuy", Some(tt_ruy), null_mut(), 0);
        lop("QCFTep", Some(tt_tep), null_mut(), 0);

        let cc = qcf_ocr::CongCu::tim();
        let pdf = match qcf_pdf::Pdf::mo(&cc.pdfium) {
            Ok(p) => p,
            Err(e) => {
                hop_bao(&format!("Không khởi động được: {e:#}\n\nHãy giải nén lại đủ các file của app vào cùng một thư mục."), MB_OK | MB_ICONERROR);
                return;
            }
        };
        let canh = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
        let chinh = CreateWindowExW(WS_EX_ACCEPTFILES, w("QCFChinh").as_ptr(), w("QCReaderPDF").as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 1180, 800, null_mut(), null_mut(), instance(), null());
        let dpi = GetDpiForWindow(chinh).max(96) as i32;
        let bao = chinh as usize;
        let ocr = DocNen::moi(pdf.clone(), cc, move || {
            PostMessageW(bao as HWND, TIN_OCR, 0, 0);
        });
        let phu = ViecPhu::moi(move || {
            PostMessageW(bao as HWND, TIN_PHU, 0, 0);
        });
        let a = Box::new(App {
            phu, tn: vec![], tn_goc: None, tn_chu: String::new(), tn_kq: vec![], so_voi: PathBuf::new(), so_goc: Default::default(), t: Tep::default(), h: Hang::default(), ocr_so: 0, xem_chu: false, van: null_mut(),
            l: Loi::moi(pdf, crate::loi::noi_tu_dien(std::env::var_os("APPDATA").map(PathBuf::from), &canh), move || {
                PostMessageW(bao as HWND, TIN_NEN, 0, 0);
            }), ocr, chinh, xem: null_mut(), khung: null_mut(), ds: null_mut(), tim: null_mut(), trang_thai: null_mut(), r: Ruy::default(), ruy: null_mut(), gon: false, y_xem: 0, sua: null_mut(), o_sua: None,
            tt_trang: null_mut(), tt_phong: null_mut(), nut_phong: vec![], chu_thich: null_mut(), thanh: null_mut(), k: ThanhKieu::default(), but: But::TuDo, o_tim: std::mem::zeroed(), dong_khung: null_mut(),
            co_nen: null_mut(), co_khung: null_mut(), co_vien: null_mut(), co_o: null_mut(), font_dam: null_mut(), font_doc: null_mut(),
            soat: vec![], lo: vec![], kiem: null_mut(), kiem_nhan: null_mut(), font: null_mut(), dpi, kieu_khung: Khung::An, hien_cot: false, lo_tt: None, da_luu: None, keo: None,
            da_xoay: vec![], nhan_tien_do: false, loi_nhan: "Bấm Mở hoặc kéo file PDF vào cửa sổ".into(),
        });
        APP.with(|p| p.set(Box::into_raw(a)));
        let a = app().unwrap();
        a.dung_con();
        a.dat_font();
        a.doc_cai_dat();
        // Cửa sổ dựng xong trước khi có `App`, nên phải tính lại khung để bỏ thanh tiêu đề của Windows
        SetWindowPos(chinh, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        a.xep();
        a.ap_mau();
        a.dong_bo_nut();
        a.cap_nhat();
        ShowWindow(chinh, SW_SHOWDEFAULT);
        for p in std::env::args_os().skip(1) {
            mo_tep(Path::new(&p));
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if (m.message == WM_KEYDOWN || m.message == WM_SYSKEYDOWN) && phim(&m) {
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

impl App {
    fn px(&self, n: i32) -> i32 {
        n * self.dpi / 96
    }

    fn tao(&self, lop: &str, chu: &str, kieu: u32, kieu_ex: u32, cha: HWND, id: usize) -> HWND {
        unsafe { CreateWindowExW(kieu_ex, w(lop).as_ptr(), w(chu).as_ptr(), WS_CHILD | kieu, 0, 0, 0, 0, cha, id as _, instance(), null()) }
    }

    fn dung_con(&mut self) {
        let c = self.chinh;
        self.chu_thich = unsafe { CreateWindowExW(WS_EX_TOPMOST, w("tooltips_class32").as_ptr(), null(), WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0, 0, 0, c, null_mut(), instance(), null()) };
        self.dung_ruy();
        self.tim = self.tao("EDIT", "", WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, c, TIM);
        unsafe { SendMessageW(self.tim, EM_SETCUEBANNER, 1, w("Tìm chữ (Ctrl+F)").as_ptr() as LPARAM) };
        self.thanh = self.tao("QCFThanh", "", WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, c, 0);
        self.dung_thanh();
        self.ds = self.tao("LISTBOX", "", WS_VSCROLL | (LBS_OWNERDRAWFIXED | LBS_EXTENDEDSEL | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32, 0, c, DS_TRANG);
        self.xem = self.tao("QCFXem", "", WS_VISIBLE | WS_HSCROLL | WS_VSCROLL | WS_CLIPCHILDREN, 0, c, 0);
        self.van = self.tao("EDIT", "", WS_VSCROLL | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32, 0, c, 0);
        unsafe { SendMessageW(self.van, EM_SETLIMITTEXT, 0, 0) };
        self.dung_tep();
        self.khung = self.tao("QCFKhung", "", WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, c, 0);
        self.trang_thai = self.tao("STATIC", "", WS_VISIBLE | SS_LEFTNOWORDWRAP | SS_CENTERIMAGE | SS_NOPREFIX, 0, c, 0);
        self.tt_trang = self.tao("STATIC", "", WS_VISIBLE | SS_RIGHT | SS_CENTERIMAGE | SS_NOPREFIX, 0, c, 0);
        self.tt_phong = self.tao("STATIC", "", WS_VISIBLE | SS_CENTER | SS_CENTERIMAGE | SS_NOPREFIX, 0, c, 0);
        self.nut_phong = [(THU_NHO, hinh::TRU, "Thu nhỏ (Ctrl+-)"), (PHONG_TO, hinh::CONG, "Phóng to (Ctrl++)"), (VUA_NGANG, hinh::VUA_NGANG, "Vừa bề ngang (Ctrl+0)")].map(|(id, b, t)| self.nut_nho(c, id, b, t)).to_vec();
        self.nut_phong.iter().for_each(|h| hien(*h, true));
        let k = self.khung;
        self.dong_khung = self.nut_nho(k, KHUNG, hinh::DONG, "Đóng khung này (F9)");
        hien(self.dong_khung, true);
        // Khung soát: tiêu đề, lý do, ô chữ, 3 cách đọc, xác nhận, kế tiếp, từ điển
        let nhan = SS_NOPREFIX;
        self.soat = vec![
            self.tao("STATIC", "", nhan, 0, k, 0),
            self.tao("STATIC", "", nhan, 0, k, 0),
            self.tao("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, k, S_CHU),
            self.nut_chu(k, S_C1, "", BS_LEFT as u32, Dang2::Thuong, None),
            self.nut_chu(k, S_C1 + 1, "", BS_LEFT as u32, Dang2::Thuong, None),
            self.nut_chu(k, S_C1 + 2, "", BS_LEFT as u32, Dang2::Thuong, None),
            self.nut_chu(k, S_XN, "Xác nhận (Enter)", 0, Dang2::Chinh, None),
            self.nut_chu(k, S_KE, "Để sau, từ kế (F8)", 0, Dang2::Thuong, None),
            self.nut_chu(k, S_TD, "Thêm vào từ điển riêng", 0, Dang2::Thuong, None),
        ];
        for i in 0..5 {
            self.lo.push(self.nut_chu(k, L_C + i, qc::TEN_TRUONG[i], 0, Dang2::DanhDau, None));
            self.lo.push(self.tao("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, k, L_O + i));
            self.lo.push(self.tao("STATIC", "", nhan, 0, k, 0));
        }
        self.lo.push(self.tao("STATIC", "Đối chiếu với ảnh gốc, sửa nếu cần, rồi đánh dấu vào tên trường để xác nhận.", nhan, 0, k, 0));
        self.lo.push(self.nut_chu(k, L_GHI, "Ghi ra Excel…", 0, Dang2::Chinh, None));
        self.kiem_nhan = self.tao("STATIC", "", nhan, 0, k, 0);
        self.kiem = self.tao("SysListView32", "", WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, 0, k, 0);
        self.dat_cot(self.kiem, &[("Kết luận", 90), ("Chỉ tiêu", 90), ("Giới hạn", 90), ("Kết quả", 70)]);
        self.tn = vec![
            self.tao("STATIC", "Chưa chọn thư mục", nhan | SS_PATHELLIPSIS, 0, k, 0),
            self.nut_chu(k, T_MUC, "Chọn thư mục…", 0, Dang2::Thuong, None),
            self.tao("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, k, T_CHU),
            self.nut_chu(k, T_TIM, "Tìm", 0, Dang2::Chinh, None),
            self.tao("STATIC", "", nhan, 0, k, 0),
            self.tao("SysListView32", "", WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, 0, k, T_DS),
        ];
        unsafe { SendMessageW(self.tn[2], EM_SETCUEBANNER, 1, w("Chữ cần tìm, ví dụ số lô").as_ptr() as LPARAM) };
        self.dat_cot(self.tn[5], &[("File", 130), ("Trang", 44), ("Đoạn chữ", 400)]);
        self.dung_hang();
    }

    /// Nút có chữ do app tự vẽ. `kieu`: thêm vào kiểu mặc định của nút.
    fn nut_chu(&self, cha: HWND, id: usize, chu: &str, kieu: u32, dang: Dang2, hinh: Option<BieuTuong>) -> HWND {
        let h = self.tao("BUTTON", chu, WS_TABSTOP | BS_OWNERDRAW as u32 | kieu, 0, cha, id);
        crate::nut::gan(h, dang, hinh);
        h
    }

    /// Nút chỉ có biểu tượng, tên hiện khi để chuột lên.
    fn nut_nho(&self, cha: HWND, id: usize, hinh: BieuTuong, ten: &str) -> HWND {
        let h = self.nut_chu(cha, id, ten, 0, Dang2::Nho, Some(hinh));
        self.chi_dan(h, ten);
        h
    }

    fn chi_dan(&self, h: HWND, s: &str) {
        let mut t = w(s);
        let i = TTTOOLINFOW { cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_IDISHWND | TTF_SUBCLASS, hwnd: unsafe { GetParent(h) }, uId: h as usize, lpszText: t.as_mut_ptr(), ..unsafe { std::mem::zeroed() } };
        unsafe { SendMessageW(self.chu_thich, TTM_ADDTOOLW, 0, &i as *const _ as LPARAM) };
    }

    fn dat_cot(&self, h: HWND, ds: &[(&str, i32)]) {
        unsafe {
            SetWindowSubclass(h, Some(tt_ds), 1, 0);
            SendMessageW(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as LPARAM);
            for (i, (t, rong)) in ds.iter().enumerate() {
                let mut t = w(t);
                let c = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH | LVCF_SUBITEM, cx: self.px(*rong), pszText: t.as_mut_ptr(), iSubItem: i as i32, ..std::mem::zeroed() };
                SendMessageW(h, LVM_INSERTCOLUMNW, i, &c as *const _ as LPARAM);
            }
        }
    }

    fn them_hang(&self, h: HWND, n: usize, o: &[&str]) {
        for (c, s) in o.iter().enumerate() {
            let mut t = w(s);
            unsafe {
                let it = LVITEMW { mask: LVIF_TEXT, iItem: n as i32, iSubItem: c as i32, pszText: t.as_mut_ptr(), ..std::mem::zeroed() };
                SendMessageW(h, if c == 0 { LVM_INSERTITEMW } else { LVM_SETITEMW }, 0, &it as *const _ as LPARAM);
            }
        }
    }

    fn dat_font(&mut self) {
        unsafe {
            let mut m: NONCLIENTMETRICSW = std::mem::zeroed();
            m.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, m.cbSize, &mut m as *mut _ as _, 0, self.dpi as u32);
            let mut f = m.lfMessageFont;
            let t = w("Segoe UI");
            f.lfFaceName[..t.len()].copy_from_slice(&t);
            let cu = std::mem::replace(&mut self.font, CreateFontIndirectW(&f));
            f.lfWeight = 600;
            let cu_dam = std::mem::replace(&mut self.font_dam, CreateFontIndirectW(&f));
            f.lfWeight = 400;
            f.lfHeight = f.lfHeight * 5 / 4;
            let cu_doc = std::mem::replace(&mut self.font_doc, CreateFontIndirectW(&f));
            let thanh = self.cac_o_thanh();
            let ds = self.cac_o_ruy().chain(&thanh).chain([&self.tt_trang, &self.tt_phong, &self.chu_thich]).chain(&self.soat).chain(&self.lo).chain(&self.tn).chain(&self.h.o).chain([&self.tim, &self.trang_thai, &self.kiem, &self.kiem_nhan, &self.ds]);
            for h in ds {
                SendMessageW(*h, WM_SETFONT, self.font as WPARAM, 1);
            }
            SendMessageW(self.van, WM_SETFONT, self.font_doc as WPARAM, 1);
            // Cột của bảng cách nhau đủ rộng để đọc
            SendMessageW(self.van, EM_SETTABSTOPS, 1, &64i32 as *const _ as LPARAM);
            for f in [cu, cu_dam, cu_doc] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
            SendMessageW(self.ds, LB_SETITEMHEIGHT, 0, self.px(150) as LPARAM);
        }
    }

    fn xep(&mut self) {
        let (r, c) = vung(self.chinh);
        if r == 0 || c == 0 {
            return;
        }
        self.xep_ruy(r);
        let p = |n| self.px(n);
        let dat = |h: HWND, x: i32, y: i32, w: i32, c: i32| unsafe { MoveWindow(h, x, y, w.max(0), c.max(0), 1) };
        let (y, nhom) = (p(CAO_TIEU_DE + CAO_TAB), self.cao_nhom());
        dat(self.ruy, 0, y, r, nhom);
        hien(self.ruy, nhom > 0);
        let co_thanh = self.loai_thanh() != Thanh::An;
        hien(self.thanh, co_thanh);
        // Hàng tab file nằm ngay trên trang, dưới ribbon
        let hang = self.cao_hang();
        dat(self.t.h, 0, y + nhom, r, hang);
        hien(self.t.h, hang > 0);
        ve_lai(self.t.h);
        dat(self.thanh, 0, y + nhom + hang, r, p(thanh::CAO_THANH));
        let (tren, day) = (y + nhom + hang + if co_thanh { p(thanh::CAO_THANH) } else { 0 }, c - p(28));
        // Ô gõ chữ nằm trong khung do cửa sổ cha vẽ
        let dat_o = |h: HWND, x: i32, y: i32, w: i32, c: i32| dat(h, x + p(8), y + (c - p(17)) / 2, w - p(16), p(17));
        let (rp, rs) = (p(3 * 28 + 48), p(110));
        dat(self.trang_thai, p(12), day + p(2), r - p(24) - rp - rs, p(24));
        dat(self.tt_trang, r - rp - rs - p(12), day + p(2), rs, p(24));
        let xp = r - rp - p(4);
        dat(self.nut_phong[0], xp, day + p(2), p(26), p(24));
        dat(self.tt_phong, xp + p(28), day + p(2), p(48), p(24));
        dat(self.nut_phong[1], xp + p(78), day + p(2), p(26), p(24));
        dat(self.nut_phong[2], xp + p(106), day + p(2), p(26), p(24));
        // Windows chép hình cũ sang chỗ mới; nút chưa kịp vẽ thì chép ra khoảng trống
        self.nut_phong.iter().for_each(|h| ve_lai(*h));
        // Thanh tiêu đề và vạch nằm trên nền cửa sổ, phải tự báo vẽ lại
        unsafe {
            for (t, d) in [(0, y), (day, c)] {
                InvalidateRect(self.chinh, &RECT { left: 0, top: t, right: r, bottom: d }, 1);
            }
        }
        let cot = if self.hien_cot { p(150) } else { 0 };
        let kh = if self.kieu_khung == Khung::An { 0 } else { p(if matches!(self.kieu_khung, Khung::Kiem | Khung::Tim | Khung::Hang) { 390 } else { 290 }).min(r / 2) };
        hien(self.ds, self.hien_cot);
        hien(self.khung, kh > 0);
        dat(self.ds, 0, tren, cot, day - tren);
        dat(self.khung, r - kh, tren, kh, day - tren);
        dat(self.xem, cot, tren, r - cot - kh, day - tren);
        dat(self.van, cot, tren, r - cot - kh, day - tren);
        hien(self.xem, !self.xem_chu);
        hien(self.van, self.xem_chu);
        unsafe { SendMessageW(self.van, EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, (p(24) | p(24) << 16) as LPARAM) };
        if kh > 0 {
            let (w, le) = (kh - p(24), p(12));
            dat(self.dong_khung, kh - p(36), p(5), p(28), p(28));
            for h in self.soat.iter().chain(&self.lo).chain(&self.tn).chain(&self.h.o).chain([&self.kiem, &self.kiem_nhan]) {
                hien(*h, false);
            }
            match self.kieu_khung {
                Khung::Soat => {
                    let mut y = p(DAU_KHUNG);
                    dat(self.soat[0], le, y, w, p(20));
                    y += p(20);
                    dat(self.soat[1], le, y, w, p(38));
                    // Chừa chỗ vẽ ảnh gốc phóng to
                    y += p(38) + p(96);
                    dat_o(self.soat[2], le, y, w, p(28));
                    y += p(34);
                    let n = self.l.cach_doc().len().min(3);
                    for i in 3..3 + n {
                        dat(self.soat[i], le, y, w, p(28));
                        y += p(31);
                    }
                    y += p(6);
                    for i in 6..9 {
                        dat(self.soat[i], le, y, w, p(30));
                        y += p(34);
                    }
                    let co = self.l.soat.is_some();
                    for (i, h) in self.soat.iter().enumerate() {
                        hien(*h, i == 0 || co && !(3..6).contains(&i) || (3..6).contains(&i) && i - 3 < n);
                    }
                }
                Khung::Lo => {
                    let mut y = p(DAU_KHUNG);
                    dat(self.lo[15], le, y, w, p(52));
                    y += p(56);
                    for i in 0..5 {
                        dat(self.lo[i * 3], le, y, w, p(22));
                        dat_o(self.lo[i * 3 + 1], le, y + p(24), w, p(26));
                        dat(self.lo[i * 3 + 2], le, y + p(52), w, p(20));
                        y += p(78);
                    }
                    dat(self.lo[16], le, y, w, p(30));
                    self.lo.iter().for_each(|h| hien(*h, true));
                }
                Khung::Kiem => {
                    let y = p(DAU_KHUNG);
                    dat(self.kiem_nhan, le, y, w, p(56));
                    dat(self.kiem, le, y + p(60), w, day - tren - y - p(70));
                    hien(self.kiem, true);
                    hien(self.kiem_nhan, true);
                }
                Khung::Tim => {
                    let nut = p(116);
                    let y = p(DAU_KHUNG);
                    dat(self.tn[0], le, y + p(6), w - nut - p(6), p(20));
                    dat(self.tn[1], le + w - nut, y, nut, p(28));
                    dat_o(self.tn[2], le, y + p(34), w - nut - p(6), p(28));
                    dat(self.tn[3], le + w - nut, y + p(34), nut, p(28));
                    dat(self.tn[4], le, y + p(68), w, p(54));
                    dat(self.tn[5], le, y + p(126), w, day - tren - y - p(136));
                    self.tn.iter().for_each(|h| hien(*h, true));
                }
                Khung::Hang => {
                    let (o, y, nua) = (&self.h.o, p(DAU_KHUNG), (w - p(8)) / 2);
                    dat(o[0], le, y, w, p(52));
                    dat(o[1], le, y + p(56), nua, p(28));
                    dat(o[2], le + w - nua, y + p(56), nua, p(28));
                    dat(o[3], le, y + p(98), w - p(116), p(20));
                    dat(o[4], le + w - p(108), y + p(92), p(108), p(28));
                    dat(o[5], le, y + p(130), w, day - tren - y - p(182));
                    dat(o[6], le, day - tren - p(42), w, p(32));
                    o.iter().for_each(|h| hien(*h, true));
                    self.co_cot_hang();
                }
                Khung::An => {}
            }
            // Vẽ lại cả nền, kẻo ảnh phóng to của khung soát còn sót giữa các nút của khung khác
            unsafe { InvalidateRect(self.khung, null(), 1) };
        }
        self.y_xem = tren;
        self.xep_nhom();
        self.xep_thanh(r);
    }

    /// Bề ngang của dòng dài nhất trong `s`.
    fn rong_chu(&self, s: &str, font: HFONT) -> i32 {
        unsafe {
            let dc = GetDC(self.chinh);
            let cu = SelectObject(dc, font);
            let rong = s.split('\n').map(|d| {
                let d: Vec<u16> = d.encode_utf16().collect();
                let mut c: SIZE = std::mem::zeroed();
                GetTextExtentPoint32W(dc, d.as_ptr(), d.len() as i32, &mut c);
                c.cx
            });
            let rong = rong.max().unwrap_or(0);
            SelectObject(dc, cu);
            ReleaseDC(self.chinh, dc);
            rong
        }
    }

    /// Vẽ những phần của cửa sổ chính không thuộc control nào.
    unsafe fn ve_nen(&self, dc: HDC) {
        let (r, c) = vung(self.chinh);
        let p = |n| self.px(n);
        self.ve_tieu_de(dc, r);
        let y = p(CAO_TIEU_DE + CAO_TAB) - 1;
        if self.r.thu && self.loai_thanh() == Thanh::An {
            FillRect(dc, &RECT { left: 0, top: y, right: r, bottom: y + 1 }, self.co_vien);
        }
        FillRect(dc, &RECT { left: 0, top: c - p(28), right: r, bottom: c - p(28) + 1 }, self.co_vien);
    }

    /// Màu cho ô gõ chữ và danh sách của Windows.
    unsafe fn mau_o(&self, dc: HDC) -> LRESULT {
        SetTextColor(dc, crate::nut::mau_gdi(hinh::mau().chu));
        SetBkColor(dc, crate::nut::mau_gdi(hinh::mau().o));
        self.co_o as LRESULT
    }

    /// Đồng bộ tiêu đề, trạng thái, thanh cuộn và nút với tài liệu.
    fn cap_nhat(&mut self) {
        let co = self.l.tl.is_some();
        let ten = if co { format!("{}{} - QCReaderPDF", if self.l.da_doi { "*" } else { "" }, self.l.ten()) } else { "QCReaderPDF".into() };
        if doc_chu(self.chinh) != ten {
            dat_chu(self.chinh, &ten);
            self.ve_lai_tieu_de();
        }
        self.mo_nut();
        self.dong_bo_nut();
        ve_lai(self.t.h);
        let n = self.l.so_soat();
        let s = if n > 0 { format!("Cần soát: {n}") } else if self.l.trang.iter().any(|t| t.ocr) { "Đã soát hết".into() } else { "Chưa có trang nào được OCR".into() };
        if doc_chu(self.soat[0]) != s {
            dat_chu(self.soat[0], &s);
        }
        self.trang_thai();
        self.thanh_cuon();
        ve_lai(self.xem);
        ve_lai(self.khung);
    }

    fn trang_thai(&self) {
        let dat = |h: HWND, s: &str| {
            if doc_chu(h) != s {
                dat_chu(h, s);
            }
        };
        if self.l.tl.is_none() {
            dat(self.trang_thai, &self.loi_nhan);
            dat(self.tt_trang, "");
            return dat(self.tt_phong, "");
        }
        let n = self.l.so_soat();
        dat(self.trang_thai, &if n > 0 { format!("Cần soát: {n}   |   {}", self.loi_nhan) } else { self.loi_nhan.clone() });
        dat(self.tt_trang, &format!("Trang {}/{}", self.l.trang_dang_xem() + 1, self.l.trang.len()));
        dat(self.tt_phong, &format!("{:.0}%", self.l.zoom * 7200.0 / self.dpi as f32));
    }

    fn thanh_cuon(&mut self) {
        self.l.chan_cuon();
        let l = &self.l;
        for (b, tong, trang, vt) in [(SB_VERT, l.cao_tong(), l.vh, l.cy), (SB_HORZ, l.rong_tong(), l.vw, l.cx)] {
            let s = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL | if b == SB_VERT { SIF_DISABLENOSCROLL } else { 0 }, nMin: 0, nMax: (tong - 1).max(0), nPage: trang.max(0) as u32, nPos: vt, nTrackPos: 0 };
            unsafe { SetScrollInfo(self.xem, b, &s, 1) };
        }
    }

    fn nhan(&mut self, s: &str) {
        self.loi_nhan = s.into();
        self.nhan_tien_do = false;
        self.trang_thai();
    }

    /// Như `nhan`, cho lời báo tiến độ.
    fn nhan_td(&mut self, s: &str) {
        self.nhan(s);
        self.nhan_tien_do = true;
    }

    /// Dựng lại cột ảnh trang; giữ các trang đang chọn nếu số trang không đổi.
    fn nap_cot(&mut self, chon: &[usize]) {
        if !self.hien_cot {
            return;
        }
        unsafe {
            SendMessageW(self.ds, WM_SETREDRAW, 0, 0);
            SendMessageW(self.ds, LB_RESETCONTENT, 0, 0);
            for i in 0..self.l.trang.len() {
                SendMessageW(self.ds, LB_ADDSTRING, 0, w(format!("Trang {}", i + 1)).as_ptr() as LPARAM);
            }
            for &i in chon {
                SendMessageW(self.ds, LB_SETSEL, 1, i as LPARAM);
            }
            SendMessageW(self.ds, WM_SETREDRAW, 1, 0);
        }
        ve_lai(self.ds);
    }

    /// Trang được chọn trong cột; không chọn gì thì lấy trang đang xem.
    fn trang_chon(&self) -> Vec<usize> {
        if self.hien_cot {
            let n = unsafe { SendMessageW(self.ds, LB_GETSELCOUNT, 0, 0) };
            if n > 0 {
                let mut b = vec![0i32; n as usize];
                unsafe { SendMessageW(self.ds, LB_GETSELITEMS, n as WPARAM, b.as_mut_ptr() as LPARAM) };
                return b.into_iter().map(|i| i as usize).filter(|&i| i < self.l.trang.len()).collect();
            }
        }
        vec![self.l.trang_dang_xem()]
    }

    fn doi_khung(&mut self, k: Khung) {
        self.kieu_khung = k;
        self.xep();
        self.cap_nhat();
    }

    /// Bật chế độ `c`; đang ở chế độ đó thì tắt.
    fn doi_che_do(&mut self, c: CheDo) {
        self.dat_che_do(if self.l.che_do == c { CheDo::Xem } else { c });
    }

    fn dat_che_do(&mut self, c: CheDo) {
        self.dong_o_sua();
        self.l.bo_ve();
        if c != CheDo::Xem {
            self.bat_chu(false);
        }
        // Ô gõ chữ luôn nằm ngang, nên phải trả trang về chiều thật
        let tra = matches!(c, CheDo::SuaDong | CheDo::SuaDoan | CheDo::ThemChu) && self.l.xoay_xem != 0;
        if tra {
            self.l.xoay_hien(-(self.l.xoay_xem as i32));
        }
        let cu = self.loai_thanh();
        self.l.che_do = c;
        self.loi_che_do();
        if tra {
            self.nhan("Đã trả cách xem về chiều gốc để sửa chữ");
            self.cap_nhat();
        }
        if self.loai_thanh() != cu {
            // Thanh thứ hai hiện ra hoặc mất đi làm khung xem dời chỗ: cuộn bù để trang đứng yên trước mắt
            self.doi_cao(|_| ());
        }
        if let Some(id) = self.lenh_che_do() {
            self.tab_cho(id);
        }
        self.dong_bo_thanh();
        self.ve_cho_sua();
    }

    /// Hướng dẫn cho chế độ đang bật.
    fn loi_che_do(&mut self) {
        let s = match self.l.che_do {
            CheDo::Xem => "",
            CheDo::SuaDong => "Bấm vào dòng cần sửa. Enter để ghi, Esc để thôi",
            CheDo::SuaDoan => "Bấm vào đoạn cần sửa. Ctrl+Enter để ghi, Esc để thôi",
            CheDo::ThemChu => "Bấm vào chỗ cần thêm chữ. Enter để ghi, Esc để thôi",
            CheDo::ThemAnh => "Kéo chuột chọn khung đặt ảnh. Esc để thôi",
            CheDo::XoaVung => "Kéo chuột chọn vùng cần xóa hẳn. Esc để thôi",
            CheDo::Che => "Kéo chuột chọn vùng cần che. Chữ trong vùng bị xóa, ảnh quét bên dưới vẫn còn. Esc để thôi",
            CheDo::To => "Kéo chuột qua chữ để tô. Ctrl+Z để bỏ",
            CheDo::Ve(But::Tay) => "Bấm hoặc kéo qua nét vẽ, chỗ highlight để tẩy",
            CheDo::Ve(_) => "Kéo chuột trên trang để vẽ. Ctrl+Z để bỏ nét",
        };
        dat_chu(self.k.nhac.0, s);
        self.nhan("");
    }

    /// Đưa mục đang soát vào khung bên phải.
    fn nap_soat(&mut self) {
        dat_chu(self.soat[1], &self.l.ly_do());
        let c = self.l.tu_soat().map(|w| w.c.clone()).unwrap_or_default();
        dat_chu(self.soat[2], &c);
        for (i, (ten, chu)) in self.l.cach_doc().iter().take(3).enumerate() {
            dat_chu(self.soat[3 + i], &format!("{ten}: {}", chu.replace('&', "&&")));
        }
        self.kieu_khung = Khung::Soat;
        self.xep();
        if self.l.soat.is_some() {
            unsafe {
                SetFocus(self.soat[2]);
                SendMessageW(self.soat[2], EM_SETSEL, 0, -1);
            }
        }
        self.cap_nhat();
    }

    fn dong_o_sua(&mut self) {
        if !self.sua.is_null() {
            let h = std::mem::replace(&mut self.sua, null_mut());
            unsafe {
                let f = SendMessageW(h, WM_GETFONT, 0, 0) as HFONT;
                DestroyWindow(h);
                DeleteObject(f);
            }
        }
        self.l.sua = None;
        self.o_sua = None;
        self.dong_bo_thanh();
    }

    fn mo_o_sua(&mut self, i: usize, chu: &str, hop: [f32; 4]) {
        let nhieu = self.l.che_do == CheDo::SuaDoan;
        let kieu = WS_VISIBLE | WS_BORDER | if nhieu { (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32 | WS_VSCROLL } else { (ES_MULTILINE | ES_AUTOVSCROLL) as u32 };
        self.sua = self.tao("EDIT", "", kieu, 0, self.xem, 0);
        self.o_sua = Some((i, hop));
        self.dong_bo_thanh();
        self.dat_o_sua();
        unsafe {
            SendMessageW(self.sua, EM_SETLIMITTEXT, 0, 0);
            dat_chu(self.sua, chu);
            self.co_o_sua();
            SetFocus(self.sua);
            SendMessageW(self.sua, EM_SETSEL, 0, -1);
        }
    }

    fn xong_o_sua(&mut self) {
        if self.sua.is_null() {
            return;
        }
        let mut chu = doc_chu(self.sua).replace("\r\n", "\n");
        // Dán nhiều hàng vào ô sửa một dòng thì nối lại thành một dòng
        if self.l.che_do != CheDo::SuaDoan {
            chu = chu.replace('\n', " ");
        }
        // Giữ ô nhập lại nếu lỗi, để người dùng không mất chữ vừa gõ
        let cu = self.l.sua.clone();
        match self.l.xong_sua(&chu) {
            Ok(n) => {
                self.dong_o_sua();
                self.cap_nhat();
                ve_lai(self.ds);
                unsafe { SetFocus(self.xem) };
                if let Some(n) = n {
                    self.nhan(&n);
                }
            }
            Err(e) => {
                self.l.sua = cu;
                bao_loi(format!("{e:#}"));
            }
        }
    }

    /// Tẩy nét vẽ dưới điểm (x, y) của khung xem.
    fn tay(&mut self, x: i32, y: i32) {
        let Some((i, px, py)) = self.l.diem(x, y) else { return };
        match self.l.tay(i, px, py) {
            Ok(true) => self.cap_nhat(),
            Ok(false) => {}
            Err(e) => {
                unsafe { ReleaseCapture() };
                bao_loi(format!("{e:#}"));
            }
        }
    }

    fn sau_khi_sua(&mut self, chon: &[usize]) {
        self.nap_cot(chon);
        self.cap_nhat();
    }

    fn nap_lo(&mut self) {
        let Some(t) = &self.lo_tt else { return };
        for (i, t) in t.truong.iter().enumerate() {
            crate::nut::bat(self.lo[i * 3], false);
            dat_chu(self.lo[i * 3 + 1], &t.gia_tri);
            let s = match (t.goc.is_empty(), t.mo_ho) {
                (true, _) => "Không tìm thấy, hãy tự gõ".to_string(),
                (_, true) => format!("Chữ gốc: {} (ngày/tháng?)", t.goc),
                _ => format!("Chữ gốc: {} (trang {})", t.goc, t.trang + 1),
            };
            dat_chu(self.lo[i * 3 + 2], &s);
        }
    }

    fn nap_kiem(&mut self, ds: &[qc::DongKiem]) {
        let dem = |f: fn(&qc::KetLuan) -> bool| ds.iter().filter(|d| f(&d.ket_luan)).count();
        let (dat, ngoai) = (dem(|k| *k == qc::KetLuan::Dat), dem(|k| *k == qc::KetLuan::Ngoai));
        dat_chu(self.kiem_nhan, &if ds.is_empty() {
            "Không tìm thấy bảng có cả cột Giới hạn (Specification) và cột Kết quả (Result).".into()
        } else {
            format!("Trong giới hạn: {dat}. Ngoài giới hạn: {ngoai}. Phải tự xem: {}.\nApp chỉ hỗ trợ soát, không thay người kiểm.", ds.len() - dat - ngoai)
        });
        unsafe {
            SendMessageW(self.kiem, LVM_DELETEALLITEMS, 0, 0);
            for (n, d) in ds.iter().enumerate() {
                let mut kl = match &d.ket_luan {
                    qc::KetLuan::Dat => "Trong giới hạn".to_string(),
                    qc::KetLuan::Ngoai => "NGOÀI GIỚI HẠN".into(),
                    qc::KetLuan::KhongSo(l) => format!("Tự xem: {l}"),
                };
                if d.nghi {
                    kl += " (còn từ chưa soát)";
                }
                self.them_hang(self.kiem, n, &[kl.as_str(), &d.chi_tieu, &d.gioi_han, &d.ket_qua]);
            }
        }
    }

    // ---- Tìm trong nhiều file ----

    fn tim_nhieu(&mut self) {
        if self.phu.ban {
            self.phu.huy();
            return;
        }
        let chu = doc_chu(self.tn[2]);
        let Some(goc) = self.tn_goc.clone() else { return dat_chu(self.tn[4], "Hãy chọn thư mục trước.") };
        let Some(kim) = Kim::moi(&chu) else { return dat_chu(self.tn[4], "Hãy gõ chữ cần tìm.") };
        self.tn_chu = chu;
        self.tn_kq.clear();
        unsafe { SendMessageW(self.tn[5], LVM_DELETEALLITEMS, 0, 0) };
        dat_chu(self.tn[4], "Đang tìm…");
        dat_chu(self.tn[3], "Dừng");
        self.phu.tim(self.l.pdf.clone(), goc, kim);
    }

    fn them_kq_tim(&mut self, v: Vec<Thay>) {
        for t in v {
            if self.tn_kq.len() >= T_TOI_DA {
                return;
            }
            let goc = self.tn_goc.as_deref().unwrap_or(Path::new(""));
            let ten = t.tep.strip_prefix(goc).unwrap_or(&t.tep).to_string_lossy().to_string();
            let trang = if t.so_cho > 0 { (t.trang + 1).to_string() } else { String::new() };
            self.them_hang(self.tn[5], self.tn_kq.len(), &[&ten, &trang, &t.doan]);
            self.tn_kq.push(t);
        }
    }

    fn tim_xong(&mut self, k: TongKet) {
        let so = self.tn_kq.len();
        let mut s = if k.so_tep == 0 && !k.huy {
            "Thư mục này không có file PDF nào.".to_string()
        } else {
            format!("{}{} trong {} file.", if k.huy { "Đã dừng. " } else { "" }, if so == 0 { "Không thấy".into() } else if so >= T_TOI_DA { format!("Hơn {so} trang có chữ này, chỉ hiện {so} trang đầu") } else { format!("Thấy ở {so} trang") }, k.so_tep)
        };
        if !k.chua_ocr.is_empty() {
            s += &format!(" {} file có trang quét chưa OCR nên có thể sót.", k.chua_ocr.len());
        }
        if !k.loi.is_empty() {
            s += &format!(" {} file không đọc được.", k.loi.len());
        }
        dat_chu(self.tn[4], &s);
        dat_chu(self.tn[3], "Tìm");
        let hang = |ds: Vec<PathBuf>, s: &str| ds.into_iter().map(|tep| Thay { tep, trang: 0, so_cho: 0, doan: s.into() }).collect::<Vec<_>>();
        self.them_kq_tim(hang(k.chua_ocr, "(có trang quét chưa OCR)"));
        self.them_kq_tim(hang(k.loi, "(không đọc được: hỏng, có mật khẩu hoặc không có quyền)"));
    }

    /// Hiện những gì luồng nền vừa làm xong.
    fn nhan_nen(&mut self) {
        let m = self.l.nhan_nen();
        if m.trang {
            ve_lai(self.xem);
        }
        if m.soat {
            ve_lai(self.khung);
        }
        if self.hien_cot {
            for ma in m.nho {
                if let Some(i) = self.l.trang.iter().position(|t| t.ma == ma) {
                    unsafe {
                        let mut r: RECT = std::mem::zeroed();
                        if SendMessageW(self.ds, LB_GETITEMRECT, i, &mut r as *mut _ as LPARAM) != LB_ERR as isize {
                            InvalidateRect(self.ds, &r, 0);
                        }
                    }
                }
            }
        }
        if m.tim {
            self.bao_tim();
            self.thanh_cuon();
            ve_lai(self.xem);
        }
        // Không đè lên lời nhắn của việc người dùng vừa làm
        if m.loai && self.loi_nhan.is_empty() {
            self.bao_da_mo();
        }
    }

    fn bao_da_mo(&mut self) {
        let can = self.l.ds_can_ocr().len();
        let soat = self.l.so_soat();
        // Ảnh dưới 200 dpi dễ mất dấu chấm thập phân
        let s = if let Some(d) = self.l.dpi_thap() {
            format!("Ảnh quét chỉ khoảng {d} dpi, dễ đọc sai số và dấu chấm. Nên quét lại từ 300 dpi")
        } else if can > 0 {
            format!("{can} trang là bản quét. Bấm OCR để đọc chữ")
        } else if soat > 0 {
            format!("Mở lại file đã OCR, còn {soat} chỗ chưa soát. Bấm F8 để soát tiếp")
        } else {
            "File đã có sẵn chữ".into()
        };
        self.nhan(&s);
    }

    fn bao_tim(&mut self) {
        let q = self.l.tim_chu.clone();
        let (n, tong) = self.l.so_tim();
        let s = match self.l.dang_tim() {
            Some(k) => format!("Đang tìm… {k}/{} trang, thấy {tong} chỗ", self.l.trang.len()),
            None if q.is_empty() => String::new(),
            None if tong > 0 => format!("Tìm thấy {n}/{tong}. Enter: kết quả kế tiếp"),
            None => {
                let con = self.l.ds_can_ocr().len();
                if con > 0 { format!("Không thấy \"{q}\". Còn {con} trang quét chưa OCR") } else { format!("Không thấy \"{q}\"") }
            }
        };
        self.nhan(&s);
    }

    fn nhan_tin(&mut self) {
        while let Ok(t) = self.ocr.nhan.try_recv() {
            match t {
                Tin::TienDo(s) => self.nhan_td(&s),
                Tin::Hang(n, s, ra) => self.tin_hang(n, &s, ra),
                // Trang của tab đang bị che: chỉ cất kết quả
                Tin::Xong(ma, kq) if self.l.so != self.ocr_so => {
                    if let Some(l) = self.tim_l(self.ocr_so) {
                        if let Some(i) = l.nhan_kq(ma, kq) {
                            let ma = l.trang[i].ma;
                            self.da_xoay.push(ma);
                        }
                    }
                    if let Some(c) = self.t.cat.iter_mut().flatten().find(|c| c.l.so == self.ocr_so) {
                        if c.kieu_khung == Khung::An {
                            c.kieu_khung = Khung::Soat;
                        }
                        c.moi_doc |= c.l.soat.is_none();
                    }
                    ve_lai(self.t.h);
                }
                Tin::Xong(ma, kq) => {
                    let dang_tim = self.l.dang_tim().is_some();
                    if let Some(i) = self.l.nhan_kq(ma, kq) {
                        // Trang vừa xoay lại cho đúng chiều: ô nhập và khung chọn trên trang đó không còn đúng chỗ
                        self.da_xoay.push(self.l.trang[i].ma);
                        if self.l.sua.as_ref().is_some_and(|s| s.0 == i) {
                            self.dong_o_sua();
                        }
                        if self.l.keo.is_some_and(|k| k.0 == i) {
                            (self.l.keo, self.keo) = (None, None);
                        }
                        if self.l.vua {
                            self.l.vua_ngang();
                        }
                        let chon = self.trang_chon();
                        self.nap_cot(if self.hien_cot { &chon } else { &[] });
                        // Xoay trang làm lượt tìm đang chạy bị bỏ dở: tìm lại từ đầu
                        if dang_tim {
                            let q = self.l.tim_chu.clone();
                            self.l.tim_nen(&q, None);
                        }
                    }
                    // Đang soát thì không giật khung; chưa thì mở khung với mục đầu tiên
                    if self.l.soat.is_none() && self.sua.is_null() {
                        if self.kieu_khung == Khung::An {
                            self.kieu_khung = Khung::Soat;
                        }
                        if self.kieu_khung == Khung::Soat {
                            self.l.soat_ke();
                            self.nap_soat();
                        }
                    }
                    if self.xem_chu {
                        let vt = unsafe { SendMessageW(self.van, EM_GETFIRSTVISIBLELINE, 0, 0) };
                        self.nap_van();
                        unsafe { SendMessageW(self.van, EM_LINESCROLL, 0, vt) };
                    }
                    self.cap_nhat();
                }
                Tin::Loi(s) if self.h.chay.is_some() => {
                    self.ocr.ban = false;
                    self.het_hang(0, true);
                    bao_loi(s);
                }
                Tin::Loi(s) => {
                    self.ocr.ban = false;
                    if self.nhan_tien_do {
                        self.nhan("");
                    }
                    bao_loi(s);
                }
                Tin::Het(n, huy) if self.h.chay.is_some() => {
                    self.ocr.ban = false;
                    self.het_hang(n, huy);
                }
                Tin::Het(n, huy) => {
                    self.ocr.ban = false;
                    let (da_xoay, so) = (std::mem::take(&mut self.da_xoay), self.ocr_so);
                    let khac = self.l.so != so;
                    // Không thấy tức là tab đó đã đóng
                    let Some(l) = self.tim_l(so) else {
                        self.cap_nhat();
                        continue;
                    };
                    let ten = if khac { format!("{}: ", l.ten()) } else { String::new() };
                    let xoay: Vec<String> = da_xoay.iter().filter_map(|m| l.trang.iter().position(|t| t.ma == *m)).map(|i| (i + 1).to_string()).collect();
                    let xoay = if xoay.is_empty() { String::new() } else { format!(". Đã xoay lại trang {} cho đúng chiều", xoay.join(", ")) };
                    let rieng = if huy { format!("Đã hủy. Đọc xong {n} trang{xoay}") } else { format!("Đã đọc xong {n} trang{xoay}. F8: từ kế tiếp, Enter: xác nhận") };
                    self.nhan(&if !khac { rieng.clone() } else if huy { format!("{ten}Đã hủy. Đọc xong {n} trang{xoay}") } else { format!("{ten}đã đọc xong {n} trang{xoay}") });
                    if let Some(c) = self.t.cat.iter_mut().flatten().find(|c| c.l.so == so) {
                        c.loi_nhan = rieng;
                    }
                    self.cap_nhat();
                }
            }
        }
    }

    fn ocr(&mut self, ds: Vec<(usize, u32)>) {
        let Some(t) = &self.l.tl else { return };
        match t.thanh_byte() {
            Ok(d) => {
                self.da_xoay.clear();
                self.ocr_so = self.l.so;
                self.ocr.chay(Viec { tai_lieu: d, ds, tu_dien: self.l.td.clone() });
                self.cap_nhat();
            }
            Err(e) => bao_loi(e),
        }
    }
}

// ---- Lệnh ----

fn nhan_tin_phu() {
    while let Some((a, t)) = app().and_then(|a| a.phu.tin().map(|t| (a, t))) {
        match t {
            TinPhu::DangTim(n, tong, v) => {
                a.them_kq_tim(v);
                dat_chu(a.tn[4], &format!("Đang tìm… {n}/{tong} file, thấy ở {} trang", a.tn_kq.len()));
            }
            TinPhu::TimXong(k) => a.tim_xong(k),
            TinPhu::DangSo(n, tong) => a.nhan_td(&format!("Đang so sánh trang {n}/{tong}. Bấm Esc để hủy")),
            TinPhu::SoXong(k) => so_xong(*k),
            TinPhu::Loi(s) if s == qcf_ocr::DA_HUY => a.nhan("Đã hủy so sánh"),
            TinPhu::Loi(s) => {
                a.nhan("");
                bao_loi(s);
            }
        }
    }
}

/// Mở file có kết quả tìm và nhảy tới trang đó.
fn mo_kq_tim(n: usize) {
    let Some(a) = app() else { return };
    let Some(t) = a.tn_kq.get(n).cloned() else { return };
    if a.tab_cua(&t.tep) != Some(a.t.dang) {
        mo_tep(&t.tep);
    }
    let Some(a) = app() else { return };
    // File không mở được thì vẫn đang ở tab cũ
    if a.tab_cua(&t.tep) != Some(a.t.dang) || t.so_cho == 0 {
        return;
    }
    a.bat_chu(false);
    let q = a.tn_chu.clone();
    dat_chu(a.tim, &q);
    a.l.toi_trang(t.trang);
    a.l.tim_nen(&q, Some(t.trang));
    a.bao_tim();
    a.cap_nhat();
}

fn so_sanh() {
    let Some(p) = chon_mo(LOC_MO, false).into_iter().next() else { return };
    let Some((x, y)) = mo_khoa(|l| l.hai_ben(&p)) else { return };
    bao_nhac();
    let (m, n) = (x.chua_ocr(), y.chua_ocr());
    if m + n > 0 {
        let s = format!("Còn trang quét chưa OCR: file đang mở {m} trang, file kia {n} trang. Các trang này chỉ so được theo hình, dễ sót chỗ đổi nhỏ như một chữ số.\n\nMuốn so theo chữ, hãy OCR cả hai file rồi lưu lại. Vẫn so luôn?");
        if hop_bao(&s, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
    }
    let Some(a) = app() else { return };
    a.so_voi = p;
    a.so_goc = (a.l.ten(), a.l.nguon.clone());
    a.nhan("Đang so sánh… Bấm Esc để hủy");
    a.phu.so(x, y);
}

fn so_xong(k: KetQuaSo) {
    let Some(a) = app() else { return };
    let kia = a.so_voi.clone();
    if k.muc.is_empty() {
        a.nhan("So sánh xong: không thấy chỗ khác nhau");
        hop_bao(&format!("Không thấy chỗ khác nhau giữa file đang mở và {}.\n\nKết quả chỉ tương đối{}.", kia.file_name().unwrap_or_default().to_string_lossy(), if k.theo_hinh > 0 { ": có trang chỉ so theo hình, có thể sót chỗ đổi nhỏ" } else { ": chỉ so chữ, không so hình ảnh, con dấu, chữ ký" }), MB_OK | MB_ICONINFORMATION);
        return;
    }
    let so = if k.theo_hinh > 0 { "So sánh xong, có chỗ khác nhau".to_string() } else { format!("So sánh xong: {} chỗ khác nhau", k.muc.len()) };
    a.nhan(&format!("{so}. Chọn nơi lưu bản đối chiếu"));
    let ten: String = format!("So sánh {} và {}", a.so_goc.0, kia.file_stem().unwrap_or_default().to_string_lossy()).chars().take(120).collect();
    let luu = chon_luu(&format!("{ten}.pdf"), LOC_PDF, "pdf");
    let Some(a) = app() else { return };
    let Some(p) = luu else { return a.nhan(&format!("{so}. Chưa lưu bản đối chiếu")) };
    let cam: Vec<&Path> = a.so_goc.1.iter().map(PathBuf::as_path).chain([kia.as_path()]).collect();
    if let Err(e) = k.ban_doi_chieu.luu(&p, &cam) {
        return bao_loi(format!("{e:#}"));
    }
    a.nhan(&format!("{so}. Đã lưu {}", p.display()));
    // Tab mới, file đang làm vẫn còn nguyên
    mo_tep(&p);
}

/// Hỏi trước khi thoát nếu còn việc dở. Trả về true nếu được thoát.
fn duoc_thoat() -> bool {
    let Some(a) = app() else { return true };
    if a.h.chay.is_some() && hop_bao("Đang xử lý hàng loạt. Dừng lại và thoát?\n\nCác file đã lưu vẫn còn, file đang làm dở sẽ không được lưu.", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES {
        return false;
    }
    let ds = app().map(|a| a.chua_luu()).unwrap_or_default();
    ds.is_empty() || hop_bao(&format!("Còn thay đổi chưa lưu trong {}. Thoát và bỏ các thay đổi này?", ds.join(", ")), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES
}

fn mo_tep(p: &Path) {
    mo_cach(p, false);
}

/// `kiem`: xét kỹ từng trang vì người dùng nghi file hỏng.
fn mo_cach(p: &Path, kiem: bool) {
    let Some(a) = app() else { return };
    if let Some(i) = a.tab_cua(p).filter(|_| !kiem) {
        return a.toi_tab(i);
    }
    let cu = a.l.so;
    if !a.them_tab() {
        return;
    }
    if mo_khoa(|l| if kiem { l.mo_va_kiem(p) } else { l.mo(p) }).is_none() {
        // Không mở được: bỏ tab vừa thêm, về lại file đang xem
        if let Some(a) = app().filter(|a| a.l.so != cu) {
            a.bo_tab_moi(cu);
        }
        return;
    }
    let Some(a) = app() else { return };
    a.da_luu = None;
    a.lo_tt = None;
    // Đang duyệt kết quả tìm nhiều file thì giữ danh sách
    if !matches!(a.kieu_khung, Khung::Tim | Khung::Hang) {
        a.kieu_khung = Khung::An;
    }
    a.loi_nhan = String::new();
    a.xem_chu = false;
    dat_chu(a.tim, "");
    a.xep();
    a.l.vua_ngang();
    a.l.toi_trang(0);
    a.nap_cot(&[]);
    a.cap_nhat();
    // Lời nhắn về OCR hiện khi luồng nền xem xong các trang
    a.nhan_nen();
    let nhac = bao_nhac();
    if kiem && !nhac {
        hop_bao("Không thấy chỗ hỏng trong cấu trúc file, đọc được đủ trang.\n\nRiêng ảnh quét bị hỏng dở (sọc, xám một nửa) thì app không nhận ra được: hãy lướt xem các trang.", MB_OK | MB_ICONINFORMATION);
    }
}

fn luu() {
    let Some(a) = app() else { return };
    a.dong_o_sua();
    let goi_y = a.da_luu.clone().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| format!("{}_moi.pdf", a.l.ten()));
    let Some(p) = chon_luu(&goi_y, LOC_PDF, "pdf") else { return };
    let Some(a) = app() else { return };
    let con = a.l.so_soat();
    match a.l.luu(&p) {
        Ok(()) => {
            a.nhan(&if con > 0 { format!("Đã lưu {}. Còn {con} chỗ chưa soát", p.display()) } else { format!("Đã lưu {}", p.display()) });
            a.da_luu = Some(p);
            a.cap_nhat();
        }
        Err(e) => bao_loi(format!("{e:#}")),
    }
}

fn xuat(id: usize) {
    let Some(a) = app() else { return };
    let b = match a.l.bo_cuc() {
        Ok(b) => b,
        Err(e) => return bao_loi(e),
    };
    let con = a.l.so_soat();
    if con > 0 && hop_bao(&format!("Còn {con} chỗ chưa soát. File xuất ra có thể sai ở các chỗ này{}.\n\nVẫn xuất?", if id == X_TXT { "" } else { " (từ nghi sai được tô vàng)" }), MB_YESNO | MB_ICONWARNING) != IDYES {
        return;
    }
    let (loc, duoi): (&[(&str, &str)], &str) = match id {
        X_EXCEL => (&[("Excel", "*.xlsx")], "xlsx"),
        X_WORD => (&[("Word", "*.docx")], "docx"),
        _ => (&[("Văn bản", "*.txt")], "txt"),
    };
    let ten = app().map(|a| a.l.ten()).unwrap_or_default();
    let Some(p) = chon_luu(&format!("{ten}.{duoi}"), loc, duoi) else { return };
    let r = match id {
        X_EXCEL => qcf_export::ghi_xlsx(&p, &b),
        X_WORD => qcf_export::ghi_word(&p, &b),
        _ => qcf_export::ghi_txt(&p, &b),
    };
    match r {
        Ok(()) => {
            if let Some(a) = app() {
                a.nhan(&format!("Đã xuất {}", p.display()));
            }
        }
        Err(e) => bao_loi(format!("{e:#}\nNếu file đang mở trong Excel hoặc Word, hãy đóng lại rồi thử lần nữa.")),
    }
}

fn ghi_lo() {
    let Some(a) = app() else { return };
    let Some(mut t) = a.lo_tt.clone() else { return };
    for (i, t) in t.truong.iter_mut().enumerate() {
        t.gia_tri = doc_chu(a.lo[i * 3 + 1]).trim().to_string();
        t.xac_nhan = crate::nut::dang_bat(a.lo[i * 3]);
    }
    let nguon = a.l.nguon.first().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ten = format!("{}_thong_tin_lo.xlsx", a.l.ten());
    if t.truong.iter().any(|t| !t.xac_nhan) && hop_bao("Còn trường chưa xác nhận. File Excel sẽ ghi rõ là chưa xác nhận.\n\nVẫn ghi?", MB_YESNO | MB_ICONWARNING) != IDYES {
        return;
    }
    let Some(p) = chon_luu(&ten, &[("Excel", "*.xlsx")], "xlsx") else { return };
    match qc::ghi_lo(&p, &[(nguon, t)]) {
        Ok(()) => {
            if let Some(a) = app() {
                a.nhan(&format!("Đã ghi {}", p.display()));
            }
        }
        Err(e) => bao_loi(format!("{e:#}\nNếu file đang mở trong Excel, hãy đóng lại rồi thử lần nữa.")),
    }
}

/// Báo trước khi sửa file có chữ ký số. Hỏi một lần cho mỗi file.
fn duoc_sua() -> bool {
    let Some(a) = app() else { return false };
    let ky = a.l.tl.as_ref().map_or(0, |t| t.so_chu_ky());
    a.l.da_doi || ky == 0 || hop_bao("File này có chữ ký số. Sửa sẽ làm chữ ký trong bản lưu mới mất hiệu lực; file gốc giữ nguyên.\n\nVẫn sửa?", MB_YESNO | MB_ICONWARNING) == IDYES
}

fn thao_tac_trang(id: usize) {
    if matches!(id, XOAY_P | XOAY_T | LEN | XUONG | XOA | GHEP) && !duoc_sua() {
        return;
    }
    let Some(a) = app() else { return };
    a.dong_o_sua();
    let ds = a.trang_chon();
    let r = match id {
        GHEP => {
            let p = chon_mo(LOC_MO, true);
            if p.is_empty() {
                return;
            }
            if mo_khoa(|l| l.ghep(&p)).is_none() {
                return;
            }
            bao_nhac();
            Ok(ds)
        }
        TACH => {
            let ten = format!("{}_trang_{}.pdf", a.l.ten(), ds.iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join("_").chars().take(40).collect::<String>());
            let Some(p) = chon_luu(&ten, LOC_PDF, "pdf") else { return };
            let a = app().unwrap();
            match a.l.tach(&ds, &p) {
                Ok(()) => a.nhan(&format!("Đã tách {} trang ra {}", ds.len(), p.display())),
                Err(e) => bao_loi(format!("{e:#}")),
            }
            return;
        }
        XOAY_P | XOAY_T => {
            let mat = ds.iter().any(|&i| a.l.trang[i].ocr);
            if mat && hop_bao("Xoay trang sẽ bỏ kết quả OCR của trang đó, phải OCR lại. Vẫn xoay?", MB_YESNO | MB_ICONQUESTION) != IDYES {
                return;
            }
            app().unwrap().l.xoay(&ds, if id == XOAY_P { 1 } else { -1 }).map(|_| ds)
        }
        LEN | XUONG => a.l.doi_cho(&ds, id == XUONG),
        XOA => {
            if hop_bao(&format!("Xóa {} trang đã chọn? Có thể hoàn tác bằng Ctrl+Z.", ds.len()), MB_YESNO | MB_ICONQUESTION) != IDYES {
                return;
            }
            app().unwrap().l.xoa(&ds).map(|_| vec![])
        }
        _ => return,
    };
    let Some(a) = app() else { return };
    match r {
        Ok(chon) => {
            if let Some(&i) = chon.first().filter(|_| matches!(id, LEN | XUONG)) {
                a.l.toi_trang(i);
            }
            a.sau_khi_sua(&chon);
        }
        Err(e) => bao_loi(format!("{e:#}")),
    }
}

fn tim() {
    let Some(a) = app() else { return };
    a.bat_chu(false);
    let q = doc_chu(a.tim);
    a.l.tim_nen(&q, None);
    a.bao_tim();
    a.cap_nhat();
}

fn lenh(id: usize) {
    let Some(a) = app() else { return };
    let mo_file = a.l.tl.is_some();
    match id {
        MO => {
            for p in chon_mo(LOC_MO, true) {
                mo_tep(&p);
            }
        }
        OCR if a.ocr.ban => {
            a.ocr.huy();
            a.nhan("Đang hủy…");
        }
        GIOI_THIEU => {
            hop_bao(
                &format!("QCReaderPDF {}\nNgười viết: Trương Quốc Cường\n\nApp chạy hoàn toàn trên máy, không gửi dữ liệu ra mạng.\nHai bộ đọc chữ vẫn có thể cùng đọc sai một chỗ: hãy đối chiếu số liệu với bản gốc.\n\nDùng PDFium, Tesseract, VietOCR, ONNX Runtime và font Liberation. Giấy phép nằm trong thư mục giay_phep.", env!("CARGO_PKG_VERSION")),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        TU_DIEN => {
            let p = a.l.td_tep.clone();
            if !p.exists() {
                if let Err(e) = std::fs::write(&p, "\u{feff}# Mỗi dòng một tên nguyên liệu, nhà cung cấp hoặc từ viết tắt. Lưu lại rồi mở lại app.\r\n") {
                    return bao_loi(format!("Không tạo được {}: {e}", p.display()));
                }
            }
            unsafe { ShellExecuteW(a.chinh, null(), w(&p).as_ptr(), null(), null(), SW_SHOWNORMAL) };
        }
        R_TAB => menu(id),
        _ if (R_TAB..R_TAB + TAB.len()).contains(&id) => a.mo_tab(id - R_TAB),
        R_GAP => a.gap_ruy(),
        SANG_TOI => a.doi_sang_toi(),
        THOAT | CS_THU | CS_PHONG | CS_DONG => {
            let l = match id {
                CS_THU => SC_MINIMIZE,
                CS_PHONG => if unsafe { IsZoomed(a.chinh) } != 0 { SC_RESTORE } else { SC_MAXIMIZE },
                _ => SC_CLOSE,
            };
            unsafe { PostMessageW(a.chinh, WM_SYSCOMMAND, l as WPARAM, 0) };
        }
        PHONG_TO => phong(1.2),
        THU_NHO => phong(1.0 / 1.2),
        SUA_HONG => {
            if let Some(p) = chon_mo(&[("PDF", "*.pdf"), ("Mọi file", "*.*")], false).first() {
                mo_cach(p, true);
            }
        }
        TIM_NHIEU => {
            a.doi_khung(Khung::Tim);
            unsafe { SetFocus(a.tn[if a.tn_goc.is_none() { 1 } else { 2 }]) };
        }
        T_MUC => {
            if let Some(p) = chon_thu_muc("Chọn thư mục chứa các file PDF cần tìm") {
                let a = app().unwrap();
                dat_chu(a.tn[0], &p.to_string_lossy());
                a.tn_goc = Some(p);
                unsafe { SetFocus(a.tn[2]) };
            }
        }
        T_TIM => a.tim_nhieu(),
        HANG_LOAT => a.doi_khung(if a.kieu_khung == Khung::Hang { Khung::An } else { Khung::Hang }),
        H_THEM..=H_CHAY => lenh_hang(id),
        DONG_TAB => dong_tab(a.t.dang),
        _ if !mo_file => {}
        SO_SANH if a.phu.ban => a.nhan("Đang có việc tìm hoặc so sánh chạy, hãy đợi xong"),
        SO_SANH => so_sanh(),
        LUU => luu(),
        XEM => {
            a.bat_chu(false);
            a.dat_che_do(CheDo::Xem);
        }
        XEM_CHU => a.bat_chu(!a.xem_chu),
        XOAY_XEM => {
            a.bat_chu(false);
            a.dong_o_sua();
            a.l.xoay_hien(1);
            a.cap_nhat();
            let g = a.l.xoay_xem as i32 * 90;
            a.nhan(&if g == 0 { "Đang xem đúng chiều gốc".into() } else { format!("Đang xem xoay phải {g} độ. File không đổi; muốn đổi file thì dùng Xoay trái, Xoay phải") });
        }
        _ if (L_C..L_C + 5).contains(&id) => {
            let h = a.lo[(id - L_C) * 3];
            crate::nut::bat(h, !crate::nut::dang_bat(h));
        }
        OCR => {
            let ds = a.l.ds_can_ocr();
            if ds.is_empty() {
                a.nhan("Không còn trang nào cần OCR. Bấm chuột phải vào trang để OCR lại");
            } else {
                a.ocr(ds);
            }
        }
        OCR_LAI if !a.ocr.ban => {
            let i = a.l.trang_dang_xem();
            if a.l.trang[i].ocr && hop_bao("OCR lại sẽ bỏ các chỗ đã soát trên trang này. Tiếp tục?", MB_YESNO | MB_ICONQUESTION) != IDYES {
                return;
            }
            let a = app().unwrap();
            a.l.soat = None;
            let ma = a.l.trang[i].ma;
            a.ocr(vec![(i, ma)]);
        }
        SUA_DONG | SUA_DOAN | THEM_CHU | THEM_ANH | CHE | XOA_VUNG | TO_SANG | VE => {
            if id == XOA_VUNG && a.l.che_do != CheDo::XoaVung {
                let s = "Kéo chuột chọn vùng cần xóa. Chữ, hình và chữ OCR trong vùng bị xóa hẳn, không ai lấy lại được từ file mới.\n\n\
                    - Trang đó thành ảnh: vẫn tìm được chữ ngoài vùng, nhưng không sửa chữ gốc được nữa.\n\
                    - Mục lục, thuộc tính và file đính kèm của PDF cũng bị bỏ, vì có thể lặp lại thông tin mật.\n\
                    - Trang khác có cùng thông tin thì phải xóa riêng.\n\
                    - Phải bấm Lưu để ghi ra file mới. File gốc vẫn còn thông tin này, đừng gửi nhầm.";
                if hop_bao(s, MB_OKCANCEL | MB_ICONWARNING) != IDOK {
                    return;
                }
            }
            if id == VE && matches!(a.l.che_do, CheDo::Ve(_)) {
                return a.dat_che_do(CheDo::Xem);
            }
            if duoc_sua() {
                let a = app().unwrap();
                a.doi_che_do(match id {
                    TO_SANG => CheDo::To,
                    VE => CheDo::Ve(a.but),
                    SUA_DONG => CheDo::SuaDong,
                    SUA_DOAN => CheDo::SuaDoan,
                    THEM_CHU => CheDo::ThemChu,
                    THEM_ANH => CheDo::ThemAnh,
                    XOA_VUNG => CheDo::XoaVung,
                    _ => CheDo::Che,
                });
            }
        }
        _ if (V_BUT..V_BUT + thanh::BUT.len()).contains(&id) => {
            let b = thanh::BUT[id - V_BUT].1;
            if a.l.che_do == CheDo::Ve(b) {
                a.dat_che_do(CheDo::Xem);
            } else if matches!(a.l.che_do, CheDo::Ve(_)) {
                a.cam_but(b);
            } else if duoc_sua() {
                let a = app().unwrap();
                if b != But::Tay {
                    a.but = b;
                }
                a.dat_che_do(CheDo::Ve(b));
            }
        }
        HOAN_TAC => {
            a.bat_chu(false);
            a.dong_o_sua();
            a.l.bo_ve();
            match a.l.hoan_tac() {
                Ok(true) => {
                    a.sau_khi_sua(&[]);
                    a.nhan("Đã hoàn tác");
                }
                Ok(false) => a.nhan("Không còn bước nào để hoàn tác"),
                Err(e) => bao_loi(e),
            }
        }
        GHEP | TACH | XOAY_P | XOAY_T | LEN | XUONG | XOA => {
            a.bat_chu(false);
            thao_tac_trang(id);
        }
        COT => {
            a.hien_cot = !a.hien_cot;
            a.xep();
            a.nap_cot(&[]);
            a.cap_nhat();
        }
        KHUNG => {
            if a.kieu_khung == Khung::An {
                a.nap_soat();
            } else {
                a.doi_khung(Khung::An);
                unsafe { SetFocus(a.xem) };
            }
        }
        VUA_NGANG => {
            a.bat_chu(false);
            a.dong_o_sua();
            a.l.vua_ngang();
            a.cap_nhat();
        }
        X_EXCEL | X_WORD | X_TXT => xuat(id),
        X_LO => match a.l.trich_lo() {
            Ok(t) => {
                a.lo_tt = Some(t);
                a.nap_lo();
                a.doi_khung(Khung::Lo);
            }
            Err(e) => bao_loi(e),
        },
        X_KIEM => match a.l.kiem_gioi_han() {
            Ok(d) => {
                a.nap_kiem(&d);
                a.doi_khung(Khung::Kiem);
            }
            Err(e) => bao_loi(e),
        },
        L_GHI => ghi_lo(),
        CHEP => {
            let i = a.l.trang_dang_xem();
            match a.l.chu_trang(i) {
                Ok(s) => {
                    chep(&s);
                    a.nhan("Đã chép chữ của trang");
                }
                Err(e) => bao_loi(e),
            }
        }
        S_XN => {
            let c = doc_chu(a.soat[2]);
            a.l.xac_nhan(&c);
            a.nap_soat();
        }
        S_KE | R_KE => {
            a.bat_chu(false);
            a.l.soat_ke();
            a.nap_soat();
        }
        S_TD => {
            let c = doc_chu(a.soat[2]);
            let c = c.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            if !c.is_empty() {
                match a.l.them_tu_dien(&c) {
                    Ok(()) => a.nhan(&format!("Đã thêm \"{c}\" vào từ điển riêng")),
                    Err(e) => bao_loi(format!("{e:#}")),
                }
            }
        }
        _ if (S_C1..S_C1 + 3).contains(&id) => {
            if let Some((_, c)) = a.l.cach_doc().get(id - S_C1) {
                dat_chu(a.soat[2], c);
                unsafe { SetFocus(a.soat[2]) };
            }
        }
        _ => {}
    }
}

fn chep(s: &str) {
    let b = w(s.replace('\n', "\r\n"));
    unsafe {
        if OpenClipboard(app().map_or(null_mut(), |a| a.chinh)) == 0 {
            return;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, b.len() * 2);
        if !h.is_null() {
            std::ptr::copy_nonoverlapping(b.as_ptr(), GlobalLock(h) as *mut u16, b.len());
            GlobalUnlock(h);
            SetClipboardData(13, h); // CF_UNICODETEXT
        }
        CloseClipboard();
    }
}

/// Mục menu đang mở: chữ, biểu tượng, có đang bật không. App tự vẽ để có màu tối và biểu tượng.
type Muc = (String, Option<BieuTuong>, bool);
thread_local!(static MENU: std::cell::RefCell<Vec<Muc>> = const { std::cell::RefCell::new(vec![]) });

fn menu(id: usize) {
    let Some(a) = app() else { return };
    let ds: &[(usize, &str, Option<BieuTuong>)] = match id {
        R_TAB => &[
            (MO, "Mở…\tCtrl+O", Some(hinh::MO)), (LUU, "Lưu ra file mới…\tCtrl+S", Some(hinh::LUU)), (0, "", None), (GHEP, "Ghép thêm file…", Some(hinh::GHEP)), (TACH, "Tách trang đã chọn ra file mới…", Some(hinh::TACH)), (HANG_LOAT, "Xử lý hàng loạt…", Some(hinh::LOAT)), (0, "", None),
            (X_EXCEL, "Xuất Excel…", Some(hinh::EXCEL)), (X_WORD, "Xuất Word…", Some(hinh::WORD)), (X_TXT, "Xuất văn bản TXT…", Some(hinh::VAN_BAN)), (0, "", None),
            (TU_DIEN, "Từ điển riêng", Some(hinh::TU_DIEN)), (GIOI_THIEU, "Giới thiệu", Some(hinh::GIOI_THIEU)), (0, "", None), (DONG_TAB, "Đóng file\tCtrl+W", None), (THOAT, "Thoát\tAlt+F4", None),
        ],
        _ => &[
            (CHEP, "Chép chữ của trang\tCtrl+C", Some(hinh::CHEP)), (OCR_LAI, "OCR lại trang này", Some(hinh::OCR_LAI)), (VUA_NGANG, "Vừa bề ngang\tCtrl+0", Some(hinh::VUA_NGANG)), (0, "", None), (COT, "Cột ảnh trang\tF4", Some(hinh::COT)),
            (KHUNG, "Khung soát\tF9", Some(hinh::KHUNG)), (TU_DIEN, "Từ điển riêng", Some(hinh::TU_DIEN)), (0, "", None), (GIOI_THIEU, "Giới thiệu", Some(hinh::GIOI_THIEU)),
        ],
    };
    unsafe {
        let m = CreatePopupMenu();
        let i = MENUINFO { cbSize: std::mem::size_of::<MENUINFO>() as u32, fMask: MIM_BACKGROUND, hbrBack: a.co_nen, ..std::mem::zeroed() };
        SetMenuInfo(m, &i);
        let mut muc = vec![];
        for (n, (i, t, b)) in ds.iter().enumerate() {
            let mo = (a.l.tl.is_none() && !matches!(*i, 0 | MO | HANG_LOAT | TU_DIEN | GIOI_THIEU | THOAT)) || (*i == OCR_LAI && a.ocr.ban);
            let co = (*i == COT && a.hien_cot) || (*i == KHUNG && a.kieu_khung != Khung::An);
            AppendMenuW(m, MF_OWNERDRAW | if *i == 0 { MF_SEPARATOR } else if mo { MF_GRAYED } else { 0 }, *i, n as _);
            muc.push((t.to_string(), *b, co));
        }
        MENU.replace(muc);
        let mut p = POINT { x: 0, y: 0 };
        if id == R_TAB {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(a.r.tab[0], &mut r);
            p = POINT { x: r.left, y: r.bottom };
        } else {
            GetCursorPos(&mut p);
        }
        let (c, ct, xem) = (a.chinh, a.chu_thich, a.xem);
        // Chú thích của nút không được hiện đè lên menu
        SendMessageW(ct, TTM_ACTIVATE, 0, 0);
        TrackPopupMenu(m, TPM_LEFTALIGN | TPM_TOPALIGN, p.x, p.y, 0, c, null());
        SendMessageW(ct, TTM_ACTIVATE, 1, 0);
        // Khép menu thì phím mũi tên, PageDown lại cuộn trang
        if crate::nut::la_nut(GetFocus()) {
            SetFocus(xem);
        }
        DestroyMenu(m);
    }
}

fn do_muc(m: &mut MEASUREITEMSTRUCT) {
    let Some(a) = app() else { return };
    MENU.with_borrow(|v| {
        let Some((t, ..)) = v.get(m.itemData) else { return };
        m.itemHeight = a.px(if t.is_empty() { 9 } else { 30 }) as u32;
        m.itemWidth = (a.rong_chu(&t.replace('\t', "      "), a.font) + a.px(48)) as u32;
    });
}

unsafe fn ve_muc(d: &DRAWITEMSTRUCT) {
    let Some(a) = app() else { return };
    let Some((t, b, bat)) = MENU.with_borrow(|v| v.get(d.itemData).cloned()) else { return };
    let (m, p) = (hinh::mau(), |n| a.px(n));
    let mut r = d.rcItem;
    let (mo, re) = (d.itemState & ODS_GRAYED != 0, d.itemState & ODS_SELECTED != 0);
    let nen = if re && !mo { m.re } else { m.nen };
    to_o(d.hDC, r, nen);
    if t.is_empty() {
        let y = (r.top + r.bottom) / 2;
        return to_o(d.hDC, RECT { left: r.left + p(8), top: y, right: r.right - p(8), bottom: y + 1 }, m.vien);
    }
    let co = p(28);
    let mut o = hinh::Bang::moi(co, co, nen);
    if bat {
        o.khung([0.5, 0.5, co as f32 - 0.5, co as f32 - 0.5], p(4) as f32, Some(m.bat), None);
    }
    if let Some(b) = b {
        o.bieu_tuong(b, p(5) as f32, p(5) as f32, p(18) as f32, mo);
    }
    crate::nut::dan_bang(d.hDC, r.left + p(3), (r.top + r.bottom - co) / 2, &o);
    let cu = SelectObject(d.hDC, a.font);
    SetBkMode(d.hDC, TRANSPARENT as _);
    r.left += p(39);
    r.right -= p(14);
    let (chu, tat) = t.split_once('\t').unwrap_or((&t, ""));
    for (s, mau, can) in [(chu, m.chu, DT_LEFT), (tat, m.mo, DT_RIGHT)] {
        SetTextColor(d.hDC, crate::nut::mau_gdi(if mo { m.tat } else { mau }));
        DrawTextW(d.hDC, w(s).as_ptr(), -1, &mut r, can | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    }
    SelectObject(d.hDC, cu);
}

/// Phím tắt chung. Trả về true nếu đã xử lý.
fn phim(m: &MSG) -> bool {
    let Some(a) = app() else { return false };
    if m.hwnd != a.chinh && unsafe { IsChild(a.chinh, m.hwnd) } == 0 {
        return false;
    }
    let (ctrl, k) = (phim_giu(VK_CONTROL), m.wParam as u16);
    let trong_sua = !a.sua.is_null() && m.hwnd == a.sua;
    // Danh sách đang thả xuống tự xử lý phím của nó
    let o_chon = [a.k.font.0, a.k.co.0, a.k.day.0].into_iter().find(|h| *h == m.hwnd || unsafe { IsChild(*h, m.hwnd) } != 0);
    if o_chon.is_some_and(|h| unsafe { SendMessageW(h, CB_GETDROPPEDSTATE, 0, 0) } != 0) {
        return false;
    }
    let trong_o = trong_sua || o_chon.is_some() || m.hwnd == a.tim || m.hwnd == a.soat[2] || m.hwnd == a.tn[2] || m.hwnd == a.van || a.lo.contains(&m.hwnd);
    if m.message == WM_SYSKEYDOWN {
        // Alt + chữ cái: lệnh hay dùng, hoặc mở tab
        let id = match k as u8 {
            b'M' => MO, b'L' => LUU, b'O' => OCR, b'H' => TO_SANG, b'V' => VE, b'F' => R_TAB, b'S' => R_TAB + 2, b'T' => R_TAB + 3, b'X' | b'C' => R_TAB + 4,
            _ => return false,
        };
        lenh(id);
        return true;
    }
    match k {
        _ if ctrl && !phim_giu(VK_MENU) => {
            match k as u8 {
                b'O' => lenh(MO),
                b'S' => lenh(LUU),
                b'F' => unsafe {
                    SetFocus(a.tim);
                    SendMessageW(a.tim, EM_SETSEL, 0, -1);
                },
                b'Z' if !trong_o => lenh(HOAN_TAC),
                b'0' => lenh(VUA_NGANG),
                b'6' => lenh(XEM_CHU),
                b'W' => lenh(DONG_TAB),
                b'A' if m.hwnd == a.van => unsafe {
                    SendMessageW(a.van, EM_SETSEL, 0, -1);
                },
                b'C' if !trong_o => lenh(CHEP),
                _ => match k {
                    VK_OEM_PLUS | VK_ADD => phong(1.2),
                    VK_OEM_MINUS | VK_SUBTRACT => phong(1.0 / 1.2),
                    VK_RETURN if trong_sua => a.xong_o_sua(),
                    VK_F1 => lenh(R_GAP),
                    VK_TAB => {
                        let n = a.t.cat.len();
                        a.toi_tab((a.t.dang + if phim_giu(VK_SHIFT) { n - 1 } else { 1 }) % n);
                    }
                    VK_HOME if !trong_o => cuon(i32::MIN / 2, 0),
                    VK_END if !trong_o => cuon(i32::MAX / 2, 0),
                    _ => return false,
                },
            }
            true
        }
        VK_F8 => {
            lenh(S_KE);
            true
        }
        VK_F4 => {
            lenh(COT);
            true
        }
        VK_F9 => {
            lenh(KHUNG);
            true
        }
        VK_F3 => {
            tim();
            true
        }
        VK_ESCAPE => {
            if trong_sua {
                a.dong_o_sua();
                unsafe { SetFocus(a.xem) };
            } else if a.phu.ban {
                a.phu.huy();
            } else if a.ocr.ban {
                a.ocr.huy();
                a.nhan("Đang hủy…");
            } else if a.l.dang_ve() {
                a.l.bo_ve();
                ve_lai(a.xem);
            } else if a.xem_chu {
                a.bat_chu(false);
            } else if a.l.che_do != CheDo::Xem {
                a.dat_che_do(CheDo::Xem);
                a.l.keo = None;
                a.keo = None;
                ve_lai(a.xem);
            } else {
                unsafe { SetFocus(a.xem) };
            }
            true
        }
        VK_RETURN if trong_sua && a.l.che_do != CheDo::SuaDoan => {
            a.xong_o_sua();
            true
        }
        VK_RETURN if m.hwnd == a.tim => {
            tim();
            true
        }
        VK_RETURN if m.hwnd == a.tn[2] => {
            a.tim_nhieu();
            true
        }
        VK_RETURN if m.hwnd == a.soat[2] => {
            lenh(S_XN);
            true
        }
        VK_RETURN if o_chon == Some(a.k.co.0) => {
            a.nhan_co(true);
            true
        }
        VK_RETURN if crate::nut::la_nut(m.hwnd) || a.lo.contains(&m.hwnd) => {
            unsafe { SendMessageW(m.hwnd, BM_CLICK, 0, 0) };
            true
        }
        VK_TAB => {
            // Đi vòng qua các control đang hiện
            unsafe {
                let h = GetNextDlgTabItem(a.chinh, m.hwnd, phim_giu(VK_SHIFT) as i32);
                if !h.is_null() {
                    SetFocus(h);
                    if h == a.tim || h == a.soat[2] || h == a.tn[2] || a.lo.contains(&h) {
                        SendMessageW(h, EM_SETSEL, 0, -1);
                    }
                }
            }
            true
        }
        _ if trong_o || m.hwnd == a.ds || m.hwnd == a.kiem || m.hwnd == a.tn[5] || m.hwnd == a.h.o[5] => false,
        VK_NEXT | VK_SPACE if m.hwnd == a.xem || k == VK_NEXT => {
            cuon(a.l.vh * 9 / 10, 0);
            true
        }
        VK_PRIOR => {
            cuon(-a.l.vh * 9 / 10, 0);
            true
        }
        VK_DOWN => {
            cuon(a.px(60), 0);
            true
        }
        VK_UP => {
            cuon(-a.px(60), 0);
            true
        }
        VK_LEFT => {
            cuon(0, -a.px(60));
            true
        }
        VK_RIGHT => {
            cuon(0, a.px(60));
            true
        }
        _ => false,
    }
}

fn cuon(doc: i32, ngang: i32) {
    let Some(a) = app() else { return };
    if !a.sua.is_null() {
        a.dong_o_sua();
    }
    a.l.cy = a.l.cy.saturating_add(doc);
    a.l.cx = a.l.cx.saturating_add(ngang);
    a.thanh_cuon();
    a.trang_thai();
    ve_lai(a.xem);
}

fn phong(k: f32) {
    let Some(a) = app() else { return };
    a.bat_chu(false);
    a.dong_o_sua();
    let (x, y) = (a.l.vw / 2, a.l.vh / 2);
    a.l.phong(a.l.zoom * k, x, y);
    a.cap_nhat();
}

// ---- Thủ tục cửa sổ ----

unsafe extern "system" fn tt_chinh(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_SIZE => {
            crate::nut::doi_hinh(a.r.cua[1], if IsZoomed(h) != 0 { hinh::CS_LAI } else { hinh::CS_PHONG });
            a.xep();
            a.cap_nhat();
        }
        WM_NCCALCSIZE => return a.tinh_khung(h, wp, lp),
        WM_NCHITTEST => return a.cham(h, wp, lp),
        // -1: đừng vẽ thanh tiêu đề của Windows đè lên thanh của app
        WM_NCACTIVATE => return DefWindowProcW(h, m, wp, -1),
        WM_ACTIVATE => {
            a.ve_lai_tieu_de();
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_ERASEBKGND => {
            let (r, c) = vung(h);
            FillRect(wp as HDC, &RECT { left: 0, top: 0, right: r, bottom: c }, a.co_nen);
            return 1;
        }
        WM_GETMINMAXINFO => {
            let i = &mut *(lp as *mut MINMAXINFO);
            i.ptMinTrackSize = POINT { x: a.px(720), y: a.px(440) };
        }
        WM_DPICHANGED => {
            a.dpi = (wp & 0xFFFF) as i32;
            a.dat_font();
            let r = &*(lp as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_COMMAND => {
            let (id, ma) = (wp & 0xFFFF, (wp >> 16 & 0xFFFF) as u32);
            if (F_FONT..F_BUT + 6).contains(&id) {
                a.lenh_thanh(id, ma);
            } else if id == DS_TRANG {
                if ma == LBN_SELCHANGE {
                    let i = SendMessageW(a.ds, LB_GETCARETINDEX, 0, 0);
                    if i >= 0 {
                        a.l.toi_trang(i as usize);
                        if a.xem_chu {
                            a.van_toi(i as usize);
                        }
                        a.thanh_cuon();
                        a.trang_thai();
                        ve_lai(a.xem);
                    }
                }
            } else if id == TIM {
                if matches!(ma, EN_SETFOCUS | EN_KILLFOCUS) {
                    a.ve_lai_tieu_de();
                }
            } else if id != 0 && ma <= 1 {
                // Bấm nút bằng chuột thì trả con trỏ phím về trang; bấm bằng phím thì để yên trên nút
                let co = GetFocus();
                if crate::nut::la_nut(co) && [a.chinh, a.ruy].contains(&GetParent(co)) && !phim_giu(VK_SPACE) && !phim_giu(VK_RETURN) {
                    a.ve_cho_sua();
                }
                lenh(id);
            }
        }
        WM_DROPFILES => {
            let d = wp as HDROP;
            let mut b = vec![0u16; 32768];
            for i in 0..DragQueryFileW(d, u32::MAX, null_mut(), 0) {
                DragQueryFileW(d, i, b.as_mut_ptr(), b.len() as u32);
                // Mở sau khi trả lời Explorer, để hộp thoại không làm treo thao tác kéo thả
                let p = Box::new(PathBuf::from(chuoi(&b)));
                PostMessageW(h, TIN_MO, 0, Box::into_raw(p) as LPARAM);
            }
            DragFinish(d);
        }
        TIN_MO => {
            let p = Box::from_raw(lp as *mut PathBuf);
            mo_tep(&p);
        }
        TIN_OCR => a.nhan_tin(),
        TIN_NEN => a.nhan_nen(),
        TIN_PHU => nhan_tin_phu(),
        TIN_KQ_TIM => mo_kq_tim(wp),
        TIN_MO_HANG => {
            if let Some(p) = a.tep_hang(wp) {
                mo_tep(&p);
            }
        }
        WM_DRAWITEM => {
            let d = &*(lp as *const DRAWITEMSTRUCT);
            if d.CtlType == ODT_MENU {
                ve_muc(d);
                return 1;
            }
            let nen = if [a.chinh, a.ruy].contains(&GetParent(d.hwndItem)) { hinh::mau().nen } else { hinh::mau().khung };
            if !crate::nut::ve(d, nen, a.dpi, a.font, a.font_dam) && d.CtlID as usize == DS_TRANG {
                ve_muc_cot(d);
            }
        }
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            a.ve_nen(dc);
            EndPaint(h, &p);
        }
        WM_CTLCOLORSTATIC if lp == a.van as LPARAM => return a.mau_o(wp as HDC),
        WM_CTLCOLORSTATIC => {
            SetBkMode(wp as HDC, TRANSPARENT as _);
            SetTextColor(wp as HDC, crate::nut::mau_gdi(hinh::mau().chu));
            return a.co_nen as LRESULT;
        }
        WM_CTLCOLOREDIT => return a.mau_o(wp as HDC),
        WM_CTLCOLORLISTBOX if lp == a.ds as LPARAM => return a.co_khung as LRESULT,
        // Bấm vào khung quanh ô tìm cũng là bấm vào ô tìm
        WM_LBUTTONDOWN => {
            let (x, y) = vi_tri(lp);
            if PtInRect(&a.o_tim, POINT { x, y }) != 0 {
                SetFocus(a.tim);
            }
        }
        WM_MEASUREITEM => {
            let i = &mut *(lp as *mut MEASUREITEMSTRUCT);
            if i.CtlType == ODT_MENU {
                do_muc(i);
            } else {
                i.itemHeight = a.px(150) as u32;
            }
        }
        WM_SETFOCUS => {
            SetFocus(if a.xem_chu { a.van } else { a.xem });
        }
        WM_CLOSE => {
            if duoc_thoat() {
                if let Some(a) = app() {
                    a.ocr.huy();
                    a.phu.huy();
                }
                DestroyWindow(h);
            }
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    if m == WM_DRAWITEM || m == WM_MEASUREITEM { 1 } else { 0 }
}

/// Vẽ mảng điểm ảnh BGRA lên màn hình.
unsafe fn ve_anh(dc: HDC, x: i32, y: i32, rw: i32, rh: i32, w: i32, h: i32, d: &[u8]) {
    let mut b: BITMAPINFO = std::mem::zeroed();
    b.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
    SetStretchBltMode(dc, HALFTONE);
    StretchDIBits(dc, x, y, rw, rh, 0, 0, w, h, d.as_ptr() as _, &b, DIB_RGB_COLORS, SRCCOPY);
}

unsafe fn ve_muc_cot(d: &DRAWITEMSTRUCT) {
    let Some(a) = app() else { return };
    let i = d.itemID as usize;
    if i >= a.l.trang.len() {
        return;
    }
    let chon = d.itemState & ODS_SELECTED != 0;
    let (rw, rh) = (d.rcItem.right - d.rcItem.left, d.rcItem.bottom - d.rcItem.top);
    let mut b = hinh::Bang::moi(rw, rh, hinh::mau().khung);
    if chon {
        let k = a.dpi as f32 / 96.0;
        b.khung([5.0 * k, 2.0 * k, rw as f32 - 5.0 * k, rh as f32 - 2.0 * k], 7.0 * k, Some(hinh::mau().bat), Some((hinh::mau().nhan, 1.5 * k)));
    }
    crate::nut::dan_bang(d.hDC, d.rcItem.left, d.rcItem.top, &b);
    // Trang quá dài thì thu nhỏ theo chiều cao ô
    let t = &a.l.trang[i];
    let rong = (a.px(84) as f32).min(a.px(118) as f32 * t.rong / t.cao) as u32;
    let giua = (d.rcItem.left + d.rcItem.right) / 2;
    if let Some((w, h, b)) = a.l.anh_nho(i, rong.max(8)) {
        ve_anh(d.hDC, giua - w as i32 / 2, d.rcItem.top + a.px(7), w as i32, h as i32, w as i32, h as i32, b);
        let (x, y) = (giua - w as i32 / 2, d.rcItem.top + a.px(7));
        FrameRect(d.hDC, &RECT { left: x - 1, top: y - 1, right: x + w as i32 + 1, bottom: y + h as i32 + 1 }, a.co_vien);
    }
    let mut r = d.rcItem;
    r.top = r.bottom - a.px(23);
    SetBkMode(d.hDC, TRANSPARENT as _);
    SetTextColor(d.hDC, crate::nut::mau_gdi(if chon { hinh::mau().nhan } else { hinh::mau().chu }));
    DrawTextW(d.hDC, w((i + 1).to_string()).as_ptr(), -1, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
}

unsafe extern "system" fn tt_xem(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_SIZE => {
            let (x, y) = vung(h);
            // Giữ nguyên trang đang xem khi đổi cỡ cửa sổ
            (a.l.vw, a.l.vh) = (x, y);
            if a.l.vua && x > 0 && a.sua.is_null() {
                a.l.vua_ngang();
            }
            a.thanh_cuon();
            ve_lai(h);
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let (x, y) = (a.l.vw, a.l.vh);
            if x > 0 && y > 0 {
                if a.l.tl.is_some() {
                    let d = a.l.ve();
                    ve_anh(dc, 0, 0, x, y, x, y, d);
                } else {
                    crate::nut::ve_trang_dau(dc, x, y, a.dpi, a.font, a.font_dam);
                }
            }
            EndPaint(h, &p);
        }
        WM_VSCROLL | WM_HSCROLL => {
            let doc = m == WM_VSCROLL;
            let trang = if doc { a.l.vh } else { a.l.vw } * 9 / 10;
            let d = match (wp & 0xFFFF) as i32 {
                SB_LINEUP => -a.px(60),
                SB_LINEDOWN => a.px(60),
                SB_PAGEUP => -trang,
                SB_PAGEDOWN => trang,
                SB_THUMBTRACK | SB_THUMBPOSITION => {
                    let mut s = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..std::mem::zeroed() };
                    GetScrollInfo(h, if doc { SB_VERT } else { SB_HORZ }, &mut s);
                    s.nTrackPos - if doc { a.l.cy } else { a.l.cx }
                }
                _ => return 0,
            };
            if doc { cuon(d, 0) } else { cuon(0, d) }
        }
        WM_MOUSEWHEEL => {
            let d = (wp >> 16) as i16 as i32;
            if wp & MK_CONTROL != 0 {
                let mut p = POINT { x: vi_tri(lp).0, y: vi_tri(lp).1 };
                ScreenToClient(h, &mut p);
                a.dong_o_sua();
                a.l.phong(a.l.zoom * if d > 0 { 1.15 } else { 1.0 / 1.15 }, p.x, p.y);
                a.cap_nhat();
            } else if wp & MK_SHIFT != 0 {
                cuon(0, -d * a.px(90) / 120);
            } else {
                cuon(-d * a.px(90) / 120, 0);
            }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = vi_tri(lp);
            if !a.sua.is_null() {
                a.xong_o_sua();
                return 0;
            }
            SetFocus(h);
            if a.l.tl.is_none() {
                PostMessageW(a.chinh, WM_COMMAND, MO, 0);
                return 0;
            }
            let Some((i, px, py)) = a.l.diem(x, y) else { return 0 };
            match a.l.che_do {
                CheDo::Xem => {
                    if let Some(k) = a.l.muc_tai(i, px, py) {
                        a.l.soat = Some((i, k));
                        a.nap_soat();
                    }
                }
                CheDo::ThemAnh | CheDo::Che | CheDo::XoaVung => {
                    a.keo = Some((i, px, py));
                    SetCapture(h);
                }
                CheDo::Ve(But::Tay) => {
                    SetCapture(h);
                    a.tay(x, y);
                }
                CheDo::To | CheDo::Ve(_) => match a.l.bat_ve(i, px, py) {
                    Ok(()) => {
                        SetCapture(h);
                        ve_lai(h);
                    }
                    Err(e) => bao_loi(format!("{e:#}")),
                },
                _ => match a.l.bat_dau_sua(i, px, py) {
                    Ok(Some((c, hop))) => a.mo_o_sua(i, &c, hop),
                    Ok(None) => a.nhan("Chỗ này không có chữ sửa được"),
                    Err(e) => bao_loi(e),
                },
            }
        }
        WM_MOUSEMOVE => {
            let (x, y) = vi_tri(lp);
            if a.l.dang_ve() {
                a.l.keo_ve(x, y, phim_giu(VK_SHIFT));
                ve_lai(h);
            } else if a.l.che_do == CheDo::Ve(But::Tay) && GetCapture() == h {
                a.tay(x, y);
            } else if let Some((i, x0, y0)) = a.keo {
                let (px, py) = a.l.diem_trong(i, x, y);
                a.l.keo = Some((i, [x0.min(px), y0.min(py), x0.max(px), y0.max(py)]));
                ve_lai(h);
            }
        }
        WM_LBUTTONUP if a.l.dang_ve() => {
            let r = a.l.xong_ve();
            ReleaseCapture();
            match r {
                Ok(_) => a.cap_nhat(),
                Err(e) => bao_loi(format!("{e:#}")),
            }
        }
        // Mất chuột giữa chừng, ví dụ do hộp thoại hiện lên: bỏ nét dở
        WM_CAPTURECHANGED => {
            a.l.bo_ve();
            a.keo = None;
            a.l.keo = None;
            ve_lai(h);
        }
        WM_COMMAND if lp == a.sua as LPARAM && !a.sua.is_null() => {
            if (wp >> 16) as u32 == EN_CHANGE {
                a.co_o_sua();
            }
        }
        WM_CTLCOLOREDIT => {
            let (chu, nen) = a.mau_o_sua();
            SetTextColor(wp as HDC, crate::nut::mau_gdi(chu));
            SetBkColor(wp as HDC, crate::nut::mau_gdi(nen));
            SetDCBrushColor(wp as HDC, crate::nut::mau_gdi(nen));
            return GetStockObject(DC_BRUSH) as LRESULT;
        }
        WM_LBUTTONUP => {
            // Tẩy xong, hoặc Esc đã bỏ nét giữa chừng: phải nhả chuột, không thì mọi cú bấm sau vẫn về trang
            if a.keo.is_none() && GetCapture() == h {
                ReleaseCapture();
                return 0;
            }
            if a.keo.take().is_some() {
                let hop = a.l.keo.take();
                ReleaseCapture();
                let Some((i, hop)) = hop else { return 0 };
                ve_lai(h);
                if hop[2] - hop[0] < 4.0 || hop[3] - hop[1] < 4.0 {
                    return 0;
                }
                if a.l.che_do == CheDo::XoaVung {
                    let co_chu = a.l.trang[i].kq.is_some();
                    SetCursor(LoadCursorW(null_mut(), IDC_WAIT));
                    match a.l.xoa_vung(i, hop) {
                        Ok(con) => {
                            a.sau_khi_sua(&[]);
                            a.nhan(if co_chu || a.l.trang[i].ocr { "Đã xóa hẳn vùng đã chọn. Bấm Lưu để ghi ra file mới; file gốc vẫn còn thông tin này" } else { "Đã xóa hẳn vùng đã chọn. Bấm Lưu để ghi ra file mới; muốn tìm được chữ thì OCR trang này" });
                            if !con.is_empty() {
                                let ds = con.iter().take(8).map(|(c, n)| format!("- {}: {n} chỗ", c.chars().take(60).collect::<String>())).collect::<Vec<_>>().join("\n");
                                hop_bao(&format!("Chữ vừa xóa vẫn còn ở chỗ khác trong file:\n\n{ds}\n\nDùng ô Tìm (Ctrl+F) để tới từng chỗ và xóa tiếp nếu cần."), MB_OK | MB_ICONWARNING);
                            }
                        }
                        Err(e) => bao_loi(format!("{e:#}")),
                    }
                    return 0;
                }
                let r = if a.l.che_do == CheDo::Che {
                    a.l.che(i, hop)
                } else {
                    let Some(p) = chon_mo(LOC_ANH, false).into_iter().next() else { return 0 };
                    app().unwrap().l.them_anh(i, &p, hop).map(|_| false)
                };
                let a = app().unwrap();
                match r {
                    Ok(false) => a.sau_khi_sua(&[]),
                    Ok(true) => {
                        a.sau_khi_sua(&[]);
                        a.nhan("Có dòng chữ chỉ bị che một phần, vẫn tìm và chép ra được. Dùng Sửa một dòng để xóa hẳn.");
                    }
                    Err(e) => bao_loi(format!("{e:#}")),
                }
            }
        }
        WM_RBUTTONUP => menu(0),
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            let c = match a.l.che_do {
                CheDo::Xem if a.l.tl.is_none() => IDC_HAND,
                CheDo::Xem => IDC_ARROW,
                CheDo::ThemAnh | CheDo::Che | CheDo::XoaVung | CheDo::Ve(_) => IDC_CROSS,
                _ => IDC_IBEAM,
            };
            SetCursor(LoadCursorW(null_mut(), c));
            return 1;
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

unsafe extern "system" fn tt_khung(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_COMMAND | WM_DRAWITEM => return SendMessageW(a.chinh, m, wp, lp),
        WM_CTLCOLOREDIT => return a.mau_o(wp as HDC),
        WM_ERASEBKGND => {
            let (r, c) = vung(h);
            FillRect(wp as HDC, &RECT { left: 0, top: 0, right: r, bottom: c }, a.co_khung);
            return 1;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            SetBkMode(wp as HDC, TRANSPARENT as _);
            SetTextColor(wp as HDC, crate::nut::mau_gdi(hinh::mau().chu));
            return a.co_khung as LRESULT;
        }
        WM_NOTIFY => {
            let n = &*(lp as *const NMHDR);
            if matches!(n.idFrom, T_DS | H_DS) && n.code == LVN_ITEMACTIVATE {
                let i = (*(lp as *const NMITEMACTIVATE)).iItem;
                if i >= 0 {
                    // Mở sau khi danh sách xử lý xong cú bấm, vì có thể hiện hộp thoại
                    PostMessageW(a.chinh, if n.idFrom == T_DS { TIN_KQ_TIM } else { TIN_MO_HANG }, i as WPARAM, 0);
                }
            }
        }
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let (r, c) = vung(h);
            FillRect(dc, &RECT { left: 0, top: 0, right: 1, bottom: c }, a.co_vien);
            let ten = match a.kieu_khung {
                Khung::Soat => "Soát chữ",
                Khung::Lo => "Thông tin lô",
                Khung::Kiem => "So với giới hạn",
                Khung::Tim => "Tìm trong nhiều file",
                Khung::Hang => "Xử lý hàng loạt",
                Khung::An => "",
            };
            let mut o = RECT { left: a.px(12), top: a.px(6), right: r - a.px(40), bottom: a.px(32) };
            let cu = SelectObject(dc, a.font_dam);
            SetBkMode(dc, TRANSPARENT as _);
            SetTextColor(dc, crate::nut::mau_gdi(hinh::mau().chu));
            DrawTextW(dc, w(ten).as_ptr(), -1, &mut o, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            SelectObject(dc, cu);
            for o in [a.soat[2], a.tn[2]].into_iter().chain((0..5).map(|i| a.lo[i * 3 + 1])).filter(|o| IsWindowVisible(*o) != 0) {
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(o, &mut r);
                MapWindowPoints(null_mut(), h, &mut r as *mut _ as *mut POINT, 2);
                let (lx, ly) = (a.px(8), a.px(5));
                let mut b = hinh::Bang::moi(r.right - r.left + 2 * lx, r.bottom - r.top + 2 * ly, hinh::mau().khung);
                b.khung([0.5, 0.5, b.w as f32 - 0.5, b.h as f32 - 0.5], a.px(4) as f32, Some(hinh::mau().o), Some((hinh::mau().vien_o, a.dpi as f32 / 96.0)));
                crate::nut::dan_bang(dc, r.left - lx, r.top - ly, &b);
            }
            if a.kieu_khung == Khung::Soat {
                // Ảnh gốc của từ đang soát, đặt ngay trên ô chữ
                let (rw, rh) = (r - a.px(24), a.px(88));
                if let Some((w, c, d)) = a.l.anh_soat(rw, rh) {
                    ve_anh(dc, a.px(12), a.px(DAU_KHUNG + 60), w, c, w, c, &d);
                }
            }
            EndPaint(h, &p);
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}
