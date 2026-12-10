//! Source-preserving tooth work and material parameter extraction.
//! A tooth row is not a prosthesis, invoice item or manufacturing instruction.
use super::{Snapshot,Error,Page,DatabaseIdentity};
use super::organisations::{key,limit,text};
use rusqlite::{params,types::ValueRef};
pub enum ToothPosition { Missing, Integer(i64), Text(String) }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WorkRole { Antagonist, HealthyReference, RequiresCatalogueReview }
pub struct ToothWork {
    pub source:DatabaseIdentity,
    pub source_row:i64,
    pub treatment_row:i64,
    pub position:ToothPosition,
    pub work_type:Option<String>,
    pub material:Option<String>,
    pub flags:Option<i64>,
    pub parameter_file:Option<String>,
    pub role:WorkRole,
}
pub struct MaterialParameter {
    pub source_row:i64,
    pub tooth_work_row:i64,
    pub kind:Option<String>,
    pub material:Option<String>,
    pub property:Option<String>,
    pub value:Option<String>,
}
impl MaterialParameter{
    /// A source color code only. Do not infer a shade system or SKU.
    pub fn shade_candidate(&self)->Option<&str>{
        if self.property.as_deref()==Some("Color")&&self.kind.as_deref()==Some("TEXTUAL"){
            self.value.as_deref().filter(|s|!s.trim().is_empty())
        }else{None}
    }
}
fn role(work:Option<&str>,material:Option<&str>)->WorkRole{
    match (work,material){
        (Some("Antagonist"),Some("Healthy"))=>WorkRole::Antagonist,
        (Some("HealthyTooth"),Some("Healthy"))=>WorkRole::HealthyReference,
        _=>WorkRole::RequiresCatalogueReview,
    }
}
impl Snapshot{
    pub fn tooth_work(&self,treatment:i64,after:Option<i64>,size:usize)->Result<Page<ToothWork,i64>,Error>{
        let cap=limit(size)?;
        let mut stmt=self.conn.prepare("SELECT w.id,w.ToothId,w.WorkTypeSN,w.MaterialSN,w.flags,w.WorkParamsFile FROM main.ToothWork w WHERE w.treatment_id=?1 AND EXISTS(SELECT 1 FROM main.Treatment t WHERE t.treatment_id=w.treatment_id) AND (?2 IS NULL OR w.id>?2) ORDER BY w.id LIMIT ?3").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![treatment,after,cap]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=q.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let id=key(row,0)?;
            let position=match row.get_ref(1).map_err(|_|Error::Query)?{
                ValueRef::Null=>ToothPosition::Missing,
                ValueRef::Integer(n)=>ToothPosition::Integer(n),
                ValueRef::Text(_)=>ToothPosition::Text(text(row,1)?.ok_or(Error::InvalidRecord)?),
                _=>return Err(Error::InvalidRecord),
            };
            let work_type=text(row,2)?;let material=text(row,3)?;
            let role=role(work_type.as_deref(),material.as_deref());
            rows.push(ToothWork{source:self.identity,source_row:id,treatment_row:treatment,position,work_type,material,flags:row.get(4).map_err(|_|Error::InvalidRecord)?,parameter_file:text(row,5)?,role});
            last=Some(id);
        }
        Ok(Page{rows,next})
    }
    /// Require both parent IDs so an unrelated case's parameters cannot leak
    /// into a selected prescription through an incorrect tooth-work ID.
    pub fn material_parameters(&self,treatment:i64,tooth_work:i64,after:Option<i64>,size:usize)->Result<Page<MaterialParameter,i64>,Error>{
        let cap=limit(size)?;
        let mut stmt=self.conn.prepare("SELECT p.id,p.PARAM_TYPE,p.MaterialSN,p.MaterialPropertySN,p.ValueSN FROM main.ValuedMaterialParameters p JOIN main.ToothWork w ON w.id=p.toothwork_id JOIN main.Treatment t ON t.treatment_id=w.treatment_id WHERE t.treatment_id=?1 AND w.id=?2 AND (?3 IS NULL OR p.id>?3) ORDER BY p.id LIMIT ?4").map_err(|_|Error::Query)?;
        let mut q=stmt.query(params![treatment,tooth_work,after,cap]).map_err(|_|Error::Query)?;
        let mut rows=Vec::new();let mut last=None;let mut next=None;
        while let Some(row)=q.next().map_err(|_|Error::Query)?{
            if rows.len()==size{next=last;break;}
            let id=key(row,0)?;
            rows.push(MaterialParameter{source_row:id,tooth_work_row:tooth_work,kind:text(row,1)?,material:text(row,2)?,property:text(row,3)?,value:text(row,4)?});
            last=Some(id);
        }
        Ok(Page{rows,next})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::tests::fixture;
    #[test]fn reference_rows_and_case_scoped_shades(){
        let conn=fixture();
        conn.execute_batch("INSERT INTO Treatment(treatment_id) VALUES(1),(2); INSERT INTO ToothWork(id,treatment_id,ToothId,WorkTypeSN,MaterialSN) VALUES(1,1,11,'Antagonist','Healthy'),(2,1,12,'HealthyTooth','Healthy'),(3,1,13,'FixtureRestoration','FixtureMaterial'),(4,2,13,'FixtureRestoration','FixtureMaterial'); INSERT INTO ValuedMaterialParameters(id,toothwork_id,PARAM_TYPE,MaterialSN,MaterialPropertySN,ValueSN) VALUES(1,3,'TEXTUAL','FixtureMaterial','Color','A2'),(2,3,'TEXTUAL','FixtureMaterial','Color','A3'),(3,4,'TEXTUAL','FixtureMaterial','Color','B1');").unwrap();
        let s=Snapshot{conn,identity:DatabaseIdentity::from_bytes([7;16]).unwrap()};
        let a=s.tooth_work(1,None,2).unwrap();
        assert_eq!(a.rows[0].role,WorkRole::Antagonist);
        assert_eq!(a.rows[1].role,WorkRole::HealthyReference);
        let b=s.tooth_work(1,a.next,2).unwrap();
        assert_eq!(b.rows.len(),1);
        assert_eq!(b.rows[0].role,WorkRole::RequiresCatalogueReview);
        assert!(matches!(&b.rows[0].position,ToothPosition::Integer(13)));
        let p=s.material_parameters(1,3,None,1).unwrap();
        assert_eq!(p.rows[0].shade_candidate(),Some("A2"));
        let p=s.material_parameters(1,3,p.next,1).unwrap();
        assert_eq!(p.rows[0].shade_candidate(),Some("A3"));
        assert!(s.material_parameters(1,4,None,10).unwrap().rows.is_empty());
    }
}
