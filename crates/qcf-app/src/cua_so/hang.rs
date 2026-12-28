//! Khung xử lý hàng loạt, và chế độ xem cả tài liệu dưới dạng chữ.
use super::*;
use crate::doc_nen::ViecHang;

/// Một file trong danh sách xử lý hàng loạt.
pub(super) struct Muc {
    tep: PathBuf,
    ra: Option<PathBuf>,
}

/// Phần của khung: 0 lời dẫn, 1 thêm file, 2 bỏ khỏi danh sách, 3 nơi lưu, 4 chọn nơi lưu, 5 danh sách, 6 bắt đầu.
#[derive(Default)]
pub(super) struct Hang {
    pub o: Vec<HWND>,
    ds: Vec<Muc>,
    ra: Option<PathBuf>,
    /// Đang chạy: vị trí trong `ds` của từng file đã giao cho luồng OCR.
    pub chay: Option<Vec<usize>>,
}

impl App {
    pub(super) fn dung_hang(&mut self) {
        let k = self.khung;
        self.h.o = vec![
            self.tao("STATIC", "Chọn các file quét. App đọc chữ rồi lưu từng file thành PDF mới có đuôi _ocr, file gốc giữ nguyên.", SS_NOPREFIX, 0, k, 0),
            self.nut_chu(k, H_THEM, "Thêm file…", 0, Dang2::Thuong, None),
            self.nut_chu(k, H_BO, "Bỏ khỏi danh sách", 0, Dang2::Thuong, None),
            self.tao("STATIC", "Lưu cạnh file gốc", SS_NOPREFIX | SS_PATHELLIPSIS, 0, k, 0),
            self.nut_chu(k, H_NOI, "Nơi lưu…", 0, Dang2::Thuong, None),
            self.tao("SysListView32", "", WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_SHOWSELALWAYS, 0, k, H_DS),
            self.nut_chu(k, H_CHAY, "Bắt đầu", 0, Dang2::Chinh, None),
        ];
        self.dat_cot(self.h.o[5], &[("File", 150), ("Trạng thái", 205)]);
        self.dong_bo_hang();
    }

    /// Cột trạng thái rộng hết danh sách, để không hở phần tiêu đề mà Windows luôn vẽ màu trắng.
    pub(super) fn co_cot_hang(&self) {
        let ds = self.h.o[5];
        unsafe {
            let dau = SendMessageW(ds, LVM_GETCOLUMNWIDTH, 0, 0) as i32;
            SendMessageW(ds, LVM_SETCOLUMNWIDTH, 1, (vung(ds).0 - dau).max(self.px(120)) as LPARAM);
        }
    }

    pub(super) fn dong_bo_hang(&self) {
        self.co_cot_hang();
        let chay = self.h.chay.is_some();
        dat_chu(self.h.o[6], if chay { "Dừng" } else { "Bắt đầu" });
        for i in [1, 2, 4] {
            unsafe { EnableWindow(self.h.o[i], !chay as i32) };
        }
        unsafe { EnableWindow(self.h.o[6], (chay || self.h.ds.iter().any(|m| m.ra.is_none())) as i32) };
        ve_lai(self.h.o[6]);
    }

