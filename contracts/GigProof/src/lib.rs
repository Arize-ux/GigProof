#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, token, Address, Env, String, Symbol,
};

// ─── Storage Keys ────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Invoice(u64),   // invoice_id → InvoiceState
    NextId,         // auto-increment counter
}

// ─── Invoice Status ───────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Open,       // created, awaiting client funding
    Funded,     // client locked USDC into contract
    Approved,   // client approved work; USDC released to student
    Disputed,   // client raised a dispute
}

// ─── Invoice Data ─────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub struct Invoice {
    pub invoice_id:  u64,
    pub student:     Address,       // freelancer / student wallet
    pub client:      Address,       // client wallet
    pub token:       Address,       // USDC token contract
    pub amount:      i128,          // amount in stroops (7 decimals for USDC on Stellar)
    pub description: String,        // milestone description
    pub status:      Status,
}

// ─── Contract ─────────────────────────────────────────────────────────────────

#[contract]
pub struct GigProofContract;

#[contractimpl]
impl GigProofContract {
    /// Student creates a new invoice specifying the client, token, amount, and work description.
    /// Returns the new invoice_id.
    pub fn create_invoice(
        env: Env,
        student: Address,
        client: Address,
        token: Address,
        amount: i128,
        description: String,
    ) -> u64 {
        // Student must sign this transaction — they are creating the invoice.
        student.require_auth();

        assert!(amount > 0, "Amount must be positive");

        // Auto-increment invoice ID
        let invoice_id: u64 = env.storage().instance().get(&DataKey::NextId).unwrap_or(0);
        let next_id = invoice_id + 1;
        env.storage().instance().set(&DataKey::NextId, &next_id);

        let invoice = Invoice {
            invoice_id,
            student,
            client,
            token,
            amount,
            description,
            status: Status::Open,
        };

        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (Symbol::new(&env, "invoice_created"),),
            (invoice_id,),
        );

        invoice_id
    }

    /// Client funds the escrow by transferring USDC from their wallet into this contract.
    /// Invoice must be in Open status.
    pub fn fund_invoice(env: Env, invoice_id: u64) {
        let mut invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        // Only the designated client can fund this invoice.
        invoice.client.require_auth();

        assert!(
            invoice.status == Status::Open,
            "Invoice must be Open to fund"
        );

        // Transfer USDC from the client into this contract (escrow).
        let token_client = token::Client::new(&env, &invoice.token);
        token_client.transfer(
            &invoice.client,
            &env.current_contract_address(),
            &invoice.amount,
        );

        invoice.status = Status::Funded;
        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (Symbol::new(&env, "invoice_funded"),),
            (invoice_id,),
        );
    }

    /// Student marks work as complete. This changes nothing on-chain yet —
    /// it signals the client to review and call approve_invoice.
    /// (Kept lightweight for MVP; production would store a deliverable hash.)
    pub fn submit_work(env: Env, invoice_id: u64) {
        let invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        // Only the student can submit work.
        invoice.student.require_auth();

        assert!(
            invoice.status == Status::Funded,
            "Invoice must be Funded before work can be submitted"
        );

        // Emit event so the client's UI can react.
        env.events().publish(
            (Symbol::new(&env, "work_submitted"),),
            (invoice_id,),
        );
    }

    /// Client approves the work. USDC is instantly released from escrow to the student.
    /// This is the core MVP transaction: approval → on-chain transfer → student paid.
    pub fn approve_invoice(env: Env, invoice_id: u64) {
        let mut invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        // Only the client can approve.
        invoice.client.require_auth();

        assert!(
            invoice.status == Status::Funded,
            "Invoice must be Funded to approve"
        );

        // Release USDC from the contract to the student — the key on-chain action.
        let token_client = token::Client::new(&env, &invoice.token);
        token_client.transfer(
            &env.current_contract_address(),
            &invoice.student,
            &invoice.amount,
        );

        invoice.status = Status::Approved;
        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (Symbol::new(&env, "invoice_approved"),),
            (invoice_id, invoice.amount),
        );
    }

    /// Client raises a dispute instead of approving — funds remain locked in escrow.
    /// In a full implementation an arbitrator address would resolve this.
    pub fn dispute_invoice(env: Env, invoice_id: u64) {
        let mut invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        invoice.client.require_auth();

        assert!(
            invoice.status == Status::Funded,
            "Invoice must be Funded to dispute"
        );

        invoice.status = Status::Disputed;
        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (Symbol::new(&env, "invoice_disputed"),),
            (invoice_id,),
        );
    }

    /// Read-only view of an invoice's current state.
    pub fn get_invoice(env: Env, invoice_id: u64) -> Invoice {
        env.storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found")
    }
}
