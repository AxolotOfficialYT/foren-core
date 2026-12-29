use foren_core::{css, html, layout, net, url::Url};

struct M;
impl layout::TextMeasurer for M {
    fn width(&mut self, text: &str, _bold: bool, _mono: bool, size: f32, _family: Option<&str>) -> f32 {
        text.chars().count() as f32 * size * 0.52
    }
}

fn main() {
    let url_str = std::env::args().nth(1).expect("usage: dump <url>");
    let url = Url::parse(&url_str).unwrap();
    let response = net::fetch(&url).unwrap();
    println!("status={} body={} final={}", response.status, response.body.len(), response.final_url);
    let body_text = response.body_text();
    let doc = html::parse(&body_text);
    println!("title={:?}", css::document_title(&doc));
    println!("stylesheets in doc={}", css::collect_stylesheets(&doc).len());
    let base = Url::parse(&response.final_url.to_string()).ok();
    let mut out = String::new();
    let mut hrefs = Vec::new();
    collect(&doc, &mut hrefs);
    println!("linked stylesheets={}", hrefs.len());
    for href in hrefs.into_iter().take(8) {
        let Some(u) = base.as_ref().and_then(|b| b.join(&href).ok()) else { continue };
        match net::fetch(&u) {
            Ok(r) => {
                println!("  css {} status={} len={}", u, r.status, r.body.len());
                if (200..300).contains(&r.status) && r.body.len() < 3_000_000 {
                    out.push_str("<style>"); out.push_str(&r.body_text().replace("</style", "<\\/style")); out.push_str("</style>");
                }
            }
            Err(e) => println!("  css {} ERR {e}", u),
        }
    }
    let full = format!("{out}{body_text}");
    let doc = html::parse(&full);
    let sheets = css::collect_stylesheets(&doc);
    println!("total style elements={}", sheets.len());
    let layout = layout::layout_document(&doc, base.as_ref(), &sheets, 1280.0, 800.0, &mut M);
    let mut texts = 0; let mut rects = 0; let mut imgs = 0; let mut rules = 0;
    for it in &layout.items {
        match it { layout::Item::Text{..} => texts += 1, layout::Item::Rect{..} | layout::Item::GradientRect{..} => rects += 1, layout::Item::Image{..} => imgs += 1, layout::Item::Rule{..} => rules += 1, layout::Item::PushClip{..} | layout::Item::PopClip | layout::Item::PushFixed | layout::Item::PopFixed | layout::Item::Canvas{..} | layout::Item::Vector{..} | layout::Item::BoxShadow{..} => {} }
    }
    println!("layout: w={} h={} bg={:?} items={} texts={} rects={} imgs={} rules={}", layout.width, layout.height, layout.background, layout.items.len(), texts, rects, imgs, rules);
    let mut shown = 0;
    for it in &layout.items {
        if let layout::Item::Text { x, y, text, size, color, .. } = it {
            if *y >= 0.0 && *y < 900.0 && shown < 25 {
                println!("  text @({:.0},{:.0}) size={:.0} color={:?}: {:?}", x, y, size, color, text);
                shown += 1;
            }
        }
    }
    let mut rc = 0;
    for it in &layout.items {
        if let layout::Item::Rect { x, y, w, h, color, gradient, border_width, .. } = it {
            if rc < 22 { println!("  rect @({:.0},{:.0}) {:.0}x{:.0} color={:?} grad={} bw={:.1}", x, y, w, h, color, gradient.is_some(), border_width); rc += 1; }
        }
    }
    let mut big_rects = 0;
    for it in &layout.items {
        if let layout::Item::Rect { w, h, color, .. } = it {
            if *w > 2000.0 || *h > 2000.0 { big_rects += 1; if big_rects < 6 { println!("  big rect w={w:.0} h={h:.0} color={color:?}"); } }
        }
    }
}

fn collect(el: &html::Element, out: &mut Vec<String>) {
    for child in &el.children {
        if let html::Node::Element(e) = child {
            if e.name == "link" {
                let rel = e.attr("rel").unwrap_or("").to_ascii_lowercase();
                if rel.split_whitespace().any(|p| p == "stylesheet") {
                    if let Some(href) = e.attr("href") { out.push(href.to_string()); }
                }
            }
            collect(e, out);
        }
    }
}
