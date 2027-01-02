//! Every kind of file, whole, cut, altered and made to do harm.

#[path = "make/locked.rs"]
mod locked;
#[path = "make/mod.rs"]
mod make;
#[path = "make/old.rs"]
mod old;

use make::*;
use paios_extract::{HEAD, Trouble, kind, text};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::time::{Duration, Instant};

fn read(data: &[u8], name: &str, limit: usize) -> Result<String, Trouble> {
    let mut out = String::new();
    let k = kind(&data[..data.len().min(HEAD)], name);
    text(&mut Cursor::new(data), k, name, limit, &mut |s| out.push_str(s))?;
    assert!(out.len() <= limit);
    Ok(out)
}

#[track_caller]
fn all(data: &[u8], name: &str) -> String {
    read(data, name, usize::MAX).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

#[track_caller]
fn has(text: &str, parts: &[&str]) {
    let mut from = 0;
    for p in parts {
        match text[from..].find(p) {
            Some(i) => from += i + p.len(),
            None => panic!("{p:?} is not after {:?} in:\n{text}", &text[..from]),
        }
    }
}

const WORDS: &str = "Ação, Привет, שלום עולם, مرحبا بالعالم, 日本語, हिन्दी, 🙂";

fn docx(how: Zip) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="w" xmlns:mc="mc"><w:body>
<w:p><w:pPr><w:tabs><w:tab w:val="left"/></w:tabs></w:pPr><w:r><w:t xml:space="preserve">{WORDS} </w:t></w:r><w:r><w:t>A &amp; B&#233;</w:t><w:tab/><w:t>after</w:t><w:br/><w:t>below</w:t></w:r></w:p>
<w:p><w:del><w:r><w:delText>ERASED</w:delText></w:r></w:del><w:r><w:instrText>PAGE</w:instrText></w:r><w:moveFrom><w:r><w:t>MOVED</w:t></w:r></w:moveFrom></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>a1</w:t></w:r></w:p></w:tc><w:tc><w:p/></w:tc><w:tc><w:p><w:r><w:t>c1</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>a2</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<mc:AlternateContent><mc:Choice><w:p><w:r><w:t>once</w:t></w:r></w:p></mc:Choice><mc:Fallback><w:p><w:r><w:t>TWICE</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent>
</w:body></w:document>"#
    );
    let notes =
        "<w:footnotes xmlns:w='w'><w:footnote><w:p><w:r><w:t>a note</w:t></w:r></w:p></w:footnote></w:footnotes>";
    zip(
        &[
            ("[Content_Types].xml", b"<Types/>"),
            (
                "_rels/.rels",
                br#"<Relationships><Relationship Id="r1" Type="http://x/officeDocument" Target="word/document.xml"/></Relationships>"#,
            ),
            ("word/document.xml", document.as_bytes()),
            ("word/footnotes.xml", notes.as_bytes()),
        ],
        how,
    )
}

