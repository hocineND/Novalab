//! Unencrypted HPS XML CA/CC mesh decoder.
//! Facet command algorithm adapted from hpsdecode, MIT (Lars Knol, 2025).
//! See THIRD_PARTY_HPSDECODE.md. No CE decryption or medical DICOM support.
use super::{Mesh,texture,MAX_SOURCE_BYTES,MAX_VERTICES,MAX_TRIANGLES,MAX_CURVE_SEGMENTS};
const INVALID:&str="Structure DCM dentaire invalide ou hors limites.";
const MAX_WORK:usize=200_000_000;
type Result<T>=std::result::Result<T,String>;
fn invalid()->String{INVALID.into()}
fn base64(text:&str,limit:usize)->Result<Vec<u8>>{
    let mut out=Vec::new();let mut acc=0u32;let mut bits=0;let mut symbols=0usize;let mut padding=0;
    for b in text.bytes(){
        if b.is_ascii_whitespace(){continue;}
        if b==b'='{padding+=1;if padding>2{return Err(invalid());}continue;}
        if padding>0{return Err(invalid());}
        let v=match b{b'A'..=b'Z'=>b-b'A',b'a'..=b'z'=>b-b'a'+26,b'0'..=b'9'=>b-b'0'+52,b'+'=>62,b'/'=>63,_=>return Err(invalid())};
        symbols+=1;acc=(acc<<6)|u32::from(v);bits+=6;
        if bits>=8{
            bits-=8;if out.len()>=limit{return Err(invalid());}
            out.push((acc>>bits) as u8);
        }
    }
    if symbols==0||symbols%4==1||(symbols+padding)%4!=0||(bits>0&&acc&((1<<bits)-1)!=0){return Err(invalid());}
    Ok(out)
}
fn child<'a,'input>(node:roxmltree::Node<'a,'input>,name:&str)->Result<roxmltree::Node<'a,'input>>{
    let mut found=node.children().filter(|n|n.has_tag_name(name));
    let value=found.next().ok_or_else(invalid)?;
    if found.next().is_some(){return Err(invalid());}Ok(value)
}
fn count(node:roxmltree::Node<'_,'_>,name:&str,max:usize)->Result<usize>{
    node.attribute(name).and_then(|v|v.parse::<usize>().ok()).filter(|&v|v>0&&v<=max).ok_or_else(invalid)
}
fn payload(node:roxmltree::Node<'_,'_>,limit:usize)->Result<Vec<u8>>{
    if node.children().any(|n|n.is_element()){return Err(invalid());}
    let data=base64(node.text().ok_or_else(invalid)?,limit)?;
    if let Some(size)=node.attribute("base64_encoded_bytes"){
        if size.parse::<usize>().ok()!=Some(data.len()){return Err(invalid());}
    }
    Ok(data)
}
struct Reader<'a>{bytes:&'a[u8],at:usize}
impl Reader<'_>{
    fn read(&mut self,width:usize)->Result<u32>{
        let end=self.at.checked_add(width).ok_or_else(invalid)?;
        let bytes=self.bytes.get(self.at..end).ok_or_else(invalid)?;
        self.at=end;let mut buf=[0;4];buf[..width].copy_from_slice(bytes);Ok(u32::from_le_bytes(buf))
    }
}
struct Frontier{edges:Vec<[u32;2]>,cursor:usize,next:u32,faces:Vec<[u32;3]>,vertices:usize,expected:usize,work:usize}
impl Frontier{
    fn emit(&mut self,t:[u32;3])->Result<()>{
        if self.faces.len()>=self.expected||t.iter().any(|&i|i as usize>=self.vertices)||t[0]==t[1]||t[1]==t[2]||t[2]==t[0]{return Err(invalid());}
        self.faces.push(t);Ok(())
    }
    fn next_vertex(&mut self)->Result<u32>{
        if self.next as usize>=self.vertices{return Err(invalid());}
        let v=self.next;self.next+=1;Ok(v)
    }
    fn restart(&mut self,t:[u32;3])->Result<()>{
        self.emit(t)?;let [a,b,c]=t;
        self.edges.clear();self.edges.extend([[a,b],[b,c],[c,a]]);self.cursor=0;Ok(())
    }
    fn advance(&mut self,n:usize)->Result<()>{
        if self.edges.is_empty(){return Err(invalid());}
        self.cursor=(self.cursor+n)%self.edges.len();Ok(())
    }
    fn extend(&mut self,v:u32)->Result<()>{
        let [a,b]=*self.edges.get(self.cursor).ok_or_else(invalid)?;
        self.emit([v,b,a])?;
        self.edges[self.cursor]=[a,v];self.edges.insert(self.cursor+1,[v,b]);self.advance(2)
    }
    fn join(&mut self,previous:bool)->Result<()>{
        let n=self.edges.len();if n<2{return Err(invalid());}
        let other=(self.cursor+if previous{n-1}else{1})%n;
        let [a,b]=self.edges[self.cursor];let [p,q]=self.edges[other];
        let edge=if previous{self.emit([a,p,b])?;[p,b]}else{self.emit([a,q,b])?;[a,q]};
        let low=self.cursor.min(other);let high=self.cursor.max(other);
        self.edges.remove(high);self.edges[low]=edge;self.cursor=(low+1)%self.edges.len();Ok(())
    }
    fn remove(&mut self)->Result<()>{
        let n=self.edges.len();if n==0{return Err(invalid());}
        let prev=(self.cursor+n-1)%n;let end=self.edges[self.cursor][1];
        if self.edges[prev][0]==end&&n>2{
            let low=self.cursor.min(prev);let high=self.cursor.max(prev);
            self.edges.remove(high);self.edges.remove(low);
            let n=self.edges.len();self.cursor=low%n;
            let start=self.edges[self.cursor][0];
            self.edges[(self.cursor+n-1)%n][1]=start;
        }else{
            self.edges[prev][1]=end;self.edges.remove(self.cursor);
            self.cursor=if self.edges.is_empty(){0}else{self.cursor%self.edges.len()};
        }
        Ok(())
    }
}
fn facets(data:&[u8],vertices:usize,expected:usize,wide:bool)->Result<Vec<[u32;3]>>{
    let mut r=Reader{bytes:data,at:0};
    let mut s=Frontier{edges:Vec::new(),cursor:0,next:0,faces:Vec::new(),vertices,expected,work:0};
    s.faces.try_reserve_exact(expected).map_err(|_|invalid())?;
    // Bound cumulative frontier work as well as output size. The reference
    // uses ordered edge-list operations; malicious inputs must not cause
    // unbounded quadratic shifts or ignored command loops.
    while r.at<data.len(){
        s.work=s.work.saturating_add(s.edges.len().max(1));
        if s.work>MAX_WORK{return Err("Complexité DCM excessive.".into());}
        match r.read(1)?{
            0=>{let v=s.next_vertex()?;s.extend(v)?;},
            1=>s.join(true)?,
            2=>s.join(false)?,
            3=>s.advance(1)?,
            4=>{let t=[s.next_vertex()?,s.next_vertex()?,s.next_vertex()?];s.restart(t)?;},
            op @ (5|6)=>{let w=if op==6||wide{4}else{2};let t=[r.read(w)?,r.read(w)?,r.read(w)?];s.restart(t)?;},
            op @ (7|8)=>{let w=if op==8||wide{4}else{2};s.extend(r.read(w)?)?;},
            9=>s.remove()?,
            10=>{s.next_vertex()?;},
            _=>return Err(invalid())
        }
    }
    if s.faces.len()!=expected{return Err(invalid());}Ok(s.faces)
}
// Adapted from hpsdecode/texture.py. Preserve per-corner seams. Use a
// compact adjacency list (4 bytes per corner, 4 per source vertex), not
// a separately allocated Vec for every vertex.
fn texture_uv(data:&[u8],nv:usize,faces:&[[u32;3]])->Result<Vec<[[f32;2];3]>>{
    if faces.len()>texture::MAX_TEXTURE_TRIANGLES{return Err(invalid());}
    const END:u32=u32::MAX;
    let mut first=vec![END;nv];let mut next=vec![END;faces.len()*3];
    for (face_index,face) in faces.iter().enumerate().rev(){
        for (local,&vertex) in face.iter().enumerate().rev(){
            let corner=face_index*3+local;let v=vertex as usize;
            if v>=nv{return Err(invalid());}
            next[corner]=first[v];first[v]=corner as u32;
        }
    }
    let mut uv=vec![[[0.;2];3];faces.len()];let mut reader=Reader{bytes:data,at:0};
    fn component(bits:u16)->f32{
        let v=f32::from(bits&0x7fff)/32767.;
        if bits&0x8000!=0{v*512.-256.}else{v}
    }
    fn coord(raw:u32)->Result<[f32;2]>{
        if raw==u32::MAX{return Err("Coordonnée UV absente.".into());}
        Ok([component(raw as u16),component((raw>>16) as u16)])
    }
    for start in first{
        let flag=reader.read(1)?;
        if flag==1{
            let raw=reader.read(4)?;
            if start!=END{
                let p=coord(raw)?;let mut c=start;
                while c!=END{let i=c as usize;uv[i/3][i%3]=p;c=next[i];}
            }
        }else{
            let mut c=start;let mut count=0u32;
            while c!=END{
                let i=c as usize;uv[i/3][i%3]=coord(reader.read(4)?)?;count+=1;c=next[i];
            }
            if flag!=255&&count!=flag{return Err(invalid());}
        }
    }
    if reader.at!=data.len(){return Err(invalid());}
    Ok(uv)
}
fn spline_points(node:roxmltree::Node<'_,'_>)->Result<(Vec<[f64;3]>,bool)>{
    let closed=node.descendants().find(|n|n.has_tag_name("Property")&&n.attribute("name")==Some("Closed"))
        .and_then(|n|n.attribute("value")).is_some_and(|s|s.eq_ignore_ascii_case("true"));
    let points=if let Some(p)=node.descendants().find(|n|n.has_tag_name("ControlPointsPacked")){
        let raw=payload(p,MAX_CURVE_SEGMENTS*12)?;
        if raw.len()%12!=0{return Err(invalid());}
        raw.chunks_exact(12).map(|p|std::array::from_fn(|i|f64::from(f32::from_le_bytes(p[i*4..i*4+4].try_into().unwrap())))).collect::<Vec<_>>()
    }else{
        let p=node.descendants().find(|n|n.has_tag_name("ControlPoints")).ok_or_else(invalid)?;
        let mut points=Vec::new();
        for obj in p.children().filter(|n|n.has_tag_name("Object")){
            if points.len()>=MAX_CURVE_SEGMENTS{return Err(invalid());}
            let v=obj.children().find(|n|n.has_tag_name("Vector")&&n.attribute("name")==Some("p")).ok_or_else(invalid)?;
            let mut point=[0.;3];for (i,axis) in ["x","y","z"].into_iter().enumerate(){
                point[i]=v.attribute(axis).and_then(|s|s.parse::<f64>().ok()).ok_or_else(invalid)?;
            }
            points.push(point);
        }
        points
    };
    if points.len()<2||points.iter().flatten().any(|v|!v.is_finite()){return Err(invalid());}
    Ok((points,closed))
}
pub(super) fn parse(bytes:&[u8])->Result<Mesh>{
    if bytes.is_empty()||bytes.len() as u64>MAX_SOURCE_BYTES{return Err(invalid());}
    let text=std::str::from_utf8(bytes).map_err(|_|"DCM non XML : format médical DICOM ou format non pris en charge.")?;
    // No DTD/external entities. Reject very large XML node counts before
    // allocating any decoded geometry.
    let doc=roxmltree::Document::parse_with_options(text,roxmltree::ParsingOptions{allow_dtd:false,nodes_limit:100_000,..Default::default()}).map_err(|_|invalid())?;
    let root=doc.root_element();
    if !root.has_tag_name("HPS"){return Err("Ce fichier n’est pas un DCM dentaire HPS pris en charge.".into());}
    let packed=child(root,"Packed_geometry")?;
    let schema=child(packed,"Schema")?.text().ok_or_else(invalid)?.trim();
    if !matches!(schema,"CA"|"CC"){return Err("Schéma DCM non pris en charge (CA/CC non chiffrés uniquement).".into());}
    let data=child(child(packed,"Binary_data")?,schema)?;
    let v=child(data,"Vertices")?;let f=child(data,"Facets")?;
    let nv=count(v,"vertex_count",MAX_VERTICES)?;let nf=count(f,"facet_count",MAX_TRIANGLES)?;
    let raw=payload(v,nv*12)?;
    if raw.len()!=nv*12{return Err(invalid());}
    let mut positions=raw.chunks_exact(12).map(|p|std::array::from_fn(|i|f64::from(f32::from_le_bytes(p[i*4..i*4+4].try_into().unwrap())))).collect::<Vec<_>>();
    drop(raw);
    let raw=payload(f,(nf*13).saturating_add(nv).min(MAX_SOURCE_BYTES as usize))?;
    let triangles=facets(&raw,nv,nf,false).or_else(|_|facets(&raw,nv,nf,true))?;
    drop(raw);
    // Retain original scan vertex indices. HPS examples draw connected control
    // points, but the vendor's exact spline evaluation is not specified.
    let mut curves=Vec::new();let mut curve_warning=false;
    for node in root.descendants().filter(|n|n.has_tag_name("Object")&&n.attribute("name")==Some("Spline")&&n.ancestors().any(|p|p.has_tag_name("Splines"))){
        match spline_points(node){
            Ok((points,closed))=>{
                let edges=points.len()-1+usize::from(closed);
                if curves.len().saturating_add(edges)>MAX_CURVE_SEGMENTS||positions.len().saturating_add(points.len())>MAX_VERTICES{curve_warning=true;break;}
                let base=positions.len() as u32;let n=points.len() as u32;
                positions.extend(points);curves.extend((0..n-1).map(|i|[base+i,base+i+1]));
                if closed{curves.push([base+n-1,base]);}
            },
            Err(_)=>curve_warning=true
        }
    }
    let control_polygon=!curves.is_empty();
    let mut mesh=Mesh::new(positions,triangles)?.with_curves(curves)?;
    mesh.curve_warning=curve_warning;mesh.control_polygon=control_polygon;
    // Only a single unencrypted RGB/RGBA set is understood; leave other
    // optional color layouts, UVs and metadata for a separate validated batch.
    if let Some(set)=root.descendants().find(|n|n.has_tag_name("VertexColorSet")&&n.parent().is_some_and(|p|p.has_tag_name("VertexColorSets"))){
        if let Ok(raw)=payload(set,nv*4){
            let stride=if raw.len()==nv*3{3}else if raw.len()==nv*4{4}else{0};
            if stride>0{let mut colors:Vec<_>=raw.chunks_exact(stride).map(|p|[p[0],p[1],p[2]]).collect();colors.resize(mesh.positions().len(),[222,212,189]);mesh=mesh.with_colors(colors)?;}
        }
    }
    if mesh.colors().is_none(){
        if let Some(rgb)=v.attribute("color").and_then(|s|s.parse::<u32>().ok()){
            let count=mesh.positions().len();mesh=mesh.with_colors(vec![[(rgb>>16) as u8,(rgb>>8) as u8,rgb as u8];count])?;
        }
    }
    // Accept only an unambiguous single embedded image with complete UVs.
    // No arbitrary external file references or encrypted texture processing.
    let mut uv_nodes=root.descendants().filter(|n|n.has_tag_name("PerVertexTextureCoord"));
    let mut images=root.descendants().filter(|n|matches!(n.tag_name().name(),"TextureImage"|"AdditionalTextureImage")&&n.parent().is_some_and(|p|p.has_tag_name("TextureImages")));
    let uv_node=uv_nodes.next();let image_node=images.next();
    if uv_node.is_some()||image_node.is_some(){
        if let (Some(uv),Some(image))=(uv_node,image_node){
            if uv_nodes.next().is_none()&&images.next().is_none()&&uv.attribute("Key").is_none()&&image.attribute("Key").is_none()&&mesh.triangles().len()<=texture::MAX_TEXTURE_TRIANGLES{
                let limit=nv.saturating_add(mesh.triangles().len().saturating_mul(12)).saturating_add(nv*4).min(MAX_SOURCE_BYTES as usize);
                let decoded=payload(uv,limit).and_then(|raw|texture_uv(&raw,nv,mesh.triangles()))
                    .and_then(|uv|payload(image,texture::MAX_INPUT as usize).and_then(texture::Image::decode_hps).map(|image|(uv,image)));
                match decoded{
                    Ok((uv,image))=>{mesh=mesh.with_uv(uv)?.with_embedded_texture(image);},
                    Err(_)=>mesh.texture_warning=true
                }
            }else{mesh.texture_warning=true;}
        }else{mesh.texture_warning=true;}
    }
    Ok(mesh)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn frontier_preserves_reference_winding(){
        assert_eq!(facets(&[4,0,1],4,3,false).unwrap(),vec![[0,1,2],[3,1,0],[1,3,2]]);
        assert_eq!(facets(&[5,0,0,1,0,2,0],3,1,false).unwrap(),vec![[0,1,2]]);
        assert_eq!(facets(&[6,0,0,0,0,1,0,0,0,2,0,0,0],3,1,true).unwrap(),vec![[0,1,2]]);
        assert!(facets(&[4,0],3,2,false).is_err());
        assert!(facets(&[4,255],3,1,false).is_err());
        assert!(facets(&[5,0],3,1,false).is_err());
    }
    #[test]fn strict_base64_limits(){
        assert_eq!(base64("BA==",1).unwrap(),vec![4]);
        assert!(base64("BA==",0).is_err());assert!(base64("BB==",1).is_err());
        assert!(base64("BA=A",10).is_err());
    }
    #[test]fn hps_texture_coordinates_preserve_corner_order(){
        let mut raw=Vec::new();
        for v in [0u32,32767,32767<<16]{raw.push(1);raw.extend(v.to_le_bytes());}
        assert_eq!(texture_uv(&raw,3,&[[0,1,2]]).unwrap(),vec![[[0.,0.],[1.,0.],[0.,1.]]]);
        raw.pop();assert!(texture_uv(&raw,3,&[[0,1,2]]).is_err());
    }
    #[test]fn hps_control_polygon_is_not_spline_evaluation(){
        let doc=roxmltree::Document::parse(r#"<Object name="Spline"><Property name="Closed" value="true"/><ControlPoints><Object><Vector name="p" x="0" y="0" z="0"/></Object><Object><Vector name="p" x="1" y="0" z="0"/></Object></ControlPoints></Object>"#).unwrap();
        let (p,closed)=spline_points(doc.root_element()).unwrap();
        assert_eq!(p,vec![[0.,0.,0.],[1.,0.,0.]]);assert!(closed);
    }
    #[test]fn synthetic_ca_and_encrypted_refusal(){
        let xml=br#"<HPS><Packed_geometry><Schema>CA</Schema><Binary_data><CA><Vertices vertex_count="3" base64_encoded_bytes="36">AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA</Vertices><Facets facet_count="1" base64_encoded_bytes="1">BA==</Facets></CA></Binary_data></Packed_geometry></HPS>"#;
        let m=parse(xml).unwrap();assert_eq!(m.positions(),&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]]);assert_eq!(m.triangles(),&[[0,1,2]]);
        assert!(parse(b"<HPS><Packed_geometry><Schema>CE</Schema></Packed_geometry></HPS>").is_err());
        assert!(parse(b"<!DOCTYPE HPS [<!ENTITY x 'test'>]><HPS>&x;</HPS>").is_err());
    }
}
