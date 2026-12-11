//! On-demand indexed topology diagnostics. No repair, welding, file writes,
//! continuous work, or claim of suitability for clinical/manufacturing use.
use super::{Mesh,MAX_TRIANGLES};
use std::sync::{Arc,atomic::{AtomicBool,AtomicU64,Ordering}};
use futures_channel::oneshot;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub(crate) struct Report{
    pub faces:usize,pub edges:usize,pub boundary:usize,pub non_manifold:usize,
    pub inconsistent_winding:usize,pub degenerate:usize,
}
type Outcome=Result<Report,String>;
type Receiver=oneshot::Receiver<Outcome>;
static BUSY:AtomicBool=AtomicBool::new(false);
static TOKEN:AtomicU64=AtomicU64::new(1);
struct Lease;
impl Drop for Lease{fn drop(&mut self){BUSY.store(false,Ordering::Release);}}
#[derive(Debug,Default)]
pub(crate) struct State{
    pub open:bool,
    pending:Option<u64>,
    result:Option<Outcome>,
}
impl State{
    pub(crate) fn toggle(&mut self,mesh:Arc<Mesh>)->Option<(u64,Receiver)>{
        self.open=!self.open;
        if !self.open||self.pending.is_some()||self.result.as_ref().is_some_and(Result::is_ok){return None;}
        if BUSY.compare_exchange(false,true,Ordering::Acquire,Ordering::Relaxed).is_err(){
            self.result=Some(Err("Une analyse précédente se termine. Fermez puis rouvrez le contrôle.".into()));return None;
        }
        let lease=Lease;
        let token=TOKEN.fetch_add(1,Ordering::Relaxed);
        let(tx,rx)=oneshot::channel();
        if std::thread::Builder::new().name("novaviewer-integrity".into()).spawn(move||{
            let _lease=lease;
            let _=tx.send(analyze(&mesh));
        }).is_err(){self.result=Some(Err("Analyse indisponible.".into()));return None;}
        self.result=None;self.pending=Some(token);Some((token,rx))
    }
    pub(crate) fn finish(&mut self,token:u64,result:Outcome){
        if self.pending==Some(token){self.pending=None;self.result=Some(result);}
    }
}
// Encode endpoint indices and directed orientation into one u64.
// Source indices are <= 2 million, so the low 32 bits have room for direction.
fn edge(a:u32,b:u32)->u64{(u64::from(a.min(b))<<32)|(u64::from(a.max(b))<<1)|u64::from(a>b)}
fn degenerate(a:[f64;3],b:[f64;3],c:[f64;3])->bool{
    let mut u:[f64;3]=std::array::from_fn(|i|b[i]-a[i]);
    let mut v:[f64;3]=std::array::from_fn(|i|c[i]-a[i]);
    let scale=u.iter().chain(v.iter()).map(|x|x.abs()).fold(0.,f64::max);
    if scale==0.||!scale.is_finite(){return true;}
    for x in u.iter_mut().chain(v.iter_mut()){*x/=scale;}
    let cross=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
    // Scale-independent near-zero area threshold; not a physical tolerance.
    cross.iter().map(|x|x*x).sum::<f64>()<=1e-24
}
pub(crate) fn analyze(mesh:&Mesh)->Outcome{
    let faces=mesh.triangles();
    if faces.len()>MAX_TRIANGLES{return Err("Maillage hors limites.".into());}
    let mut edges=Vec::new();
    edges.try_reserve_exact(faces.len()*3).map_err(|_|"Mémoire insuffisante pour l’analyse.")?;
    let mut report=Report{faces:faces.len(),..Default::default()};
    let p=mesh.positions();
    for &[a,b,c] in faces{
        edges.extend([edge(a,b),edge(b,c),edge(c,a)]);
        if degenerate(p[a as usize],p[b as usize],p[c as usize]){report.degenerate+=1;}
    }
    edges.sort_unstable();
    let mut i=0;
    while i<edges.len(){
        let key=edges[i]>>1;let mut j=i+1;
        while j<edges.len()&&edges[j]>>1==key{j+=1;}
        report.edges+=1;
        match j-i{
            1=>report.boundary+=1,
            2 if edges[i]==edges[i+1]=>report.inconsistent_winding+=1,
            2=>(),
            _=>report.non_manifold+=1,
        }
        i=j;
    }
    Ok(report)
}
pub(crate) fn panel<M:'static>(state:&State)->iced::Element<'static,M>{
    use iced::widget::{column,text,row,container};
    let mut content=column![text("Contrôle du maillage").size(14)].spacing(3);
    if state.pending.is_some(){
        content=content.push(text("Analyse des faces et arêtes…").size(12));
    }else if let Some(result)=&state.result{
        match result{
            Ok(r)=>{
                content=content.push(text(format!("{} faces · {} arêtes indexées",r.faces,r.edges)).size(12))
                    .push(row![text(format!("Arêtes ouvertes : {}",r.boundary)).size(12),text(format!("Non-manifold : {}",r.non_manifold)).size(12)].spacing(14))
                    .push(row![text(format!("Orientation incohérente : {}",r.inconsistent_winding)).size(12),text(format!("Faces dégénérées : {}",r.degenerate)).size(12)].spacing(14))
                    .push(text("Tous les modèles, même masqués. Les bords ouverts peuvent être normaux pour un scan.").size(12))
                    .push(text("Contrôle par indices, sans soudure, détection d’intersections ni validation clinique.").size(12));
            },
            Err(e)=>content=content.push(text(e.clone()).size(12)),
        }
    }
    container(content).padding(8).style(crate::ui::theme::panel).into()
}
#[cfg(test)]
mod tests{
    use super::*;
    fn mesh(faces:Vec<[u32;3]>)->Mesh{
        Mesh::new(vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[0.,0.,1.],[2.,0.,0.]],faces).unwrap()
    }
    #[test]fn closed_tetrahedron_and_open_surface(){
        let closed=analyze(&mesh(vec![[0,2,1],[0,1,3],[1,2,3],[2,0,3]])).unwrap();
        assert_eq!((closed.edges,closed.boundary,closed.non_manifold,closed.inconsistent_winding,closed.degenerate),(6,0,0,0,0));
        let open=analyze(&mesh(vec![[0,1,2]])).unwrap();assert_eq!(open.boundary,3);
    }
    #[test]fn detects_orientation_and_nonmanifold_and_degenerate(){
        let bad=analyze(&mesh(vec![[0,1,2],[0,1,3]])).unwrap();
        assert_eq!(bad.inconsistent_winding,1);assert_eq!(bad.boundary,4);
        let bad=analyze(&mesh(vec![[0,1,2],[0,1,3],[0,1,4]])).unwrap();
        assert_eq!(bad.non_manifold,1);assert_eq!(bad.degenerate,1);
    }
    #[test]fn scale_independent_and_stale_result(){
        assert!(!degenerate([0.;3],[1e-100,0.,0.],[0.,1e-100,0.]));
        assert!(degenerate([0.;3],[1.,0.,0.],[2.,0.,0.]));
        let mut state=State::default();state.finish(99,Ok(Report::default()));assert!(state.result.is_none());
    }
}
