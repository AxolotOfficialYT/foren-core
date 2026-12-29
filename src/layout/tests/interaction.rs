use super::*;
use crate::interaction::InteractionState;

fn with_state(markup:&str, state:InteractionState)->PageLayout {
    layout_html_with_interaction(
        markup,&mut css::DocumentStyles::default(),None,600.0,480.0,
        &mut FakeMeasurer,None,&HashMap::new(),state
    )
}

fn borders(layout:&PageLayout,color:Color)->Vec<(f32,f32,f32,f32,f32)> {
    layout.items.iter().filter_map(|item| match item {
        Item::Rect{x,y,w,h,border_color,border_width,..} if *border_color==color && *border_width>0.0 =>
            Some((*x,*y,*w,*h,*border_width)),
        _=>None,
    }).collect()
}

#[test]
fn keyboard_outline_follows_border_radius_and_never_resizes_the_element() {
    let markup=r#"<style>
        body {margin:20px}
        button {padding:2px; margin:0; border-radius:8px; border:1px solid black}
        button:focus-visible {outline-offset:3px;outline:solid #123456 2px}
        </style><button data-foren-node-id="41">Next</button><p>After</p>"#;
    let plain = with_state(markup,Default::default());
    let keyboard=with_state(markup,InteractionState {focused:Some(41),..Default::default()});
    let pointer=with_state(markup,InteractionState {focused:Some(41),pointer_focus:true,..Default::default()});
    let color=Color::rgb(18,52,86);
    assert_eq!(plain.node_boxes, keyboard.node_boxes);
    assert_eq!(texts(&plain),texts(&keyboard));
    assert_eq!(plain.height,keyboard.height);
    assert!(borders(&plain,color).is_empty() && borders(&pointer,color).is_empty());
    assert!(keyboard.outlined_nodes.contains(&41));
    let b=keyboard.node_boxes.iter().find(|b|b.node_id==41).unwrap();
    assert_eq!(borders(&keyboard,color),[(b.x-5.0,b.y-5.0,b.w+10.0,b.h+10.0,2.0)]);
    assert!(keyboard.items.iter().any(|it| matches!(it,Item::Rect {border_color,radius,..} if *border_color==color && *radius==13.0)));
}

#[test]
fn inline_outline_supports_current_color_offset_and_invalid_declarations() {
    let markup=r#"<style>
        a {color:#237aba; outline-style:solid;outline-color:currentColor;outline-width:.125em;
           outline-offset:-1px;outline-width:-2px;outline-offset:50%;outline:bogus}
        .off {outline:none}
        </style>
        <a data-foren-node-id="1" href="/">Paint</a>
        <a class="off" data-foren-node-id="2">Other</a>"#;
    let page=layout_of(markup,480.0,320.0);
    let b=page.node_boxes.iter().find(|b|b.node_id==1).unwrap();
    assert_eq!(borders(&page,Color::rgb(35,122,186)),[(b.x-1.0,b.y-1.0,b.w+2.0,b.h+2.0,2.0)]);
    assert_eq!(page.items.len(),page.item_transforms.len());
    assert_eq!(page.outlined_nodes,HashSet::from([1]));
}

#[test]
fn details_markers_point_to_state_and_can_be_replaced_by_author_styles() {
    let markers=|markup:&str| {
        let page=layout_of(markup,380.0,300.0);
        page.items.iter().filter_map(|it| match it{
            Item::Vector {ops,..}=> match ops.as_slice() {
                [VectorOp::Polygon {points,..}]=>Some(points.clone()), _=>None
            },
            _=>None
        }).collect::<Vec<_>>()
    };
    let closed=markers("<details><summary>Open</summary>Body</details>");
    let open=markers("<details open><summary>Close</summary>Body</details>");
    assert_eq!(closed.len(),1);
    assert_eq!(open.len(),1);
    assert!(closed[0][1].0 > closed[0][0].0 && closed[0][0].0 == closed[0][2].0);
    assert!(open[0][2].1 > open[0][0].1 && open[0][0].1 == open[0][1].1);
    for style in ["list-style:none","display:flex","display:none","visibility:hidden"]{
        assert!(markers(&format!("<details><summary style='{style}'>Title</summary>Body</details>")).is_empty(),"{style}");
    }
}

#[test]
fn closed_details_do_not_leak_content_or_hide_stylesheets() {
    let markup=r#"<details>
        <summary data-foren-node-id="1">Only</summary>
        <style>.outside{color:#405060}</style>
        <div style="display:flex!important" data-foren-node-id="2">Never</div>
        <input data-foren-node-id="3" placeholder="Secret">
        <a href="/none" data-foren-node-id="4">No</a>
        </details><p class="outside">Still</p>"#;
    let page=layout_of(markup,450.0,320.0);
    assert_eq!(texts(&page).iter().map(|t|t.0).collect::<Vec<_>>(),["Only","Still"]);
    assert!(page.form_controls.is_empty());
    assert!(page.hit_regions.iter().all(|r| r.node_id==1));
    assert!(page.items.iter().any(|it|matches!(it,Item::Text{text,color,..} if text=="Still" && *color==Color::rgb(64,80,96))));
    let doc=crate::html::parse(markup);
    let page=layout_document(&doc,None,&[],450.0,320.0,&mut FakeMeasurer);
    assert!(page.form_controls.is_empty());
    assert!(doc.text_content().contains("Never"));
}

#[test]
fn static_tab_order_uses_link_ancestors_and_preserves_the_original_hits() {
    let markup=r#"<a data-foren-node-id="5" href="/path"><span data-foren-node-id="6">Next</span></a>
        <a data-foren-node-id="9" tabindex="1" href='#first'>First</a>
        <span tabindex="-1" data-foren-node-id="10">Pointer</span>"#;
    let page=layout_of(markup,420.0,300.0);
    let nav=&page.navigation;
    assert_eq!(nav.advance(None,false),Some(9));
    assert_eq!(nav.advance(Some(9),false),Some(5));
    assert_eq!(nav.advance(Some(5),false),None);
    assert_eq!(nav.advance(None,true),Some(5));
    assert_eq!(nav.pointer_focus(10),Some(10));
    assert_eq!(nav.pointer_focus(6),Some(5));
    let b=page.node_boxes.iter().find(|b|b.node_id==5).unwrap();
    assert_eq!(page.hit_test(b.x+b.w*0.5,b.y+b.h*0.5,0.0),Some(6));
}

#[test]
fn first_paint_respects_group_order_and_anonymous_summary_hit_bounds() {
    let layout=layout_of(r#"
        <div><details data-foren-node-id="1" name="g" open>Body</details></div>
        <details data-foren-node-id="2" name="g" open><summary>Two</summary>Hidden</details>
        <details name="" open><summary>Third</summary>Visible</details>"#,480.0,320.0);
    let text=texts(&layout);
    assert_eq!(text.iter().map(|t|t.0).collect::<Vec<_>>(),["Details","Body","Two","Third","Visible"]);
    for item in &layout.items {
        if let Item::Text{text,..}=item {
            let (x,y,w,h)=item.bounds();
            let id=layout.hit_test(x+w/2.0,y+h/2.0,0.0);
            match text.as_str() {
                "Details"=>assert_eq!(id,Some(1)),
                "Body"=>assert_ne!(id,Some(1)),
                _=>{}
            }
        }
    }
}
