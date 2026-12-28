use eyre::{Result, eyre};
use kurbo::{Point, Rect, Vec2};
use peniko::Color;
use taffy::tree::TraversePartialTree;
use vello::Scene;
use winit::dpi::PhysicalSize;

use crate::{
    InputState,
    element::{Element, ElementBuilder},
};

trait TaffyTreeExt {
    fn for_tree<T: Copy>(
        &mut self,
        stack: &mut Vec<(taffy::NodeId, T)>,
        root: taffy::NodeId,
        payload: T,
        visit: impl FnMut(&mut taffy::TaffyTree<Element>, taffy::NodeId, T) -> Result<T>,
    ) -> Result<()>;
}
impl TaffyTreeExt for taffy::TaffyTree<Element> {
    fn for_tree<T: Copy>(
        &mut self,
        stack: &mut Vec<(taffy::NodeId, T)>,
        root: taffy::NodeId,
        payload: T,
        mut visit: impl FnMut(&mut taffy::TaffyTree<Element>, taffy::NodeId, T) -> Result<T>,
    ) -> Result<()> {
        stack.clear();
        stack.push((root, payload));
        while let Some((node, value)) = stack.pop() {
            let next = visit(self, node, value)?;
            for index in (0..self.child_count(node)).rev() {
                stack.push((self.get_child_id(node, index), next));
            }
        }
        Ok(())
    }
}

pub struct View {
    taffy: taffy::TaffyTree<Element>,
    root_node: taffy::NodeId,
    node_stack: Vec<(taffy::NodeId, ())>,
    layout_stack: Vec<(taffy::NodeId, Point)>,
    layout_dirty: bool,
}
impl View {
    pub fn new(root_builder: ElementBuilder) -> Result<Self> {
        let mut taffy = taffy::TaffyTree::new();
        let root_node = root_builder.into_taffy_node(&mut taffy)?;
        Ok(Self {
            taffy,
            root_node,
            node_stack: Vec::new(),
            layout_stack: Vec::new(),
            layout_dirty: false,
        })
    }
    pub fn root_node(&self) -> taffy::NodeId {
        self.root_node
    }
    pub fn new_leaf(&mut self, builder: ElementBuilder) -> Result<taffy::NodeId> {
        builder.into_taffy_node(&mut self.taffy)
    }
    pub fn add_child(&mut self, parent: taffy::NodeId, child: taffy::NodeId) -> Result<()> {
        self.taffy.add_child(parent, child)?;
        Ok(())
    }
    pub fn make_scene(&mut self) -> Result<Scene> {
        let mut scene = Scene::new();
        self.taffy.for_tree(
            &mut self.node_stack,
            self.root_node,
            (),
            |taffy, node, _| {
                if let Some(element) = taffy.get_node_context(node) {
                    element.paint(&mut scene)?;
                }
                Ok(())
            },
        )?;
        Ok(scene)
    }
    pub fn base_color(&self) -> Option<Color> {
        Some(
            self.taffy
                .get_node_context(self.root_node)?
                .style
                .background_color,
        )
    }
    pub fn resize(&mut self, size: PhysicalSize<u32>) -> Result<()> {
        self.taffy.compute_layout(
            self.root_node,
            taffy::Size {
                width: taffy::AvailableSpace::Definite(size.width as f32),
                height: taffy::AvailableSpace::Definite(size.height as f32),
            },
        )?;
        self.layout_dirty = true;
        Ok(())
    }
    pub fn compute(&mut self, input_state: &InputState) -> Result<()> {
        let mut hit_node = None;
        if self.layout_dirty {
            self.taffy.for_tree(
                &mut self.layout_stack,
                self.root_node,
                Point::new(0., 0.),
                |taffy, node, parent_position| {
                    let layout = taffy.layout(node)?;
                    let position = parent_position
                        + Vec2::new(layout.location.x as f64, layout.location.y as f64);
                    let rect = Rect::new(
                        position.x,
                        position.y,
                        position.x + layout.size.width as f64,
                        position.y + layout.size.height as f64,
                    );
                    let element = taffy
                        .get_node_context_mut(node)
                        .ok_or_else(|| eyre!("节点缺少 Element"))?;
                    element.rect = rect;
                    if input_state
                        .mouse_state
                        .position
                        .is_some_and(|point| element.rect.contains(point))
                    {
                        hit_node = Some(node);
                    }
                    element.reset();
                    Ok(position)
                },
            )?;
            self.layout_dirty = false;
        } else {
            self.taffy.for_tree(
                &mut self.node_stack,
                self.root_node,
                (),
                |taffy, node, _| {
                    let element = taffy
                        .get_node_context_mut(node)
                        .ok_or_else(|| eyre!("节点缺少 Element"))?;
                    if input_state
                        .mouse_state
                        .position
                        .is_some_and(|point| element.rect.contains(point))
                    {
                        hit_node = Some(node);
                    }
                    element.reset();
                    Ok(())
                },
            )?;
        }
        while let Some(node) = hit_node {
            if let Some(element) = self.taffy.get_node_context_mut(node) {
                element.hit(input_state.mouse_state);
            }
            hit_node = self.taffy.parent(node);
        }
        Ok(())
    }
}
