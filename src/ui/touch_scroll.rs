//! Gesture arbitration for the main vertical workspace (Iced 0.14).
//! Delay child touch presses until a tap is established; a drag scrolls
//! the viewport directly, without activating a button or text input.
use crate::{Message,Page};
use iced::{Element,Event,Length,Point,Rectangle,Size,Vector,Theme,Renderer,touch,mouse};
use iced::advanced::{Widget,Clipboard,Shell,Layout,layout,renderer,overlay,widget::{Tree,tree,Operation,Id,operation}};
use iced::widget::Scrollable;

const SLOP:f32=9.0;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Axis{Vertical,Horizontal}
fn classify(start:Point,end:Point)->Option<Axis>{
    let dx=(end.x-start.x).abs();let dy=(end.y-start.y).abs();
    if dx.max(dy)<SLOP{None}else if dy>=dx{Some(Axis::Vertical)}else{Some(Axis::Horizontal)}
}
#[derive(Clone,Copy)]
struct Gesture{finger:touch::Finger,start:Point,last:Point,axis:Option<Axis>}
struct State{page:Page,gesture:Option<Gesture>}
struct TouchWorkspace<'a>{page:Page,inner:Element<'a,Message>}
pub(crate) fn workspace<'a>(page:Page,inner:Scrollable<'a,Message>)->Element<'a,Message>{
    Element::new(TouchWorkspace{page,inner:inner.into()})
}

