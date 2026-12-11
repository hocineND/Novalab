//! Bounded non-rational OBJ free-form curve subset.
//! Evaluate Bézier/de Boor spans independently; never connect discontinuities.
//! Generated display vertices are appended only after parsing OBJ indices.
use super::{MAX_CURVE_SEGMENTS,MAX_VERTICES};
const MAX_CONTROLS:usize=4096;
const STEPS:usize=24;
type Point=[f64;3];
#[derive(Clone,Copy,PartialEq,Eq)]
enum Kind{Bezier,BSpline}
struct Curve{kind:Kind,degree:usize,range:[f64;2],points:Vec<Point>,knots:Vec<f64>}
#[derive(Default)]
pub(super) struct Parser{
    kind:Option<Kind>,degree:Option<usize>,pending:Option<Curve>,
    points:Vec<Point>,edges:Vec<[u32;2]>,pub warning:bool,
}
fn number(s:Option<&str>)->Option<f64>{
    s?.parse::<f64>().ok().filter(|v|v.is_finite()&&v.abs()<=1e12)
}
fn index(s:&str,n:usize)->Option<usize>{
    let i=s.parse::<i64>().ok()?;
    if i==0{return None;}
    let v=if i<0{(n as i64).checked_add(i)?}else{i-1};
    (v>=0&&(v as usize)<n).then_some(v as usize)
}
fn lerp(a:Point,b:Point,t:f64)->Point{
    std::array::from_fn(|i|a[i]*(1.0-t)+b[i]*t)
}
fn bezier(points:&[Point],t:f64)->Point{
    let mut work=[[0.;3];4];work[..points.len()].copy_from_slice(points);
    for level in 1..points.len(){
        for i in 0..points.len()-level{work[i]=lerp(work[i],work[i+1],t);}
    }
    work[0]
}
fn de_boor(points:&[Point],knots:&[f64],p:usize,k:usize,u:f64)->Point{
    let mut d=[[0.;3];4];
    d[..=p].copy_from_slice(&points[k-p..=k]);
    for r in 1..=p{
        for j in (r..=p).rev(){
            let i=k-p+j;
            let denom=knots[i+p-r+1]-knots[i];
            let t=if denom>0.0{((u-knots[i])/denom).clamp(0.,1.)}else{0.};
            d[j]=lerp(d[j-1],d[j],t);
        }
    }
    d[p]
}
impl Curve{
    fn spans(&self)->Option<Vec<(usize,f64,f64)>>{
        let p=self.degree;let n=self.points.len();
        if self.range[0]>=self.range[1]||self.knots.len()<2||self.knots.windows(2).any(|w|w[0]>w[1]){return None;}
        let (first,last)=match self.kind{
            Kind::Bezier=>{
                if self.knots.windows(2).any(|w|w[0]>=w[1])||n!=(self.knots.len()-1)*p+1{return None;}
                (0,self.knots.len()-1)
            },
            Kind::BSpline=>{
                if n<=p||self.knots.len()!=n+p+1{return None;}
                (p,n)
            }
        };
        if self.range[0]<self.knots[first]||self.range[1]>self.knots[last]{return None;}
        let spans=(first..last).filter_map(|k|{
            let lo=self.range[0].max(self.knots[k]);let hi=self.range[1].min(self.knots[k+1]);
            (lo<hi).then_some((k,lo,hi))
        }).collect::<Vec<_>>();
        (!spans.is_empty()).then_some(spans)
    }
    fn sample(&self,remaining:usize)->Option<Vec<[Point;STEPS+1]>>{
        let spans=self.spans()?;
        if spans.len()>remaining/STEPS{return None;}
        let mut result=Vec::new();result.try_reserve_exact(spans.len()).ok()?;
        for (k,lo,hi) in spans{
            let points=std::array::from_fn(|i|{
                let u=lo+(hi-lo)*i as f64/STEPS as f64;
                match self.kind{
                    Kind::Bezier=>{
                        let t=((u-self.knots[k])/(self.knots[k+1]-self.knots[k])).clamp(0.,1.);
                        let start=k*self.degree;
                        bezier(&self.points[start..=start+self.degree],t)
                    },
                    Kind::BSpline=>de_boor(&self.points,&self.knots,self.degree,k,u)
                }
            });
            if points.iter().flatten().any(|v|!v.is_finite()){return None;}
            result.push(points);
        }
        Some(result)
    }
}
impl Parser{
    pub(super) fn record<'a>(&mut self,kind:&str,mut words:impl Iterator<Item=&'a str>,positions:&[Point],explicit_edges:usize)->bool{
        match kind{
            "cstype"=>{
                if self.pending.take().is_some(){self.warning=true;}
                self.kind=match (words.next(),words.next()){
                    (Some("bezier"),None)=>Some(Kind::Bezier),
                    (Some("bspline"),None)=>Some(Kind::BSpline),
                    _=>None
                };
            },
            "deg"=>{self.degree=words.next().and_then(|v|v.parse::<usize>().ok()).filter(|v|(1..=3).contains(v));if words.next().is_some(){self.degree=None;}},
            "curv"=>{
                if self.pending.take().is_some(){self.warning=true;}
                let curve=(||{
                    let kind=self.kind?;let degree=self.degree?;
                    let range=[number(words.next())?,number(words.next())?];
                    let mut points=Vec::new();
                    for word in words{
                        if points.len()>=MAX_CONTROLS{return None;}
                        points.push(positions[index(word,positions.len())?]);
                    }
                    if points.len()<degree+1{return None;}
                    Some(Curve{kind,degree,range,points,knots:Vec::new()})
                })();
                if curve.is_none(){self.warning=true;}
                self.pending=curve;
            },
            "parm"=>{
                if let Some(curve)=&mut self.pending{
                    let knots=(||{
                        if words.next()!=Some("u"){return None;}
                        let mut knots=Vec::new();
                        for v in words{
                            if knots.len()>=MAX_CONTROLS+4{return None;}
                            knots.push(number(Some(v))?);
                        }
                        Some(knots)
                    })();
                    if let Some(knots)=knots{curve.knots=knots;}else{self.pending=None;self.warning=true;}
                }
            },
            "end"=>{
                if let Some(curve)=self.pending.take(){
                    let remaining=MAX_CURVE_SEGMENTS.saturating_sub(explicit_edges.saturating_add(self.edges.len()));
                    if let Some(spans)=curve.sample(remaining){
                        let count=spans.len()*(STEPS+1);
                        if positions.len().saturating_add(self.points.len()).saturating_add(count)>MAX_VERTICES{
                            self.warning=true;return true;
                        }
                        for span in spans{
                            let base=self.points.len() as u32;
                            self.points.extend_from_slice(&span);
                            self.edges.extend((0..STEPS as u32).map(|i|[base+i,base+i+1]));
                        }
                    }else{self.warning=true;}
                }
            },
            "surf"|"curv2"|"bmat"|"trim"|"hole"|"scrv"|"sp"=>{
                self.pending=None;self.warning=true;
            },
            _=>return false,
        }
        true
    }
    pub(super) fn finish(mut self,positions:&mut Vec<Point>,edges:&mut Vec<[u32;2]>)->bool{
        if self.pending.is_some(){self.warning=true;}
        if positions.len().saturating_add(self.points.len())>MAX_VERTICES||
            edges.len().saturating_add(self.edges.len())>MAX_CURVE_SEGMENTS{return true;}
        let base=positions.len() as u32;
        positions.extend(self.points);
        edges.extend(self.edges.into_iter().map(|e|e.map(|i|i+base)));
        self.warning
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn cubic_bezier_and_clamped_bspline_agree(){
        let points=vec![[0.,0.,0.],[0.,2.,0.],[2.,2.,0.],[2.,0.,0.]];
        let b=Curve{kind:Kind::Bezier,degree:3,range:[0.,1.],points:points.clone(),knots:vec![0.,1.]};
        let s=Curve{kind:Kind::BSpline,degree:3,range:[0.,1.],points,knots:vec![0.,0.,0.,0.,1.,1.,1.,1.]};
        let a=b.sample(24).unwrap();let b=s.sample(24).unwrap();
        assert_eq!(a[0][12],[1.,1.5,0.]);
        for i in 0..=STEPS{for axis in 0..3{assert!((a[0][i][axis]-b[0][i][axis]).abs()<1e-12);}}
        assert!(s.sample(23).is_none());
    }
    #[test]fn separate_spans_and_trimmed_range(){
        let s=Curve{kind:Kind::BSpline,degree:1,range:[0.5,1.5],points:vec![[0.,0.,0.],[2.,0.,0.],[2.,2.,0.]],knots:vec![0.,0.,1.,2.,2.]};
        let spans=s.sample(48).unwrap();
        assert_eq!(spans.len(),2);assert_eq!(spans[0][0],[1.,0.,0.]);assert_eq!(spans[1][STEPS],[2.,1.,0.]);
    }
}
