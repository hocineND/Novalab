//! Shared financial draft helpers.
use crate::database;
use super::App;

pub(super) fn payment_target(a:&App)->Option<database::PaymentTarget>{
    match (a.billing.payment_customer,a.billing.invoice_id){
        (Some(id),None)=>Some(database::PaymentTarget::Customer(id)),
        (None,Some(id))=>Some(database::PaymentTarget::Invoice(id)),
        _=>None
    }
}
pub(super) fn price_input(v:Option<i64>)->String{v.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default()}
pub(super) fn clear_tariff(a:&mut App){a.tariff_form=false;a.tariff_reason.clear();a.tariff_edit=None;a.cat_kind.clear();a.cat_material.clear();a.cat_price.clear();a.tariff_per_element=false;a.tariff_material_cost.clear();a.tariff_labour_cost.clear();a.tariff_fixed_cost.clear();}