fn xlsx() -> Vec<u8> {
    let sheet = r#"<worksheet><sheetData>
<row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row>
<row r="2"><c r="A2" s="1"><v>45366</v></c><c r="B2" s="2"><v>1234.5</v></c><c r="C2" t="b"><v>1</v></c><c r="D2" t="e"><v>#N/A</v></c></row>
<row r="4"><c r="A4" t="inlineStr"><is><t>in line</t></is></c><c r="B4" t="str"><f>A1&amp;"x"</f><v>result</v></c><c><v>0.30000000000000004</v></c></row>
</sheetData></worksheet>"#;
    zip(
        &[
            ("[Content_Types].xml", b"<Types/>"),
            ("_rels/.rels", br#"<R><Relationship Id="r1" Type="x/officeDocument" Target="/xl/workbook.xml"/></R>"#),
            (
                "xl/workbook.xml",
                "<workbook xmlns:r='r'><sheets><sheet name='Página 1' sheetId='1' r:id='a'/><sheet name='Hidden' sheetId='2' state='hidden' r:id='b'/></sheets></workbook>".as_bytes(),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                br#"<R><Relationship Id="a" Type="x/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="b" Type="x/worksheet" Target="worksheets/sheet2.xml"/></R>"#,
            ),
            (
                "xl/styles.xml",
                br##"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="&quot;R$&quot; #,##0.00"/><numFmt numFmtId="165" formatCode="dd/mm/yyyy"/></numFmts><cellStyleXfs><xf numFmtId="9"/></cellStyleXfs><cellXfs><xf numFmtId="0"/><xf numFmtId="165"/><xf numFmtId="164"/></cellXfs></styleSheet>"##,
            ),
            (
                "xl/sharedStrings.xml",
                "<sst><si><t>Olá</t></si><si><r><t>東</t></r><r><t>京</t></r><rPh><t>とうきょう</t></rPh></si></sst>".as_bytes(),
            ),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
            ("xl/worksheets/sheet2.xml", b"<worksheet><sheetData><row><c><v>7</v></c></row></sheetData></worksheet>"),
        ],
        Zip::Packed,
    )
}

fn pptx() -> Vec<u8> {
    let slide = |t: &str| {
        format!(
            "<p:sld><p:sp><p:txBody><a:p><a:r><a:t>{t}</a:t></a:r><a:br/><a:r><a:t>more</a:t></a:r></a:p></p:txBody></p:sp><a:fld type='slidenum'><a:t>99</a:t></a:fld></p:sld>"
        )
    };
    zip(
        &[
            ("[Content_Types].xml", b"<Types/>"),
            ("_rels/.rels", br#"<R><Relationship Id="r1" Type="x/officeDocument" Target="ppt/presentation.xml"/></R>"#),
            (
                "ppt/presentation.xml",
                b"<p:presentation><p:sldIdLst><p:sldId id='256' r:id='z'/><p:sldId id='257' r:id='y'/></p:sldIdLst></p:presentation>",
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                br#"<R><Relationship Id="y" Type="x/slide" Target="slides/slide1.xml"/><Relationship Id="z" Type="x/slide" Target="slides/slide2.xml"/></R>"#,
            ),
            ("ppt/slides/slide1.xml", slide("Last one").as_bytes()),
            ("ppt/slides/slide2.xml", slide(WORDS).as_bytes()),
            (
                "ppt/slides/_rels/slide2.xml.rels",
                br#"<R><Relationship Id="n" Type="x/notesSlide" Target="../notesSlides/notesSlide1.xml"/></R>"#,
            ),
            ("ppt/notesSlides/notesSlide1.xml", b"<p:notes><a:p><a:r><a:t>say this</a:t></a:r></a:p></p:notes>"),
        ],
        Zip::Later,
    )
}

fn ods() -> Vec<u8> {
    let content = r#"<office:document-content><office:body><office:spreadsheet><table:table table:name="Sheet1">
<table:table-row><table:table-cell office:value-type="string"><text:p>Olá  <text:s text:c="2"/>mundo</text:p></table:table-cell><table:table-cell table:number-columns-repeated="2" office:value="5"><text:p>5,00</text:p></table:table-cell><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
<table:table-row table:number-rows-repeated="1048576"><table:table-cell/></table:table-row>
<table:table-row><table:table-cell office:value="9"/><table:table-cell><text:p>x</text:p><office:annotation><dc:creator>WHO</dc:creator><text:p>a comment</text:p></office:annotation></table:table-cell></table:table-row>
</table:table></office:spreadsheet></office:body></office:document-content>"#;
    zip(
        &[("mimetype", b"application/vnd.oasis.opendocument.spreadsheet"), ("content.xml", content.as_bytes())],
        Zip::Stored,
    )
}

fn odt() -> Vec<u8> {
    let content = format!(
        r#"<office:document-content><office:body><office:text><text:tracked-changes><text:p>ERASED</text:p></text:tracked-changes><text:h>Title</text:h><text:p>{WORDS}<text:tab/>x<text:line-break/>y <text:date>today</text:date></text:p></office:text></office:body></office:document-content>"#
    );
    zip(&[("mimetype", b"application/vnd.oasis.opendocument.text"), ("content.xml", content.as_bytes())], Zip::Big)
}

fn epub() -> Vec<u8> {
    zip(
        &[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", b"<container><rootfile full-path='OPS/book.opf'/></container>"),
            (
                "OPS/book.opf",
                br#"<package><metadata><dc:title>The Book</dc:title></metadata><manifest><item id="one" href="a%20b.xhtml" media-type="application/xhtml+xml"/><item id="two" href="c.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="two"/><itemref idref="one"/></spine></package>"#,
            ),
            ("OPS/a b.xhtml", format!("<html><body><p>{WORDS}</p></body></html>").as_bytes()),
            ("OPS/c.xhtml", b"<html><head><title/></head><body><h1>Chapter&nbsp;1</h1></body></html>"),
        ],
        Zip::Packed,
    )
}

fn doc() -> Vec<u8> {
    let (first, second) = ("Olá mundo\r\u{13} PAGE \u{14}7\u{15}\ra1\u{7}b1\u{7}\u{7}", format!("{WORDS}\r"));
    let first: Vec<u8> = first.chars().map(|c| c as u32 as u8).collect();
    let second_wide = wide(&second);
    let mut main = vec![0u8; 0x400];
    main[..4].copy_from_slice(&[0xec, 0xa5, 0xc1, 0]);
    main[11] = 2;
    let (a, b) = (first.len() as u32, second.encode_utf16().count() as u32);
    let mut pieces = Vec::new();
    [0, a, a + b].iter().for_each(|n| pieces.extend(n.to_le_bytes()));
    for at in [0x400 * 2 | 0x4000_0000, 0x400 + a] {
        pieces.extend([0, 0]);
        pieces.extend(at.to_le_bytes());
        pieces.extend([0, 0]);
    }
    let mut table = vec![1, 2, 0, 9, 9, 2];
    table.extend((pieces.len() as u32).to_le_bytes());
    table.extend(pieces);
    main[0x1a6..0x1aa].copy_from_slice(&(table.len() as u32).to_le_bytes());
    main.extend(first);
    main.extend(second_wide);
    main.resize(main.len().max(5000), 0);
    ole(&[("WordDocument", main), ("1Table", table)])
}

fn xls() -> Vec<u8> {
    let start = |kind: u8| biff(0x809, &[0, 6, kind, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let mut strings = Vec::new();
    [3u32, 3].iter().for_each(|n| strings.extend(n.to_le_bytes()));
    strings.extend([3, 0, 0, b'O', b'l', 0xe1]);
    // A text with formats, cut in the middle and going on in two bytes.
    strings.extend([6, 0, 8, 1, 0, b'a', b'b', b'c']);
    let mut rest = vec![1];
    rest.extend(wide("дня"));
    rest.extend([0; 4]);
    rest.extend([2, 0, 1]);
    rest.extend(wide("東京"));
    let format = [&[164, 0, 10, 0, 0][..], b"dd/mm/yyyy"].concat();
    let xf = |f: u16| biff(0xe0, &[&[0, 0][..], &f.to_le_bytes(), &[0; 16]].concat());
    let sheet_name = |at: u32| {
        let name = "Página";
        let mut b = [&at.to_le_bytes()[..], &[0, 0, name.chars().count() as u8, 0]].concat();
        b.extend(name.chars().map(|c| c as u8));
        biff(0x85, &b)
    };
    let globals = |at: u32| {
        [
            start(5),
            biff(0x42, &[0xb0, 4]),
            biff(0x41e, &format),
            xf(0),
            xf(164),
            xf(4),
            sheet_name(at),
            biff(0xfc, &strings),
            biff(0x3c, &rest),
            biff(0x0a, &[]),
        ]
        .concat()
    };
    let cell = |row: u16, column: u16, xf: u16, rest: &[u8]| {
        [&row.to_le_bytes()[..], &column.to_le_bytes(), &xf.to_le_bytes(), rest].concat()
    };
    let mut note = vec![0; 18];
    note[10] = 4;
    let sheet = [
        start(16),
        biff(0xfd, &cell(0, 0, 0, &[0, 0, 0, 0])),
        biff(0xfd, &cell(0, 1, 0, &[1, 0, 0, 0])),
        biff(0xfd, &cell(0, 3, 0, &[2, 0, 0, 0])),
        biff(0x203, &cell(1, 0, 1, &45366f64.to_le_bytes())),
        biff(0x27e, &cell(1, 1, 2, &((123456u32 << 2) | 3).to_le_bytes())),
        biff(0x06, &cell(1, 2, 0, &[0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 0, 0, 0])),
        biff(0x207, &[2, 0, 0, b'o', b'k']),
        biff(0x205, &cell(1, 3, 0, &[7, 1])),
        biff(0x1b6, &note),
        biff(0x3c, b"\0note"),
        biff(0x3c, &[0; 8]),
        biff(0x0a, &[]),
    ]
    .concat();
    let at = globals(0).len() as u32;
    let mut book = [globals(at), sheet].concat();
    book.resize(book.len().max(4096), 0);
    ole(&[("Workbook", book)])
}

fn ppt() -> Vec<u8> {
    let record = |kind: u16, first: u16, data: &[u8]| {
        [&first.to_le_bytes()[..], &kind.to_le_bytes(), &(data.len() as u32).to_le_bytes(), data].concat()
    };
    let mut stream = record(1008, 15, &record(4008, 0, b"OLD VERSION"));
    let slide_at = stream.len() as u32;
    stream.extend(record(1006, 15, &record(0xf00d, 15, &record(4000, 0, &wide(WORDS)))));
    let document_at = stream.len() as u32;
    let list =
        [record(1011, 0, &[2u32.to_le_bytes(), [0; 4], [0; 4], [0; 4]].concat()), record(4008, 0, b"Title\rtwo")];
    stream.extend(record(1000, 15, &record(4080, 15, &list.concat())));
    let places_at = stream.len() as u32;
    let places = [(2u32 << 20 | 1).to_le_bytes(), document_at.to_le_bytes(), slide_at.to_le_bytes()].concat();
    stream.extend(record(6002, 0, &places));
    let edit_at = stream.len() as u32;
    let edit = [[0; 4], [0; 4], [0; 4], places_at.to_le_bytes(), 1u32.to_le_bytes(), [0; 4], [0; 4]].concat();
    stream.extend(record(4085, 0, &edit));
    let user = [20u32.to_le_bytes(), 0xe391_c05fu32.to_le_bytes(), edit_at.to_le_bytes(), [0; 4]].concat();
    ole(&[("PowerPoint Document", stream), ("Current User", record(4086, 0, &user))])
}

fn rtf() -> Vec<u8> {
    let mut s = br"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Arial;}{\f1\fcharset204 Arial Cyr;}{\f2\fcharset128 Mincho;}}{\info{\title SECRET}}{\*\unknown HIDDEN}\f0 Ol\'e1 {\b mundo}\par ".to_vec();
    s.extend(br"\f1 \'cf\'f0\'e8\'e2\'e5\'f2\f2 \'93\'fa\f0\line\uc1\u1488?\u-10179?\u-8638?\tab x\{y\}\par a1\cell b1\cell\row{\pict\bin5 }}{{0102}after}".iter());
    s
}

fn mail() -> Vec<u8> {
    let html = "PHA+aHRtbDwvcD4=";
    format!(
        "Received: by x\r\nFrom: =?UTF-8?B?Sm/Do28=?= <a@b.c>\r\nTo: x@y.z\r\nSubject: =?iso-8859-1?Q?Ol=E1_?=\r\n =?iso-8859-1?Q?mundo?=\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"out er\"\r\n\r\nIGNORED\r\n--out er\r\nContent-Type: multipart/alternative; boundary=in\r\n\r\n--in\r\nContent-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nA=E7=E3o da=\r\n qui\r\n\r\nNext\r\n--in\r\nContent-Type: text/html\r\nContent-Transfer-Encoding: base64\r\n\r\n{html}\r\n--in--\r\n--out er\r\nContent-Type: application/pdf; name=\"x\"\r\nContent-Disposition: attachment; filename*=utf-8''contrato%20%C3%A9.pdf\r\n\r\nBINARY\r\n--out er\r\nContent-Type: message/rfc822\r\n\r\nSubject: inner one\r\n\r\ninside\r\n--out er--\r\nIGNORED\r\n"
    )
    .into_bytes()
}

const HELVETICA: &str =
    "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> /F2 3 0 R >>";

/// A font of many glyphs whose text comes only from its own table.
fn wide_font() -> Vec<Vec<u8>> {
    let map = b"begincmap 1 begincodespacerange <0000> <FFFF> endcodespacerange\n2 beginbfrange <0001> <001B> <05D0> <0020> <0022> [<0627> <0644> <FEFB>] endbfrange 2 beginbfchar <0030> <D83DDE42> <0031> <0020> endbfchar endcmap";
    vec![
        b"<< /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H /DescendantFonts [ << /Subtype /CIDFontType2 /DW 500 >> ] /ToUnicode 4 0 R >>".to_vec(),
        stream("/Filter /FlateDecode", &zlib(map)),
    ]
}

fn a_pdf() -> Vec<u8> {
    let first = b"q BT /F1 12 Tf 72 700 Td (Ol\xe1 mundo) Tj 0 -14 Td [(wo) 20 (rd) -300 (next exam-)] TJ T* 0 -14 Td (ple done) Tj ET Q
BI /W 1 /H 1 /BPC 8 ID \x00(EI x) EI
BT /F1 12 Tf 72 600 Td (Left) Tj 200 0 Td (Right) Tj ET";
    // Hebrew from left to right, as the eye sees it: the letters 1, 2, 3 and the number 12.
    let second = b"BT /F2 10 Tf 100 700 Td <000300020001> Tj /F1 10 Tf 20 0 Td (12) Tj ET BT /F2 10 Tf 1 0 0 1 100 650 Tm <0030> Tj ET";
    pages(&[first, second], HELVETICA, &wide_font())
}

#[test]
fn documents() {
    for how in [Zip::Stored, Zip::Packed, Zip::Later, Zip::Big] {
        let t = all(&docx(how), "x.docx");
        has(&t, &[WORDS, " A & Bé\tafter\nbelow\n", "a1\t\tc1\na2\n", "once", "a note"]);
        for no in ["ERASED", "PAGE", "MOVED", "TWICE"] {
            assert!(!t.contains(no), "{no}");
        }
    }
    let t = all(&pptx(), "x.pptx");
    has(&t, &[WORDS, "\nmore", "say this", "Last one\nmore"]);
    assert!(!t.contains("99"));
    let t = all(&odt(), "x.odt");
    has(&t, &["Title\n", WORDS, "\tx\ny today"]);
    assert!(!t.contains("ERASED"));
    has(&all(&epub(), "x.epub"), &["The Book", "Chapter\u{a0}1", WORDS]);
    has(&all(&doc(), "x.doc"), &["Olá mundo\n7\na1\tb1\n", WORDS]);
    let t = all(&ppt(), "x.ppt");
    has(&t, &["Title\ntwo", WORDS]);
    assert!(!t.contains("OLD"));
}

#[test]
fn sheets() {
    has(
        &all(&xlsx(), "x.xlsx"),
        &["Página 1\nOlá\t\t東京\n15/03/2024\tR$ 1,234.50\tTRUE\t#N/A\nin line\tresult\t0.3\n", "Hidden\n7"],
    );
    let t = all(&ods(), "x.ods");
    has(&t, &["Sheet1\nOlá", "mundo\t5,00\t5,00\n9\tx\na comment"]);
    assert!(!t.contains("WHO"));
    has(&all(&xls(), "x.xls"), &["Página\nOlá\tabcдня\t\t東京\n15/03/2024\t1,234.56\tok\t#DIV/0!\n", "note"]);
}

#[test]
fn marked_text() {
    has(&all(&rtf(), "x.rtf"), &["Olá mundo\nПривет日\nא🙂\tx{y}\na1\tb1\nafter"]);
    let t = all(&rtf(), "x.rtf");
    assert!(!t.contains("SECRET") && !t.contains("HIDDEN"));
    let t = all(&mail(), "x.eml");
    has(
        &t,
        &["From: João <a@b.c>", "Subject: Olá mundo\n", "Ação da qui\n\nNext", "contrato é.pdf", "inner one", "inside"],
    );
    for no in ["IGNORED", "BINARY", "html"] {
        assert!(!t.contains(no), "{no}");
    }
    let page = "<!DOCTYPE html><html><head><title>T &amp; U</title><script>if (a<b) NO</script><style>NO</style></head>\
        <body><!-- NO --><p>One\n  two<br>three</p><table><tr><td>a<td>b</tr></table><pre>x  y\n z</pre>\
        <img alt='a picture'>5 < 6 &copy; &#x41; &#150; &nope; caf&eacute;</body></html>";
    let t = all(page.as_bytes(), "x.html");
    has(&t, &["T & U\n\nOne two\nthree\n\na", "b", "x  y\nz", "a picture 5 < 6 © A – &nope; café"]);
    assert!(!t.contains("NO"));
    let svg = "<svg xmlns='x'><text>drawn</text><text>words</text></svg>";
    has(&all(svg.as_bytes(), "x.svg"), &["drawn\nwords"]);
}

#[test]
fn plain_text() {
    assert_eq!(all(b"one\r\ntwo\rthree\n\n\n  four\x07", "a.txt"), "one\ntwo\nthree\n\n\n  four");
    assert_eq!(all(br#"{"a":"caf\u00e9 \ud83d\ude42 \\u00e9 \n"}"#, "a.json"), r#"{"a":"café 🙂 \\u00e9 \n"}"#);
    assert_eq!(all(b"<?xml version='1.0'?><a b='1'>caf&#233;</a>", "a.xml"), "<?xml version='1.0'?><a b='1'>café</a>");
    for (big, mark) in [(false, true), (true, true), (false, false), (true, false)] {
        let text = format!("{}{WORDS}\n日本語の文章です。\nmore words", if mark { "\u{feff}" } else { "" });
        let b: Vec<u8> =
            text.encode_utf16().flat_map(|c| if big { c.to_be_bytes() } else { c.to_le_bytes() }).collect();
        has(&all(&b, "a.txt"), &[WORDS, "日本語の文章です。", "more words"]);
    }
    for (name, text, hex) in old::OLD {
        let b = unhex(hex);
        assert_eq!(all(&b, "a.txt"), *text, "{name}");
        // Found also when the first letters come late.
        let late = [vec![b'-'; 100_000], b"\n".to_vec(), b.clone()].concat();
        has(&all(&late, "a.txt"), &[text]);
        // Said by who made the file.
        let page = [format!("<html><meta charset='{name}'><p>").as_bytes(), &b].concat();
        has(&all(&page, "a.html"), &[text]);
    }
}

#[test]
fn pdf_files() {
    let t = all(&a_pdf(), "x.pdf");
    has(&t, &["Olá mundo\nword next example done", "Left\tRight", "12 אבג", "🙂"]);
    // Without its index, and without its end.
    let good = a_pdf();
    for n in [good.len() - 30, good.len() - 300] {
        has(&all(&good[..n], "x.pdf"), &["Olá mundo", "Left\tRight"]);
    }
    let moved = [&b"junk before\n"[..], &good].concat();
    has(&all(&moved, "x.pdf"), &["Olá mundo"]);
    // Objects inside a stream, and the index in another.
    let inside = "1 0 2 35 <</Type/Catalog/Pages 2 0 R     >> <</Type/Pages/Kids[4 0 R]/Resources<</Font<</F1<</Type/Font/Subtype/Type1/BaseFont/Times>>>>>>>>";
    let first = inside.find("<<").unwrap();
    let mut b = b"%PDF-1.5\n".to_vec();
    let mut places = Vec::new();
    for (id, o) in [
        (3, stream(&format!("/Type /ObjStm /N 2 /First {first} /Filter /FlateDecode"), &zlib(inside.as_bytes()))),
        (4, b"<< /Type /Page /Parent 2 0 R /Contents [5 0 R 5 0 R] >>".to_vec()),
        (
            5,
            stream(
                "/Filter /ASCIIHexDecode",
                b"4254202f46312039205466203120302030203120392039 20546d2028 6869 2920546a204554>",
            ),
        ),
    ] {
        places.push(b.len() as u16);
        b.extend(format!("{id} 0 obj\n").bytes());
        b.extend(o);
        b.extend(b"\nendobj\n");
    }
    let start = b.len() as u16;
    let mut rows = vec![0, 0, 0, 0, 2, 0, 3, 0, 2, 0, 3, 1];
    places.iter().chain([&start]).for_each(|p| {
        rows.push(1);
        rows.extend(p.to_be_bytes());
        rows.push(0);
    });
    b.extend(b"6 0 obj\n");
    b.extend(stream("/Type /XRef /W [1 2 1] /Size 7 /Root 1 0 R /Filter /FlateDecode", &zlib(&rows)));
    b.extend(format!("\nendobj\nstartxref\n{start}\n%%EOF").bytes());
    has(&all(&b, "x.pdf"), &["hi"]);
}

fn unhex(hex: &str) -> Vec<u8> {
    hex.as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap()).collect()
}

/// Encrypted only to forbid printing and the like: no password is needed.
#[test]
fn pdf_with_an_empty_password() {
    for (name, hex) in locked::LOCKED {
        let b = unhex(hex);
        has(&all(&b, name), &["open to all", "a remark"]);
        for n in 0..40 {
            survives(&b[..b.len() * n / 40], "a.pdf", name);
        }
    }
}

#[test]
fn what_has_no_text() {
    let trouble = |b: &[u8], name: &str| read(b, name, 1000).unwrap_err();
    assert!(matches!(trouble(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", "a.png"), Trouble::NoText));
    assert!(matches!(trouble(b"", "a.txt"), Trouble::NoText));
    assert!(matches!(trouble(&pages(&[b"0 0 1 1 re f"], "", &[]), "a.pdf"), Trouble::NoText));
    assert!(matches!(trouble(&zip(&[("a.bin", b"x")], Zip::Stored), "a.zip"), Trouble::NoText));
    assert!(matches!(trouble(b"%PDF-1.4 nothing else", "a.pdf"), Trouble::Broken));
    assert!(matches!(trouble(&docx(Zip::Packed)[..40], "a.docx"), Trouble::Broken));
    // Passwords.
    assert!(matches!(trouble(&ole(&[("EncryptedPackage", vec![1; 5000])]), "a.docx"), Trouble::Protected));
    let locked = [biff(0x809, &[0, 6, 5, 0]), biff(0x2f, &[0; 6])].concat();
    assert!(matches!(trouble(&ole(&[("Workbook", locked)]), "a.xls"), Trouble::Protected));
    let root = b"<< /Type /Catalog >>".to_vec();
    let secret = "/Encrypt << /Filter /Standard /V 2 /R 3 /Length 128 /P -4 /O (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa) /U (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) >>";
    assert!(matches!(trouble(&pdf(&[root], secret), "a.pdf"), Trouble::Protected));
    let odt = zip(
        &[
            ("mimetype", b"application/vnd.oasis.opendocument.text"),
            ("content.xml", b"\x01\x02"),
            ("META-INF/manifest.xml", b"<m><encryption-data/></m>"),
        ],
        Zip::Stored,
    );
    assert!(matches!(trouble(&odt, "a.odt"), Trouble::Protected));
    // Nothing that is inside goes to the message.
    assert_eq!(Trouble::Broken.to_string(), "the file is damaged");
}

/// A source that fails after some bytes.
struct Fails(Cursor<Vec<u8>>, u64);
impl Read for Fails {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.0.position() >= self.1 { Err(io::Error::other("gone")) } else { self.0.read(b) }
    }
}
impl Seek for Fails {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

#[test]
fn the_source_and_the_limit() {
    let mut from = Fails(Cursor::new(vec![b'a'; 1 << 20]), 300_000);
    let mut out = 0;
    let r = text(&mut from, "text/plain", "a", usize::MAX, &mut |s| out += s.len());
    assert!(matches!(r, Err(Trouble::Io(_))) && out > 0);
    for (data, name) in samples() {
        for limit in [0, 1, 7, 50] {
            let t = read(&data, name, limit).unwrap();
            assert!(t.len() <= limit && t.len() + 3 >= limit.min(20), "{name} {limit} {t:?}");
        }
    }
    // Whatever size the pieces have, they are not cut in the middle of a letter.
    let (mut pieces, mut t) = (0, String::new());
    let long = WORDS.repeat(5000);
    text(&mut Cursor::new(long.as_bytes()), "text/plain", "a", usize::MAX, &mut |s| {
        pieces += 1;
        t.push_str(s)
    })
    .unwrap();
    assert!(pieces > 1 && t == long);
}

#[test]
fn kinds() {
    for (head, name, expected) in [
        (&b"\xff\xd8\xff\xe0"[..], "a.txt", "image/jpeg"),
        (b"RIFF\0\0\0\0WEBPVP8 ", "", "image/webp"),
        (b"\0\0\0\x18ftypisom", "a.mp4", "video/mp4"),
        (b"\0\0\0\x18ftypM4A ", "a", "audio/mp4"),
        (b"\x1a\x45\xdf\xa3", "a.webm", "video/webm"),
        (b"ID3\x04", "a.mp3", "audio/mpeg"),
        (b"hello", "a", "text/plain"),
        (b"hello", "a.md", "text/markdown"),
        (b"hello", "a.exe", "text/plain"),
        (b"a,b\n", "A.CSV", "text/csv"),
        (b"\0\x01\x02\x03\x04", "a.txt", "application/octet-stream"),
        (b"\0\x01\x02\x03\x04", "a", "application/octet-stream"),
        (b"<!doctype HTML><p>", "a", "text/html"),
        (b"<?xml version='1.0'?><svg >", "a", "image/svg+xml"),
        (b"", "a.pdf", "application/pdf"),
        (b"", "", "application/octet-stream"),
        ("Ação de graças".as_bytes(), "a", "text/plain"),
    ] {
        assert_eq!(kind(head, name), expected, "{name}");
    }
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    assert_eq!(kind(&docx(Zip::Stored), "a"), word);
    assert_eq!(kind(&odt(), "a"), "application/vnd.oasis.opendocument.text");
    assert_eq!(kind(&epub(), "a.zip"), "application/epub+zip");
    assert_eq!(kind(&mail(), "a"), "message/rfc822");
    assert_eq!(kind(&a_pdf(), "a.docx"), "application/pdf");
}

fn samples() -> Vec<(Vec<u8>, &'static str)> {
    vec![
        (docx(Zip::Packed), "a.docx"),
        (docx(Zip::Later), "a.docx"),
        (xlsx(), "a.xlsx"),
        (pptx(), "a.pptx"),
        (odt(), "a.odt"),
        (ods(), "a.ods"),
        (epub(), "a.epub"),
        (doc(), "a.doc"),
        (xls(), "a.xls"),
        (ppt(), "a.ppt"),
        (rtf(), "a.rtf"),
        (mail(), "a.eml"),
        (a_pdf(), "a.pdf"),
        (format!("<html><p class='a'>{WORDS}<!-- x --><b>&amp;").into_bytes(), "a.html"),
        (WORDS.repeat(3).into_bytes(), "a.txt"),
    ]
}

/// What a damaged file gives does not matter: only that it ends, soon, and says so.
fn survives(data: &[u8], name: &str, what: &str) {
    let start = Instant::now();
    let _ = read(data, name, 1 << 20);
    assert!(start.elapsed() < Duration::from_secs(20), "{name} {what}: {:?}", start.elapsed());
}

#[test]
fn cut_at_many_points() {
    for (data, name) in samples() {
        for i in 0..80 {
            let n = data.len() * i / 80;
            survives(&data[..n], name, &format!("cut at {n}"));
            // The start is missing too.
            survives(&data[n..], name, &format!("from {n}"));
        }
    }
}

#[test]
fn altered_at_many_points() {
    let mut seed = 42u64;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for (data, name) in samples() {
        for i in 0..300 {
            let mut bad = data.clone();
            for _ in 0..1 + random(4) {
                let at = random(bad.len());
                match random(4) {
                    0 => bad[at] = 0xff,
                    1 => bad[at] = 0,
                    2 => bad[at] ^= 1 << random(8),
                    _ => bad[at] = random(256) as u8,
                }
            }
            survives(&bad, name, &format!("alteration {i}"));
        }
    }
}

#[test]
fn bombs() {
    let huge = [b"<w:document><w:p>".to_vec(), vec![b' '; 40 << 20]].concat();
    survives(&zip(&[("word/document.xml", &huge)], Zip::Packed), "a.docx", "spaces");
    // A limit stops what would give text for ever.
    let huge = [b"<w:document><w:p><w:r><w:t>".to_vec(), vec![b'a'; 40 << 20]].concat();
    let t = read(&zip(&[("word/document.xml", &huge)], Zip::Packed), "a.docx", 1000).unwrap();
    assert_eq!(t.len(), 1000);
    let laughs = "<!DOCTYPE x [<!ENTITY a \"ha\"><!ENTITY b \"&a;&a;&a;\"><!ENTITY f SYSTEM \"file:///etc/passwd\">]><w:document><w:p><w:r><w:t>&b;&f;</w:t></w:r></w:p></w:document>";
    let t = all(&zip(&[("word/document.xml", laughs.as_bytes())], Zip::Stored), "a.docx");
    assert_eq!(t, "&b;&f;");
    // Packed three times.
    let data = zlib(&zlib(&zlib(&vec![b' '; 30 << 20])));
    let page = b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_vec();
    let root = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    let list = b"<< /Type /Pages /Kids [ 3 0 R 2 0 R 3 0 R ] /Count 1 >>".to_vec();
    let packed = stream("/Filter [ /FlateDecode /FlateDecode /FlateDecode ]", &data);
    survives(&pdf(&[root.clone(), list.clone(), page.clone(), packed], ""), "a.pdf", "packed");
}

#[test]
fn circles() {
    let root = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    let list = b"<< /Type /Pages /Kids [ 3 0 R 2 0 R 2 0 R ] /Parent 2 0 R >>".to_vec();
    let page = b"<< /Type /Page /Contents 4 0 R /Resources << /XObject << /A 5 0 R /B 6 0 R >> >> >>".to_vec();
    // Each drawing uses the other twice, and the size of a stream is the stream.
    let form = |s: &[u8]| stream("/Subtype /Form /Resources << /XObject << /A 5 0 R /B 6 0 R >> >>", s);
    let own = b"<< /Length 4 0 R >>\nstream\n/A Do /B Do\nendstream".to_vec();
    let b = pdf(&[root.clone(), list, page, own, form(b"/B Do /B Do"), form(b"/A Do /A Do")], "/Prev 15");
    survives(&b, "a.pdf", "drawings");
    let myself = stream("/Type /ObjStm /N 1 /First 4 /Extends 2 0 R", b"2 0 2 0 R");
    survives(&pdf(&[root.clone(), myself], ""), "a.pdf", "a stream inside itself");
    let deep = [b"<< /Pages ".to_vec(), vec![b'['; 1 << 20]].concat();
    survives(&pdf(&[deep], ""), "a.pdf", "depth");
    let sizes = b"<< /Type /Catalog /Pages 99999999999999999999 0 R /X -9999999999999 /Y 1.2.3.4--5 >>".to_vec();
    survives(&pdf(&[sizes], "/Prev 99999999999999999999"), "a.pdf", "sizes");
    // A chain of sectors that comes back to its start.
    let mut b = ole(&[("WordDocument", vec![0xec; 20_000]), ("1Table", vec![1; 9000])]);
    let table = u32::from_le_bytes(b[76..80].try_into().unwrap()) as usize;
    (0..128).for_each(|i| b[(table + 1) * 512 + i * 4..][..4].copy_from_slice(&[0; 4]));
    survives(&b, "a.doc", "sectors");
    survives("<a".repeat(500_000).as_bytes(), "a.html", "tags");
    survives("<a \">".repeat(300_000).as_bytes(), "a.html", "quotes");
    survives(&[b"{\\rtf1".to_vec(), vec![b'{'; 1 << 20]].concat(), "a.rtf", "groups");
    let parts = "Content-Type: multipart/mixed; boundary=a\n\n--a\n".repeat(20_000);
    survives(format!("Received: x\nFrom: a\nSubject: b\n{parts}").as_bytes(), "a.eml", "parts");
}
