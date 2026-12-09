//! Inventory and material movement events.
use crate::{auth::Role,database};
use super::{App,Message,Page,refresh};
use crate::{quantity,date_valid};

// All events arrive after central authorization.
pub(super) fn handle(a:&mut App,msg:Message,role:Role){
    let Some(db)=a.path.clone() else{return;};let p=db.as_path();
    match msg{
        Message::StockName(s)=>a.inventory.stock_name=s, Message::StockUnit(s)=>a.inventory.stock_unit=s, Message::StockThreshold(s)=>a.inventory.stock_threshold=s,
        Message::LotBatch(s)=>a.inventory.lot_batch=s, Message::LotExpiry(s)=>a.inventory.lot_expiry=s, Message::StockQuantity(s)=>a.inventory.stock_quantity=s, Message::StockReason(s)=>a.inventory.stock_reason=s, Message::StockProsthesis(s)=>a.inventory.stock_prosthesis=s,
        Message::CloseStockDetail=>{if a.page==Page::Stock{a.inventory.stock_item=None;a.inventory.stock_lot=None;a.inventory.lots.clear();a.inventory.movements.clear();a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();a.inventory.lot_cost.clear();a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();}},
        Message::SelectStockItem(id)=>{if a.page!=Page::Stock||!a.inventory.stock.iter().any(|i|i.id==id){return;}a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();a.inventory.lot_cost.clear();a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();a.inventory.stock_item=Some(id);a.inventory.stock_lot=None;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::SelectStockLot(id)=>{if a.page!=Page::Stock||!a.inventory.lots.iter().any(|l|l.id==id){return;}a.inventory.lot_cost.clear();a.inventory.stock_lot=Some(id);a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::LotCost(s)=>a.inventory.lot_cost=s,
        Message::SaveLotCost=>{if a.page!=Page::Stock||role!=Role::Admin{return;}if let (Some(lot),Some(rate))=(a.inventory.stock_lot,database::parse_price(&a.inventory.lot_cost)){match database::set_lot_cost(p,lot,rate,&a.account.as_ref().unwrap().username){Ok(())=>{a.inventory.lot_cost.clear();a.message="Coût du lot enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e.to_string()}}else{a.message="Saisir un coût unitaire valide.".into();}},
        action=>{
            let result=match &action{
                Message::AddStockItem if quantity(&a.inventory.stock_threshold).is_some()=>database::add_stock_item(p,&a.inventory.stock_name,&a.inventory.stock_unit,quantity(&a.inventory.stock_threshold).unwrap()),
                Message::AddStockLot if a.inventory.stock_item.is_some() && date_valid(a.inventory.lot_expiry.trim())=>database::add_stock_lot(p,a.inventory.stock_item.unwrap(),&a.inventory.lot_batch,&a.inventory.lot_expiry),
                Message::MoveStock(inbound) if a.inventory.stock_lot.is_some() && quantity(&a.inventory.stock_quantity).is_some() && (a.inventory.stock_prosthesis.trim().is_empty() || a.inventory.stock_prosthesis.trim().parse::<i64>().is_ok())=>{
                    let n=quantity(&a.inventory.stock_quantity).unwrap();
                    database::move_stock(p,a.inventory.stock_lot.unwrap(),if *inbound{n}else{-n},&a.inventory.stock_reason,a.inventory.stock_prosthesis.trim().parse().ok())
                },
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            super::mutation::finish(a,p,&action,result,|a|{match &action{Message::AddStockItem=>{a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.stock_threshold.clear();},Message::AddStockLot=>{a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();},Message::MoveStock(_)=>{a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();},_=>{}}});
        }
    }
}
