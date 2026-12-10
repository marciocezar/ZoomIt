//! Área de transferência nativa do macOS (`NSPasteboard`), formato PNG.

use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG};
use objc2_foundation::NSData;
use rustzoom_render::{Image, encode_png};

pub fn copy_png(img: &Image) -> Result<(), String> {
    let png = encode_png(img).map_err(|e| e.to_string())?;
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    let data = NSData::with_bytes(&png);
    if pb.setData_forType(Some(&data), unsafe { NSPasteboardTypePNG }) {
        Ok(())
    } else {
        Err("NSPasteboard recusou os dados".into())
    }
}
