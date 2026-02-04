use crate::shares::chain::chain_store_handle::ChainStoreHandle;
use bitcoin::{Transaction, Txid, OutPoint, TxOut};
use bitcoin::hashes::Hash;
use bitcoin::consensus;
use std::sync::OnceLock;

static GLOBAL_CHAIN_STORE_HANDLE: OnceLock<ChainStoreHandle> = OnceLock::new();

pub fn set_global_chain_store_handle(handle: ChainStoreHandle) {
    let _ = GLOBAL_CHAIN_STORE_HANDLE.set(handle);
}

pub fn validate_transaction(tx: Transaction) -> bool {
    let handle = match GLOBAL_CHAIN_STORE_HANDLE.get() {
        Some(h) => h,
        None => return false,
    };
    validate_transaction_with_handle(&tx, handle)
}

pub fn validate_transaction_with_handle(tx: &Transaction, chain_store_handle: &ChainStoreHandle) -> bool {
    //coinbase check 
    if is_coinbase_like(tx) {
        return true;
    }

    let store = chain_store_handle.store_handle().store();

    let mut prev_outputs: Vec<bitcoin::TxOut> = Vec::with_capacity(tx.input.len());
    
    //for double spending
    for input in &tx.input {
        let prev = &input.previous_output;
        match store.get_tx(&prev.txid) {
            Ok(prev_tx) => {
                let vout = prev.vout as usize;
                if vout >= prev_tx.output.len() {
                    return false;
                }
                match store.is_spent(&prev.txid, prev.vout) {
                    Ok(Some(_outpoint)) => {
                        return false; //double spend 
                    }
                    Ok(None) => {
                        prev_outputs.push(prev_tx.output[vout].clone());
                    }
                    Err(_) => return false,
                }
            }
            Err(_) => return false,
        }
    }

    for input in &tx.input {
        if let Ok(Some(_)) = store.is_spent(&input.previous_output.txid, input.previous_output.vout) {
            return false;
        }
    }

    let mut spent_fetcher = |outpoint: &OutPoint| -> Option<TxOut> {
        match store.get_tx(&outpoint.txid) {
            Ok(prev_tx) => {
                let vout = outpoint.vout as usize;
                if vout < prev_tx.output.len() {
                    Some(prev_tx.output[vout].clone())
                } else {
                    None
                }
            }
            Err(_) => None,
        }
    };
    //used bitcoin::consensus::verify_transaction for tx verify 
    if let Err(_) = consensus::verify_transaction(tx, &mut spent_fetcher) {
        return false;
    }

    true
}

//custom coinbase check 
fn is_coinbase_like(tx: &Transaction) -> bool {
    if tx.input.len() != 1 {
        return false;
    }
    let inp = &tx.input[0];
    let null_txid = Txid::all_zeros();
    if inp.previous_output.txid == null_txid && inp.previous_output.vout == u32::MAX {
        return true;
    }
    false
}
