//! Transient page state shared by the style engine and the live DOM.
//! UI ids identify rendered nodes. The script arena uses its own indices.

use crate::html::{Element, Node};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InteractionState<Id = u32> {
    pub hovered: Option<Id>,
    pub focused: Option<Id>,
    pub active: Option<Id>,
    pub target: Option<Id>,
    /// Pointer focus still gets a visible indicator on text editors.
    pub pointer_focus: bool,
}

pub fn accepts_text(tag: &str, input_type: Option<&str>) -> bool {
    tag == "textarea" || (tag == "input" && !matches!(
        input_type.unwrap_or("").to_ascii_lowercase().as_str(),
        "button" | "submit" | "reset" | "checkbox" | "radio" | "file" | "image" |
        "range" | "color" | "hidden"
    ))
}

fn reserved(name: &str) -> bool {
    const ATTRS: &[&str] = &["data-foren-hovered", "data-foren-focused",
        "data-foren-focus-within", "data-foren-focus-visible", "data-foren-active",
        "data-foren-target", "data-foren-disclosure", "data-foren-collapsed", "data-foren-fallback"];
    name != "data-foren-node-id"
        && name.get(..11).is_some_and(|s| s.eq_ignore_ascii_case("data-foren-"))
        && ATTRS.iter().any(|a| name.eq_ignore_ascii_case(a))
}

/// Avoid cloning a caller-owned tree when no rendering annotations are needed.
pub(crate) fn needs_preparation(el: &Element) -> bool {
    let mut stack = vec![el];
    while let Some(el) = stack.pop() {
        if el.name == "details" || el.attrs.iter().any(|(k,_)| reserved(k)) {
            return true;
        }
        stack.extend(el.children.iter().filter_map(element));
    }
    false
}

fn element(node:&Node)->Option<&Element> {
    match node { Node::Element(el)=>Some(el),Node::Text(_)=>None }
}

fn element_mut(node:&mut Node)->Option<&mut Element> {
    match node { Node::Element(el)=>Some(el),Node::Text(_)=>None }
}

/// Copy a borrowed document only when it needs cleaning. Avoid recursive
/// Clone on the input tree, which can be much deeper than the layout limit.
pub(crate) fn render_copy(doc:&Element) -> Element {
    fn shallow(el:&Element) -> Element {
        Element {name: el.name.clone(), attrs: el.attrs.clone(),children:Vec::new()}
    }
    let mut copy = shallow(doc);
    let mut stack = vec![(doc,&mut copy)];
    while let Some((src,dst))=stack.pop() {
        dst.children = src.children.iter().map(|n|match n{
            Node::Element(e)=>Node::Element(shallow(e)),
            Node::Text(s)=>Node::Text(s.clone()),
        }).collect();
        stack.extend(src.children.iter().filter_map(element)
            .zip(dst.children.iter_mut().filter_map(element_mut)));
    }
    copy
}

fn mark(el: &mut Element, name: &str) {
    el.attrs.push((name.into(), Some(String::new())));
}

#[derive(Default)]
struct Marks {
    hovered: bool,
    focused: bool,
    within: bool,
    active: bool,
    target: bool,
}

impl InteractionState {
    /// Locate the first matching node for each id in document order. Both
    /// passes use preorder indices, including for ancestors without a node id.
    fn paths(mut self, doc:&Element) -> std::collections::HashMap<usize, Marks> {
        let mut marks = std::collections::HashMap::<usize,Marks>::new();
        let mut path=Vec::new();
        let mut stack=vec![(doc,0)];
        let mut index=0;
        while let Some((el,depth))=stack.pop() {
            if self.hovered.is_none() && self.active.is_none() && self.focused.is_none() && self.target.is_none() {break;}
            path.truncate(depth);
            path.push(index);
            if let Some(id) = el.attr("data-foren-node-id").and_then(|v|v.trim().parse::<u32>().ok()) {
                if self.hovered == Some(id) {
                    self.hovered=None;
                    for &i in &path {marks.entry(i).or_default().hovered=true;}
                }
                if self.active == Some(id) {
                    self.active=None;
                    for &i in &path {marks.entry(i).or_default().active=true;}
                }
                if self.focused == Some(id) {
                    self.focused=None;
                    for &i in &path {marks.entry(i).or_default().within=true;}
                    marks.entry(index).or_default().focused=true;
                }
                if self.target == Some(id) {
                    self.target=None;
                    marks.entry(index).or_default().target=true;
                }
            }
            index+=1;
            stack.extend(el.children.iter().rev().filter_map(element).map(|child|(child,depth+1)));
        }
        marks
    }

