//! Écriture d'un PDF minimal : une image JPEG pleine page par planche.

use std::fmt::Write as _;
use std::io::Write;
use tiny_skia::Pixmap;

/// Une page à exporter : son rendu et sa taille physique en mm.
pub struct PdfPage<'a> {
    /// Rendu de la page.
    pub pixmap: &'a Pixmap,
    /// Largeur physique, en mm.
    pub width_mm: f32,
    /// Hauteur physique, en mm.
    pub height_mm: f32,
}

fn jpeg(pm: &Pixmap, quality: u8) -> Vec<u8> {
    // Page opaque : on retire l'alpha.
    let rgb: Vec<u8> = pm
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, _]| [r, g, b])
        .collect();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    enc.encode(
        &rgb,
        pm.width(),
        pm.height(),
        image::ExtendedColorType::Rgb8,
    )
    .expect("encodage JPEG en mémoire");
    out
}

/// Produit le PDF. `title` va dans les métadonnées du document.
pub fn write_pdf(pages: &[PdfPage<'_>], title: &str) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets: Vec<usize> = Vec::new();
    // Objets : 1 catalogue, 2 arbre des pages, 3 infos, puis 3 par page (page, contenu, image).
    let n = pages.len();
    let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        let id = offsets.len();
        writeln!(out, "{id} 0 obj").unwrap();
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + i * 3)).collect();
    obj(
        &mut out,
        &mut offsets,
        format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).as_bytes(),
    );
    let escaped =
        title
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .fold(String::new(), |mut acc, b| {
                let _ = write!(acc, "{b:02X}");
                acc
            });
    obj(
        &mut out,
        &mut offsets,
        format!("<< /Title <FEFF{escaped}> /Producer (BD Maker) >>").as_bytes(),
    );
    for (i, p) in pages.iter().enumerate() {
        let w = p.width_mm / 25.4 * 72.0;
        let h = p.height_mm / 25.4 * 72.0;
        let page_id = 4 + i * 3;
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                page_id + 2,
                page_id + 1
            )
            .as_bytes(),
        );
        let content = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /Im0 Do Q");
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .as_bytes(),
        );
        let data = jpeg(p.pixmap, 90);
        let mut body = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            p.pixmap.width(),
            p.pixmap.height(),
            data.len()
        )
        .into_bytes();
        body.extend_from_slice(&data);
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offsets, &body);
    }
    let xref = out.len();
    write!(out, "xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).unwrap();
    for o in &offsets {
        writeln!(out, "{o:010} 00000 n ").unwrap();
    }
    write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    )
    .unwrap();
    out
}
