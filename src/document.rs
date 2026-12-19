//! Text is sent to a plain text node, never to a browser document parser.
use anyhow::{Context, Result, bail, ensure};
use encoding_rs::{Encoding, GB18030, UTF_8, UTF_16BE, UTF_16LE};
use quick_xml::{Reader, escape::resolve_xml_entity, events::Event};
use std::path::Path;

pub const TEXT_LIMIT: usize = 2 * 1024 * 1024;
pub fn decode(bytes: &[u8]) -> Result<(String, &'static str)> {
    ensure!(bytes.len() <= TEXT_LIMIT, "文本超过 2 MiB，请解压后查看");
    let (codec, offset) = Encoding::for_bom(bytes).unwrap_or_else(|| {
        if std::str::from_utf8(bytes).is_ok() {
            (UTF_8, 0)
        } else {
            (GB18030, 0)
        }
    });
    ensure!(
        matches!(codec.name(), "UTF-8" | "UTF-16LE" | "UTF-16BE" | "gb18030"),
        "不支持此文本编码"
    );
    let s = codec
        .decode_without_bom_handling_and_without_replacement(&bytes[offset..])
        .context("无法识别文本编码，请解压后查看")?;
    ensure!(
        !s.contains('\0')
            && !s
                .chars()
                .any(|c| c < ' ' && !matches!(c, '\n' | '\r' | '\t' | '\u{c}')),
        "文件含有二进制内容，请解压后查看"
    );
    let name = if codec == UTF_16LE {
        "UTF-16 LE"
    } else if codec == UTF_16BE {
        "UTF-16 BE"
    } else if codec == GB18030 {
        "GB18030 / GBK"
    } else {
        "UTF-8"
    };
    Ok((s.into_owned(), name))
}

pub fn document_kind(item: &str) -> Option<(&'static str, &'static str)> {
    match Path::new(item)
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "docx" => Some(("word/document.xml", "DOCX")),
        "odt" => Some(("content.xml", "ODT")),
        _ => None,
    }
}
// Read paragraphs and tab/break tags. Embedded code, formatting and remote
// resources are never loaded. No external entity expansion is supported.
pub fn paragraphs(xml: &[u8], kind: &str) -> Result<String> {
    let mut reader = Reader::from_str(std::str::from_utf8(xml)?);
    let mut output = String::new();
    let mut depth = 0usize;
    let mut inside = 0usize;
    loop {
        match reader.read_event()? {
            Event::Start(e) => {
                depth += 1;
                ensure!(depth < 512, "文档层级过深");
                if matches!(
                    (kind, e.local_name().into_inner()),
                    ("DOCX", "t") | ("ODT", "p" | "h")
                ) {
                    inside += 1;
                }
            }
            Event::Empty(e) => match e.local_name().into_inner() {
                "tab" => output.push('\t'),
                "br" | "cr" | "line-break" => output.push('\n'),
                "s" if kind == "ODT" => output.push(' '),
                _ => {}
            },
            Event::End(e) => {
                depth = depth.saturating_sub(1);
                let tag = e.local_name().into_inner();
                if matches!((kind, tag), ("DOCX", "t") | ("ODT", "p" | "h")) {
                    inside = inside.saturating_sub(1);
                }
                if matches!(tag, "p" | "h") {
                    output.push('\n');
                }
            }
            Event::Text(e) if inside > 0 => output.push_str(&e),
            Event::CData(e) if inside > 0 => output.push_str(&e),
            Event::GeneralRef(e) if inside > 0 => {
                if let Some(c) = e.resolve_char_ref()? {
                    output.push(c)
                } else {
                    output.push_str(resolve_xml_entity(&e).context("无法识别文档字符")?)
                }
            }
            Event::DocType(_) => bail!("暂不预览包含 DTD 的文档"),
            Event::Eof => break,
            _ => {}
        }
        ensure!(
            output.len() <= TEXT_LIMIT,
            "文档正文超过 2 MiB，请解压后查看"
        );
    }
    ensure!(
        depth == 0 && !output.trim().is_empty(),
        "未找到可预览的文档正文"
    );
    Ok(output)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodings_and_binary() {
        for b in [
            b"\xef\xbb\xbf\xe4\xb8\xad".as_slice(),
            b"\xd6\xd0",
            b"\xff\xfe\x2d\x4e",
            b"\xfe\xff\x4e\x2d",
        ] {
            assert_eq!(decode(b).unwrap().0, "中");
        }
        assert!(decode(b"\0bin").is_err());
        assert!(decode(&vec![b'x'; TEXT_LIMIT + 1]).is_err());
    }
    #[test]
    fn office_text() {
        assert_eq!(
            paragraphs(
                "<w:p><w:t>文档&amp;字</w:t><w:tab/><w:t>&#97;</w:t></w:p>".as_bytes(),
                "DOCX"
            )
            .unwrap(),
            "文档&字\ta\n"
        );
        assert_eq!(
            paragraphs(
                "<text:p>文<text:span>本</text:span></text:p>".as_bytes(),
                "ODT"
            )
            .unwrap(),
            "文本\n"
        );
    }
}