    fn dat_trang_thai(&self, i: usize, s: &str) {
        let mut t = w(s);
        unsafe {
            let it = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, iSubItem: 1, pszText: t.as_mut_ptr(), ..std::mem::zeroed() };
            SendMessageW(self.h.o[5], LVM_SETITEMW, 0, &it as *const _ as LPARAM);
            SendMessageW(self.h.o[5], LVM_ENSUREVISIBLE, i, 0);
        }
    }

    fn them_hang_loat(&mut self, ds: Vec<PathBuf>) {
        for p in ds {
            if self.h.ds.iter().any(|m| crate::loi::cung_tep(&m.tep, &p)) {
                continue;
            }
            let ten = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            self.them_hang(self.h.o[5], self.h.ds.len(), &[&ten, "Chờ"]);
            self.h.ds.push(Muc { tep: p, ra: None });
        }
        self.dong_bo_hang();
    }

    fn bo_hang(&mut self) {
        unsafe {
            // Xóa từ dưới lên để số thứ tự phía trên không đổi
            for i in (0..self.h.ds.len()).rev() {
                if SendMessageW(self.h.o[5], LVM_GETITEMSTATE, i, LVIS_SELECTED as LPARAM) as u32 & LVIS_SELECTED != 0 {
                    SendMessageW(self.h.o[5], LVM_DELETEITEM, i, 0);
                    self.h.ds.remove(i);
                }
            }
        }
        self.dong_bo_hang();
    }

    fn chay_hang(&mut self) {
        if self.h.chay.is_some() {
            self.ocr.huy();
            return self.nhan("Đang dừng…");
        }
        if self.ocr.ban {
            return self.nhan("Đang OCR file khác, hãy đợi xong hoặc bấm Hủy trước");
        }
        let vt: Vec<usize> = (0..self.h.ds.len()).filter(|i| self.h.ds[*i].ra.is_none()).collect();
        if vt.is_empty() {
            return;
        }
        vt.iter().for_each(|i| self.dat_trang_thai(*i, "Chờ"));
        self.ocr.chay_hang(ViecHang { ds: vt.iter().map(|i| self.h.ds[*i].tep.clone()).collect(), ra: self.h.ra.clone(), td_tep: self.l.td_tep.clone() });
        self.ocr_so = 0;
        self.h.chay = Some(vt);
        self.dong_bo_hang();
        self.cap_nhat();
    }

    /// Luồng OCR báo tin về file thứ `n` đã giao.
    pub(super) fn tin_hang(&mut self, n: usize, s: &str, ra: Option<PathBuf>) {
        let Some(i) = self.h.chay.as_ref().and_then(|v| v.get(n).copied()) else { return };
        self.dat_trang_thai(i, s);
        if ra.is_some() {
            self.h.ds[i].ra = ra;
        }
    }

    pub(super) fn het_hang(&mut self, so: usize, huy: bool) {
        let tong = self.h.chay.take().map_or(0, |v| v.len());
        self.nhan(&format!("{} {so}/{tong} file. Bấm đúp vào file đã xong để mở", if huy { "Đã dừng, đã lưu" } else { "Xử lý hàng loạt xong, đã lưu" }));
        self.dong_bo_hang();
        self.cap_nhat();
    }

    /// Mở kết quả của hàng `n`; chưa xong thì mở file gốc.
    pub(super) fn tep_hang(&self, n: usize) -> Option<PathBuf> {
        self.h.ds.get(n).map(|m| m.ra.clone().unwrap_or_else(|| m.tep.clone()))
    }

    // ---- Xem dạng chữ ----

    pub(super) fn bat_chu(&mut self, co: bool) {
        if co == self.xem_chu {
            return;
        }
        self.dat_che_do(CheDo::Xem);
        self.xem_chu = co;
        if co {
            self.nap_van();
            self.van_toi(self.l.trang_dang_xem());
        }
        self.xep();
        self.cap_nhat();
        unsafe { SetFocus(if co { self.van } else { self.xem }) };
        self.nhan(if co { "Đang xem dạng chữ, chỉ để đọc và chép. Bấm Esc để về trang" } else { "" });
    }

    pub(super) fn nap_van(&mut self) {
        unsafe { SetCursor(LoadCursorW(null_mut(), IDC_WAIT)) };
        let s = match self.l.toan_van() {
            Ok(s) => s,
            Err(e) => format!("Không lấy được chữ: {e:#}"),
        };
        dat_chu(self.van, &s.replace('\n', "\r\n"));
        unsafe { SetCursor(LoadCursorW(null_mut(), IDC_ARROW)) };
    }

    /// Cuộn tới đầu trang `i` trong khung chữ.
    pub(super) fn van_toi(&self, i: usize) {
        let s: Vec<u16> = doc_chu(self.van).encode_utf16().collect();
        let k: Vec<u16> = crate::loi::dau_trang(i).encode_utf16().collect();
        let Some(vt) = s.windows(k.len()).position(|v| v == k) else { return };
        unsafe {
            let dong = SendMessageW(self.van, EM_LINEFROMCHAR, vt, 0) - SendMessageW(self.van, EM_GETFIRSTVISIBLELINE, 0, 0);
            SendMessageW(self.van, EM_LINESCROLL, 0, dong);
        }
    }
}

pub(super) fn lenh_hang(id: usize) {
    let Some(a) = app() else { return };
    match id {
        H_THEM => {
            let ds = chon_mo(LOC_MO, true);
            if let Some(a) = app() {
                a.them_hang_loat(ds);
            }
        }
        H_BO => a.bo_hang(),
        H_NOI => {
            if let Some(p) = chon_thu_muc("Chọn thư mục để lưu các file đã đọc chữ") {
                let a = app().unwrap();
                dat_chu(a.h.o[3], &format!("Lưu vào {}", p.display()));
                a.h.ra = Some(p);
            }
        }
        H_CHAY => a.chay_hang(),
        _ => {}
    }
}