    /// Annotate a disposable layout snapshot without trusting page markup.
    pub(crate) fn prepare(self, doc: &mut Element) {
        let marks = self.paths(doc);
        let mut stack = vec![&mut *doc];
        let mut index = 0;
        let mut disclosures = false;
        let mut open_groups = std::collections::HashSet::new();
        while let Some(el) = stack.pop() {
            el.attrs.retain(|(k,_)| !reserved(k));
            if el.name == "details" {
                disclosures = true;
                // The initial paint precedes the script worker's first update.
                // Apply the same first-open rule here in source order.
                if el.attrs.iter().any(|(k,_)| k=="open") {
                    if let Some(name) = el.attr("name").filter(|s|!s.is_empty()) {
                        if !open_groups.insert(name.to_owned()) {
                            el.attrs.retain(|(k,_)|k!="open");
                        }
                    }
                }
            }
            if let Some(m) = marks.get(&index).filter(|_|el.name!="#document") {
                if m.hovered {mark(el,"data-foren-hovered");}
                if m.active {mark(el,"data-foren-active");}
                if m.target {mark(el,"data-foren-target");}
                if m.within {mark(el,"data-foren-focus-within");}
                if m.focused {
                    mark(el,"data-foren-focused");
                    if !self.pointer_focus || accepts_text(&el.name,el.attr("type")) {
                        mark(el,"data-foren-focus-visible");
                    }
                }
            }
            index+=1;
            stack.extend(el.children.iter_mut().rev().filter_map(element_mut));
        }
        // Only now can inserting an anonymous heading change the tree order.
        if disclosures {
            let mut stack = vec![doc];
            while let Some(el)=stack.pop() {
                if el.name=="details" { prepare_details(el); }
                stack.extend(el.children.iter_mut().filter_map(element_mut));
            }
        }
    }
}

/// A disclosure renders the first direct summary before its body. Retain
/// hidden elements for structural selectors and suppress their boxes even
/// when author rules set an explicit display type.
fn prepare_details(el: &mut Element) {
    let open = el.attrs.iter().any(|(k,_)| k=="open");
    let heading = el.children.iter().position(|node| matches!(node, Node::Element(e) if e.name=="summary"));
    let mut summary = if let Some(index) = heading {
        el.children.remove(index)
    } else {
        // Only the anonymous heading should trigger the default action. Keep
        // the surrounding body out of its hit region, including raw text.
        let attrs = el.attrs.iter().filter(|(k,_)| k=="data-foren-node-id").cloned().collect();
        mark(el, "data-foren-fallback");
        Node::Element(Element { name: "summary".into(), attrs, children: vec![Node::Text("Details".into())] })
    };
    if let Node::Element(heading) = &mut summary {
        heading.attrs.push(("data-foren-disclosure".into(), Some(if open {"open"} else {"closed"}.into())));
    }
    if !open {
        el.children.retain_mut(|node| match node {
            Node::Element(child) => {mark(child,"data-foren-collapsed"); true}
            Node::Text(_) => false,
        });
    }
    el.children.insert(0,summary);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{css::{DocumentStyles, Viewport},html};

    #[test]
    fn deep_interaction_paths_and_borrowed_copies_use_bounded_stack() {
        let doc = html::parse(&format!(
            "<main data-foren-focus-visible>{}<details><summary data-foren-node-id='41'>End</summary></details>{}</main>",
            "<div>".repeat(12000), "</div>".repeat(12000)
        ));
        assert!(needs_preparation(&doc));
        let mut copy = render_copy(&doc);
        InteractionState {hovered: Some(41), focused: Some(41), active: Some(41), target: Some(41), ..Default::default()}.prepare(&mut copy);
        let main = copy.find("main").unwrap();
        for attr in ["data-foren-hovered","data-foren-focus-within","data-foren-active"] {
            assert_eq!(main.attr(attr),Some(""));
        }
        assert!(main.attr("data-foren-focus-visible").is_none());
        let target = copy.find("summary").unwrap();
        assert_eq!(target.attr("data-foren-target"), Some(""));
        assert_eq!(target.attr("data-foren-focus-visible"),Some(""));
        assert!(doc.find("summary").unwrap().attr("data-foren-disclosure").is_none());
    }

    #[test]
    fn focus_and_target_are_unique_and_private_render_marks_are_cleared() {
        let mut doc=html::parse("<main data-foren-target data-foren-collapsed data-foren-active>
            <input data-foren-node-id=8><button data-foren-node-id=8 data-foren-disclosure=open data-foren-hovered data-foren-focus-visible data-foren-focus-within data-foren-focused>Impostor</button></main>");
        InteractionState {focused:Some(8),target:Some(8),pointer_focus:true,..Default::default()}.prepare(&mut doc);
        let input = doc.find("input").unwrap();
        assert_eq!(input.attr("data-foren-focus-visible"),Some(""));
        assert_eq!(input.attr("data-foren-target"),Some(""));
        assert!(!doc.find("button").unwrap().attrs.iter().any(|(k,_)| reserved(k)));
        assert_eq!(doc.find("main").unwrap().attrs.iter().filter(|(k,_)|reserved(k)).count(),1);
    }

    #[test]
    fn active_styles_invalidate_only_when_referenced_state_changes() {
        let doc=html::parse(r#"<style>
          @media (min-width:500px) {
            div:has(:is(a:focus-visible, p:target)) {color:red}
            div:not(:active) {color:blue}
          }
          @media (max-width:499px) { :where(input:focus-within) {color:green} }
          </style>"#);
        let mut styles=DocumentStyles::default();
        let state=InteractionState {hovered:Some(5),focused:Some(2),active:Some(3),target:Some(4),pointer_focus:true};
        styles.for_viewport(&doc,Viewport{width:720.0,height:480.0});
        assert_eq!(styles.relevant_state(state),InteractionState{hovered:None,..state});
        styles.for_viewport(&doc,Viewport{width:380.0,height:640.0});
        assert_eq!(styles.relevant_state(state),InteractionState{focused:Some(2),..Default::default()});
        styles.for_viewport(&html::parse("<div>Hello</div>"),Viewport{width:380.0,height:640.0});
        assert_eq!(styles.relevant_state(state),InteractionState::default());
    }
}