/// Operate on the main scroller directly, or the first horizontal child
/// under the original contact. Never send a drag to a text field/button.
struct Pan{axis:Axis,origin:Point,delta:f32,root:bool,done:bool}
impl Operation for Pan{
    fn traverse(&mut self,children:&mut dyn FnMut(&mut dyn Operation)){
        if !self.done&&self.axis==Axis::Horizontal{children(self);}
    }
    fn scrollable(&mut self,_:Option<&Id>,bounds:Rectangle,content:Rectangle,translation:Vector,state:&mut dyn operation::Scrollable){
        if self.done{return;}
        if self.root{
            self.root=false;
            if self.axis==Axis::Vertical{
                state.scroll_by(operation::scrollable::AbsoluteOffset{x:0.0,y:self.delta},bounds,content);
                self.done=true;
            }else{
                self.origin=self.origin+translation;
            }
        }else if self.axis==Axis::Horizontal&&bounds.contains(self.origin)&&content.width>bounds.width+1.0{
            state.scroll_by(operation::scrollable::AbsoluteOffset{x:self.delta,y:0.0},bounds,content);
            self.done=true;
        }
    }
}
impl Widget<Message,Theme,Renderer> for TouchWorkspace<'_>{
    fn size(&self)->Size<Length>{self.inner.as_widget().size()}
    fn size_hint(&self)->Size<Length>{self.inner.as_widget().size_hint()}
    fn tag(&self)->tree::Tag{tree::Tag::of::<State>()}
    fn state(&self)->tree::State{tree::State::new(State{page:self.page,gesture:None})}
    fn children(&self)->Vec<Tree>{vec![Tree::new(self.inner.as_widget())]}
    fn diff(&self,tree:&mut Tree){
        let s=tree.state.downcast_mut::<State>();
        if s.page!=self.page{s.page=self.page;s.gesture=None;}
        tree.children[0].diff(self.inner.as_widget());
    }
    fn layout(&mut self,tree:&mut Tree,renderer:&Renderer,limits:&layout::Limits)->layout::Node{
        self.inner.as_widget_mut().layout(&mut tree.children[0],renderer,limits)
    }
    fn draw(&self,tree:&Tree,renderer:&mut Renderer,theme:&Theme,style:&renderer::Style,layout:Layout<'_>,cursor:mouse::Cursor,viewport:&Rectangle){
        self.inner.as_widget().draw(&tree.children[0],renderer,theme,style,layout,cursor,viewport)
    }
    fn operate(&mut self,tree:&mut Tree,layout:Layout<'_>,renderer:&Renderer,operation:&mut dyn Operation){
        self.inner.as_widget_mut().operate(&mut tree.children[0],layout,renderer,operation)
    }
    fn mouse_interaction(&self,tree:&Tree,layout:Layout<'_>,cursor:mouse::Cursor,viewport:&Rectangle,renderer:&Renderer)->mouse::Interaction{
        self.inner.as_widget().mouse_interaction(&tree.children[0],layout,cursor,viewport,renderer)
    }
    fn overlay<'b>(&'b mut self,tree:&'b mut Tree,layout:Layout<'b>,renderer:&Renderer,viewport:&Rectangle,translation:Vector)->Option<overlay::Element<'b,Message,Theme,Renderer>>{
        self.inner.as_widget_mut().overlay(&mut tree.children[0],layout,renderer,viewport,translation)
    }
    fn update(&mut self,tree:&mut Tree,event:&Event,layout:Layout<'_>,cursor:mouse::Cursor,renderer:&Renderer,clipboard:&mut dyn Clipboard,shell:&mut Shell<'_,Message>,viewport:&Rectangle){
        let state=tree.state.downcast_mut::<State>();
        let bounds=layout.bounds();
        match event.clone(){
            Event::Touch(touch::Event::FingerPressed{id,position})=>{
                if state.gesture.is_some(){shell.capture_event();return;}
                // Leave the native scrollbar grab lane and out-of-viewport touches alone.
                if bounds.contains(position)&&viewport.contains(position)&&position.x<bounds.x+bounds.width-12.0{
                    state.gesture=Some(Gesture{finger:id,start:position,last:position,axis:None});
                    shell.capture_event();return;
                }
            }
            Event::Touch(touch::Event::FingerMoved{id,position})=>{
                if let Some(g)=state.gesture.as_mut(){
                    if g.finger!=id{shell.capture_event();return;}
                    if g.axis.is_none(){g.axis=classify(g.start,position);}
                    if let Some(axis)=g.axis{
                        let delta=match axis{Axis::Vertical=>g.last.y-position.y,Axis::Horizontal=>g.last.x-position.x};
                        let mut pan=Pan{axis,origin:g.start,delta,root:true,done:false};
                        self.inner.as_widget_mut().operate(&mut tree.children[0],layout,renderer,&mut pan);
                        g.last=position;
                        shell.request_redraw();
                    }
                    shell.capture_event();return;
                }
            }
            Event::Touch(touch::Event::FingerLifted{id,position})=>{
                if let Some(g)=state.gesture{
                    if g.finger!=id{shell.capture_event();return;}
                    state.gesture=None;
                    // Replay only a genuine tap, at the same target, never a drag.
                    if g.axis.is_none()&&classify(g.start,position).is_none()&&bounds.contains(position)&&viewport.contains(position){
                        let cursor=mouse::Cursor::Available(g.start);
                        let child=self.inner.as_widget_mut();
                        // Each replay is a distinct event. Reusing the outer shell
                        // lets a captured press suppress the release in child containers.
                        for event in [touch::Event::FingerPressed{id,position:g.start},touch::Event::FingerLifted{id,position:g.start}]{
                            let mut messages=Vec::new();
                            let mut replay=Shell::new(&mut messages);
                            child.update(&mut tree.children[0],&Event::Touch(event),layout,cursor,renderer,clipboard,&mut replay,viewport);
                            shell.merge(replay,|message|message);
                        }
                        shell.publish(Message::ToothDragEnd);
                    }
                    shell.request_redraw();
                    shell.capture_event();return;
                }
            }
            Event::Touch(touch::Event::FingerLost{id,..})=>{
                if state.gesture.is_some_and(|g|g.finger==id){state.gesture=None;shell.capture_event();return;}
            }
            Event::Window(iced::window::Event::Unfocused)=>{state.gesture=None;}
            _=>{}
        }
        self.inner.as_widget_mut().update(&mut tree.children[0],event,layout,cursor,renderer,clipboard,shell,viewport);
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn distinguish_tap_and_direction(){
        let start=Point::new(100.0,100.0);
        assert_eq!(classify(start,Point::new(104.0,105.0)),None);
        assert_eq!(classify(start,Point::new(102.0,125.0)),Some(Axis::Vertical));
        assert_eq!(classify(start,Point::new(70.0,102.0)),Some(Axis::Horizontal));
    }
}
