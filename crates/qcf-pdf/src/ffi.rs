//! Khai báo các hàm PDFium cần dùng, nạp động lúc chạy.
#![allow(non_snake_case, clippy::too_many_arguments, clippy::type_complexity)]
use std::os::raw::{c_char, c_int, c_uint, c_ulong, c_void};
pub type P = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MaTran {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

#[repr(C)]
pub struct GhiTep {
    pub version: c_int,
    pub ghi: extern "C" fn(*mut GhiTep, *const c_void, c_ulong) -> c_int,
    pub ra: *mut Vec<u8>,
}

/// Nguồn dữ liệu trong bộ nhớ cho PDFium đọc ảnh JPEG.
#[repr(C)]
pub struct DocTep {
    pub dai: c_ulong,
    pub doc: extern "C" fn(*mut c_void, c_ulong, *mut u8, c_ulong) -> c_int,
    pub nguon: *const Vec<u8>,
}

macro_rules! ham {
    ($($ten:ident($($k:ty),*) $(-> $r:ty)?;)*) => {
        pub struct Ham { $(pub $ten: unsafe extern "system" fn($($k),*) $(-> $r)?,)* _tv: libloading::Library }
        impl Ham {
            pub fn nap(p: &std::path::Path) -> anyhow::Result<Self> {
                unsafe {
                    let tv = libloading::Library::new(p)?;
                    Ok(Self { $($ten: *tv.get::<unsafe extern "system" fn($($k),*) $(-> $r)?>(concat!(stringify!($ten), "\0").as_bytes())?,)* _tv: tv })
                }
            }
        }
    };
}
ham! {
    FPDF_InitLibrary();
    FPDF_LoadMemDocument64(*const c_void, usize, *const c_char) -> P;
    FPDF_CreateNewDocument() -> P;
    FPDF_CloseDocument(P);
    FPDF_GetLastError() -> c_ulong;
    FPDF_GetPageCount(P) -> c_int;
    FPDF_LoadPage(P, c_int) -> P;
    FPDF_ClosePage(P);
    FPDF_GetPageWidthF(P) -> f32;
    FPDF_GetPageHeightF(P) -> f32;
    FPDF_DeviceToPage(P, c_int, c_int, c_int, c_int, c_int, c_int, c_int, *mut f64, *mut f64) -> c_int;
    FPDF_PageToDevice(P, c_int, c_int, c_int, c_int, c_int, f64, f64, *mut c_int, *mut c_int) -> c_int;
    FPDF_SaveAsCopy(P, *mut GhiTep, c_ulong) -> c_int;
    FPDF_ImportPagesByIndex(P, P, *const c_int, c_ulong, c_int) -> c_int;
    FPDF_ImportNPagesToOne(P, f32, f32, usize, usize) -> P;
    FPDF_MovePages(P, *const c_int, c_ulong, c_int) -> c_int;
    FPDF_GetSignatureCount(P) -> c_int;
    FPDFPage_New(P, c_int, f64, f64) -> P;
    FPDFPage_Delete(P, c_int);
    FPDFPage_Flatten(P, c_int) -> c_int;
    FPDFPage_GetAnnotCount(P) -> c_int;
    FPDFPage_GetAnnot(P, c_int) -> P;
    FPDFPage_CloseAnnot(P);
    FPDFAnnot_GetSubtype(P) -> c_int;
    FPDFPage_GetRotation(P) -> c_int;
    FPDFPage_SetRotation(P, c_int);
    FPDFPage_GenerateContent(P) -> c_int;
    FPDFPage_CountObjects(P) -> c_int;
    FPDF_GetPageSizeByIndexF(P, c_int, *mut [f32; 2]) -> c_int;
    FPDFPage_GetObject(P, c_int) -> P;
    FPDFImageObj_GetImagePixelSize(P, *mut c_uint, *mut c_uint) -> c_int;
    FPDFText_GetTextObject(P, c_int) -> P;
    FPDFText_GetCharOrigin(P, c_int, *mut f64, *mut f64) -> c_int;
    FPDFPageObj_Transform(P, f64, f64, f64, f64, f64, f64);
    FPDFPage_InsertObject(P, P);
    FPDFPage_InsertObjectAtIndex(P, P, usize) -> c_int;
    FPDFPage_RemoveObject(P, P) -> c_int;
    FPDFBitmap_CreateEx(c_int, c_int, c_int, P, c_int) -> P;
    FPDFBitmap_Destroy(P);
    FPDF_RenderPageBitmap(P, P, c_int, c_int, c_int, c_int, c_int, c_int);
    FPDFText_LoadPage(P) -> P;
    FPDFText_ClosePage(P);
    FPDFText_CountChars(P) -> c_int;
    FPDFText_GetUnicode(P, c_int) -> c_uint;
    FPDFText_IsGenerated(P, c_int) -> c_int;
    FPDFText_HasUnicodeMapError(P, c_int) -> c_int;
    FPDFText_GetLooseCharBox(P, c_int, *mut [f32; 4]) -> c_int;
    FPDFPageObj_GetType(P) -> c_int;
    FPDFPageObj_GetBounds(P, *mut f32, *mut f32, *mut f32, *mut f32) -> c_int;
    FPDFPageObj_GetMatrix(P, *mut MaTran) -> c_int;
    FPDFPageObj_SetMatrix(P, *const MaTran) -> c_int;
    FPDFPageObj_Destroy(P);
    FPDFPageObj_AddMark(P, *const c_char) -> P;
    FPDFPageObj_CountMarks(P) -> c_int;
    FPDFPageObj_GetMark(P, c_ulong) -> P;
    FPDFPageObjMark_SetBlobParam(P, P, P, *const c_char, *const u8, c_ulong) -> c_int;
    FPDFPageObjMark_GetParamBlobValue(P, *const c_char, *mut u8, c_ulong, *mut c_ulong) -> c_int;
    FPDFPageObj_GetFillColor(P, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_int;
    FPDFPageObj_SetFillColor(P, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFPageObj_CreateNewRect(f32, f32, f32, f32) -> P;
    FPDFPath_SetDrawMode(P, c_int, c_int) -> c_int;
    FPDFPageObj_NewImageObj(P) -> P;
    FPDFImageObj_SetBitmap(*mut P, c_int, P, P) -> c_int;
    FPDFImageObj_LoadJpegFileInline(*mut P, c_int, P, *mut DocTep) -> c_int;
    FPDFFormObj_CountObjects(P) -> c_int;
    FPDFText_LoadFont(P, *const u8, u32, c_int, c_int) -> P;
    FPDFFont_Close(P);
    FPDFPageObj_CreateTextObj(P, P, f32) -> P;
    FPDFText_SetText(P, *const u16) -> c_int;
    FPDFTextObj_GetText(P, P, *mut u16, c_ulong) -> c_ulong;
    FPDFTextObj_GetFontSize(P, *mut f32) -> c_int;
    FPDFTextObj_GetTextRenderMode(P) -> c_int;
    FPDFTextObj_SetTextRenderMode(P, c_int) -> c_int;
    FPDFTextObj_GetFont(P) -> P;
    FPDFFont_GetBaseFontName(P, *mut c_char, usize) -> usize;
    FPDFFont_GetFlags(P) -> c_int;
    FPDFFont_GetWeight(P) -> c_int;
    FPDFPageObj_CreateNewPath(f32, f32) -> P;
    FPDFPath_MoveTo(P, f32, f32) -> c_int;
    FPDFPath_LineTo(P, f32, f32) -> c_int;
    FPDFPath_BezierTo(P, f32, f32, f32, f32, f32, f32) -> c_int;
    FPDFPath_GetDrawMode(P, *mut c_int, *mut c_int) -> c_int;
    FPDFPath_CountSegments(P) -> c_int;
    FPDFPath_GetPathSegment(P, c_int) -> P;
    FPDFPathSegment_GetPoint(P, *mut f32, *mut f32) -> c_int;
    FPDFPathSegment_GetType(P) -> c_int;
    FPDFPageObj_SetStrokeColor(P, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFPageObj_SetStrokeWidth(P, f32) -> c_int;
    FPDFPageObj_GetStrokeWidth(P, *mut f32) -> c_int;
    FPDFPageObj_SetLineCap(P, c_int) -> c_int;
    FPDFPageObj_SetLineJoin(P, c_int) -> c_int;
    FPDFPageObj_SetBlendMode(P, *const c_char);
    FPDFPageObjMark_GetName(P, *mut u16, c_ulong, *mut c_ulong) -> c_int;
    FPDFPageObjMark_SetIntParam(P, P, P, *const c_char, c_int) -> c_int;
    FPDFPageObjMark_GetParamIntValue(P, *const c_char, *mut c_int) -> c_int;
}
