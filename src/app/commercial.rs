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
pub(super) fn clear_tariff(a:&mut App){a.catalog.tariff_form=false;a.catalog.tariff_reason.clear();a.catalog.tariff_edit=None;a.catalog.cat_kind.clear();a.catalog.cat_material.clear();a.catalog.cat_price.clear();a.catalog.tariff_per_element=false;a.catalog.tariff_material_cost.clear();a.catalog.tariff_labour_cost.clear();a.catalog.tariff_fixed_cost.clear();}

