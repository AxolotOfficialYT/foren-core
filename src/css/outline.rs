//! CSS outlines are painted around the border without consuming layout space.

use super::{length_contains_percent, parse_border_style_token, parse_length, resolve_color_value, split_value_tokens, BorderStyle, Color, ComputedStyle, ResolveCtx};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub style: BorderStyle,
    pub width: f32,
    pub offset: f32,
    pub color: Option<Color>,
}

impl Default for Outline {
    fn default() -> Self {
        Self {style: BorderStyle::None, width: 3.0, offset: 0.0, color: None}
    }
}

impl Outline {
    pub fn paint(&self, current:Color) -> Option<OutlinePaint> {
        let color = self.color.unwrap_or(current);
        if self.style.is_none() || self.width <= 0.0 || color.a == 0 {return None;}
        Some(OutlinePaint {color,offset:self.offset,width:self.width})
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OutlinePaint {
    pub width: f32,
    pub offset: f32,
    pub color: Color,
}

fn length(value:&str, style:&ComputedStyle, ctx:&ResolveCtx)->Option<f32> {
    let len=parse_length(value)?;
    if length_contains_percent(&len) {return None;}
    let px=ctx.len(&len,style,0.0);
    px.is_finite().then_some(px)
}

fn width(value:&str, style:&ComputedStyle, ctx:&ResolveCtx)->Option<f32> {
    match value.to_ascii_lowercase().as_str() {
        "thin"=>Some(1.0),
        "medium"=>Some(3.0),
        "thick"=>Some(5.0),
        _=>length(value,style,ctx).filter(|px|*px>=0.0),
    }
}

fn line(value:&str)->Option<BorderStyle> {
    if value.eq_ignore_ascii_case("auto") {Some(BorderStyle::Solid)}
    else {parse_border_style_token(value).filter(|s|*s!=BorderStyle::Hidden)}
}

fn color(value:&str,style:&ComputedStyle)->Option<Option<Color>> {
    if value.eq_ignore_ascii_case("currentcolor") {Some(None)}
    else {resolve_color_value(value,style).map(Some)}
}

pub(super) fn apply(style:&mut ComputedStyle, prop:&str, value:&str, ctx:&ResolveCtx) {
    match prop {
        "outline-offset"=>if let Some(px)=length(value,style,ctx) {style.outline.offset=px;},
        "outline-color"=>if let Some(c)=color(value,style) {style.outline.color=c;},
        "outline-width"=>if let Some(px)=width(value,style,ctx) {style.outline.width=px;},
        "outline-style"=>if let Some(line)=line(value) {style.outline.style=line;},
        "outline"=>{
            let mut line_style=None;
            let mut line_color=None;
            let mut line_width=None;
            for token in split_value_tokens(value) {
                if let Some(s)=line(token) {
                    if line_style.replace(s).is_some(){return;}
                } else if let Some(w)=width(token,style,ctx) {
                    if line_width.replace(w).is_some(){return;}
                } else if let Some(c)=color(token,style) {
                    if line_color.replace(c).is_some(){return;}
                } else {return;}
            }
            // The shorthand resets all components except outline-offset.
            style.outline=Outline {
                style:line_style.unwrap_or(BorderStyle::None),
                width:line_width.unwrap_or(3.0),
                color:line_color.flatten(),
                offset:style.outline.offset,
            };
        }
        _=>{}
    }
}
