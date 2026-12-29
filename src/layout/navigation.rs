//! Native keyboard navigation for documents that release their worker.

use super::{Element, Node, NodeBox};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Navigation {
    /// Tab stops in positive tabindex order, then document order.
    stops: Vec<u32>,
    links: HashMap<u32, String>,
    /// Children of a link or focusable container inherit its click target.
    owners: HashMap<u32,u32>,
}

impl Navigation {
    pub fn pointer_focus(&self, node: u32) -> Option<u32> {
        self.owners.get(&node).copied()
    }

    pub fn href(&self, node:u32) -> Option<&str> {
        self.links.get(&node).map(String::as_str)
    }

    pub fn advance(&self,current:Option<u32>,backwards:bool) -> Option<u32> {
        match self.stops.iter().position(|id| Some(*id)==current) {
            None if backwards => self.stops.last().copied(),
            None => self.stops.first().copied(),
            Some(i) if backwards => i.checked_sub(1).map(|p|self.stops[p]),
            Some(i) => self.stops.get(i+1).copied(),
        }
    }

    pub(super) fn collect(doc:&Element, boxes:&mut Vec<NodeBox>) -> Self {
        let mut nav = Self::default();
        if boxes.is_empty() {return nav;}
        let mut positions:HashMap<_,_> = boxes.iter().enumerate().map(|(i,b)|(b.node_id,i)).collect();
        let mut order = Vec::new();
        // An inline link may consist entirely of a nested span or image. Keep
        // the innermost hit region and use its box for a missing focus or
        // fragment destination, without changing the order of pointer hits.
        let mut unboxed = Vec::new();
        let mut stack = vec![(doc,None,0,false)];
        while let Some((el,mut owner,depth,inert)) = stack.pop() {
            unboxed.truncate(depth);
            let inert = inert || el.attrs.iter().any(|(k,_)| k=="inert");
            if let Some(id) = el.attr("data-foren-node-id").and_then(|v|v.parse::<u32>().ok()) {
                let href = (el.name=="a").then(||el.attr("href")).flatten();
                let tab = el.attr("tabindex").and_then(|v|v.trim().parse::<i32>().ok());
                let focusable = !inert && (href.is_some() || tab.is_some());
                if focusable {
                    owner=Some(id);
                    if let Some(href) = href {nav.links.insert(id,href.into());}
                    let rank = tab.unwrap_or(0);
                    if rank>=0 {order.push((if rank==0 {u32::MAX} else {rank as u32}, id));}
                }
                if let Some(owner)=owner.filter(|_|!inert) {nav.owners.insert(id,owner);}
                if let Some(&pos)=positions.get(&id) {
                    if boxes[pos].keyboard_visible() {
                        for &parent in unboxed.iter().rev() {
                            if positions.contains_key(&parent) {break;}
                            positions.insert(parent,boxes.len());
                            boxes.push(NodeBox {node_id:parent,..boxes[pos]});
                        }
                    }
                } else if focusable || el.attr("id").is_some() || matches!(el.name.as_str(),"a"|"summary") {
                    unboxed.push(id);
                }
            }
            stack.extend(el.children.iter().rev().filter_map(|child|match child {
                Node::Element(child) => Some((child,owner,unboxed.len(),inert)),
                Node::Text(_) => None,
            }));
        }
        order.sort_by_key(|&(rank,_)|rank);
        nav.stops = order.into_iter().filter_map(|(_,id)|{
            positions.get(&id).filter(|&&pos|boxes[pos].keyboard_visible()).map(|_|id)
        }).collect();
        nav
    }
}
